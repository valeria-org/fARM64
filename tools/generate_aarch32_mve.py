#!/usr/bin/env python3
"""Reproduce MVE semantic tables from the pinned DDI0553B.s encoding diagrams.

Python 3.10+, PyMuPDF and LLVM 21 are generation-only dependencies. Run:
    python tools/generate_aarch32_mve.py
    python tools/generate_aarch32_mve.py --check
    cargo test --test aarch32_mve

The official Arm manual stays in ignored refs/. Its factual encoding diagrams
are extracted geometrically by extract_mve_diagrams.py, preserving page/field
provenance. This generator enumerates every nonregister encoding parameter and
uses LLVM 21 as an independent oracle. Runtime tables contain semantic operand
fields and exact affine/XOR parameter cubes, never an encoding-text dictionary.
"""
import argparse
import collections
import copy
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import urllib.request

import mve_tables as oracle

ROOT = Path(__file__).resolve().parents[1]
CACHE = ROOT / 'refs/mve-generator'
SOURCE_URL = 'https://documentation-service.arm.com/static/62501530caabfd7b3c13e9d2'
SOURCE_HASH = '8252cbe135e65d9dafe715e590223221e6e2c894250225786f6c3b5436440313'
REG_FIELDS = {'Qd', 'Qda', 'Qm', 'Qn', 'Rm', 'Rn', 'Rt', 'Rt2', 'Rda',
              'RdaHi', 'RdaLo', 'Rdm', 'Rdn', 'RdnHi', 'RdnLo', 'Vd', 'Vm', 'Vn', 'D', 'M', 'N', 'Da'}
TAIL_FAMILIES = {'C2.4.67', 'C2.4.103', 'C2.4.492'}
LANE_FAMILIES = {'C2.4.393', 'C2.4.402'}
SYSTEM_FAMILIES = {'C2.4.406', 'C2.4.407'}
SHARED_FP_FAMILIES = {'C2.4.63', 'C2.4.64', 'C2.4.362', 'C2.4.363', 'C2.4.364',
                      'C2.4.390', 'C2.4.391', 'C2.4.392', 'C2.4.397', 'C2.4.427',
                      'C2.4.432', 'C2.4.470', 'C2.4.482', 'C2.4.483', 'C2.4.484'}


def cached(name, generate):
    path = CACHE / name
    if path.exists():
        return json.loads(path.read_text())
    value = generate()
    path.write_text(json.dumps(value) + '\n')
    return value


def primary(records):
    words = {}
    for record in records:
        mask, value = int(record['mask'], 16), int(record['value'], 16)
        register_mask = 0
        for field in record['fields']:
            if field['name'] in REG_FIELDS:
                register_mask |= sum(1 << bit for bit in field['bits'])
                # Choose legal distinct witnesses for scalar shifts, paired
                # core moves and writeback gather loads before parameter
                # enumeration. Every actual register value is probed later.
                baseline = {'Rm': 2, 'Rt2': 1, 'Qn': 1, 'Qm': 2}.get(field['name'], 0)
                value |= baseline << field['start']
        bits = [bit for bit in range(32) if (~mask & ~register_mask) >> bit & 1]
        if len(bits) > 16:
            raise RuntimeError((record['id'], 'unbounded parameter inventory', len(bits)))
        for combination in range(1 << len(bits)):
            word = value | sum(((combination >> index) & 1) << bit for index, bit in enumerate(bits))
            words.setdefault(word, []).append(record['id'])
    print('Primary parameter candidates', len(words), flush=True)
    decoded = cached('decoded.json', lambda: oracle.disassemble(list(words)))
    output = []
    for raw_word, text in decoded.items():
        word = int(raw_word)
        if word not in words:
            continue
        try:
            name, suffix, operands, mask = oracle.parse(text)
        except (ValueError, AssertionError, StopIteration) as error:
            raise RuntimeError((hex(word), text)) from error
        if not name.startswith('v') and name not in {'asrl', 'lsll', 'lsrl', 'sqrshr', 'sqrshrl', 'sqshl',
                'sqshll', 'srshr', 'srshrl', 'uqrshl', 'uqrshll', 'uqshl', 'uqshll', 'urshr', 'urshrl'}:
            continue
        if name.startswith('vcx'):
            continue
        # The source's shared VMRS/VMSR allocation also includes VFP state.
        if name in ['vmrs', 'vmsr'] and not any(o.get('name') in ['vpr', 'p0'] for o in operands):
            continue
        output.append([word, oracle.render(name, suffix, operands, mask), words[word]])
    # LLVM disassembly describes some CONSTRAINED UNPREDICTABLE register
    # combinations. Its independent assembler rejects these; keep only legal
    # semantic witnesses before inferring variable operand fields.
    assembled = oracle.assemble([row[1] for row in output])
    output = [row for index, row in enumerate(output) if index in assembled and oracle.valid_semantics(row[1])]
    found = set(identifier for _, _, origins in output for identifier in origins)
    missing = [record['id'] for record in records if record['id'] not in found]
    print('Primary legal semantic rows', len(output), 'unwitnessed source diagrams', missing, flush=True)
    return output


