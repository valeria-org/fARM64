#!/usr/bin/env python3
"""Generate independent witnesses for every pinned AARCHMRS A32/T32 variant.

This is an audit, not a runtime dependency. LLVM acceptance corroborates source
allocation constraints; rejected trial words are never called missing coverage.
The BSD source has no ASL, so constrained-unpredictable semantics still require
manual/architectural tests. Cache and manifests remain in gitignored refs/.
"""
import argparse
import collections
import concurrent.futures
import hashlib
import json
import os
import random
import re
import subprocess
from pathlib import Path

ATTRS = '+v8.9a,+crc,+dsp,+neon,+vfp4,+fullfp16,+dotprod,+i8mm,+bf16,+fp16fml,+ras,+sb,+crypto'


def pattern(value):
    bits = value.strip("'")
    return (int(bits.replace('x', '0'), 2), int(''.join('0' if x == 'x' else '1' for x in bits), 2))


def equal(a, b):
    if isinstance(a, tuple):
        a, b = b, a
    return a & b[1] == b[0] if isinstance(b, tuple) else a == b


def evaluate(node, env):
    kind = node['_type']
    if kind in ('AST.Bool', 'AST.Integer'):
        return node['value']
    if kind == 'AST.Identifier':
        return env[node['value']]
    if kind == 'Values.Value':
        return pattern(node['value'])
    if kind == 'AST.Set':
        return [evaluate(x, env) for x in node['values']]
    if kind == 'AST.Function':
        assert node['name'] == 'IsFeatureImplemented'
        return True  # Inventory of all implemented optional extensions.
    if kind == 'AST.UnaryOp':
        assert node['op'] == '!'
        return not evaluate(node['expr'], env)
    if kind == 'AST.SquareOp':
        span = node['arguments'][0]
        hi, lo = evaluate(span['left'], env), evaluate(span['right'], env)
        return evaluate(node['var'], env) >> lo & ((1 << (hi - lo + 1)) - 1)
    if kind == 'AST.BinaryOp':
        a, b = evaluate(node['left'], env), evaluate(node['right'], env)
        op = node['op']
        if op == '&&':
            return bool(a and b)
        if op == 'IN':
            return any(equal(a, x) for x in b)
        if op == '==':
            return equal(a, b)
        if op == '!=':
            return not equal(a, b)
    raise ValueError(f'unsupported constraint: {node}')


def frames(source):
    result = {}

    def walk(node, inherited):
        own = inherited + [node]
        if node['_type'] == 'Instruction.Instruction':
            result[node['name']] = own
        for child in node.get('children', []):
            if child['_type'] != 'Instruction.InstructionAlias':
                walk(child, own)
    for isa in source['instructions']:
        if isa['name'] in ('A32', 'T32'):
            walk(isa, [])
    return result


def constraints(word, chain):
    env = {}
    for frame in chain:
        for f in (frame.get('encoding') or {}).get('values', []):
            if 'name' in f:
                env[f['name']] = word >> f['range']['start'] & ((1 << f['range']['width']) - 1)
        if frame.get('condition') and not evaluate(frame['condition'], env):
            return False
    return True


