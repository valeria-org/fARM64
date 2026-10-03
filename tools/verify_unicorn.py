"""Differentially execute original and fresh fARM64 encodings with Unicorn 2.1.4.

Requires development-only `unicorn==2.1.4`, LLVM, and the batch Rust example.
No instruction rejection is counted as a successful execution. The JSON report
retains every case, CPU model, seed, rejection, and mismatch.
"""
import argparse
from collections import Counter
from dataclasses import dataclass
import hashlib
import gzip
import json
from pathlib import Path
import random
import re
import subprocess
import time

import unicorn as u
from unicorn import arm_const as ar
from verify_aarch32 import assemble, cases as llvm_cases
from unicorn_support import create_engine

ROOT = Path(__file__).resolve().parents[1]
IP = 0x10000
PAGE = 0x1000
FLAG_MASK = 0xf80f0000
WRITE = {2, 3, 5}
READ = {1, 3, 4}
FEATURE_GAPS_AR = {6: 'Fp16', 7: 'Bf16', 11: 'I8mm'}
FEATURE_GAPS_M = {28: 'Mve', 29: 'MveFloat', 30: 'LowOverheadBranch', 32: 'PacBti', 33: 'Cde', 34: 'FpDouble', 35: 'FpD32'}
GP = [getattr(ar, f'UC_ARM_REG_R{n}') for n in range(13)] + [ar.UC_ARM_REG_SP, ar.UC_ARM_REG_LR, ar.UC_ARM_REG_PC]
DS = [getattr(ar, f'UC_ARM_REG_D{n}') for n in range(32)]
BANK_MODES = {0x10: 'usr', 0x11: 'fiq', 0x12: 'irq', 0x13: 'svc', 0x16: 'mon', 0x17: 'abt', 0x1a: 'hyp', 0x1b: 'und', 0x1f: 'usr'}


def bank_name(number, mode):
    if number < 13:
        return f'r{number}_' + ('fiq' if mode == 0x11 else 'usr')
    return ('sp_' if number == 13 else 'lr_') + BANK_MODES.get(mode, f'mode{mode}')


def bank_snapshot(engine, record):
    if record['mode'] == 'mthumb' or not any(s['name'] == 'cpsr' and s['access'] in WRITE or '_' in s['name'] for s in record['systems']):
        return {}
    saved = engine.reg_read(ar.UC_ARM_REG_CPSR)
    values = {}
    for mode in BANK_MODES:
        engine.reg_write(ar.UC_ARM_REG_CPSR, (saved & ~31) | mode)
        if engine.reg_read(ar.UC_ARM_REG_CPSR) & 31 != mode:
            continue  # The MAX model lacks Monitor/Hyp mode in this build.
        for number in range(8, 15):
            values[bank_name(number, mode)] = engine.reg_read(GP[number])
    engine.reg_write(ar.UC_ARM_REG_CPSR, saved)
    return values


@dataclass
class Case:
    mode: str
    target: bytes
    source: str
    prefix: bytes = b''
    edits: str = ''
    reference: bytes | None = None

    def request(self):
        return '\t'.join((self.mode, f'{IP:x}', self.prefix.hex() or '-', self.target.hex(), self.edits))


def raw(word, mode, width=4):
    if width == 2 or mode.endswith('arm'):
        return word.to_bytes(width, 'little')
    return (word >> 16).to_bytes(2, 'little') + (word & 65535).to_bytes(2, 'little')


