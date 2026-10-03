# AArch32 and the C/C++ interface

The existing root `Decoder`, `Instruction`, formatter, and semantic encoder
continue to describe A64. `fARM64::arm32` adds a separate allocation-free
instruction model for A32 and Thumb. ARM16 means the 16-bit Thumb encoding;
Thumb-2 also contains 32-bit instructions in the same stream. Both execute on
the 32-bit AArch32 register file.

```rust
use fARM64::arm32::{Decoder, DecoderOptions, Formatter, Mnemonic};
use fARM64::format::BufSink;

let bytes = [0x01, 0x20, 0x70, 0x47]; // movs r0, #1; bx lr
let mut decoder = Decoder::new(&bytes, 0x1000, DecoderOptions::THUMB);
let instruction = decoder.decode();
assert_eq!(instruction.mnemonic(), Mnemonic::Mov);
assert_eq!(instruction.len(), 2);
let mut buffer = [0u8; 128];
let mut sink = BufSink::new(&mut buffer);
Formatter::new().format(&instruction, &mut sink).unwrap();
assert_eq!(sink.as_str(), "movs r0, #0x1");
```

`DecoderOptions::ARM` and `THUMB` select the instruction set. Byte order is
explicit: `Little` reads little-endian ARM words or Thumb halfwords; `Big`
reads big-endian words/halfwords (BE32). BE8 executable instructions use
`Little`, even if data accesses are big-endian. Interworking branches do not
switch the linear decoder's instruction set.

The decoder consumes four bytes for A32 and two or four for Thumb. The first
Thumb halfword identifies a wide instruction before dispatch, so unsupported
Thumb-2 instructions still consume four bytes. `can_decode()` is false on a
truncated wide instruction. Explicit decoding of a short tail reports
`EndOfInstruction`, returns an invalid instruction with length zero and the
current address, and leaves the cursor unchanged. Unsupported complete
instructions report `Unmatched` and advance. Invalid instructions preserve
their raw word and consumed width.

Addresses and destinations wrap at 32 bits. A32 branch destinations use
`ip + 8`; Thumb branches use `ip + 4`, with alignment for BLX and ADR.
Literal memory operands retain the PC base and byte displacement; resolve
their effective address using `ip + 8` for ARM or aligned `ip + 4` for Thumb.
`word()` stores a Thumb-2 instruction's first halfword in bits 31:16 and its
second halfword in bits 15:0, independently of byte order.

Thumb IT state is maintained across sequential calls, including across a wide
instruction. Implicit narrow ALU flag writes are suppressed in IT blocks;
explicit comparisons still set flags. `set_position()` and `set_ip()` clear IT
state. `state()`/`restore_state()` preserve it when suspending a decoder; a
snapshot belongs to the same byte stream and options. The decoder rejects
nested IT, CBZ/CBNZ in IT, and conditional branches with their own condition
inside IT. It does not implement every architecture-version-specific
UNPREDICTABLE restriction or validate all control transfers' IT placement.

## Implemented instruction families

| Family | A32 | Thumb |
|-|-|-|
| Integer arithmetic, logical operations, comparisons | Immediate and shifted-register forms | Narrow ALU, modified immediates and shifted-register wide forms |
| Barrel shifts | Immediate, register, RRX | Narrow immediate/register, wide register/operand shifts |
| Multiply and multiply-accumulate | MUL/MLA/MLS and signed/unsigned long forms | Narrow MUL, wide MUL/MLA/MLS and long forms |
| Branches and calls | B/BL, BX/BLX, immediate BLX | Narrow/wide B, BL/BLX, BX, CBZ/CBNZ |
| Integer memory | Word/byte/halfword, signed byte/halfword, doubleword; immediate/register offsets and writeback | Narrow and common wide immediate/register forms, literals, writeback and doublewords |
| Multiple transfers | IA/IB/DA/DB and PUSH/POP aliases | Narrow IA and PUSH/POP; wide IA/DB |
| Wide moves and address generation | MOVW/MOVT; PC-based arithmetic retains operands | MOVW/MOVT, narrow ADR and wide ADDW/SUBW/ADR |
| Bit operations | CLZ, REV/REV16/REVSH/RBIT, extensions and bitfields | Narrow/wide reversal/extensions, CLZ/RBIT and bitfields |
| Division | SDIV/UDIV | Wide SDIV/UDIV |
| Hints and exceptions | NOP/YIELD/WFE/WFI/SEV, SVC/BKPT/UDF, barriers | Narrow/wide hints, SVC/BKPT/UDF, barriers, IT, narrow CPS/SETEND |

