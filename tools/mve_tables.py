"""Independent LLVM oracle and semantic parser for M-profile vector tables."""
import copy
import os
import re
import struct
import subprocess

TRIPLE = 'thumbv8.1m.main-none-eabi'
ATTRS = '+mve.fp,+fp64,+8msecext,+lob'
LLVM = os.environ.get('FARM64_MVE_LLVM', 'llvm-mc')


def splitops(text):
    parts, part, depth = [], '', 0
    for char in text:
        if char in '[{':
            depth += 1
        if char in ']}':
            depth -= 1
        if char == ',' and depth == 0:
            parts.append(part.strip())
            part = ''
        else:
            part += char
    if part.strip():
        parts.append(part.strip())
    return parts


def reg(text):
    match = re.fullmatch(r'([rsdq])(\d+)(!?)', text)
    if match:
        return match[1], int(match[2]), bool(match[3])
    if text in ['sp', 'lr', 'pc']:
        return 'r', ['sp', 'lr', 'pc'].index(text) + 13, False
    raise ValueError(text)


VPT_NAMES = {8: 't', 4: 'tt', 12: 'te', 2: 'ttt', 6: 'tte', 10: 'tee',
             14: 'tet', 1: 'tttt', 3: 'ttte', 5: 'ttee', 7: 'ttet',
             9: 'teee', 11: 'teet', 13: 'tett', 15: 'tete'}
COND = {'eq': 'Eq', 'ne': 'Ne', 'hs': 'Cs', 'cs': 'Cs', 'lo': 'Cc', 'cc': 'Cc',
        'mi': 'Mi', 'pl': 'Pl', 'vs': 'Vs', 'vc': 'Vc', 'hi': 'Hi', 'ls': 'Ls',
        'ge': 'Ge', 'lt': 'Lt', 'gt': 'Gt', 'le': 'Le', 'al': 'Al'}