def mappings(data):
    grouped = collections.defaultdict(list)
    for row in data:
        grouped[oracle.key(row[1])].append(row)
    groups = list(grouped.values())
    probes, jobs, templates = [], [], []
    for group_index, group in enumerate(groups):
        word, text, _ = group[0]
        name, suffix, operands, mask = oracle.parse(text)
        templates.append([name, suffix, operands, mask])
        probes.append(text)
        jobs.append([group_index, -1, '', -1])
        paired = []
        if name == 'vmov' and len(operands) == 4:
            paired = [index for index, operand in enumerate(operands) if operand['kind'] == 'lane']
        for operand_index, operand in enumerate(operands):
            if paired and operand_index == paired[1]:
                continue
            fields = ['n'] if 'n' in operand else []
            if operand['kind'] == 'mem' and operand['index'] is not None:
                fields.append('index')
            for field in fields:
                cls = operand['icls'] if field == 'index' else operand['cls']
                limit = 8 if cls == 'q' else 16 if cls == 'r' else 32
                for number in range(limit):
                    mutated = copy.deepcopy(operands)
                    mutated[operand_index][field] = number
                    if paired and operand_index == paired[0]:
                        mutated[paired[1]]['n'] = number
                    probes.append(oracle.render(name, suffix, mutated, mask))
                    jobs.append([group_index, operand_index, field, number])
    print('Independent register probes', len(probes), flush=True)
    assembled = oracle.assemble(probes)
    baselines = {group: assembled[index] for index, (group, operand, field, number) in enumerate(jobs)
                 if operand == -1 and index in assembled}
    fields = [collections.defaultdict(dict) for _ in groups]
    for index, (group, operand, field, number) in enumerate(jobs):
        if operand >= 0 and index in assembled:
            fields[group][(operand, field)][number] = assembled[index]
    result = []
    for group, template in enumerate(templates):
        name, suffix, operands, mask = template
        maps = []
        for (operand, field), numbers in fields[group].items():
            baseline_number = operands[operand][field]
            baseline_word = baselines[group]
            mapping, available = [], 0
            for bit in range(5):
                number = baseline_number ^ (1 << bit)
                # A single baseline probe can be prohibited by early-clobber
                # register constraints. Other legal pairs still prove the bit.
                pairs = [(n,n^(1<<bit)) for n in numbers if n^(1<<bit) in numbers]
                for low, high in pairs:
                    delta = numbers[low] ^ numbers[high]
                    if delta and delta & (delta-1)==0:
                        mapping.append([bit,delta.bit_length()-1])
                        available |= 1<<bit
                        break
            fixed = baseline_number & ~available
            cls = operands[operand]['icls'] if field == 'index' else operands[operand]['cls']
            limit = 8 if cls == 'q' else 16 if cls == 'r' else 32
            # Early-clobber bans are relationships between operands, not bank
            # restrictions. Their independently probed field remains complete;
            # runtime validates each relationship using the final operands.
            allowed = sum(1 << number for number in range(limit) if number & ~available == fixed
                          and (cls != 'r' or number not in [13,15] or number in numbers))
            for number, encoded in numbers.items():
                reconstructed = baseline_word
                for bit, position in mapping:
                    if (number ^ baseline_number) >> bit & 1:
                        reconstructed ^= 1 << position
                if reconstructed != encoded or number & ~available != fixed:
                    raise RuntimeError(('nonlinear register map', name+suffix, operand, field, number, mapping))
            maps.append([operand, field, mapping, fixed, allowed])
        if name == 'vmov' and len(operands) == 4:
            pair = [index for index, operand in enumerate(operands) if operand['kind'] == 'lane']
            if len(pair) == 2:
                entry = next(value for value in maps if value[:2] == [pair[0], 'n'])
                maps.append([pair[1], *entry[1:]])
        for index, operand in enumerate(operands):
            for field in ['n'] + (['index'] if operand['kind'] == 'mem' and operand['index'] is not None else []):
                if field not in operand:
                    continue
                if not any(entry[:2] == [index, field] for entry in maps):
                    maps.append([index, field, [], operand[field], 1 << operand[field]])
        result.append([template, maps, groups[group], baselines[group]])
    print('Semantic shapes', len(result), 'valid register probes', len(assembled), flush=True)
    return result