def corpus(llvm, include_mve):
    result = []
    for mode in ('arm', 'thumb'):
        lines = llvm_cases(mode == 'thumb')
        result.extend(Case(mode, code, f'LLVM:{text}') for text, code in zip(lines, assemble(lines, mode == 'thumb', llvm)))
    # Checked source facts, not the ignored downloaded manuals or oracle caches.
    vector = (ROOT / 'tests/aarch32_vector.rs').read_text()
    for a, t, text in re.findall(r'^\s*\((0x[0-9a-f]+),(0x[0-9a-f]+),"([^"]+)"\),', vector, re.M):
        for mode, word in [('arm', int(a, 16)), ('thumb', int(t, 16))]:
            result.append(Case(mode, raw(word, mode), f'VFP/NEON:{text}'))
    legacy = (ROOT / 'tests/fixtures/aarch32_legacy.rs').read_text()
    for word, width, arm, text in re.findall(r'\((0x[0-9a-f]+),0x[0-9a-f]+,0x[0-9a-f]+,(\d+),(true|false),"([^"]+)"\)', legacy):
        mode = 'arm' if arm == 'true' else 'thumb'
        result.append(Case(mode, raw(int(word, 16), mode, int(width)), f'Historical:{text}'))
    aliases = (ROOT / 'tests/fixtures/aarch32_aliases.rs').read_text()
    for isa, word, width, it, source in re.findall(r'\(Isa::(Arm|Thumb),\s*(0x[0-9a-f]+),\s*(\d+),\s*(true|false),\s*"([^"]+)"', aliases):
        mode = 'arm' if isa == 'Arm' else 'thumb'
        result.append(Case(mode, raw(int(word, 16), mode, int(width)), f'Alias:{source}', bytes.fromhex('08bf') if it == 'true' else b''))
    dsp = (ROOT / 'tests/aarch32_dsp.rs').read_text()
    for word, isa, text in re.findall(r'\((0x[0-9a-f]+),\s*Isa::(Arm|Thumb),\s*"([^"]+)"', dsp):
        mode = 'arm' if isa == 'Arm' else 'thumb'
        result.append(Case(mode, raw(int(word, 16), mode), f'DSP:{text}'))
    base = (ROOT / 'tests/aarch32_base_extra.rs').read_text()
    block = re.search(r'const FIXTURES[^=]*=\s*&\[(.*?)\n\];', base, re.S).group(1)
    for isa, word, text in re.findall(r'\(Isa::(Arm|Thumb),\s*(0x[0-9a-f_]+),\s*"([^"]+)"', block):
        mode = 'arm' if isa == 'Arm' else 'thumb'
        value = int(word.replace('_', ''), 16)
        result.append(Case(mode, raw(value, mode, 2 if value <= 65535 else 4), f'Integer-extension:{text}'))
    system = (ROOT / 'tests/aarch32_system.rs').read_text()
    for label, mode in [('ARM', 'arm'), ('THUMB', 'thumb')]:
        block = re.search(rf'const {label}_FIXTURES[^=]*=\s*&\[(.*?)\n\];', system, re.S).group(1)
        for word, mnemonic in re.findall(r'\((0x[0-9a-f_]+),\s*M::(\w+)\)', block):
            value = int(word.replace('_', ''), 16)
            result.append(Case(mode, raw(value, mode, 2 if value <= 65535 else 4), f'System/atomic:{mnemonic}'))
    for file in ['aarch32_m_profile.rs', 'aarch32_m_profile_fp.rs', 'fixtures/aarch32_cde.rs'] + (['aarch32_mve.rs'] if include_mve else []):
        text = (ROOT / 'tests' / file).read_text()
        # Stop at the end of the initial fixture array: tests also contain
        # intentionally reserved patterns which are not executable fixtures.
        match = re.search(r'(?:const|static) FIXTURES[^=]*=\s*&?\[(.*?)\n\];', text, re.S)
        if not match:
            continue
        for word, source in re.findall(r'\((0x[0-9a-f_]+),\s*"([^"]+)"\)', match[1]):
            result.append(Case('mthumb', raw(int(word.replace('_', ''), 16), 'thumb', 2 if int(word.replace('_', ''), 16) <= 65535 else 4), f'{file}:{source}'))
    # Independent assembler references for operand edits, not encoded output
    # recycled as its own oracle. Destination, immediate and address edits.
    for mode in ('arm', 'thumb'):
        triples = [
            ('add r2, r1, #3', 'add r3, r1, #3', 'reg:0:3'),
            ('add r2, r1, #3', 'add r2, r1, #7', 'imm:2:7'),
            ('ldr r2, [r1, #4]', 'ldr r2, [r4, #4]', 'mem_base:4'),
            ('str r2, [r1, #4]', 'str r2, [r1, #12]', 'mem_disp:12'),
            ('and r2, r1, r3', 'and r2, r1, r4', 'reg:2:4'),
        ]
        if mode == 'thumb':
            triples = [(a.split(' ')[0]+'.w '+a.split(' ', 1)[1], b.split(' ')[0]+'.w '+b.split(' ', 1)[1], edit) for a, b, edit in triples]
        for source, expected, edits in triples:
            original, reference = assemble([source, expected], mode == 'thumb', llvm)
            result.append(Case(mode, original, f'Edit:{source}=>{expected}', edits=edits, reference=reference))
    # Both taken and skipped IT instructions, including flag suppression.
    for mask in (8, 4):
        for code in ('0130', '0046', '0121'):
            result.append(Case('thumb', bytes.fromhex(code), f'IT:{mask:02x}:{code}', bytes([mask, 0xbf])))
            result.append(Case('mthumb', bytes.fromhex(code), f'IT:{mask:02x}:{code}', bytes([mask, 0xbf])))
    for word in [0xec300a00, 0xec300a80, 0xec200a00, 0xec200a80]:
        result.append(Case('mthumb', raw(word, 'thumb'), 'Lazy-FP-context'))
    # R profile uses an independent Cortex-R model for common families.
    for mode, word in [('rarm', 0xe2810001), ('rthumb', 0xf2010001), ('rarm', 0xf57ff04c), ('rthumb', 0xf3bf8f4c)]:
        result.append(Case(mode, raw(word, mode), 'R-profile'))
    return result