def parse(text):
    fields = text.split(None, 1)
    head, tail = fields[0], fields[1] if len(fields) > 1 else ''
    name = head.split('.')[0]
    suffix = head[len(name):]
    mask = 0
    if name.startswith(('vpst', 'vpt')):
        prefix = 'vpst' if name.startswith('vpst') else 'vpt'
        block = 't' + name[len(prefix):]
        mask = next(k for k, v in VPT_NAMES.items() if v == block)
        name = prefix
    operands = []
    for token in splitops(tail):
        if token.startswith('{'):
            regs = [reg(r) for r in splitops(token[1:-1])]
            operands.append(dict(kind='list', cls=regs[0][0], n=regs[0][1],
                                 count=len(regs), stride=regs[1][1]-regs[0][1] if len(regs)>1 else 1))
        elif token.startswith('['):
            args = splitops(token[1:token.rindex(']')])
            cls, number, _ = reg(args[0])
            value = dict(kind='mem', cls=cls, n=number, index=None, icls='r',
                         disp=0, shift=0, pre=True, wb=token.endswith('!'))
            if len(args) > 1:
                if args[1].startswith('#'):
                    value['disp'] = int(args[1][1:], 0)
                else:
                    value['icls'], value['index'], _ = reg(args[1])
            if len(args) > 2:
                assert args[2].startswith(('uxtw #', 'lsl #')), args
                value['shift'] = int(args[2].split('#')[1])
            operands.append(value)
        elif token.startswith('#'):
            literal = token[1:]
            if any(c in literal for c in '.e') and not literal.startswith(('0x', '-0x')):
                value = struct.unpack('<I', struct.pack('<f', float(literal)))[0]
                operands.append(dict(kind='float', value=value))
            else:
                operands.append(dict(kind='imm', value=int(literal, 0) & 0xffffffffffffffff))
        elif re.fullmatch(r'[sdq]\d+\[\d+\]', token):
            register, lane = token[:-1].split('[')
            cls, number, _ = reg(register)
            # Arm's M-profile lane-transfer syntax uses Q registers. LLVM
            # prints the equivalent D alias for the old single-lane form.
            if cls == 'd' and name == 'vmov':
                bits = int(suffix.lstrip('.')[1:] if suffix.lstrip('.')[:1] in 'isu' else suffix.lstrip('.') or '32')
                lane = int(lane) + (number & 1) * (64 // bits)
                number //= 2
                cls = 'q'
            operands.append(dict(kind='lane', cls=cls, n=number, lane=int(lane)))
        elif token in COND:
            operands.append(dict(kind='cond', name=COND[token]))
        else:
            try:
                cls, number, wb = reg(token)
                operands.append(dict(kind='reg', cls=cls, n=number, wb=wb))
            except ValueError:
                operands.append(dict(kind='system', name=token))
    if len(operands) >= 2 and operands[-2]['kind'] == 'mem' and operands[-1]['kind'] == 'imm':
        immediate = operands.pop()
        operands[-1].update(disp=immediate['value'], pre=False, wb=True)
    return name, suffix, operands, mask


def key(text):
    name, suffix, operands, mask = parse(text)
    shape = []
    for operand in operands:
        value = operand.copy()
        if 'n' in value:
            value.pop('n')
        if value['kind'] == 'lane':
            value['lane'] = 'arg'
        if value['kind'] == 'mem':
            value['disp'] = 'arg'
            value['index'] = 'reg' if value['index'] is not None else None
        if value['kind'] in ['imm', 'float']:
            value['value'] = 'arg'
        shape.append(tuple(sorted(value.items())))
    return name, suffix, tuple(shape), mask


def valid_semantics(text):
    """DDI0553B.s early-clobber constraints omitted by LLVM disassembly."""
    name, suffix, operands, _ = parse(text)
    def number(index, cls):
        if index<len(operands) and operands[index].get('cls')==cls and operands[index]['kind'] in ['reg','lane']:
            return operands[index]['n']
        return None
    if name in ['vmrs','vmsr'] and any(o['kind']=='reg' and o.get('cls')=='r' and o['n'] in [13,15] for o in operands):
        return False
    if name=='vmov' and len(operands)==4 and number(0,'r') is not None and number(0,'r')==number(1,'r'):
        return False
    if name in ['asrl','lsll','sqrshrl','uqrshll'] and number(2,'r') is not None and number(2,'r') in [number(0,'r'),number(1,'r')]:
        return False
    if name in ['sqrshr','uqrshl'] and number(0,'r')==number(1,'r'):
        return False
    if name=='vcadd' and suffix.endswith('32') and number(0,'q')==number(2,'q'):
        return False
    if name in ['vmullb','vmullt','vqdmullb','vqdmullt'] and suffix in ['.s32','.u32']:
        if number(0,'q')==number(1,'q') or number(2,'q') is not None and number(0,'q')==number(2,'q'):
            return False
    for operand in operands:
        if operand['kind']=='mem':
            if operand['cls']=='r' and (operand['n']==15 or operand['n']==13 and operand['wb']):
                return False
            if name.startswith('vld') and number(0,'q') is not None:
                if operand['cls']=='q' and operand['n']==number(0,'q') or operand['icls']=='q' and operand['index']==number(0,'q'):
                    return False
    return True


def render(name, suffix, operands, mask=0):
    if mask:
        name += VPT_NAMES[mask][1:]
    out = []
    for operand in operands:
        kind = operand['kind']
        if kind == 'reg':
            out.append(operand['cls'] + str(operand['n']) + ('!' if operand['wb'] else ''))
        elif kind == 'lane':
            out.append(operand['cls'] + str(operand['n']) + '[' + str(operand['lane']) + ']')
        elif kind == 'list':
            out.append('{' + ', '.join(operand['cls']+str(operand['n']+j*operand['stride']) for j in range(operand['count'])) + '}')
        elif kind == 'mem':
            text = operand['cls'] + str(operand['n'])
            if operand['index'] is not None:
                text += ', ' + operand['icls'] + str(operand['index'])
                if operand['shift']:
                    text += ', uxtw #' + str(operand['shift'])
            elif operand['disp'] and operand['pre']:
                value = operand['disp']
                text += ', #' + str(value if value < 1<<63 else value-(1<<64))
            out.append('[' + text + ']' + ('!' if operand['wb'] and operand['pre'] else ''))
            if not operand['pre']:
                value = operand['disp']
                out.append('#' + str(value if value < 1<<63 else value-(1<<64)))
        elif kind == 'float':
            value = format(struct.unpack('<f', struct.pack('<I', operand['value']))[0], '.9g')
            out.append('#' + value + ('.0' if '.' not in value and 'e' not in value else ''))
        elif kind == 'imm':
            out.append('#' + str(operand['value']))
        elif kind == 'cond':
            out.append(next(k for k, v in COND.items() if v == operand['name']))
        else:
            out.append(operand['name'])
    return name + suffix + (' ' + ', '.join(out) if out else '')


def assemble(lines):
    source = '.syntax unified\n.thumb\n'
    for index, line in enumerate(lines):
        source += f'L{index}:\n{line}\n'
        name = line.split()[0].split('.')[0]
        if name.startswith(('vpt', 'vpst')):
            prefix = 'vpst' if name.startswith('vpst') else 'vpt'
            block = 't' + name[len(prefix):]
            source += ''.join(f'vadd{predicate}.i32 q0, q0, q0\n' for predicate in block)
    result = subprocess.run([LLVM, '--triple='+TRIPLE, '--mattr='+ATTRS, '--show-encoding'],
                            input=source, text=True, capture_output=True)
    words, index = {}, None
    for line in result.stdout.splitlines():
        match = re.match(r'L(\d+):', line)
        if match:
            index = int(match[1])
        match = re.search(r'encoding: \[([0-9a-fx, ]+)\]', line)
        if match and index not in words:
            data = bytes(int(v, 16) for v in match[1].split(','))
            words[index] = int.from_bytes(data[:2], 'little') << 16 | int.from_bytes(data[2:], 'little')
    return words


def disassemble(words):
    result = {}
    for start in range(0, len(words), 10000):
        chunk = words[start:start+10000]
        source = ''
        for word in chunk:
            data = (word >> 16).to_bytes(2, 'little') + (word & 0xffff).to_bytes(2, 'little')
            source += '[' + ' '.join(f'0x{v:02x}' for v in data) + ']\n'
            # The independent disassembler retains VPT state across lines.
            # Drain any block so every requested word is decoded in isolation.
            source += '[0x00 0xbf 0x00 0xbf 0x00 0xbf 0x00 0xbf]\n'
        output = subprocess.run([LLVM, '--disassemble', '--triple='+TRIPLE, '--mattr='+ATTRS, '--show-encoding'],
                                input=source, text=True, capture_output=True)
        for line in output.stdout.splitlines():
            match = re.search(r'encoding: \[([0-9a-fx, ]+)\]', line)
            if match:
                data = bytes(int(v, 16) for v in match[1].split(','))
                if len(data) != 4:
                    continue
                word = int.from_bytes(data[:2], 'little') << 16 | int.from_bytes(data[2:], 'little')
                result[word] = line.split('@')[0].strip()
        print('Disassembled', start + len(chunk), 'valid', len(result), flush=True)
    return result
