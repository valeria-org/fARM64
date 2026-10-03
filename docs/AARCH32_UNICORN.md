# AArch32 execution validation with Unicorn

`tools/verify_unicorn.py` compares independently sourced instruction bytes with
fresh encodings built through the public AArch32 semantic API. Unicorn 2.1.4
is a development dependency; the core and C/C++ bindings do not link to it.
Linux CI runs the complete fixture corpus and the verifier's negative controls.

## Validation record: 2026-10-03

The complete corpus contains **39,824 fixtures**. **8,996 fixtures** had at least
one enabled execution with matching state and compatible observed metadata.
The final report contains 24,379 matching execution trials, 2,612 matching
condition skips, and **zero export, execution, or metadata mismatches**.

It separately records 30,758 unavailable-feature diagnostics, 159 other emulator
rejections, 36 intentional-trap outcomes, and 12 observations of the known FCMA
defect. None of these is counted as a successful instruction execution.

The complete uncached run was followed by a supported-case rerun with the final
PC-transfer and capability checks. Of 57,956 recorded outcomes, 27,205 were
fresh trials and 30,751 unchanged unavailable-feature diagnostics were reused
with matching corpus, feature requirements, and instruction bytes. The full
record is `refs/unicorn_validation.json.gz`; capability calibration contains
300 explicit observations. All 13 verifier controls pass.

This validation corrected three library defects: integer register-list memory
direction, NEON structure post-index metadata, and full-FP16 admission for
integer/half conversions. Focused regressions, workspace tests, strict Clippy,
formatting/documentation checks, Rust 1.74.1, bare-metal ARM/Thumb checks, and
native C11/C++17 integration checks passed.

## Reproduce

Install Python 3.11 or newer, Rust, LLVM (`llvm-mc` on PATH), and the pinned
emulator, then run from the crate root:

```sh
python -m pip install unicorn==2.1.4
python -m unittest discover -s tools -p test_verify_unicorn.py
python tools/unicorn_support.py --output refs/unicorn-support.json
python tools/verify_unicorn.py --include-mve --seeds 3
python tools/reproduce_unicorn_fcma.py --output refs/unicorn-fcma.json
```

The default report is `refs/unicorn_validation.json.gz`, containing the corpus
SHA-256, selected CPU model, input and encoded bytes, state seed, and every
outcome. `--report PATH.json` writes uncompressed JSON; `--start`, `--limit`,
and `--seeds` support focused reproduction. Generated reports are ignored by Git.
`--reuse-feature-gaps PREVIOUS.json.gz` carries forward only identical
unavailable-feature diagnostics from the same corpus and emulator version;
every supported case executes again. The report records reused diagnostic
counts and the previous report's SHA-256. CI performs a complete uncached run.

## What the verifier checks

The corpus includes LLVM integer/Thumb assembly, paired A32/Thumb VFP and NEON
fixtures, historical instructions, aliases, DSP, system and atomic operations,
M-profile FP, CDE, and optional complete MVE fixtures. Additional cases exercise
IT conditions and semantic operand edits against independent LLVM assembly.

The Rust exporter reconstructs every target and prefix with a fresh instruction
whose cached word is zero. Original and fresh bytes execute in separate engines
with identical deterministic registers and memory. The comparison covers all
GPRs, D registers, CPSR, FPSCR, memory-access traces, and resulting written bytes.
Three seeds exercise both outcomes of conditions and vary data and flags.
Known unavailable feature families receive one diagnostic trial per fixture.
This corpus uses little-endian instruction storage and data.

Observed writes must agree with instruction metadata, including S/D/Q overlap,
flags, memory direction, effective address, access width, and banked registers.
CPS mode changes are checked against physical register banks, and unexpected
PC transfers require a declared PC write or control flow. Exception-return
frames preserve a legal execution mode, and a code hook stops after the target.
The suite checks observable writes; it does not establish completeness of all
declared reads or prove numerical semantics for every possible input.

Negative controls deliberately change an ADD immediate, erase register and
memory writes, and inject emulator errors. They also distinguish skipped
conditions, unavailable features accepted as overlapping older instructions,
and the narrowly diagnosed FCMA emulator defect.

## Emulator scope and outcomes

A-profile uses Unicorn's explicitly selected MAX CPU, R-profile Cortex-R5F,
and M-profile Cortex-M33. `unicorn_support.py` calibrates additional A15,
M0/M3/M4/M7 models with FP enabled and disabled. CPU selection is checked by
reading it back; `UC_MODE_MCLASS` is avoided because it overrides M7 with M33
in this version. FP setup follows [Unicorn's FAQ](https://github.com/unicorn-engine/unicorn/blob/2.1.4/docs/FAQ.md).
The A/R CPACR/FPEXC controls do not disable M-profile FP in this engine;
disabled-control M results therefore do not establish NOCP exception behavior.

The calibrated MAX model rejects full FP16 arithmetic, BF16, and I8MM reference
encodings. The available M CPUs lack MVE and CDE execution support; M33 also
lacks double-precision arithmetic and the upper D bank. Armv8.1-M VSCCLRM
words can execute as older VLDM allocations, so raw acceptance cannot certify
the intended newer instruction. PACG/AUTG/BXAUT can likewise execute older
arithmetic allocations, while PAC/AUT/PACBTI/BTI can retire as compatible NOP
hints; authentication and BTI behavior are therefore reported as gaps.
R5F likewise accepts a Thumb NEON reference
whose A32 counterpart it rejects. These gaps remain explicit in reports.

Outcome names have deliberately different meanings:

- `passed`: matching execution and compatible observed-write metadata.
- `passed_predicate_skip`: matching state with the target condition false.
- `expected_trap`: matching errors for an intentional trap instruction.
- `oracle_feature_gap`: the selected CPU cannot validate the required family,
  even if the raw word executes an older allocation.
- `oracle_rejected`: another matching emulator error; no execution proof.
- `oracle_known_bug`: the specific FCMA defect described below was observed.
- `code_data_dependency`: changed instruction bytes were themselves read as data.
- Export, execution, and metadata mismatches fail the command and CI.

Unicorn 2.1.4's indexed `VCMLA.f32` with a D destination overwrites the adjacent
D register. The Q control correctly writes two D registers. The reproducer
and [upstream helper](https://github.com/unicorn-engine/unicorn/blob/2.1.4/qemu/target/arm/vec_helper.c#L567-L601)
identify a four-element loop within an eight-byte destination. The verifier
classifies only the two minimized D encodings and their expected overrun;
any additional mismatch still fails. fARM64 retains Arm-correct destination
metadata, consistent with [Arm's indexed intrinsic](https://arm-software.github.io/acle/neon_intrinsics/advsimd.html#complex-multiply-accumulate-by-scalar).

Execution agreement supplements the Arm/LLVM encoding inventory and Rust tests.
It cannot replace architectural validation for extensions the emulator lacks.
