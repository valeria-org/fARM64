#!/usr/bin/env python3
"""Audit every pinned AARCHMRS alias, including conditional preference predicates."""
import argparse
import collections
import concurrent.futures
from dataclasses import dataclass
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess

import audit_aarch32_coverage as base
from inventory_aarch32 import ARM_LICENSE


@dataclass
class Bits:
    value: int
    width: int
    mask: int = -1

    def __post_init__(self):
        if self.mask == -1:
            self.mask = (1 << self.width)-1


def number(x):
    return x.value if isinstance(x, Bits) else x


def equal(a, b):
    if isinstance(a, Bits) and a.mask != (1 << a.width)-1:
        a, b = b, a
    return number(a) & b.mask == b.value if isinstance(b, Bits) else number(a) == number(b)


def ror(value, amount):
    amount &= 31
    return (value >> amount | value << ((32-amount)&31)) & 0xffffffff


def t32_imm(value):
    if value >> 10 == 0:
        byte = value & 255
        return (byte, byte * 0x10001, byte * 0x10100, byte * 0x1010101)[value >> 8 & 3]
    return ror((value & 127)|128, value >> 7)


A32_IMM = {ror(v, r*2) for v in range(256) for r in range(16)}
T32_IMM = {t32_imm(v) for v in range(4096)}


def evaluate(node, env, in_it):
    kind = node['_type']
    if kind in ('AST.Bool', 'AST.Integer'):
        return node['value']
    if kind == 'AST.Identifier':
        return env[node['value']]
    if kind == 'Values.Value':
        bits = node['value'].strip("'")
        return Bits(int(bits.replace('x', '0'), 2), len(bits),
                    int(bits.replace('0', '1').replace('x', '0'), 2))
    if kind == 'AST.Set':
        return [evaluate(v, env, in_it) for v in node['values']]
    if kind == 'AST.UnaryOp':
        x = evaluate(node['expr'], env, in_it)
        if node['op'] == '!': return not x
        if node['op'] == 'NOT':
            assert isinstance(x, Bits)
            return Bits(~x.value & ((1 << x.width)-1), x.width)
        raise ValueError('Unknown unary '+node['op'])
    if kind == 'AST.SquareOp':
        span = node['arguments'][0]
        if span['_type'] == 'AST.Slice':
            high = number(evaluate(span['left'], env, in_it)); low = number(evaluate(span['right'], env, in_it))
        else:
            high = low = number(evaluate(span, env, in_it))
        return Bits(number(evaluate(node['var'], env, in_it)) >> low & ((1 << (high-low+1))-1), high-low+1)
    if kind == 'AST.Function':
        name = node['name']
        if name == 'InITBlock': return in_it
        if name == 'IsFeatureImplemented': return True
        args = [evaluate(x, env, in_it) for x in node['arguments']]
        if name == 'UInt': return number(args[0])
        if name == 'SInt':
            x = args[0]; return x.value - (1 << x.width) if x.value & (1 << (x.width-1)) else x.value
        if name == 'BitCount': return number(args[0]).bit_count()
        if name == 'T32ExpandImm': return t32_imm(number(args[0]))
        if name == 'T32EncodingExists': return number(args[0]) in T32_IMM
        if name == 'A32EncodingExists': return number(args[0]) in A32_IMM
        raise ValueError('Unknown function '+name)
    if kind == 'AST.BinaryOp':
        a = evaluate(node['left'], env, in_it); b = evaluate(node['right'], env, in_it); op = node['op']
        if op == '::':
            assert isinstance(a, Bits) and isinstance(b, Bits)
            return Bits(a.value << b.width | b.value, a.width+b.width, a.mask << b.width | b.mask)
        if op == 'IN': return any(equal(a, x) for x in b)
        if op == '==': return equal(a, b)
        if op == '!=': return not equal(a, b)
        if op == '&&': return bool(a and b)
        if op == '||': return bool(a or b)
        a, b = number(a), number(b)
        if op == '<': return a < b
        if op == '>': return a > b
        if op == '>=': return a >= b
        if op == 'XOR':
            width = max(getattr(evaluate(node['left'], env, in_it), 'width', 1),
                        getattr(evaluate(node['right'], env, in_it), 'width', 1))
            return Bits(a ^ b, width)
        if op == 'MOD': return a % b
    raise ValueError('Unhandled AST '+str(node))