def candidates(row, limit):
    defaults = dict(cond=14, Rd=2, Rn=1, Rm=3, Rs=4, Ra=4, Rt=2, Rt2=3,
                    RdHi=3, RdLo=2, register_list=12, registers=12, coproc=5,
                    mode=19, imm8=3, mask=8, firstcond=1, P=1, U=1, size=0,
                    A=1, I=1, F=1)
    if row['instruction_set'] == 'T32':
        defaults['cond'] = 1
    if row['operation_id'].startswith(('STREX', 'STLEX')):
        defaults['Rd'] = 4
    if row['operation_id'].startswith(('REV', 'RBIT', 'CLZ')):
        defaults['Rm'] = 1
    if row['encoding_id'] == 'CMP_r_T2':
        defaults['N'] = 1  # Both low registers are constrained-unpredictable.
    if row['encoding_id'] == 'SUBS_PC_T5_AS':
        defaults['Rn'] = 14
    if row['operation_id'] == 'CPS':
        if row['encoding_id'].startswith('CPS_'):
            defaults.update(A=0, I=0, F=0)
        elif row['encoding_id'].endswith('_AS'):
            defaults['mode'] = 0
    fixed, mask = int(row['value'], 16), int(row['mask'], 16)
    word = fixed
    fields = []
    for f in row['fields']:
        _, m = pattern(f['value']['value'])
        free = ((1 << f['range']['width']) - 1) ^ m
        if free:
            fields.append((f.get('name'), f['range']['start'], free))
            word |= (defaults.get(f.get('name'), 0) & free) << f['range']['start']
    yield word
    # Local changes preserve ordinary safe registers and cover size/shift/list
    # specializations before deterministic random combinations are attempted.
    seen = {word}
    for name, start, free in fields:
        for value in (0, 1, 2, 3, 4, 8, 12, 15, 16, 31, 32, 63, 255):
            trial = word & ~(free << start) | ((value & free) << start)
            if trial not in seen:
                seen.add(trial)
                yield trial
    rng = random.Random(row['encoding_id'])
    for _ in range(limit):
        trial = fixed
        for name, start, free in fields:
            value = rng.randrange(free + 1)
            if name in ('Rd', 'Rn', 'Rm', 'Rs', 'Ra', 'Rt', 'Rt2', 'RdHi', 'RdLo'):
                value = rng.randrange(0, 12)
            if name == 'cond':
                value = defaults['cond']
            trial |= (value & free) << start
        assert trial & mask == fixed
        if trial not in seen:
            seen.add(trial)
            yield trial


def raw(row, word):
    width = row['width'] // 8
    if row['instruction_set'] == 'A32' or width == 2:
        return word.to_bytes(width, 'little')
    return (word >> 16).to_bytes(2, 'little') + (word & 65535).to_bytes(2, 'little')


def oracle(llvm, row, word):
    triple = 'armv8a-none-eabi' if row['instruction_set'] == 'A32' else 'thumbv8a-none-eabi'
    proc = subprocess.run([llvm, '--disassemble', '--triple=' + triple, '--mattr=' + ATTRS],
                          input=' '.join(f'0x{x:02x}' for x in raw(row, word)) + '\n',
                          text=True, capture_output=True, check=False)
    lines = [x.strip() for x in proc.stdout.splitlines() if x.strip() and not x.strip().startswith('.')]
    accepted = proc.returncode == 0 and 'invalid instruction encoding' not in proc.stderr and len(lines) == 1
    return dict(accepted=accepted, text=lines[0] if accepted else None,
                diagnostics=proc.stderr.strip())


def decode(executable, rows, verify_encode):
    env = os.environ.copy()
    if verify_encode:
        env['FARM64_VERIFY_ENCODE'] = '1'
    for isa, mode in [('A32', 'arm'), ('T32', 'thumb')]:
        # IT must terminate the stream, so its condition does not affect the next
        # unrelated witness. Addresses are recorded explicitly for branches.
        selected = [r for r in rows if r['instruction_set'] == isa and r.get('witness')]
        selected.sort(key=lambda r: r['operation_id'] == 'IT')
        packed = b''.join(bytes.fromhex(r['witness']['bytes']) for r in selected)
        proc = subprocess.run([executable, mode], input=packed.hex(), text=True, capture_output=True, env=env, check=True)
        decoded = [line.split('\t', 2) for line in proc.stdout.splitlines()]
        if len(decoded) != len(selected):
            raise ValueError('decoder did not consume one instruction per witness')
        for row, (ip, length, text) in zip(selected, decoded):
            row['farm64'] = dict(ip=ip, length=int(length), text=text)
            if text.startswith('.inst'):
                row['status'] = 'unsupported_or_rejected_legal_witness'
                row['reason'] = 'LLVM accepts the source-constrained witness; fARM64 rejects it.'
            elif int(length) != row['width'] // 8:
                row['status'] = 'wrong_length'
                row['reason'] = f'Source width {row["width"] // 8} bytes; decoder width {length} bytes.'
            else:
                row['semantic_encode'] = 'passed' if 'FARM64_VERIFY_ENCODE' in env else 'not_checked'
                actual = text.split()[0].split('.')[0]
                expected = row['source_spelling'].lower()
                row['status'] = 'decoded' if actual == expected or actual.startswith(expected) else 'decoded_canonical_alias'
                row['reason'] = f'Source operation {row["operation_id"]}; decoder spelling {actual}; LLVM spelling {row["witness"]["llvm"]}.'