The A/R-profile implementation also includes saturation and parallel DSP,
exclusive/acquire-release transfers, status and banked registers, coprocessor
operations, privileged system instructions, VFP, NEON, AES/SHA, CRC32, and the
FP16/BF16/FHM/FCMA/DotProd/I8MM/JSCVT/RDM extensions. Deprecated VFP transfer
forms are included in the architectural inventory. The full-support audit and
its validation evidence is recorded in [AARCH32_COVERAGE.md](AARCH32_COVERAGE.md).
Coverage is measured against a pinned Arm AARCHMRS edition; a passing sample
alone is not a proof of every architectural constraint.

## Encoding, editing and analysis

`Instruction::encode()` rebuilds an opcode from semantic operands, without
consulting `word()`. `encode_bytes(Endianness)` produces two or four bytes with
correct Thumb halfword ordering. Operand, register, immediate, memory,
condition, branch-target and width setters support editing; `re_encode()`
updates the cached word after successful validation. `Instruction::new()`
constructs an independent instruction (default width four); narrow Thumb
constructors must call `set_len(2)`. Branches retain absolute targets when the
instruction address changes with `set_ip()`; `relocate()` moves both address
and targets by the same wrapping delta.

Flag-setting logical immediates carry `ImmediateCarry` metadata. A rotated A32
immediate can set carry even when another encoding of the same value preserves
carry. Decoding and semantic encoding retain this distinction. Fresh
instructions may leave it `Unspecified` to select a canonical encoding, or set
it explicitly.

Thumb plain-immediate ADDW/SUBW retain distinct typed mnemonics, allowing fresh
construction and operand edits to preserve that encoding family. Preferred
assembly aliases include shifted MOV, single-register PUSH/POP and equal-input
vector ORR; formatting does not change the underlying typed operands.

`DecoderOptions::features` defaults to `FeatureSet::ALL`; callers can disable
individual extensions. `required_features()` and `is_supported_by()` inspect
admission without decoding again. Profile selection distinguishes Application,
RealTime and Microcontroller. The M-profile implementation includes baseline
and mainline instructions, secure and FP context transfers, PAC/BTI, conditional
selects, future and low-overhead branches, MVE integer/floating instructions,
VPT/VPST state, and CDE scalar/vector operations. Its independent source inventory
and validation scope are tracked in [AARCH32_PROFILES.md](AARCH32_PROFILES.md).
`required_features()` reports mandatory requirements. `is_supported_by()` also
checks alternative capabilities, such as shared instructions available with
either MVE or VFP. Feature bits are extension selection, not a complete
architecture-version or execution-privilege validator. `HalfConvert` selects
older half conversions separately from full FP16 arithmetic; enabling `Fp16`
also enables `HalfConvert`.
`FpDouble` selects double-precision arithmetic and conversions; doubleword
register transfers remain available without it. `FpD32` selects D16-D31 and
Q8-Q15. For a single-precision D16 configuration, disable `AdvancedSimd`,
`FpDouble`, and `FpD32`. RealTime uses the preferred `dfb` spelling for DSB #12
and excludes EL3 instructions and Monitor banked registers.

`info()` returns fixed-capacity register, system-register, operand-access,
memory and control-flow summaries, including the banked base of SRS transfers. `flag_access()` reports CPSR fields including
NZCV, sticky Q and GE separately. `Register::overlaps()` understands overlapping
S/D/Q banks; analysis retains the spelling and width actually accessed. State
register accesses are explicit; system operations can affect architectural
state beyond the listed registers and memory.

Future-branch operands retain their trigger label first and target second.
`near_branch_target()` and its setter refer to the target; BFX/BFLX use a register
target and return no near target. These instructions update `LO_BRANCH_INFO`
without immediately changing PC or LR, so their `flow_control()` is `Next`.
`relocate()` adjusts all stored labels, including the trigger and alternate target.