def chains(source):
    out = {}
    def walk(node, stack, isa, parent=None):
        stack = stack+[node]
        if node['_type'] == 'Instruction.Instruction': parent = node['name']
        if node['_type'] == 'Instruction.InstructionAlias': out[(isa, parent, node['name'])] = stack
        for child in node.get('children', []): walk(child, stack, isa, parent)
    for isa in source['instructions']:
        if isa['name'] in ('A32', 'T32'): walk(isa, [], isa['name'])
    return out


def environment(word, chain):
    env = {}
    for frame in chain:
        for f in (frame.get('encoding') or {}).get('values', []):
            if 'name' in f:
                width = f['range']['width']; low = f['range']['start']
                env[f['name']] = Bits(word >> low & ((1 << width)-1), width)
    return env


def legal(word, chain, it):
    # Field identifiers are scoped: inner opcode tables reuse op0/op1 names.
    return all(not frame.get('condition') or
               bool(evaluate(frame['condition'], environment(word, chain[:n+1]), it))
               for n, frame in enumerate(chain))


def prefer(word, chain, it):
    return bool(evaluate(chain[-1]['preferred'], environment(word, chain), it))


def literal(assembly):
    return next(x['value'] for x in assembly['symbols'] if x['_type'] == 'Instruction.Symbols.Literal').lower()


def guided(row, alias, chain, word):
    fields = {}
    for frame in chain:
        for f in (frame.get('encoding') or {}).get('values', []):
            if 'name' in f: fields[f['name']] = f
    def force(node):
        nonlocal word
        if not isinstance(node, dict): return
        if node.get('_type') == 'AST.BinaryOp' and node['op'] == '==':
            a, b = node['left'], node['right']
            if a.get('_type') == 'AST.Function' and a['name'] == 'UInt': a = a['arguments'][0]
            if a.get('_type') == 'AST.Identifier' and a['value'] in fields:
                try: v = evaluate(b, environment(word, chain), False)
                except (KeyError, ValueError): v = None
                if v is not None:
                    f = fields[a['value']]; start = f['range']['start']; width = f['range']['width']
                    free = ((1 << width)-1) ^ base.pattern(f['value']['value'])[1]
                    word = word & ~(free << start) | (number(v) & free) << start
        for v in node.values():
            if isinstance(v, dict): force(v)
            elif isinstance(v, list):
                for x in v: force(x)
    if chain[-1].get('condition'): force(chain[-1]['condition'])
    force(alias['preferred'])
    # Assembly literals imply selectors that several alias AST conditions omit.
    # These are verified by the independent disassembler, not relaxed predicates.
    spelling = literal(alias['assembly']).rstrip('s')
    def set_field(name, value):
        nonlocal word
        if name not in fields: return
        f = fields[name]; start = f['range']['start']; width = f['range']['width']
        free = ((1 << width)-1) ^ base.pattern(f['value']['value'])[1]
        word = word & ~(free << start) | (value & free) << start
    if row['operation_id'].startswith('MOV') and spelling in ('lsl', 'lsr', 'asr', 'ror', 'rrx'):
        set_field('stype', {'lsl': 0, 'lsr': 1, 'asr': 2, 'ror': 3, 'rrx': 3}[spelling])
        if spelling == 'lsl':
            set_field('imm5', 1); set_field('imm2', 1)
        if spelling == 'rrx':
            set_field('imm5', 0); set_field('imm3', 0); set_field('imm2', 0)
    if spelling in ('push', 'pop'):
        set_field('Rn', 13); set_field('W', 1)
    if row['encoding_id'] == 'B_T4':
        set_field('S', 0); set_field('J1', 1); set_field('J2', 1)
        set_field('imm10', 0); set_field('imm11', 0)
    return word


CONDITIONS = ('eq', 'ne', 'cs', 'hs', 'cc', 'lo', 'mi', 'pl', 'vs', 'vc',
              'hi', 'ls', 'ge', 'lt', 'gt', 'le', 'al')
SOURCE_STEMS = set()


def stem(assembly):
    token = assembly.split()[0].lower().split('.')[0]
    if token not in SOURCE_STEMS and token[-2:] in CONDITIONS and token[:-2] in SOURCE_STEMS:
        token = token[:-2]
    return token


