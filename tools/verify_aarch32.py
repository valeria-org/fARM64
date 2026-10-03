"""Assemble legal cases with LLVM, decode, and reassemble the formatted result.

Run from the crate root after `cargo build --example aarch32`.
Requires llvm-mc in PATH; uses no third-party Python packages.
Branches/ADR are tested by Rust fixtures because LLVM assembly operands use
displacements while the decoder exposes absolute targets.
"""
import argparse
import os
import pathlib
import re
import subprocess


def assemble(lines, thumb, llvm):
    source = ".syntax unified\n" + (".thumb\n" if thumb else ".arm\n") + "\n".join(lines)
    result = subprocess.run([llvm, "--triple=thumbv7-none-eabi" if thumb else "--triple=armv7-none-eabi",
                             "--mattr=+hwdiv,+hwdiv-arm", "--show-encoding"],
                            input=source, text=True, capture_output=True, check=True)
    encodings = []
    for line in result.stdout.splitlines():
        match = re.search(r"encoding: \[([^]]+)\]", line)
        if match:
            encodings.append(bytes(int(n.strip(), 16) for n in match.group(1).split(",")))
    if len(encodings) != len(lines):
        raise RuntimeError("unexpected LLVM encoding count")
    return encodings


def cases(thumb):
    result = []
    if thumb:
        for rd in range(8):
            rn = (rd + 1) % 8
            for n in (0, 1, 31):
                for op in ("lsls", "lsrs", "asrs"):
                    result.append(f"{op} r{rd}, r{rn}, #{n if op == 'lsls' else n + 1}")
            for op in ("movs", "cmp", "adds", "subs"):
                for n in (0, 1, 255):
                    result.append(f"{op} r{rd}, #{n}")
            for op in ("ands", "eors", "lsls", "lsrs", "asrs", "adcs", "sbcs", "rors", "tst", "cmp", "cmn", "orrs", "muls", "bics", "mvns"):
                result.append(f"{op} r{rd}, r{rn}")
            for op, scale in (("ldr", 4), ("str", 4), ("ldrb", 1), ("strb", 1), ("ldrh", 2), ("strh", 2)):
                for n in (0, 1, 31):
                    result.append(f"{op} r{rd}, [r{rn}, #{n * scale}]")
            for op in ("ldr", "str", "ldrb", "strb", "ldrh", "strh", "ldrsb", "ldrsh"):
                result.append(f"{op} r{rd}, [r{rn}, r{(rn + 1) % 8}]")
            for op in ("sxth", "sxtb", "uxth", "uxtb", "rev", "rev16", "revsh"):
                result.append(f"{op} r{rd}, r{rn}")
        for rd in (0, 3, 8, 12):
            for op in ("and", "bic", "orr", "eor", "add", "adc", "sbc", "sub", "rsb"):
                result.append(f"{op}.w r{rd}, r1, r2, lsl #3")
                for n in (0, 1, 255, 0x100, 0xff00ff00):
                    result.append(f"{op}{'' if op in ('adc', 'sbc') else '.w'} r{rd}, r1, #{n}")
            for op in ("movw", "movt"):
                for n in (0, 1, 0xabcd, 65535):
                    result.append(f"{op} r{rd}, #{n}")
            for op in ("ldr", "str", "ldrb", "strb", "ldrh", "strh", "ldrsb", "ldrsh"):
                for n in (0, 1, 255, 4095):
                    result.append(f"{op}.w r{rd}, [r1, #{n}]")
                result.extend((f"{op}.w r{rd}, [r1, #-12]!", f"{op}.w r{rd}, [r1], #12", f"{op}.w r{rd}, [r1, r2, lsl #2]"))
            for op in ("sdiv", "udiv", "mul"):
                result.append(f"{op} r{rd}, r1, r2")
            for op in ("mla", "mls"):
                result.append(f"{op} r{rd}, r1, r2, r3")
            for op in ("rev", "rev16", "rbit", "revsh", "clz"):
                result.append(f"{op}{'' if op in ('rbit', 'clz') else '.w'} r{rd}, r1")
        result.extend(("push {r0, r3, lr}", "pop {r0, r3, pc}", "stmia r0!, {r1, r2}", "ldmia r0!, {r1, r2}", "push.w {r0, r8, lr}", "pop.w {r0, r8, pc}", "ldmia.w r0!, {r1, r8}", "stmia.w r0!, {r1, r8}", "dmb sy", "dsb sy", "isb sy", "nop.w", "yield.w", "wfe.w", "wfi.w", "sev.w", "cpsie if", "cpsid i", "setend be"))
    else:
        for condition in ("", "eq", "ne", "gt"):
            for rd in (0, 3, 12):
                for op in ("and", "eor", "sub", "rsb", "add", "adc", "sbc", "rsc", "orr", "bic"):
                    for n in (0, 1, 255, 0xff000000):
                        result.append(f"{op}{condition} r{rd}, r1, #{n}")
                    for s in ("", ", lsl #3", ", lsr #32", ", asr #32", ", ror #3", ", rrx", ", lsl r3"):
                        result.append(f"{op}{condition} r{rd}, r1, r2{s}")
                for op in ("mov", "mvn"):
                    result.extend((f"{op}{condition} r{rd}, #255", f"{op}{condition} r{rd}, r2, lsr #32"))
                for op in ("cmp", "cmn", "tst", "teq"):
                    result.extend((f"{op}{condition} r{rd}, #1", f"{op}{condition} r{rd}, r2, lsl #3"))
                for op in ("ldr", "str", "ldrb", "strb", "ldrh", "strh", "ldrsb", "ldrsh"):
                    for addr in ("[r1]", "[r1, #12]!", "[r1], #-12", "[r1, r2]", "[r1, -r2]"):
                        result.append(f"{op}{condition} r{rd}, {addr}")
                for op in ("mul", "mla", "mls"):
                    result.append(f"{op}{condition} r{rd}, r1, r2" + (", r3" if op != "mul" else ""))
                for op in ("movw", "movt"):
                    result.append(f"{op}{condition} r{rd}, #43981")
                result.append(f"clz{condition} r{rd}, r1")
        for op in ("umull", "umlal", "smull", "smlal"):
            result.append(f"{op} r0, r1, r2, r3")
        for op in ("ldmia", "ldmib", "ldmda", "ldmdb", "stmia", "stmib", "stmda", "stmdb"):
            result.append(f"{op} r0!, {{r1, r2, r8}}")
        result.extend(("push {r0, r8, lr}", "pop {r0, r8, pc}", "ldrd r0, r1, [r2, #12]", "strd r0, r1, [r2, #-12]!", "ldrt r0, [r1], #4", "strbt r0, [r1], #-4", "dmb sy", "dsb sy", "isb sy", "nop", "yield", "wfe", "wfi", "sev", "svc #42", "bkpt #43981"))
    if thumb:
        for op in ("sxth", "sxtb", "uxth", "uxtb"):
            for rotation in (0, 8, 16, 24):
                result.append(f"{op}.w r0, r1" + (f", ror #{rotation}" if rotation else ""))
        for op in ("lsl", "lsr", "asr", "ror"):
            result.extend((f"{op}.w r0, r1, r2", f"{op}s.w r0, r1, r2"))
    else:
        for op in ("sxth", "sxtb", "uxth", "uxtb"):
            for rotation in (0, 8, 16, 24):
                result.append(f"{op} r0, r1" + (f", ror #{rotation}" if rotation else ""))
        for op in ("rev", "rev16", "rbit", "revsh", "sdiv", "udiv"):
            result.append(f"{op} r0, r1" + (", r2" if op.endswith("div") else ""))
    for op in ("smull", "umull", "smlal", "umlal"):
        result.append(f"{op} r0, r1, r2, r3")
    for op in ("bfi", "sbfx", "ubfx"):
        for lsb, width in ((0, 1), (3, 5), (0, 32), (31, 1)):
            result.append(f"{op} r0, r1, #{lsb}, #{width}")
    result.extend(("bfc r0, #3, #5", "ldrd r0, r1, [r2, #12]", "strd r0, r1, [r2, #-12]!"))
    return result


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--llvm-mc", default="llvm-mc")
    args = parser.parse_args()
    executable = pathlib.Path("target/debug/examples/aarch32")
    if pathlib.Path(str(executable) + ".exe").exists():
        executable = pathlib.Path(str(executable) + ".exe")
    failures = []
    for thumb in (False, True):
        lines = cases(thumb)
        encoded = assemble(lines, thumb, args.llvm_mc)
        result = subprocess.run([str(executable), "thumb" if thumb else "arm"],
                                input=b"".join(encoded).hex(), text=True, capture_output=True,
                                env={**os.environ,"FARM64_VERIFY_ENCODE":"1"})
        if result.returncode:
            raise RuntimeError(result.stderr)
        decoded = [line.split("\t", 2)[2] for line in result.stdout.splitlines()]
        if len(decoded) != len(lines):
            raise RuntimeError("decoder instruction count differs")
        try:
            regenerated = assemble(decoded, thumb, args.llvm_mc)
        except subprocess.CalledProcessError:
            regenerated = [None] * len(decoded)
        for source, original, text, reproduced in zip(lines, encoded, decoded, regenerated):
            if text.startswith(".inst"):
                failures.append((source, original.hex(), text))
                continue
            if reproduced is None:
                try:
                    reproduced = assemble([text], thumb, args.llvm_mc)[0]
                except subprocess.CalledProcessError as error:
                    failures.append((source, original.hex(), text, error.stderr.strip()))
                    continue
            if reproduced != original:
                # Narrow Thumb MOVS is an architectural alias of LSLS #0;
                # GNU/LLVM may choose a different equivalent opcode for MOVS.
                if source.startswith("lsls") and source.endswith("#0") and text.startswith("movs"):
                    continue
                failures.append((source, original.hex(), text, reproduced.hex()))
        print(f"{'Thumb' if thumb else 'ARM'}: {len(lines)} LLVM assembly/format round trips")
    for failure in failures[:40]:
        print("FAIL:", failure)
    if failures:
        raise SystemExit(f"{len(failures)} failures")


if __name__ == "__main__":
    main()
