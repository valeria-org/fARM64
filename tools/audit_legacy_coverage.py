#!/usr/bin/env python3
"""Audit representative DDI0100I instruction diagrams against LLVM and fARM64.

The geometric source mask is independent of the implementation. Candidate
operands use ordinary low registers, AL conditions and positive offsets; LLVM
corroborates allocation legality. Witnesses cover parameter points, not all
addressing submodes, privileged execution contexts or VFP vector state.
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

ATTRS = '+dsp,+neon,+vfp4,+fp64'
EXE = Path('target/system-agent/debug/examples/aarch32.exe')
VFP = {
    'FABS': ('vabs',), 'FADD': ('vadd',), 'FCMPEZ': ('vcmpe',),
    'FCMPE': ('vcmpe',), 'FCMPZ': ('vcmp',), 'FCMP': ('vcmp',),
    'FCPY': ('vmov',), 'FCVT': ('vcvt',), 'FDIV': ('vdiv',),
    'FLDM': ('vldmia', 'vldmdb', 'vpop'), 'FLD': ('vldr',),
    'FMAC': ('vmla',), 'FMSC': ('vnmls',), 'FMUL': ('vmul',),
    'FNMAC': ('vmls',), 'FNMSC': ('vnmla',), 'FNMUL': ('vnmul',),
    'FNEG': ('vneg',), 'FSQRT': ('vsqrt',), 'FSUB': ('vsub',),
    'FSTM': ('vstmia', 'vstmdb', 'vpush'), 'FST': ('vstr',),
    'FSITO': ('vcvt',), 'FUITO': ('vcvt',), 'FTOSI': ('vcvt', 'vcvtr'),
    'FTOUI': ('vcvt', 'vcvtr'), 'FMRX': ('vmrs',), 'FMXR': ('vmsr',),
    'FMSTAT': ('vmrs',), 'FMDHR': ('vmov',), 'FMDLR': ('vmov',),
    'FMDRR': ('vmov',), 'FMRDH': ('vmov',), 'FMRDL': ('vmov',),
    'FMRRD': ('vmov',), 'FMRRS': ('vmov',), 'FMRS': ('vmov',),
    'FMSR': ('vmov',), 'FMSRR': ('vmov',),
    'FLDMX': ('fldmiax', 'fldmdbx'), 'FSTMX': ('fstmiax', 'fstmdbx'),
}


def stem(text):
    return text.strip().split()[0].split('.')[0].lower().rstrip(',')


def expected(row):
    name = row['family'].split()[1].rstrip(',')
    if name.startswith('F'):
        if name in VFP:
            return set(VFP[name])
        for key in sorted(VFP, key=len, reverse=True):
            if name.startswith(key):
                return set(VFP[key])
    names = {name.lower(), name.lower()+'s'}
    if name == 'BL':
        names.add('blx')
    if name == 'LDM':
        names.update(('ldm', 'ldmia', 'ldmda', 'ldmdb', 'ldmib', 'pop'))
    if name == 'STM':
        names.update(('stm', 'stmia', 'stmda', 'stmdb', 'stmib', 'push'))
    if name in ('ASR', 'LSL', 'LSR', 'ROR', 'RRX'):
        names.update(('mov', 'movs'))
    if name == 'ADD':
        names.add('adr')
    if name == 'SUB':
        names.add('adr')
    if name == 'MOV':
        names.update(('lsl', 'lsls'))
        if row['family'].endswith('MOV (2)'):
            names.update(('add','adds'))  # DDI0100I expressly defines ADDS #0.
    if name == 'B':
        names.update('b'+c for c in ('eq','ne','cs','hs','cc','lo','mi','pl','vs','vc','hi','ls','ge','lt','gt','le'))
    if name == 'CPY':
        names.add('mov')
    if name == 'SWI':
        names.add('svc')
    if name == 'NEG':
        names.update(('rsb','rsbs'))
    if name == 'CPS':
        names.update(('cpsie','cpsid'))
    if name.startswith(('LDMIA','STMIA')):
        names.add(name[:3].lower())
    if name in ('RFE','SRS'):
        names.update(name.lower()+s for s in ('ia','ib','da','db'))
    if 'ADDSUBX' in name:
        names.add(name.replace('ADDSUBX','ASX').lower())
    if 'SUBADDX' in name:
        names.add(name.replace('SUBADDX','SAX').lower())
    if '<' in name:
        template = name.lower()
        for x in 'bt':
            for y in 'bt':
                names.add(template.replace('<x>',x).replace('<y>',y))
    return names


def data(row, word):
    if row['width'] == 16:
        return word.to_bytes(2, 'little')
    if row['instruction_set'] == 'T32':
        return (word >> 16).to_bytes(2, 'little')+(word & 65535).to_bytes(2, 'little')
    return word.to_bytes(4, 'little')


def candidates(row):
    mask, value = int(row['mask'], 16), int(row['value'], 16)
    rng = random.Random(row['id'])
    out = []
    defaults = dict(cond=14, Rd=2, Rn=1, Rm=3, Rs=4, RdHi=6, RdLo=2,
                    Dd=2, Dn=1, Dm=3, Fd=2, Fn=1, Fm=3, Sm=2,
                    register_list=12, registers=12, reg=1, mask=8, cp_num=5,
                    field_mask=8, mode=19, coproc=5, P=1, U=1,
                    H=2, H1=1, A=1, I=1, F=1, shifter_operand=3)
    if row['family'].split()[1] == 'CPS':
        defaults.update(imod=2 if row['instruction_set']=='A32' else 0,mmod=0,mode=0)
    if row['instruction_set'] != 'A32':
        defaults['cond'] = 1
    for trial in range(40):
        word = value
        for f in row['fields']:
            name, bits = f['name'], f['width']
            n = defaults.get(name, 0)
            if name.lower().startswith(('immed', 'offset')):
                n = 2
            if name == 'offset' and row['family'].split()[1] in ('FLDMX', 'FSTMX'):
                n = 3
            if trial:
                if bits == 1:
                    n = rng.randrange(2)
                elif name == 'cond':
                    n = defaults['cond']
                elif name in ('Rn','Rd','Rm','Rs','Dd','Dn','Dm','Fd','Fn','Fm','Sm'):
                    n = rng.randrange(1, min(8, 1 << bits))
                elif name == 'H':
                    n = 2
                else:
                    n = rng.randrange(min(16, 1 << bits))
            word |= (n & ((1 << bits)-1)) << f['start']
        word = word & ~mask | value
        # Pre-Thumb2 calls are two sequential halfwords, not a lone H field.
        if row['family'].startswith('A7.1.17 '):
            row['width'], row['instruction_set'] = 32, 'T32'
            word = ((word & 65535) << 16) | 0xf802
        if word not in out:
            out.append(word)
    return out


def oracle(row, word):
    triple = 'armv7-none-eabi' if row['instruction_set'] == 'A32' else 'thumbv7-none-eabi'
    p = subprocess.run(['llvm-mc', '-triple='+triple, '-mattr='+ATTRS, '-disassemble'],
                       input=' '.join(f'0x{b:02x}' for b in data(row,word)),
                       text=True, capture_output=True)
    lines = [s.strip() for s in p.stdout.splitlines() if s.strip() and not s.strip().startswith('.')]
    if p.returncode == 0 and len(lines) == 1 and 'invalid' not in p.stderr and stem(lines[0]) in expected(row):
        return lines[0]
    return None


def decode_batch(rows):
    out = {}
    env = dict(os.environ, FARM64_VERIFY_ENCODE='1')
    for mode in ('arm', 'thumb'):
        selected = [r for r in rows if ('arm' if r['instruction_set']=='A32' else 'thumb') == mode and r.get('word')]
        # Padding expires an IT state and prevents a lone call prefix consuming
        # another witness. Exact source lengths are checked at recorded offsets.
        frames, positions = bytearray(), {}
        for r in selected:
            positions[len(frames)] = r
            frames.extend(data(r,int(r['word'],16)))
            frames.extend(bytes.fromhex('0000a0e1') if mode=='arm' else bytes.fromhex('00bf')*8)
        p = subprocess.run([str(EXE), mode], input=frames.hex(), text=True, capture_output=True)
        if p.returncode:
            raise RuntimeError(p.stderr)
        for line in p.stdout.splitlines():
            address, length, assembly = line.split('\t',2)
            if int(address,16) not in positions:
                continue
            r = positions[int(address,16)]
            r['farm64'], r['decoded_width'] = assembly,int(length)*8
            if r['decoded_width'] != r['width'] or stem(assembly) not in set(r['expected']):
                r['status'] = 'unsupported_or_alias_mismatch'
                continue
            verify = subprocess.run([str(EXE),mode,data(r,int(r['word'],16)).hex()], text=True,capture_output=True,env=env)
            r['encode_verified'] = verify.returncode == 0
            if verify.returncode == 0:
                r['farm64_isolated'] = verify.stdout.strip().split('\t',2)[2]
            r['status'] = 'witnessed' if r['encode_verified'] else 'encode_failure'
            if verify.returncode:
                r['diagnostic'] = verify.stderr.strip()
            out[r['id']] = r
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--strict', action='store_true')
    parser.add_argument('--write-fixtures', action='store_true', help='Regenerate compact source/oracle Rust witnesses.')
    args = parser.parse_args()
    subprocess.run(['cargo','build','--example','aarch32','--target-dir','target/system-agent'],check=True)
    inventory = json.loads(Path('refs/legacy_diagram_inventory.json').read_text())
    def witness(row):
        words = candidates(row)
        report = {k:row[k] for k in ('id','family','page','width','instruction_set','mask','value')}
        if row['family'].startswith('A7.1.17 '):
            report.update(source_diagram_width=16,mask=f"0x{int(row['mask'],16)<<16:08x}",
                          value=f"0x{int(row['value'],16)<<16:08x}")
        report.update(expected=sorted(expected(row)), status='unresolved_legal_witness', trial_count=len(words))
        for word in words:
            independent = oracle(row,word)
            if independent:
                report.update(word=f'0x{word:08x}',bytes=data(row,word).hex(),llvm=independent)
                return report
        return report
    with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
        reports = list(pool.map(witness,inventory['encodings']))
    decode_batch(reports)
    result = dict(source_revision=inventory['source_revision'], source_sha256=inventory['source_sha256'],
                  heading_count=inventory['heading_count'], diagram_count=len(reports),
                  summary=dict(collections.Counter(r['status'] for r in reports)), encodings=reports,
                  limitations=['Representative parameter points only; not exhaustive addressing/register/immediate fields.',
                               'Runtime privilege, current mode, VFP vector LEN/STRIDE and data-dependent execution constraints are not simulated.',
                               'LLVM is corroboration of allocation; rejected trials never establish a missing architectural family.'])
    result['llvm_version'] = subprocess.run(['llvm-mc','--version'],text=True,capture_output=True,check=True).stdout.splitlines()[0]
    Path('refs/legacy_coverage_audit.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8')
    print(result['summary'])
    if args.write_fixtures:
        if any(r['status'] != 'witnessed' for r in reports):
            raise SystemExit('Refusing incomplete fixture regeneration')
        lines = ['// Generated by tools/audit_legacy_coverage.py --write-fixtures.',
                 '// DDI0100I SHA256 '+inventory['source_sha256']+'.',
                 '// '+result['llvm_version']+'; source diagram mask + independent allocation oracle.',
                 '// 287 headings, 288 diagrams; representative fields only, no execution-state claim.',
                 '// word, source mask, source value, byte length, is_arm, canonical assembly.',
                 'pub const LEGACY_FIXTURES: &[(u32,u32,u32,usize,bool,&str)] = &[']
        for r in reports:
            lines.append('    ('+','.join([r['word'],r['mask'],r['value'],str(r['width']//8),
                         str(r['instruction_set']=='A32').lower(),json.dumps(r['farm64_isolated'])])+'), // '+r['family'])
        lines.append('];')
        Path('tests/fixtures/aarch32_legacy.rs').write_text('\n'.join(lines)+'\n',encoding='utf-8')
    for row in reports:
        if row['status'] != 'witnessed':
            print(row['id'],row['family'],row['status'],row.get('word'),row.get('llvm'),row.get('farm64'))
    if args.strict and any(r['status'] != 'witnessed' for r in reports):
        raise SystemExit(1)


if __name__ == '__main__':
    main()