def classify(report, alias):
    actual = stem(report['farm64']); llvm = stem(report['llvm']); expected = report['alias_spelling']
    if not report['preferred_at_witness']:
        if actual == llvm:
            return 'alternate_assembler_spelling', 'Source preference is false; independent LLVM canonical mnemonic agrees.'
        if (actual, llvm) in (('stmia', 'stm'), ('ldmia', 'ldm')):
            return 'alternate_address_mode_synonym', 'Source preference is false; LLVM omits the explicit increment-after suffix.'
        word = int(report['word'], 16)
        n = ((word >> 7 & 1) << 4) | (word >> 16 & 15)
        m = ((word >> 5 & 1) << 4) | (word & 15)
        if report['encoding_id'].startswith('VORR_r_') and actual == 'vmov' and llvm == 'vorr' and n == m:
            return 'alternate_zero_shift', 'Source zero-shift spelling is not preferred; equal VORR inputs meet the primary VMOV preference.'
        return 'preferred_spelling_mismatch', f'Alternate source spelling unresolved: formatter {actual}; LLVM {llvm}.'
    if actual == expected:
        return 'preferred_spelling', 'Preferred source mnemonic agrees with typed formatter.'
    if report['encoding_id'] == 'ADR_T2' and expected == 'sub' and actual == llvm == 'subw':
        return 'plain_immediate_width', 'Negative-zero ADR uses the source SUB alias with the unambiguous plain-immediate SUBW spelling.'
    # Architectural synonym lists and a shifted MOV spell the same operations.
    if expected in ('stmia', 'stmea') and actual == 'stmia':
        return 'address_mode_synonym', 'STMIA and STMEA name the same increment-after transfer.'
    if expected in ('ldmia', 'ldmfd') and actual == 'ldmia':
        return 'address_mode_synonym', 'LDMIA and LDMFD name the same increment-after transfer.'
    if expected in ('mov', 'movs') and actual in ('lsl', 'lsls', 'lsr', 'lsrs', 'asr', 'asrs', 'ror', 'rors', 'rrx', 'rrxs') and actual == llvm:
        return 'shift_alias_priority', 'Shift mnemonic is the canonical spelling of the source shifted-MOV alias; LLVM agrees.'
    return 'preferred_spelling_mismatch', f'Source prefers {expected}; formatter gives {actual}; LLVM gives {llvm}.'


def farm(row, word, it):
    mode = 'arm' if row['instruction_set'] == 'A32' else 'thumb'
    blob = (bytes.fromhex('08bf') if it else b'')+base.raw(row, word)
    env = dict(os.environ, FARM64_VERIFY_ENCODE='1')
    p = subprocess.run(['target/debug/examples/aarch32.exe', mode, blob.hex()], text=True, capture_output=True, env=env)
    if p.returncode: return None, p.stderr.strip()
    line = p.stdout.splitlines()[-1].split('\t', 2)
    return {'width': int(line[1])*8, 'text': line[2]}, ''


