#!/usr/bin/env python3
"""Witness audit for all 695 hash-pinned DDI0553B.s encoding diagrams.

LLVM is independent evidence, not a substitute for architectural legality.
The manifest explicitly carries each row's remaining source-guard review.
Invalid trial words never establish a missing architectural instruction.
"""
import argparse
import collections
import concurrent.futures
import json
import os
import random
import re
import subprocess
from pathlib import Path

import generate_m_profile_guards as source

ATTRS = '+mve,+mve.fp,+dsp,+fp64,+fullfp16,+pacbti,+8msecext,'+','.join(f'+cdecp{n}' for n in range(8))
EXE = Path('target/debug/examples/aarch32.exe')


def data(word, width):
    if width == 16:
        return word.to_bytes(2, 'little')
    return (word >> 16).to_bytes(2, 'little')+(word & 65535).to_bytes(2, 'little')


def stem(text):
    name = text.strip().split()[0].split('.')[0].lower().rstrip(',')
    if re.fullmatch(r'b(?:eq|ne|cs|cc|mi|pl|vs|vc|hi|ls|ge|lt|gt|le)', name):
        return 'b'
    return name


def spellings(row):
    names = set(re.findall(r'\b[A-Z][A-Z0-9]*\b', row['family'].split(' ', 1)[1]))
    names.update(re.findall(r'^([A-Z][A-Z0-9]+)[<{ ]', row['decode_text'], re.M))
    out = {n.lower() for n in names}
    out.update(n[:-1] for n in list(out) if n.endswith('s'))
    if out & {'asr', 'lsl', 'lsr', 'ror', 'rrx'}:
        out.update(('mov', 'movs'))
    if 'adr' in out:
        out.update(('add', 'sub'))
    # Plain 12-bit immediate ADD/SUB use the unambiguous preferred W spelling.
    if 'add' in out: out.add('addw')
    if 'sub' in out: out.add('subw')
    for name in list(out):
        if name in {'asr', 'lsl', 'lsr', 'ror', 'mov'}:
            out.add(name+'s')
        if name in {'vmovl', 'vmovn', 'vmull', 'vqdmull', 'vqmovn', 'vqmovun',
                    'vqrshrn', 'vqrshrun', 'vqshrn', 'vqshrun', 'vrshrn', 'vshll', 'vshrn'}:
            out.update((name+'b', name+'t'))
        if name in {'vld2', 'vld4', 'vst2', 'vst4'}:
            out.update(name+str(n) for n in range(4))
        if name in {'vcvt', 'vrint'}:
            out.update(name+x for x in 'abtmnpz')
        if name == 'vmladav':
            out.update(('vmlav', 'vmlava', 'vmladava', 'vmladavx', 'vmladavax'))
        if name == 'vmlaldav':
            out.update(('vmlalv', 'vmlalva', 'vmlaldava', 'vmlaldavx', 'vmlaldavax'))
        if name == 'vrmlaldavh':
            out.update(('vrmlalvh', 'vrmlalvha', 'vrmlaldavha', 'vrmlaldavhx', 'vrmlaldavhax'))
        if name == 'vsel':
            out.update(name+c for c in ('eq', 'vs', 'ge', 'gt'))
    if out & {'ldm', 'ldmia', 'ldmfd'}:
        out.add('pop')
    if out & {'stmdb', 'stmfd'}:
        out.add('push')
    if 'register-shifted register' in row['family']:
        out.update(('lsl', 'lsls', 'lsr', 'lsrs', 'asr', 'asrs', 'ror', 'rors'))
    return out


def evaluate(predicate, word):
    expression = predicate.replace(' as i64', '').replace('&&', ' and ').replace('||', ' or ')
    expression = re.sub(r'!(?!=)', ' not ', expression).replace('.count_ones()', '.bit_count()')
    expression = expression.replace('true', 'True').replace('false', 'False')
    expression = expression.replace(' / ', ' // ')
    expression = re.sub(r'\(if (.*?) \{ (.*?) \} else \{ (.*?) \}\)',
                        lambda m: f'({m[2]} if {m[1]} else {m[3]})', expression)
    return bool(eval(expression, {'__builtins__': {}}, {'w': word, 'it': False, 'last': False, 'vpt': False}))


