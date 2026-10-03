#!/usr/bin/env python3
"""Minimize Unicorn 2.1.4's AArch32 indexed VCMLA D-register overrun.

Run: python tools/reproduce_unicorn_fcma.py [--output PATH]
Arm's float32x2_t vcmla_lane_f32 result occupies one D register:
https://arm-software.github.io/acle/neon_intrinsics/advsimd.html#complex-multiply-accumulate-by-scalar
Unicorn's gvec_fcmlas_idx inner loop processes a full 16-byte segment even
when its translator supplies opr_sz=8 for Q=0:
https://github.com/unicorn-engine/unicorn/blob/2.1.4/qemu/target/arm/vec_helper.c#L567-L601
https://github.com/unicorn-engine/unicorn/blob/2.1.4/qemu/target/arm/translate.c#L7140-L7149
The Q-register control legitimately writes two D registers. This probe reports
the emulator defect; it must not broaden an instruction's architectural writes.
"""
import argparse
import json
from pathlib import Path
import struct

import unicorn
from unicorn import arm_const as a
from unicorn_support import CODE, create_engine, encoding


def run(mode, word, destination, q):
    engine, model = create_engine(mode)
    for index in range(32):
        bits = int.from_bytes(struct.pack('<ff', index + 1.0, index + 2.0), 'little')
        engine.reg_write(getattr(a, f'UC_ARM_REG_D{index}'), bits)
    before = [engine.reg_read(getattr(a, f'UC_ARM_REG_D{n}')) for n in range(32)]
    engine.mem_write(CODE, encoding(word, mode == 'thumb'))
    engine.emu_start(CODE | int(mode == 'thumb'), CODE + 4, count=1)
    after = [engine.reg_read(getattr(a, f'UC_ARM_REG_D{n}')) for n in range(32)]
    expected = [destination, destination + 1] if q else [destination]
    changed = [n for n in range(32) if before[n] != after[n]]
    return dict(mode=mode, model=model, word=f'{word:08x}',
                expected_written_d=expected, observed_written_d=changed,
                extra_written_d=[n for n in changed if n not in expected],
                values=[dict(register=f'D{n}', before=f'{before[n]:016x}',
                             after=f'{after[n]:016x}') for n in changed])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path)
    args = parser.parse_args()
    report = dict(unicorn_version=unicorn.__version__, probes=[
        run(mode, word, destination, q)
        for mode in ['arm', 'thumb']
        for word, destination, q in [(0xfe800800, 0, False),
                                      (0xfec00800, 16, False),
                                      (0xfe800840, 0, True)]])
    payload = json.dumps(report, indent=2) + '\n'
    if args.output:
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(payload)
    print(payload)


if __name__ == '__main__':
    main()