## C and C++

The workspace member `farm64-ffi` builds an owned-handle C ABI:

```text
cargo build -p farm64-ffi --release
```

This produces a static library and shared library (`farm64_ffi.dll` with
`farm64_ffi.dll.lib` on Windows; `libfarm64_ffi.so`/`.a` on Linux;
`libfarm64_ffi.dylib`/`.a` on macOS). Include `ffi/include/farm64.h` for C, or
`farm64.hpp` for the C++11-compatible RAII wrapper (the local Windows standard
library requires C++14 or later). Define `FARM64_SHARED` when importing the DLL
on Windows. The ABI version is `farm64_abi_version() == 1`.

```cpp
#include "farm64.hpp"
const uint8_t bytes[] = {0x01, 0x20, 0x70, 0x47};
auto decoder = farm64::make_decoder(bytes, sizeof(bytes), 0x1000, FARM64_THUMB);
while (auto instruction = farm64::next(decoder.get())) {
    auto assembly = farm64::format(instruction.get());
    // consume assembly
}
```

Modes are `FARM64_A64`, `FARM64_A32`, and `FARM64_THUMB`. A32/Thumb addresses
must fit `uint32_t`. A64 instruction byte order is always little-endian.
Creating a decoder copies the input, so its original buffer can be released.
Each returned instruction is independent and remains valid after its decoder
is freed. Every handle must be freed once; null frees are harmless. Concurrent
mutation or using a freed/foreign handle violates the C contract. Header
comments specify pointer validity, ownership, and output-buffer requirements.

`farm64_decoder_next()` returns an owned invalid instruction on `UNMATCHED`;
it returns a null handle on `END` (which includes truncated input). Metadata
exposes address, length, mode, condition, flags, raw encoding and flow class.
`farm64_instruction_operand()` exposes common typed operands: registers and
their decorations, immediates, labels, scalar memory addresses, conditions and
AArch32 register lists. Advanced A64 operand shapes outside this projection
use `FARM64_OP_OTHER`; full assembly remains available through formatting.
Formatting queries return the required capacity including the NUL byte.
An undersized buffer returns `BUFFER_TOO_SMALL` and clears a nonempty buffer.
No Rust enum layouts cross the ABI. Semantic encoding and register/immediate
edits are available for A64, A32 and Thumb. Additive version-2 accessors expose
AArch32 vector, system, coprocessor and decorated operand data while retaining
the version-1 record layouts; see `ffi/README.md` for the complete API.

The FFI crate uses the host standard library and allocates for handles and the
input copy. Unsafe pointer handling is confined to it; the core crate retains
`forbid(unsafe_code)`, `no_std`, and zero-allocation decoding/formatting. The
default FFI build includes the optional A64 modules; use
`cargo build -p farm64-ffi --no-default-features` to omit those modules.

## Validation

- `cargo test -p fARM64 --test aarch32` checks operands, addresses, IT state,
  endian storage, truncation and unsupported widths, every Thumb first
  halfword, and a deterministic sample of 32-bit words for totality.
- The allocation audit includes ARM and mixed Thumb/Thumb-2 decode and format.
- `cargo build --example aarch32` then `python tools/verify_aarch32.py` performs
  LLVM assemble/decode/format/reassemble checks for the implemented families.
  LLVM is a local development oracle, not a build/runtime dependency.
- `python tools/verify_unicorn.py --include-mve --seeds 3` compares original
  bytes with fresh semantic encodings in Unicorn and checks observed metadata.
  See [execution validation](AARCH32_UNICORN.md) for setup, capability probes,
  known emulator defects, and explicitly reported coverage gaps.
- `ffi/tests/smoke.c` and `smoke.cpp` compile, link and execute against the shared
  library, checking ABI layout, ownership, errors, A64 edits, all three modes,
  AArch32 encoding and operand edits, and IT state across C calls. CI executes
  these on Linux and Windows.

Encoding semantics follow the [Arm A32/T32 ISA reference](https://support.arm.com/documentation/ddi0597/2026-06)
and [Armv7-A/R Architecture Reference Manual](https://support.arm.com/documentation/ddi0406/c).
LLVM checks are independent cross-checks of supported instructions.