def accepted_source(row, word):
    if '_audit_guards' not in row:
        row['_audit_guards'], _, _ = source.derive(row)
    guards = row['_audit_guards']
    if any(evaluate(p, word) for p in guards + row['_redirects']):
        return False
    # Alias diagram notes describe assignments omitted from geometric cells.
    fields = {re.match(r'\w+', f['name'])[0]: (f['start'], f['width'])
              for f in row['fields'] if f['name']}
    fields.update({'S': (20, 1), 'C': (15, 1), 'sr_type': (4, 2)})
    if any(not f['name'] and f['start'] == 21 and f['width'] == 2 for f in row['fields']):
        fields['sr_type'] = (21, 2)
    if 'equivalent to' in row['decode_text'] and 'Decode for this encoding' not in row['decode_text']:
        prefix = row['decode_text'].split('variant', 1)[0]
        for name, bits in re.findall(r'\b(\w+)\s*=\s*([01]+)\b', prefix):
            if name in fields:
                low, width = fields[name]
                if word >> low & ((1 << width)-1) != int(bits, 2):
                    return False
    return True


def corpus():
    out = {}
    path = Path('refs/aarch32_coverage_manifest.json')
    if path.exists():
        for r in json.loads(path.read_text())['encodings']:
            if r['instruction_set'] != 'A32' and r.get('witness'):
                w = r['witness']; out[(int(w['word'], 16), r['width'])] = w.get('llvm', '')
    path = Path('refs/mve-generator-v4/primary-legal.json')
    if path.exists():
        for word, assembly, _ in json.loads(path.read_text()):
            out[(word, 32)] = assembly
    for path in Path('tests').rglob('aarch32*.rs'):
        text = path.read_text()
        for word, assembly in re.findall(r'\(0x([0-9a-fA-F]{8}),\s*"([^"\n]+)"', text):
            if re.match(r'[a-z][a-z0-9]*(?:\.|\s|$)', assembly):
                out[(int(word, 16), 32)] = assembly
    seeds = ['asr r2,r3', 'asr.w r2,r3,r4', 'asrs.w r2,r3,r4', 'lsl r2,r3',
             'lsl r2,r3,#1', 'lsr r2,r3', 'lsr.w r2,r3,r4', 'lsrs.w r2,r3,r4',
             'ror r2,r3', 'ror.w r2,r3,r4', 'rors.w r2,r3,r4',
             'ldc p12,c0,[r0]', 'ldc p12,c0,[pc]', 'stc p12,c0,[r0]',
             'pop.w {r0,r1,r2}', 'push {r0,r1,r2}', 'pop {r0,r1,r2}',
             'vpop {s0-s3}', 'vpop {d0-d3}', 'vlldm r0', 'vlstm r0']
    for assembly in seeds:
        p = subprocess.run(['llvm-mc', '-triple=thumbv8.1m.main-none-eabi', '-mattr='+ATTRS, '-show-encoding'],
                           input='.syntax unified\n.thumb\n'+assembly+'\n', text=True, capture_output=True)
        found = re.search(r'encoding: \[([^]]+)\]', p.stdout)
        if p.returncode == 0 and found:
            b = bytes(int(n.strip(), 16) for n in found[1].split(','))
            word = int.from_bytes(b[:2], 'little') << 16 | int.from_bytes(b[2:], 'little') if len(b) == 4 else int.from_bytes(b, 'little')
            out[(word, len(b)*8)] = assembly
    return out


def candidates(row, known):
    mask, value = int(row['mask'], 16), int(row['value'], 16)
    width = row['width']; expected = spellings(row); seen = set(); out = []
    for (word, bits), assembly in known.items():
        if bits == width and word & mask == value and (not assembly or stem(assembly) in expected):
            if accepted_source(row, word):
                out.append(word); seen.add(word)
                if len(out) == 8:
                    break
    rng = random.Random(row['id'])
    for attempt in range(80 if not out else 4):
        word = value
        for field in row['fields']:
            name = field['name'].split()[0] if field['name'] else ''
            bits = field['width']; n = rng.randrange(1 << bits) if attempt > 7 else attempt & ((1 << bits)-1)
            if name in ('Rd', 'Rdn', 'Rt', 'RdaLo', 'Vd', 'Qd'):
                n = (2 if name not in ('RdaLo', 'Vd', 'Qd') else 1) if attempt < 8 else n
            elif name in ('Rn', 'Vn', 'Qn'):
                n = 1 if attempt < 8 else n
            elif name in ('Rm', 'Vm', 'Qm', 'Rt2', 'RdHi', 'RdaHi'):
                n = 3 if attempt < 8 else n
            elif name == 'coproc':
                n = 0 if row['feature_class'] == 'CustomDataprocExtension' else 12
                n &= (1 << bits)-1
            word |= (n & ((1 << bits)-1)) << field['start']
        word = word & ~mask | value
        if word not in seen and accepted_source(row, word):
            out.append(word); seen.add(word)
    return out