def update_document(manifest):
    path = Path('docs/AARCH32_COVERAGE.md')
    doc = path.read_text(encoding='utf-8')
    begin, end = '<!-- AARCH32_WITNESS_AUDIT_BEGIN -->', '<!-- AARCH32_WITNESS_AUDIT_END -->'
    rows = manifest['encodings']
    accepted = sum('witness' in r for r in rows)
    decoded = sum(r['status'] in ('decoded', 'decoded_canonical_alias') for r in rows)
    encoded = sum(r.get('semantic_encode') == 'passed' for r in rows)
    aliases = [r for r in rows if r['status'] == 'decoded_canonical_alias']
    gaps = [r for r in rows if r['status'] not in ('decoded', 'decoded_canonical_alias')]
    lines = [begin, '## Representative architectural witnesses', '',
             f'The audit has {accepted}/{len(rows)} LLVM-accepted source-constrained witnesses,',
             f'{decoded}/{len(rows)} witnesses decoded at the correct width, and',
             f'{encoded}/{len(rows)} successful semantic encoder calls. LLVM oracle: `{manifest["llvm_version"]}`.',
             f'{len(aliases)} variants use a canonical spelling different from the source assembly literal.',
             'Each source ID, witness word, bytes, LLVM spelling, decoder result and reason is',
             'recorded in `refs/aarch32_coverage_manifest.json`. The oracle cache and manifest',
             'are intentionally gitignored and reproducible from the pinned source.', '',
             '```text', 'python tools/fetch_aarch32_specs.py',
             'python tools/inventory_aarch32.py refs/Instructions.json',
             'cargo build --example aarch32',
             'python tools/audit_aarch32_coverage.py --strict --verify-encode',
             'cargo test --test aarch32_dsp --test aarch32_base_extra', '```', '',
             '`--strict` fails for unresolved witnesses, decoder rejection or wrong length.',
             '`--verify-encode` sets `FARM64_VERIFY_ENCODE=1` in the decoder example; an',
             'encoder error fails the audit. Environment-supplied `FARM64_VERIFY_ENCODE`',
             'also enables this gate. Independent source-word poison and fresh-constructor',
             'tests remain separate: this gate does not prove every operand edit or exact',
             'byte preservation for alternate architectural encodings.', '',
             'The generator evaluates every inherited AARCHMRS allocation condition in',
             'its original field scope with optional features enabled. It uses deterministic',
             'register/immediate candidates and independent LLVM disassembly. Known CPS',
             'flag/mode and high-register CMP restrictions are respected; the T32 SUBS-PC',
             'witness uses the explicit LR assembly operand. A rejected trial is never',
             'classified as an implementation gap merely because a wildcard field default',
             'was malformed. The independent [Arm ISA 2024-03 manual](https://documentation-service.arm.com/static/66054b941bc22b03bca913ed)',
             'also establishes the Armv8-A R13 relaxations exercised by 130 LLVM-assembled',
             'LR/SP boundary fixtures, with reserved PC/duplicate-field neighbors.', '',
             'This establishes representative allocation coverage. It does not establish',
             'exhaustive coverage of every field value, historical',
             'versions, other architecture profiles, metadata, feature admission, or the',
             'complete C/C++ surface. Those areas have separate evidence described below.', '']
    if gaps:
        lines += ['Current concrete unresolved variants:', '']
        lines += [f'- `{r["encoding_id"]}`: {r["reason"]}' for r in gaps]
    else:
        lines += ['No source variant remains unsupported or unresolved in this witness audit.']
    lines += ['', 'Canonical mappings:', '']
    lines += [f'- `{r["encoding_id"]}`: `{r["source_spelling"]}` → `{r["farm64"]["text"]}`.' for r in aliases]
    lines += [end, '']
    section = '\n'.join(lines)
    if begin in doc:
        doc = doc[:doc.index(begin)] + section + doc[doc.index(end) + len(end):].lstrip('\n')
    else:
        doc = doc.replace('## Completion gates', section + '\n## Completion gates', 1)
    path.write_text(doc, encoding='utf-8')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--llvm', default='llvm-mc')
    parser.add_argument('--decoder', default='target/debug/examples/aarch32.exe')
    parser.add_argument('--trials', type=int, default=256)
    parser.add_argument('--workers', type=int, default=8)
    parser.add_argument('--strict', action='store_true', help='Fail for an unresolved, rejected or wrong-length witness.')
    parser.add_argument('--verify-encode', action='store_true', help='Enable the decoder example FARM64_VERIFY_ENCODE gate.')
    args = parser.parse_args()
    source_path = Path('refs/Instructions.json')
    source = json.loads(source_path.read_text(encoding='utf-8'))
    chain = frames(source)
    inventory = json.loads(Path('refs/aarch32_inventory.json').read_text(encoding='utf-8'))
    cache_path = Path('refs/aarch32_oracle_cache.json')
    cache = json.loads(cache_path.read_text()) if cache_path.exists() else {}
    version = subprocess.run([args.llvm, '--version'], capture_output=True, text=True, check=True).stdout.splitlines()[0]
    cache_prefix = version + '|' + ATTRS + '|'
    rows = []

    def witness(row):
        report = {k: row[k] for k in ('encoding_id', 'operation_id', 'instruction_set', 'width')}
        report['source_spelling'] = next(x['value'] for x in row['assembly']['symbols']
                                         if x['_type'] == 'Instruction.Symbols.Literal')
        report['status'] = 'no_independent_legal_witness'
        report['reason'] = 'LLVM did not recognize a source-constrained trial; oracle omission and malformed candidates remain distinct from missing support.'
        attempts = 0
        try:
            for word in candidates(row, args.trials):
                if not constraints(word, chain[row['encoding_id']]):
                    continue
                attempts += 1
                key = cache_prefix + row['instruction_set'] + f'|{row["width"]}|{word:08x}'
                check = cache.get(key)
                if check is None:
                    check = oracle(args.llvm, row, word)
                    cache[key] = check
                if check['accepted']:
                    report['witness'] = dict(word=f'0x{word:08x}', bytes=raw(row, word).hex(),
                                             llvm=check['text'], evidence='AARCHMRS inherited allocation constraints + independent LLVM disassembler')
                    break
        except KeyError as error:
            report['status'] = 'source_constraint_unresolved'
            report['reason'] = f'Unresolved field in source condition: {error}'
        report['source_constrained_trials'] = attempts
        return report

    with concurrent.futures.ThreadPoolExecutor(max_workers=args.workers) as pool:
        for index, report in enumerate(pool.map(witness, inventory['encodings']), 1):
            rows.append(report)
            if index % 100 == 0:
                print(f'{index}/2220 source variants audited', flush=True)
                cache_path.write_text(json.dumps(cache.copy(), indent=2))
    cache_path.write_text(json.dumps(cache, indent=2))
    decode(args.decoder, rows, args.verify_encode)
    manifest = dict(source_sha256=hashlib.sha256(source_path.read_bytes()).hexdigest(),
                    llvm_version=version, llvm_attributes=ATTRS,
                    summary=dict(collections.Counter(r['status'] for r in rows)), encodings=rows,
                    limitations=['Witnesses establish representative decode allocation, not every operand combination.',
                                 'BSD source omits ASL constrained-unpredictable restrictions.',
                                 'Canonical aliases require semantic/formatting review, not name-only approval.',
                                 'Semantic encoder edits, feature admission, metadata and reserved-neighbor tests remain separate completion gates.'])
    Path('refs/aarch32_coverage_manifest.json').write_text(json.dumps(manifest, indent=2) + '\n')
    update_document(manifest)
    print(json.dumps(manifest['summary'], indent=2))
    if args.strict and any(r['status'] not in ('decoded', 'decoded_canonical_alias') for r in rows):
        raise SystemExit(1)


if __name__ == '__main__':
    main()
