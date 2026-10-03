# fARM64 C/C++ bindings

Build with `cargo build -p farm64-ffi --release` from the workspace root.
The C ABI is in [include/farm64.h](include/farm64.h); the header-only C++ RAII
wrapper is in [include/farm64.hpp](include/farm64.hpp).

See [the interface guide](../docs/AARCH32.md#c-and-c) for modes, ownership,
buffer contracts, coverage, limitations and examples. C callers must release
each decoder/instruction handle. C++ callers can use `farm64::decoder` and
`farm64::instruction` to release them automatically.

A32 and Thumb now support semantic encoding, byte encoding, register/immediate
edits, branch targets, conditions and memory edits. `farm64_instruction_encode`
returns the canonical word; Thumb-2 places its first halfword in the upper bits.
Use `farm64_instruction_encode_bytes` for executable bytes: it respects ARM word
order, Thumb halfword order, and the instruction's two- or four-byte length.

The original metadata and operand structs retain their ABI layouts, and
`farm64_abi_version()` remains 1. The additive API is identified by
`farm64_api_version()==2`. Its `_v2` operand accessor projects every AArch32
operand: general and S/D/Q registers, vector lists and lanes, aligned vector
memory, coprocessors, status/banked registers, barriers, 64-bit immediates and
floating-point bits. The v2 setter reconstructs those operands for editing;
encoding rejects invalid architectural combinations. Existing A64 projections
retain their documented limitations.

V2 metadata includes profile, mnemonic token/name, vector suffix, IT state,
immediate shifter carry and required extension bits. Stable AArch32 register IDs
are GP 0–15, S 16–47, D 48–79, Q 80–95, followed by CPSR/SPSR/FPSCR/FPEXC 96–99.
The header provides register macros and system-register IDs. Absent IDs and
lanes are `UINT32_MAX`. Mnemonic tokens are local to a library build; obtain
them by name lookup or metadata instead of persisting raw numbers.

`farm64_decoder_create_v2` accepts an explicit profile and extension mask.
The original creator enables all extensions. Analysis APIs expose operand
access, register/system-register effects, explicit and implicit memory accesses,
and architectural CPSR flag masks. Analysis is allocation-free in the core;
FFI decoder creation copies the input and allocates owned handles.
Memory analysis preserves SRS's selected stack bank in
`address.system_register_id` and its architectural name. The extension mask
includes `FARM64_FEATURE_HALF_CONVERT` for legacy half-precision conversions,
independent of full FP16 arithmetic.
M-profile NS and PAC key registers, MVE memory operands, VPR/P0, and optional
MVE/low-overhead-branch/PACBTI extension bits have stable header identifiers.
The separate predication accessor/setter preserves terminal IT slots, VPT masks
and vector Then/Else predicates without changing existing metadata layouts.
FP context transfers expose FPSCR_nzcvqc, FPCXT_S/NS and implicit FPDSCR_NS
effects. Register ID `FARM64_ZR` represents the architectural zero register used
by M-profile conditional selects; its register class is `FARM64_REGISTER_ZERO`.
`FARM64_FEATURE_FP_DOUBLE` and `FARM64_FEATURE_FP_D32` separately admit
double-precision arithmetic and the upper D-register bank. Future branches
report deferred `LO_BRANCH_INFO` and `CCR` effects; their branch target accessor
edits the eventual direct destination, leaving the trigger address intact.
Lazy FP context transfers expose conditional memory regions and FPCCR/FPCAR
effects. Their 32-register list denotes a frame format; dummy upper slots do
not require upper-bank arithmetic support. `FARM64_FEATURE_THUMB_EE` admits
the Application-profile ENTERX/LEAVEX transitions.

Fresh AArch32 instructions can be constructed with the C creator or the C++
wrapper. Set the operand count before supplying v2 operands. This example
constructs a 16-bit Thumb instruction without any original encoding:

```cpp
auto i = farm64::make_instruction(FARM64_THUMB, "mov");
farm64::set_length(i.get(), 2);
farm64::set_flags(i.get(), true);
farm64::set_operand_count(i.get(), 2);
auto reg = farm64::empty_operand(FARM64_OP_REGISTER);
reg.register_id = FARM64_R(2);
farm64::set_operand(i.get(), 0, reg);
auto imm = farm64::empty_operand(FARM64_OP_UNSIGNED);
imm.common.value = 7;
farm64::set_operand(i.get(), 1, imm);
auto encoded = farm64::encode_bytes(i.get()); // 07 22
```

Opaque handles remain owned by the caller. C++ wrappers throw on invalid or
unsupported operations and release handles through RAII. Edits preserve the
original decoded metadata word; encoding reconstructs bytes from semantics.
Inspection and encoding outputs remain unchanged on errors, apart from the
documented formatting and byte-buffer size-query results.

On Linux, run the smoke tests after building:

```sh
cargo build -p farm64-ffi
cc -std=c11 -Wall -Wextra -Werror -I ffi/include ffi/tests/smoke.c \
  -L target/debug -lfarm64_ffi -Wl,-rpath,"$PWD/target/debug" -o target/debug/ffi-smoke-c
c++ -std=c++11 -Wall -Wextra -Werror -I ffi/include ffi/tests/smoke.cpp \
  -L target/debug -lfarm64_ffi -Wl,-rpath,"$PWD/target/debug" -o target/debug/ffi-smoke-cpp
target/debug/ffi-smoke-c
target/debug/ffi-smoke-cpp
```

On Windows (LLVM/Clang and the MSVC SDK installed):

```powershell
cargo build -p farm64-ffi
clang -std=c11 -Wall -Wextra -Werror -DFARM64_SHARED -I ffi/include ffi/tests/smoke.c target/debug/farm64_ffi.dll.lib -o target/debug/ffi-smoke-c.exe
clang++ -std=c++17 -Wall -Wextra -Werror -DFARM64_SHARED -I ffi/include ffi/tests/smoke.cpp target/debug/farm64_ffi.dll.lib -o target/debug/ffi-smoke-cpp.exe
./target/debug/ffi-smoke-c.exe
./target/debug/ffi-smoke-cpp.exe
```