def decode_batch(pairs):
    frames = bytearray(); positions = {}
    for word, width in pairs:
        positions[len(frames)] = (word, width)
        frames.extend(data(word, width)); frames.extend(bytes.fromhex('00bf')*8)
    result = subprocess.run([str(EXE), 'mthumb'], input=frames.hex(), text=True, capture_output=True, check=True)
    out = {}
    for line in result.stdout.splitlines():
        address, length, assembly = line.split('\t', 2)
        if int(address, 16) in positions:
            out[positions[int(address, 16)]] = (int(length)*8, assembly)
    return out


def llvm(word, width):
    result = subprocess.run(['llvm-mc', '-triple=thumbv8.1m.main-none-eabi',
                             '-mattr='+ATTRS, '-disassemble'],
                            input=' '.join(f'0x{b:02x}' for b in data(word, width)),
                            text=True, capture_output=True)
    lines = [line.strip() for line in result.stdout.splitlines() if line.strip() and not line.strip().startswith('.')]
    return lines[0] if result.returncode == 0 and len(lines) == 1 and 'invalid' not in result.stderr else None


def check_encode(word, width):
    env = dict(os.environ, FARM64_VERIFY_ENCODE='1')
    p = subprocess.run([str(EXE), 'mthumb', data(word, width).hex()], text=True, capture_output=True, env=env)
    return p.returncode == 0, p.stderr.strip()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--strict', action='store_true')
    parser.add_argument('--strict-encodings', action='store_true',
                        help='Require all encoding witnesses and no unreviewed static guards; retain configuration limits.')
    parser.add_argument('--verify-encode', action='store_true')
    args = parser.parse_args()
    subprocess.run(['cargo', 'build', '--example', 'aarch32'], check=True)
    inventory = json.loads(Path('refs/m_profile_diagram_inventory.json').read_text())
    review_path = Path('refs/m_profile_guard_review.json')
    review = json.loads(review_path.read_text()) if review_path.exists() else {}
    reviewed = {r['id']: r['unsupported'] for r in review.get('review', [])}
    known = corpus(); rows = inventory['encodings']
    trials = [candidates(r, known) for r in rows]
    pairs = sorted({(w, r['width']) for r, words in zip(rows, trials) for w in words})
    decoded = decode_batch(pairs)
    print(f'{len(rows)} source diagrams; {len(pairs)} independently generated/cached trials', flush=True)
    def witness(item):
        row, words = item; expected = spellings(row); _, remaining, features = source.derive(row)
        report = {'id': row['id'], 'family': row['family'], 'width': row['width'],
                  'page': row['page'], 'remaining_guards': reviewed.get(row['id'], remaining), 'required_features': features}
        for word in words:
            length, assembly = decoded.get((word, row['width']), (0, '.inst'))
            if length != row['width'] or stem(assembly) not in expected:
                continue
            independent = known.get((word, row['width']))
            if not independent or stem(independent) not in expected:
                independent = llvm(word, row['width'])
            if not independent or stem(independent) not in expected:
                continue
            verified, diagnostic = check_encode(word, row['width']) if args.verify_encode else (None, '')
            report.update(status='witnessed' if verified is not False else 'encode_failure',
                          word=f'0x{word:08x}', bytes=data(word, row['width']).hex(),
                          farm64=assembly, llvm=independent, encode_verified=verified)
            if diagnostic:
                report['diagnostic'] = diagnostic
            return report
        report.update(status='unresolved_legal_witness', trial_count=len(words),
                      trial_decodes=[decoded.get((w, row['width']), (0, '')) for w in words[:8]])
        return report
    with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
        reports = list(pool.map(witness, zip(rows, trials)))
    summary = dict(collections.Counter(r['status'] for r in reports))
    result = {'source_sha256': inventory['source_sha256'], 'source_revision': inventory['source_revision'],
              'summary': summary, 'diagrams': reports,
              'guard_review_categories': review.get('review_categories', {}),
              'limitations': ['LLVM acceptance alone does not prove architectural legality.',
                              'Remaining guard entries require handler-specific reserved-encoding evidence.',
                              'A witness certifies one parameter point, not all register/immediate/predication combinations.']}
    Path('refs/m_profile_coverage_manifest.json').write_text(json.dumps(result, indent=2)+'\n')
    print(summary)
    if args.strict and any(r['status'] != 'witnessed' or r['remaining_guards'] for r in reports):
        raise SystemExit(1)
    if args.strict_encodings and (any(r['status'] != 'witnessed' for r in reports)
                                  or review.get('static_guards_remaining', 1) != 0):
        raise SystemExit(1)


if __name__ == '__main__':
    main()