def element(name, suffix, operand, cls):
    parts = suffix.lstrip('.').split('.')
    text = parts[0] if operand == 0 else parts[-1]
    if text and text[0].isdigit():
        text = 'i' + text
    if not text or not re.fullmatch('[isufp](8|16|32|64)', text):
        text = 'i32' if name == 'vmov' and cls == 'q' else ''
    if operand == 0 and text:
        width = int(text[1:])
        if name in ['vmullb', 'vmullt', 'vqdmullb', 'vqdmullt', 'vmovlb', 'vmovlt', 'vshllb', 'vshllt']:
            text = text[0] + str(width*2)
        if name in ['vmovnb', 'vmovnt', 'vqmovnb', 'vqmovnt', 'vqmovunb', 'vqmovunt',
                    'vshrnb', 'vshrnt', 'vrshrnb', 'vrshrnt', 'vqshrnb', 'vqshrnt',
                    'vqshrunb', 'vqshrunt', 'vqrshrnb', 'vqrshrnt', 'vqrshrunb', 'vqrshrunt']:
            text = ('u' if 'un' in name else text[0]) + str(width//2)
    return text.upper() if text else 'None'


def shapes_and_rows(groups, records):
    source = {r['id']: r for r in records}
    specs, rows = [], []
    for shape_index, (template, maps, group, baseline) in enumerate(groups):
        name, suffix, operands, vpt_mask = template
        origin = source[group[0][2][0]]
        map_dict = {(operand, field): (mapping, fixed, allowed) for operand, field, mapping, fixed, allowed in maps}
        args, emitted = [], []
        register_mask = 0
        def fmap(index, field):
            nonlocal register_mask
            mapping, fixed, allowed = map_dict[(index, field)]
            available = sum(1 << bit for bit, _ in mapping)
            encoded_map = sum(position << (bit*5) for bit, position in mapping)
            register_mask |= sum(1 << position for _, position in mapping)
            return f'Field{{map:0x{encoded_map:x},available:{available},fixed:{fixed},allowed:0x{allowed:x}}}'
        def arg(index, field):
            result = len(args)
            args.append([index, field])
            return result
        for index, operand in enumerate(operands):
            kind = operand['kind']
            cls = {'r': 0, 's': 1, 'd': 2, 'q': 3}.get(operand.get('cls'), 0)
            elem = element(name, suffix, index, operand.get('cls')) if cls else 'None'
            bits = int(elem[1:]) if elem != 'None' else 0
            lanes = (128 if cls == 3 else 64 if cls == 2 else 32)//bits if bits else 1
            if kind in ['reg', 'lane']:
                lane = arg(index, 'lane') if kind == 'lane' else 255
                emitted.append(f'Op::Reg({cls},{fmap(index,"n")},{str(operand.get("wb",False)).lower()},E::{elem},{lanes},{lane})')
            elif kind == 'list':
                emitted.append(f'Op::List({cls},{fmap(index,"n")},E::{elem},{lanes},{operand["count"]},{operand["stride"]})')
            elif kind == 'mem':
                has_index = operand['index'] is not None
                index_map = fmap(index, 'index') if has_index else 'Field::ZERO'
                index_cls = {'r': 0, 'q': 3}[operand['icls']]
                emitted.append(f'Op::Mem({cls},{fmap(index,"n")},{index_cls},{index_map},{str(has_index).lower()},{operand["shift"]},{str(operand["pre"]).lower()},{str(operand["wb"]).lower()},{arg(index,"disp")})')
            elif kind in ['imm', 'float']:
                immediate_kind = 2 if kind == 'float' else 1 if suffix == '.i64' else 0
                emitted.append(f'Op::Imm({immediate_kind},{arg(index,"value")})')
            elif kind == 'cond':
                emitted.append(f'Op::Condition(Condition::{operand["name"]})')
            elif kind == 'system':
                emitted.append('Op::ZeroRegister' if operand['name']=='zr' else 'Op::System(Sys::'+operand['name'].capitalize()+')')
            else:
                raise RuntimeError((name, kind))
        if len(args) > 3:
            raise RuntimeError((name, 'too many parameters', args))
        # Related integer allocation masks can redirect size=11 to a floating
        # comparison; classify the final semantic form, including these aliases.
        # Vector VMOV's F32 immediate expands bits under ExtType_Mve; it does
        # not execute floating-point arithmetic or require MVE-FP.
        fp = name != 'vmov' and any(part in ['f16','f32'] for part in suffix.split('.'))
        vpt = origin['vpt_compatible'] is True
        it = origin['it_compatible'] is not False
        # Single-lane core transfers and VPR moves are explicitly unpredicated.
        if name in ['vmrs', 'vmsr'] or name == 'vmov' and any(o['kind'] == 'lane' for o in operands):
            vpt = False
        specs.append(dict(name=name, suffix=suffix, vpt_mask=vpt_mask, fp=fp, vpt=vpt, it=it,
                          ops=emitted, mask=register_mask, args=args))
        for word, text, origins in group:
            actual = oracle.parse(text)[2]
            values = [(actual[index][field] or 0) & 0xffffffffffffffff for index, field in args]
            values += [0]*(3-len(values))
            rows.append([word & ~register_mask, shape_index, values])
    return specs, rows


def compress(specs, rows):
    cubes = {(word, shape, 0, (), tuple(args)) for word, shape, args in rows}
    for iteration in range(5):
        before = len(cubes)
        for bit in range(32):
            grouped = collections.defaultdict(dict)
            for word, shape, mask, terms, args in cubes:
                grouped[(shape, mask, terms)][word] = args
            result = set()
            for (shape, mask, terms), variants in grouped.items():
                consumed = set()
                xor = specs[shape]['name'] in ['vmov', 'vmvn', 'vorr', 'vbic']
                for word, args in sorted(variants.items()):
                    if word in consumed:
                        continue
                    high = word | (1 << bit)
                    if not (word | mask) >> bit & 1 and high in variants:
                        delta = tuple((a ^ b) if xor else (b-a) & 0xffffffffffffffff for a, b in zip(args, variants[high]))
                        result.add((word, shape, mask | (1 << bit), tuple(sorted(terms+((bit,delta),))), args))
                        consumed.add(high)
                    else:
                        result.add((word, shape, mask, terms, args))
            cubes = result
        print('Compression', iteration, 'cubes', len(cubes), flush=True)
        if len(cubes) == before:
            break
    return sorted(cubes)


def replace(path, marker, generated, check):
    start_marker, end_marker = '// BEGIN GENERATED '+marker, '// END GENERATED '+marker
    existing = path.read_text()
    start, end = existing.index(start_marker), existing.index(end_marker)
    replacement = start_marker+'\n'+generated
    if check:
        if existing[start:end] != replacement:
            raise RuntimeError(str(path)+' differs; regenerate without --check')
    else:
        path.write_text(existing[:start]+replacement+existing[end:])


def emit(specs, cubes, records, data, maps, check):
    source = ['#[rustfmt::skip]', 'static SHAPES: &[Shape] = &[']
    for shape in specs:
        source.append('Shape{mnemonic:M::'+shape['name'].capitalize()+',suffix:"'+shape['suffix']+'",mask:0x'+format(shape['mask'],'08x')+
                      ',vpt_mask:'+str(shape['vpt_mask'])+',fp:'+str(shape['fp']).lower()+',vpt:'+str(shape['vpt']).lower()+
                      ',it:'+str(shape['it']).lower()+',ops:&['+','.join(shape['ops'])+']},')
    source += ['];', '#[rustfmt::skip]', 'static ROWS: &[Row] = &[']
    for word, shape, mask, terms, args in cubes:
        encoded_terms = ','.join('Term{bit:'+str(bit)+',delta:['+','.join(f'0x{v:x}' for v in delta)+']}' for bit, delta in terms)
        source.append(f'Row{{word:0x{word:08x},shape:{shape},args:['+','.join(f'0x{v:x}' for v in args)+f'],variable:0x{mask:08x},terms:&[{encoded_terms}]}},')
    source += ['];', '#[rustfmt::skip]']
    masks = sorted({specs[shape]['mask'] | mask for _, shape, mask, _, _ in cubes})
    source.append('static MASKS: &[u32] = &['+','.join(f'0x{v:x}' for v in masks)+'];')
    index = sorted(range(len(cubes)), key=lambda i: cubes[i][1])
    source += ['#[rustfmt::skip]', 'static ENCODE: &[u16] = &[']
    source += [','.join(map(str,index[start:start+24]))+',' for start in range(0,len(index),24)]
    source += ['];', '#[rustfmt::skip]']
    allocations = sorted({(int(r['mask'],16),int(r['value'],16)) for r in records})
    source.append('static ALLOCATIONS: &[(u32,u32)] = &['+','.join(f'(0x{m:x},0x{v:x})' for m,v in allocations)+'];')
    replace(ROOT/'src/arm32/mve.rs', 'MVE TABLES', '\n'.join(source)+'\n', check)
    fixtures = {(word,text) for word,text,_ in data}
    high_texts = []
    for template, maps_for_group, group, baseline in maps:
        name, suffix, operands, mask = template
        for index, field, mapping, fixed, allowed in maps_for_group:
            for number in range(31, -1, -1):
                if not allowed >> number & 1:
                    continue
                mutated = copy.deepcopy(operands)
                mutated[index][field] = number
                if name=='vmov' and len(operands)==4 and operands[index]['kind']=='lane':
                    for second,operand in enumerate(operands):
                        if operand['kind']=='lane':
                            mutated[second]['n']=mutated[index][field]
                text = oracle.render(name,suffix,mutated,mask)
                if oracle.valid_semantics(text):
                    high_texts.append(text)
                    break
    for index,word in oracle.assemble(high_texts).items():
        fixtures.add((word,high_texts[index]))
    fixture_lines = ['#[rustfmt::skip]', 'static FIXTURES: &[(u32,&str)] = &[']
    def normalize(text):
        name,suffix,operands,mask = oracle.parse(text)
        tokens = oracle.splitops(text.split(None,1)[1]) if ' ' in text else []
        for index,operand in enumerate(operands):
            if operand['kind']=='imm':
                tokens[index]='#0x'+format(operand['value'],'x')
            elif operand['kind']=='float':
                import struct
                tokens[index]='#'+str(struct.unpack('<f',struct.pack('<I',operand['value']))[0])
        text=text.split()[0]+(' '+', '.join(tokens) if tokens else '')
        text=re.sub(r'\br13\b','sp',text)
        text=re.sub(r'\br14\b','lr',text)
        return text
    fixture_lines += [f'(0x{word:08x},"{normalize(text)}"),' for word,text in sorted(fixtures)]
    fixture_lines += ['];']
    replace(ROOT/'tests/aarch32_mve.rs', 'MVE FIXTURES', '\n'.join(fixture_lines)+'\n', check)
    print('Generated',len(specs),'shapes',len(cubes),'cubes',len(fixtures),'independent fixtures',flush=True)


def main():
    global CACHE
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    parser.add_argument('--llvm-mc', default='llvm-mc')
    args = parser.parse_args()
    os.chdir(ROOT)
    oracle.LLVM = args.llvm_mc
    version = subprocess.run([args.llvm_mc,'--version'],check=True,capture_output=True,text=True).stdout
    if not re.search(r'version 21\.',version):
        raise RuntimeError('MVE generator requires LLVM 21')
    source = ROOT/'refs/profile_v8m.pdf'
    if not source.exists():
        source.parent.mkdir(parents=True, exist_ok=True)
        with urllib.request.urlopen(SOURCE_URL) as response:
            source.write_bytes(response.read())
    if hashlib.sha256(source.read_bytes()).hexdigest() != SOURCE_HASH:
        raise RuntimeError('MVE primary manual SHA-256 mismatch')
    if not (ROOT/'refs/mve_diagram_inventory.json').exists():
        subprocess.run([sys.executable,str(ROOT/'tools/extract_mve_diagrams.py')],check=True)
    inventory = json.loads((ROOT/'refs/mve_diagram_inventory.json').read_text())
    digest = hashlib.sha256()
    for input_file in [Path(__file__), ROOT/'tools/mve_tables.py', ROOT/'refs/mve_diagram_inventory.json']:
        digest.update(input_file.read_bytes())
    digest.update(version.encode())
    CACHE /= digest.hexdigest()[:20]
    CACHE.mkdir(parents=True, exist_ok=True)
    records = [record for record in inventory['encodings'] if record['family'].split()[0] not in TAIL_FAMILIES | SHARED_FP_FAMILIES
               and (record['feature_class']=='Mve' or record['family'].split()[0] in LANE_FAMILIES | SYSTEM_FAMILIES)]
    manifest = dict(source_url=SOURCE_URL,sha256=SOURCE_HASH,revision='DDI0553B.s',llvm=version.splitlines()[1],
                    encoding_ids=[r['id'] for r in records])
    (CACHE/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
    data = cached('primary-legal-final.json',lambda: primary(records))
    maps = cached('maps.json',lambda: mappings(data))
    emitted = cached('shapes-final.json',lambda: shapes_and_rows(maps,records))
    specs, rows = emitted
    cubes = cached('cubes.json',lambda: compress(specs,rows))
    emit(specs,cubes,records,data,maps,args.check)


if __name__=='__main__':
    main()