def reassemble(report, row):
    """Validate formatter operands through independent assembly, including labels."""
    text = report['farm64']; name = stem(text)
    report['assembly_projections'] = []
    # LLVM21's ARM extra-load parser crashes when a PC offset is omitted.
    # An explicit zero is the identical architectural addressing operand.
    if report['instruction_set'] == 'A32' and name in ('ldrh', 'ldrsb', 'ldrsh'):
        if '[pc]' in text: report['assembly_projections'].append('Explicit zero PC offset avoids LLVM21 extra-load parser crash.')
        text = text.replace('[pc]', '[pc, #0]')
    if (report['encoding_id'] == 'MUL_T2' and report['alias_id'] == 'T2B'
            and report['preferred_at_witness'] and name == 'mul' and report['in_it']
            and text.split()[0].endswith('.w')):
        # The primary source requires this disambiguator; LLVM's assembler does
        # not accept it. Its equivalent narrow result is checked below.
        text = text.replace('.w ', ' ', 1)
        report['assembly_projections'].append('Primary MUL.W inside IT: LLVM21 rejects .W, so project the identical operands without its unsupported suffix.')
    ip = 2 if report['in_it'] else 0
    if name in ('b', 'bl', 'blx', 'adr'):
        match = re.search(r'0x([0-9a-f]+)$', text)
        if not match: return 'unresolved', 'Cannot project the absolute branch/address operand.'
        pc = ip + (8 if report['instruction_set'] == 'A32' else 4)
        if name == 'adr' or name == 'blx' and report['instruction_set'] == 'T32': pc &= ~3
        displacement = (int(match[1], 16)-pc+0x80000000) % 0x100000000-0x80000000
        text = text[:match.start()]+f'#{displacement}'
        report['assembly_projections'].append('Absolute instruction target projected to LLVM displacement.')
    source = '.syntax unified\n'+('.arm\n' if report['instruction_set'] == 'A32' else '.thumb\n')
    if report['in_it']: source += 'it eq\n'
    source += text+'\n'
    triple = 'armv8a-none-eabi' if report['instruction_set'] == 'A32' else 'thumbv8a-none-eabi'
    p = subprocess.run(['llvm-mc', '--triple='+triple, '--mattr='+base.ATTRS, '--show-encoding'],
                       input=source, text=True, capture_output=True)
    encodings = re.findall(r'encoding: \[([^]]+)\]', p.stdout)
    if p.returncode or not encodings: return 'failed', p.stderr.strip()
    try: blob = bytes(int(x.strip(), 16) for x in encodings[-1].split(','))
    except ValueError: return 'unresolved', 'LLVM returned an unresolved fixup.'
    if blob.hex() == report['bytes']: return 'passed_exact', ''
    if report['instruction_set'] == 'A32' or len(blob) == 2:
        word = int.from_bytes(blob, 'little')
    else:
        word = int.from_bytes(blob[:2], 'little') << 16 | int.from_bytes(blob[2:], 'little')
    alternate = dict(row, width=len(blob)*8)
    decoded, diagnostic = farm(alternate, word, report['in_it'])
    if decoded and decoded['text'] == report['farm64']:
        return 'passed_canonical_equivalent', ''
    if decoded and name in ('mul', 'muls'):
        original = report['farm64'].split(' ', 1)
        alternate_text = decoded['text'].split(' ', 1)
        operands = alternate_text[1].split(', ') if len(alternate_text) == 2 else []
        if len(operands) == 2 and original[0].removesuffix('.w') == alternate_text[0]:
            if ', '.join(operands+[operands[0]]) == original[1]:
                return 'passed_canonical_equivalent', 'Narrow MUL carries the destination as its implicit third source; both forms suppress flag writes in IT.'
    return 'failed', f'Assembler {blob.hex()} decodes {decoded}; expected {report["farm64"]}. {diagnostic}'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--strict', action='store_true'); parser.add_argument('--trials', type=int, default=400)
    parser.add_argument('--skip-build', action='store_true', help='Use the already-built debug CLI.')
    args = parser.parse_args()
    path = Path('refs/Instructions.json'); source = json.loads(path.read_text()); chain = chains(source)
    inv = json.loads(Path('refs/aarch32_inventory.json').read_text()); aliases = inv['aliases']
    SOURCE_STEMS.update(literal(r['assembly']) for r in inv['encodings']+aliases)
    rows = {r['encoding_id']: r for r in inv['encodings']}
    previous = {r['encoding_id']: r for r in json.loads(Path('refs/aarch32_coverage_manifest.json').read_text())['encodings']}
    version = subprocess.check_output(['llvm-mc', '--version'], text=True).strip()
    oracle_signature = version+'\n'+base.ATTRS
    cache_path = Path('refs/aarch32_alias_oracle_cache.json')
    cache_state = json.loads(cache_path.read_text()) if cache_path.exists() else {}
    cache = cache_state.get('entries', {}) if cache_state.get('signature') == oracle_signature else {}
    if not args.skip_build: subprocess.run(['cargo', 'build', '--example', 'aarch32'], check=True)
    def witness(alias):
        key = (alias['instruction_set'], alias['encoding_id'], alias['alias_id']); frames = chain[key]
        row = rows[alias['encoding_id']]; name = literal(alias['assembly'])
        report = {k: alias[k] for k in ('instruction_set', 'encoding_id', 'alias_id', 'operation_id')}
        report.update(width=row['width'], alias_spelling=name, conditions=alias['conditions'], preferred=alias['preferred'])
        parent_word = int(previous[alias['encoding_id']]['witness']['word'], 16)
        trials = [guided(row, alias, frames, parent_word), parent_word]
        trials += [guided(row, alias, frames, w) for w in base.candidates(row, args.trials)]
        trials += list(base.candidates(row, args.trials))
        candidates = []
        try:
            for it in (False, True) if alias['instruction_set'] == 'T32' else (False,):
                for word in dict.fromkeys(trials):
                    if legal(word, frames, it): candidates.append((not prefer(word, frames, it), it, word))
        except (KeyError, ValueError, AssertionError) as error:
            report.update(status='source_predicate_unresolved', reason=str(error)); return report
        guided_word = trials[0]
        candidates.sort(key=lambda c: (c[0], c[1], c[2] != guided_word, c[2]))
        for nonpreferred, it, word in candidates:
            cache_key = f'{row["instruction_set"]}|{row["width"]}|{word:08x}'
            oracle = cache.get(cache_key)
            if oracle is None:
                oracle = base.oracle('llvm-mc', row, word); cache[cache_key] = oracle
            if not oracle['accepted']: continue
            decoded, error = farm(row, word, it)
            if decoded is None: continue
            if decoded['width'] != row['width'] or decoded['text'].startswith('.inst'): continue
            report.update(status='witnessed', word=f'0x{word:08x}', bytes=base.raw(row, word).hex(),
                          in_it=it, preferred_at_witness=not nonpreferred, llvm=oracle['text'],
                          farm64=decoded['text'], semantic_encode='passed')
            report['source_explicit_width'] = any(s.get('value') == 'W' for s in alias['assembly']['symbols'])
            report['mapping'], report['mapping_reason'] = classify(report, alias)
            if report['mapping'] == 'preferred_spelling_mismatch': report['status'] = 'preferred_spelling_mismatch'
            if nonpreferred and alias['preferred'] != {'_type': 'AST.Bool', 'value': False}:
                report['status'] = 'preferred_predicate_unwitnessed'
            if not nonpreferred and report['source_explicit_width'] and not decoded['text'].split()[0].endswith('.w'):
                report['status'] = 'preferred_width_mismatch'
            report['independent_reassembly'], diagnostic = reassemble(report, row)
            if diagnostic: report['reassembly_note'] = diagnostic
            if not report['independent_reassembly'].startswith('passed'):
                report['status'] = 'independent_reassembly_failure'; report['reassembly_diagnostic'] = diagnostic
            return report
        report.update(status='no_legal_witness', source_constrained_trials=len(candidates)); return report
    with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
        reports = list(pool.map(witness, aliases))
    summary = dict(collections.Counter(r['status'] for r in reports))
    mappings = dict(collections.Counter(r.get('mapping', 'unclassified') for r in reports))
    out = {'source_sha256': hashlib.sha256(path.read_bytes()).hexdigest(), 'summary': summary,
           'reassembly_summary': dict(collections.Counter(r.get('independent_reassembly', 'unclassified') for r in reports)),
           'mapping_summary': mappings, 'llvm_version': '\n'.join(version.splitlines()[:2]),
           'aliases': reports, 'limitations': ['Alternate assembler aliases need not be the preferred disassembly.',
                                             'Preferred predicates are evaluated with explicit IT state and inherited fields.']}
    Path('refs/aarch32_alias_coverage_manifest.json').write_text(json.dumps(out, indent=2)+'\n')
    cache_path.write_text(json.dumps({'signature': oracle_signature, 'entries': cache})+'\n'); print(summary)
    if all(r['status'] == 'witnessed' for r in reports):
        lines = ['// Generated by tools/audit_aarch32_aliases.py from pinned Arm AARCHMRS.',
                 '// Every row passes inherited conditions, LLVM disassembly, and semantic encoding.',
                 '// (ISA, source word, byte length, IT context, source alias ID, canonical assembly, mapping)',
                 'const ALIASES: &[(Isa, u32, u8, bool, &str, &str, &str)] = &[']
        lines[0:0] = [('// '+line).rstrip() for line in ARM_LICENSE.splitlines()]+['//']
        for r in reports:
            isa = 'Arm' if r['instruction_set'] == 'A32' else 'Thumb'
            identity = '/'.join((r['instruction_set'], r['encoding_id'], r['alias_id']))
            quoted = ', '.join(json.dumps(x) for x in (identity, r['farm64'], r['mapping']))
            lines.append(f'    (Isa::{isa}, {r["word"]}, {r["width"]//8}, {str(r["in_it"]).lower()}, {quoted}),')
        lines.append('];')
        Path('tests/fixtures/aarch32_aliases.rs').write_text('\n'.join(lines)+'\n')
    if args.strict and any(r['status'] != 'witnessed' for r in reports): raise SystemExit(1)


if __name__ == '__main__': main()