def export(cases, executable):
    run = subprocess.run([str(executable)], input='\n'.join(c.request() for c in cases)+'\n', text=True, capture_output=True, check=True)
    records = [json.loads(line) for line in run.stdout.splitlines()]
    if len(records) != len(cases):
        raise RuntimeError(f'Exporter returned {len(records)} records for {len(cases)} cases')
    return records


def page_bytes(address, seed):
    # Deterministic, nonzero data, identical even for lazily mapped pages.
    block = bytes(((address >> 12) + seed * 29 + n * 17) & 255 for n in range(256))
    return block * (PAGE // len(block))


def shift(value, kind, amount, carry):
    if kind is None: return value
    if kind == 'lsl': return (value << amount) & 0xffffffff
    if kind == 'lsr': return value >> amount if amount < 32 else 0
    if kind == 'asr': return ((value - 0x100000000 if value & 0x80000000 else value) >> amount) & 0xffffffff
    if kind == 'rrx': return (carry << 31) | (value >> 1)
    if kind == 'ror':
        amount %= 32
        return ((value >> amount) | (value << ((32-amount) % 32))) & 0xffffffff
    raise ValueError(f'Unknown memory shift: {kind}')


def execute(record, code, seed):
    uc, model = create_engine(record['mode'])
    rng = random.Random(0x64a32 + seed)
    initial_gp = [rng.getrandbits(32) for _ in range(16)]
    initial_gp[13] = 0x28000
    initial_gp[14] = 0x18000 | (record['mode'].endswith('thumb'))
    for memory in record['memory']:
        base, index = memory['base_id'], memory['index_id']
        if base < 15: initial_gp[base] = 0x20000 + base * 0x100
        if index is not None and index < 15 and index != base: initial_gp[index] = (seed + 1) * 4
    cpsr = uc.reg_read(ar.UC_ARM_REG_CPSR)
    cpsr = (cpsr & ~FLAG_MASK) | ((seed * 5 & 15) << 28) | ((seed & 1) << 27) | ((seed * 3 & 15) << 16)
    uc.reg_write(ar.UC_ARM_REG_CPSR, cpsr)
    for reg, value in zip(GP[:15], initial_gp[:15]): uc.reg_write(reg, value)
    for reg in DS:
        lo, hi = 0x3f800000 | rng.randrange(65536), 0x40000000 | rng.randrange(65536)
        uc.reg_write(reg, lo | hi << 32)
    uc.reg_write(ar.UC_ARM_REG_FPSCR, 0)
    initial_gp[15] = record['target_ip'] + (4 if record['mode'].endswith('thumb') else 8)
    mapped = {page for low, high, _ in uc.mem_regions() for page in range(low, high+1, PAGE)}
    events = []
    for page in mapped:
        uc.mem_write(page, page_bytes(page, seed))

    def map_region(address, size):
        for page in range(address & -PAGE, (address+size+PAGE-1) & -PAGE, PAGE):
            if page not in mapped:
                uc.mem_map(page, PAGE)
                uc.mem_write(page, page_bytes(page, seed))
                mapped.add(page)

    def missing(engine, kind, address, size, value, data):
        map_region(address, size)
        return True

    def access(engine, kind, address, size, value, data):
        events.append((kind, address, size))

    # Exception returns can replace PC and execution state. Some Unicorn
    # translation paths run beyond count=1; stop before a second target executes.
    reached_target = False
    executed = []
    def instruction(engine, address, size, data):
        nonlocal reached_target
        if reached_target:
            engine.emu_stop()
            return
        executed.append((address, size))
        reached_target = address == record['target_ip']

    map_region(record['ip'], len(code) + 8)
    uc.mem_write(record['ip'], code)
    if record['mnemonic'].startswith('rfe'):
        # A legal same-mode return frame, rather than random mode/IT bits.
        memory = record['memory'][0]
        address = (initial_gp[memory['base_id']] + memory['displacement']) & 0xffffffff
        map_region(address, 8)
        uc.mem_write(address, (0x18000).to_bytes(4, 'little') + cpsr.to_bytes(4, 'little'))
    hooks = [uc.hook_add(u.UC_HOOK_MEM_INVALID, missing),
             uc.hook_add(u.UC_HOOK_MEM_READ | u.UC_HOOK_MEM_WRITE, access),
             uc.hook_add(u.UC_HOOK_CODE, instruction)]
    before = dict(gp=[uc.reg_read(reg) for reg in GP], d=[uc.reg_read(reg) for reg in DS], cpsr=uc.reg_read(ar.UC_ARM_REG_CPSR), fpscr=uc.reg_read(ar.UC_ARM_REG_FPSCR), banks=bank_snapshot(uc, record))
    error = None
    try:
        uc.emu_start(record['ip'] | int(record['mode'].endswith('thumb')), record['ip'] + len(code), count=record['prefix_instruction_count'] + 1)
    except u.UcError as exception:
        error = exception.errno
    after = dict(gp=[uc.reg_read(reg) for reg in GP], d=[uc.reg_read(reg) for reg in DS], cpsr=uc.reg_read(ar.UC_ARM_REG_CPSR), fpscr=uc.reg_read(ar.UC_ARM_REG_FPSCR), banks=bank_snapshot(uc, record))
    writes = sorted(set((address, size, bytes(uc.mem_read(address, size)).hex()) for kind, address, size in events if kind == u.UC_MEM_WRITE))
    # Break the hook -> mapped-page closure -> engine reference cycle so large
    # fixture runs release native CPU/memory state promptly.
    for hook in hooks: uc.hook_del(hook)
    return dict(before=before, after=after, error=error, events=sorted(set(events)), writes=writes, model=model, initial_gp=initial_gp, executed=executed)


def metadata_errors(record, execution):
    issues = []
    declared = record['registers']
    before, after = execution['before'], execution['after']
    if after['gp'][15] != record['target_ip'] + record['len'] and record['flow'] == 0 and not any(r['id'] == 15 and r['access'] in WRITE for r in declared):
        issues.append('undeclared PC transfer')
    for n in range(15):
        # A CPS mode switch changes which physical bank a GPR name denotes.
        if n >= 8 and before.get('banks'): continue
        if before['gp'][n] != after['gp'][n] and not any(r['id'] == n and r['access'] in WRITE for r in declared):
            issues.append(f'undeclared write r{n}')
    for name, value in before.get('banks', {}).items():
        if value == after['banks'][name]: continue
        number = 13 if name.startswith('sp_') else 14 if name.startswith('lr_') else int(name.split('_')[0][1:])
        active = name == bank_name(number, before['cpsr'] & 31)
        gp_write = active and any(r['id'] == number and r['access'] in WRITE for r in declared)
        sys_write = any(s['name'] == name and s['access'] in WRITE for s in record['systems'])
        if not gp_write and not sys_write: issues.append(f'undeclared bank write {name}')
    for n in range(32):
        if before['d'][n] == after['d'][n]: continue
        def overlap(r):
            identity = r['id']
            return (16 <= identity < 48 and (identity-16)//2 == n
                    or 48 <= identity < 80 and identity-48 == n
                    or 80 <= identity < 96 and (identity-80)*2 <= n < (identity-80)*2+2)
        if n < 16:
            for half in range(2):
                if (before['d'][n] >> (half*32)) & 0xffffffff == (after['d'][n] >> (half*32)) & 0xffffffff:
                    continue
                scalar = n*2 + half
                if not any(r['access'] in WRITE and (r['id'] == 16+scalar or 48 <= r['id'] < 80 and r['id']-48 == n or 80 <= r['id'] < 96 and (r['id']-80)*2 <= n < (r['id']-80)*2+2) for r in declared):
                    issues.append(f'undeclared write s{scalar}')
        elif not any(overlap(r) and r['access'] in WRITE for r in declared):
            issues.append(f'undeclared write d{n}')
    if before['fpscr'] != after['fpscr'] and not any(r['id'] == 98 and r['access'] in WRITE for r in declared):
        issues.append('undeclared FPSCR write')
    changed = (before['cpsr'] ^ after['cpsr']) & FLAG_MASK
    if changed & ~record['flags']['written']:
        issues.append(f'undeclared CPSR flags 0x{changed & ~record["flags"]["written"]:08x}')
    for kind, address, size in execution['events']:
        needed = READ if kind == u.UC_MEM_READ else WRITE
        ranges = []
        for memory in record['memory']:
            if memory['access'] not in needed: continue
            base = memory['base_id']
            if base >= 16: continue
            value = before['banks'][memory['banked_base']] if memory['banked_base'] else execution['initial_gp'][base]
            if base == 15 and record['mode'].endswith('thumb'): value &= -4
            if memory['mode'] != 2:
                index = memory['index_id']
                offset = memory['displacement'] if index is None else shift(execution['initial_gp'][index], memory['shift_kind'], memory['shift_amount'], before['cpsr'] >> 29 & 1) * (1 if memory['add'] else -1)
                value = (value + offset) & 0xffffffff
            ranges.append((value, value + memory['size']))
        if not any(low <= address and address+size <= high for low, high in ranges):
            issues.append(f'undeclared memory {"read" if kind == u.UC_MEM_READ else "write"} {address:#x}+{size}')
    return issues


def predicate_passes(condition, cpsr):
    n, z, c, v = (bool(cpsr & (1 << bit)) for bit in (31, 30, 29, 28))
    tests = [z, c, n, v, c and not z, n == v, not z and n == v, True]
    result = tests[condition >> 1]
    return not result if condition < 14 and condition & 1 else result


def check(case, record, seed):
    if 'error' in record: return {'status': 'export_error', 'detail': record['error']}
    reference = record['original_hex'] if case.reference is None else case.prefix.hex() + case.reference.hex()
    original = execute(record, bytes.fromhex(reference), seed)
    encoded = execute(record, bytes.fromhex(record['encoded_hex']), seed)
    outcome = {'seed': seed, 'model': original['model'], 'original_error': original['error'], 'encoded_error': encoded['error']}
    if original['error'] != encoded['error']:
        return dict(outcome, status='execution_mismatch', detail='different emulator errors')
    gaps = feature_gaps(record)
    if gaps:
        return dict(outcome, status='oracle_feature_gap', features=gaps,
                    raw_execution='executed' if original['error'] is None else 'rejected')
    if original['error'] is not None:
        trap = record['mnemonic'] in {'svc', 'bkpt', 'udf', 'hvc', 'smc', 'hlt'}
        return dict(outcome, status='expected_trap' if trap and original['after'] == encoded['after'] else 'oracle_rejected')
    if original['after'] != encoded['after'] or original['writes'] != encoded['writes'] or original['events'] != encoded['events']:
        reads_code = any(kind == u.UC_MEM_READ and address < record['target_ip'] + record['len'] and address+size > record['target_ip'] for kind, address, size in original['events'])
        if reads_code and reference != record['encoded_hex']:
            return dict(outcome, status='code_data_dependency', detail='Instruction reads changed instruction bytes as data')
        return dict(outcome, status='execution_mismatch', original=original, encoded=encoded)
    errors = metadata_errors(record, original)
    if errors and fcma_overrun(record, errors):
        return dict(outcome, status='oracle_known_bug', detail=errors,
                    bug='Unicorn 2.1.4 indexed VCMLA.f32 D destination writes adjacent D register')
    passed = 'passed' if predicate_passes(record['condition'], original['before']['cpsr']) else 'passed_predicate_skip'
    return dict(outcome, status='metadata_mismatch' if errors else passed, detail=errors)


def fcma_overrun(record, errors):
    # Minimized source-backed emulator defect; do not enlarge architectural
    # write metadata or suppress any unrelated register/flag/memory mismatch.
    # qemu/target/arm/vec_helper.c:gvec_fcmlas_idx iterates four f32 elements
    # within a segment even when opr_sz is eight bytes. See the reproducer.
    data = bytes.fromhex(record['target_original_hex'])
    if len(data) != 4 or record['mnemonic'] != 'vcmla': return False
    word = int.from_bytes(data, 'little') if record['mode'].endswith('arm') else (int.from_bytes(data[:2], 'little') << 16) | int.from_bytes(data[2:], 'little')
    expected = {0xfe800800: {'undeclared write s2', 'undeclared write s3'},
                0xfec00800: {'undeclared write d17'}}
    return word in expected and set(errors).issubset(expected[word])


def feature_gaps(record):
    # These families were calibrated with independent reference encodings on
    # the explicitly selected CPU. Accepted overlapping words are not evidence
    # that an unavailable extension's operation actually executed.
    gaps = FEATURE_GAPS_M if record['mode'] == 'mthumb' else FEATURE_GAPS_AR
    missing = [name for bit, name in gaps.items() if record.get('required_features', 0) & (1 << bit)]
    if record['mode'] == 'mthumb' and record.get('mnemonic') == 'vscclrm':
        missing.append('Armv8.1-M VSCCLRM')
    if record['mode'] == 'mthumb' and record.get('mnemonic') in {'pac', 'aut', 'pacbti', 'bti'}:
        missing.append('Armv8.1-M PAC/BTI (compatible older hint)')
    return missing


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--llvm-mc', default='llvm-mc')
    parser.add_argument('--seeds', type=int, default=3)
    parser.add_argument('--include-mve', action='store_true')
    parser.add_argument('--limit', type=int)
    parser.add_argument('--start', type=int, default=0)
    parser.add_argument('--report', type=Path, default=Path('refs/unicorn_validation.json.gz'))
    parser.add_argument('--reuse-feature-gaps', type=Path,
                        help='Reuse identical unavailable-feature diagnostics from a matching complete report; execute supported cases afresh')
    args = parser.parse_args()
    if u.__version__ != '2.1.4': parser.error('Install calibrated development dependency unicorn==2.1.4')
    if args.seeds < 1: parser.error('--seeds must be positive')
    subprocess.run(['cargo', 'build', '--example', 'unicorn_aarch32', '--release', '--quiet'], cwd=ROOT, check=True)
    executable = ROOT / 'target/release/examples/unicorn_aarch32'
    if executable.with_suffix('.exe').exists(): executable = executable.with_suffix('.exe')
    suite = corpus(args.llvm_mc, args.include_mve)
    suite = suite[args.start:]
    if args.limit: suite = suite[:args.limit]
    records = export(suite, executable)
    digest = hashlib.sha256('\n'.join(c.request() for c in suite).encode()).hexdigest()
    gap_cache = {}
    cache_hash = None
    if args.reuse_feature_gaps:
        cached_bytes = args.reuse_feature_gaps.read_bytes()
        cached = json.loads(gzip.decompress(cached_bytes) if args.reuse_feature_gaps.suffix == '.gz' else cached_bytes)
        if cached['corpus_sha256'] != digest or cached['unicorn_version'] != u.__version__:
            parser.error('Feature-gap report must match the exact corpus SHA-256 and Unicorn version')
        cache_hash = hashlib.sha256(cached_bytes).hexdigest()
        gap_cache = {r['case']: r for r in cached['results'] if r['status'] == 'oracle_feature_gap' and r['seed'] == 0}
    results = []
    reused = 0
    start = time.monotonic()
    for index, (case, record) in enumerate(zip(suite, records)):
        # One diagnostic trial for known absent families; additional random
        # states cannot make an unavailable CPU feature into an execution proof.
        for seed in range(1 if feature_gaps(record) else args.seeds):
            cached = gap_cache.get(index)
            gaps = feature_gaps(record)
            if 'error' not in record and gaps and cached and cached['features'] == gaps and cached['input_hex'] == case.target.hex() and cached['encoded_hex'] == record['target_encoded_hex']:
                outcome = dict(cached)
                reused += 1
            else:
                outcome = check(case, record, seed)
            outcome.update(case=index, source=case.source, mode=case.mode, input_hex=case.target.hex(), encoded_hex=record.get('target_encoded_hex'))
            results.append(outcome)
        if (index+1) % 500 == 0: print(f'{index+1}/{len(suite)} instructions: {dict(Counter(r["status"] for r in results))}', flush=True)
    executed_cases = len({r['case'] for r in results if r['status'] == 'passed'})
    report = dict(unicorn_version=u.__version__, corpus_sha256=digest, corpus_count=len(suite), executed_case_count=executed_cases, seeds=args.seeds, state_trials=len(results), fresh_state_trials=len(results)-reused, reused_feature_gap_trials=reused, feature_gap_cache_sha256=cache_hash, summary=dict(Counter(r['status'] for r in results)), elapsed_seconds=round(time.monotonic()-start, 2), results=results)
    args.report.parent.mkdir(parents=True, exist_ok=True)
    data = (json.dumps(report, indent=2)+'\n').encode()
    args.report.write_bytes(gzip.compress(data) if args.report.suffix == '.gz' else data)
    print(json.dumps({k:v for k,v in report.items() if k != 'results'}, indent=2))
    failures = [r for r in results if r['status'] in {'export_error', 'execution_mismatch', 'metadata_mismatch'}]
    for failure in failures[:20]: print('FAIL', json.dumps(failure))
    if failures: raise SystemExit(f'{len(failures)} Unicorn validation failures')


if __name__ == '__main__':
    main()
