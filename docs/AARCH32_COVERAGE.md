# AArch32 coverage inventory

The pinned A-profile manifest is fully accounted for: 2,220 encoding variants
and 319 alias records have independent witnesses and semantic encoding evidence.
M/R-profile and historical evidence is recorded in [AARCH32_PROFILES.md](AARCH32_PROFILES.md)
and [AARCH32_HISTORICAL.md](AARCH32_HISTORICAL.md). The inventories establish the
architectural denominator; the audits and tests establish implementation evidence.

## Pinned source and license

Arm AARCHMRS `2026-03_rel`, build `751`, schema `2.8`.
Original [Arm download](https://developer.arm.com/-/cdn-downloads/permalink/Exploration-Tools-OS-Machine-Readable-Data/AARCHMRS_BSD/AARCHMRS_OPENSOURCE_A_profile_FAT-2026-03.tar.gz); [byte-preserving transport mirror](https://kernel.googlesource.com/pub/scm/linux/kernel/git/maz/AARCHMRS/+/47b5446cf08ef6a46c86147c7deb0d56caf99d93/Instructions.json).
The original Arm Developer CDN returned HTTP 403 in this development environment.
The mirror retains Arm's embedded metadata and BSD 3-clause notice.
Instructions.json SHA-256: `d4664a2ee00f684dcedee32e30b9891bc8fd962a03ca25d2498dd307a704cbe6`.

Generated encoding identifiers below are derived from the BSD package. Its full
notice is retained at the end of this document. Generated runtime tables must
retain that notice in source and binary distribution materials. Arm's separate
proprietary XML and PDF packages do not acquire the BSD package's license.

Fetch the hash-checked source with `python tools/fetch_aarch32_specs.py`
(add `--all` for Features.json and Registers.json), then reproduce with
`python tools/inventory_aarch32.py refs/Instructions.json`.
The JSON result in `refs/aarch32_inventory.json` retains each encoding's width,
mask, value, field layout, assembly description, inherited conditions, aliases,
and group path. Definition-only inventory statuses are `unverified`; the
representative witness audit below records current implementation evidence.

## Architecture scope

The pinned package describes A-profile AArch32 A32 and T32, including deprecated
forms present in that release, scalar VFP, Advanced SIMD/NEON, DSP, crypto,
coprocessor and privileged instructions. T32 contains both Thumb instruction
widths. It is not a complete R-profile or M-profile specification.

The full-support goal also needs a separately pinned R-profile/M-profile inventory:
Armv7-R and Armv8-R AArch32; Armv6-M, Armv7-M/Armv7E-M, Armv8-M and Armv8.1-M
including Security, low-overhead loops, scalar FP and MVE/Helium. Historical
Armv4T/Armv5TE/Armv6 Thumb BL/BLX and removed instructions need an explicitly
versioned compatibility inventory. A-profile data alone cannot establish those gates.

Feature admission follows profile and extension constraints from the manuals
and Features.json within the documented union of legal revisions. Runtime
privilege/security state and exact processor revisions are not decoder options;
opcode mask acceptance alone is insufficient to establish static legality.
The BSD instruction data omits operation pseudocode and some descriptive content.
Its JSON schema and the pinned release may contain known architectural errata.

| Instruction set | Width | Architectural encoding variants |
|-|-|-|
| A32 | 32 | 1099 |
| T32 | 16 | 83 |
| T32 | 32 | 1038 |

Total: 2220 encoding variants, 319 aliases, 523 operation IDs.
Variants include address-mode and type specializations; aliases do not add distinct opcodes.
These are source-inventory counts, not verified implementation coverage percentages.

<!-- AARCH32_WITNESS_AUDIT_BEGIN -->
## Representative architectural witnesses

The audit has 2220/2220 LLVM-accepted source-constrained witnesses,
2220/2220 witnesses decoded at the correct width, and
2220/2220 successful semantic encoder calls. LLVM oracle: `LLVM (http://llvm.org/):`.
18 variants use a canonical spelling different from the source assembly literal.
Each source ID, witness word, bytes, LLVM spelling, decoder result and reason is
recorded in `refs/aarch32_coverage_manifest.json`. The oracle cache and manifest
are intentionally gitignored and reproducible from the pinned source.

```text
python tools/fetch_aarch32_specs.py
python tools/inventory_aarch32.py refs/Instructions.json
cargo build --example aarch32
python tools/audit_aarch32_coverage.py --strict --verify-encode
cargo test --test aarch32_dsp --test aarch32_base_extra
```

`--strict` fails for unresolved witnesses, decoder rejection or wrong length.
`--verify-encode` sets `FARM64_VERIFY_ENCODE=1` in the decoder example; an
encoder error fails the audit. Environment-supplied `FARM64_VERIFY_ENCODE`
also enables this gate. Independent source-word poison and fresh-constructor
tests remain separate: this gate does not prove every operand edit or exact
byte preservation for alternate architectural encodings.

The generator evaluates every inherited AARCHMRS allocation condition in
its original field scope with optional features enabled. It uses deterministic
register/immediate candidates and independent LLVM disassembly. Known CPS
flag/mode and high-register CMP restrictions are respected; the T32 SUBS-PC
witness uses the explicit LR assembly operand. A rejected trial is never
classified as an implementation gap merely because a wildcard field default
was malformed. The independent [Arm ISA 2024-03 manual](https://documentation-service.arm.com/static/66054b941bc22b03bca913ed)
also establishes the Armv8-A R13 relaxations exercised by 130 LLVM-assembled
LR/SP boundary fixtures, with reserved PC/duplicate-field neighbors.

This establishes representative allocation coverage. It does not establish
exhaustive coverage of every field value, historical
versions, other architecture profiles, metadata, feature admission, or the
complete C/C++ surface. Those areas have separate evidence described below.

No source variant remains unsupported or unresolved in this witness audit.

Canonical mappings:

- `MOV_r_A1_RRX`: `MOV` → `rrx r2, r3`.
- `MOVS_r_A1_RRX`: `MOVS` → `rrxs r2, r3`.
- `MOVS_rr_A1`: `MOVS` → `lsls r2, r3, r4`.
- `MOV_rr_A1`: `MOV` → `lsl r2, r3, r4`.
- `ADR_A2`: `ADR` → `sub r2, pc, #0x0`.
- `ADR_A1`: `ADR` → `add r2, pc, #0x0`.
- `VORR_r_A1_D`: `VORR` → `vmov d0, d0`.
- `VORR_r_A1_Q`: `VORR` → `vmov q0, q0`.
- `MOV_rr_T1_ASR`: `MOV` → `asrs r0, r4`.
- `MOV_rr_T1_LSL`: `MOV` → `lsls r0, r4`.
- `MOV_rr_T1_LSR`: `MOV` → `lsrs r0, r4`.
- `MOV_rr_T1_ROR`: `MOV` → `rors r0, r4`.
- `VORR_r_T1_D`: `VORR` → `vmov d0, d0`.
- `VORR_r_T1_Q`: `VORR` → `vmov q0, q0`.
- `MOV_r_T3_RRX`: `MOV` → `rrx r2, r3`.
- `MOVS_r_T3_RRX`: `MOVS` → `rrxs r2, r3`.
- `MOVS_rr_T2`: `MOVS` → `lsls.w r2, r3, r4`.
- `MOV_rr_T2`: `MOV` → `lsl.w r2, r3, r4`.
<!-- AARCH32_WITNESS_AUDIT_END -->
<!-- AARCH32_ALIAS_AUDIT_BEGIN -->
## Preferred and alternate assembly aliases

All **319/319** alias records in the pinned AARCHMRS release now have a legal
source-constrained witness, independent LLVM disassembly, correct decoded width,
a successful semantic encoder call, and a reviewed canonical assembly mapping.
Each canonical output also passes independent LLVM assembly, with 318 exact
encoding matches and one explicitly checked equivalent MUL encoding.
The records comprise 95 A32 and 224 T32 aliases; 26 witnesses use explicit IT state.
Every nonconstant preference predicate is exercised where it is true: 189 records
prefer their alias at the selected witness, while 130 have a constant false
preference and document an alternate assembler spelling.

Preferred mappings comprise 180 direct mnemonic matches, six shifted-MOV spellings
whose canonical shift mnemonic agrees with LLVM, two equivalent transfer address-mode
names, and one negative-zero ADR represented by the unambiguous SUBW spelling.
The alternate spellings comprise 114 LLVM canonical matches, eight transfers where
LLVM omits the explicit IA suffix, and eight zero-shift spellings canonicalized to
VMOV because the VORR inputs are equal. No preferred mismatch, unclassified mapping,
unresolved source predicate, or unwitnessed nonconstant preference remains.

The audit evaluates inherited conditions in each original field scope, including
modified-immediate encodability, concatenation, bit slices, bitwise complements,
register-list population, and IT predicates. Assembly-literal selectors supply
shift types and stack bases where the alias AST omits them; these witnesses still
must satisfy every original condition and be accepted independently by LLVM.
Overlapping shifted-MOV and shift aliases are explicitly accounted for rather than
requiring two distinct preferred strings for the same instruction.

```text
python tools/audit_aarch32_aliases.py --strict
cargo test --test aarch32_aliases
```

The strict audit fails on rejected or absent witnesses, unresolved predicates,
wrong widths, semantic encoder errors, preferred spelling mismatches, and a
nonconstant preference without a true witness. Explicit source `.W` symbols and
independent formatter reassembly are checked too. The reproducible full manifest is
`refs/aarch32_alias_coverage_manifest.json`; its LLVM cache is tied to the exact
LLVM version and feature arguments. Both are intentionally gitignored. The checked
fixture `tests/fixtures/aarch32_aliases.rs` retains all 319 source identities,
witnesses, IT contexts, canonical strings, mapping classifications, and Arm's BSD
notice. The two regression tests check every canonical string and reconstruct every
instruction from a new zero-word instruction through the public semantics API,
then compare the decoded mnemonic, operands, flags, condition, carry semantics,
and formatted result after encoding.

The independent assembler projection converts absolute branch/ADR targets to
displacements and supplies an explicit zero PC offset for three A32 extra-load
literals whose omitted-offset syntax crashes LLVM21. Arm's preferred wide MUL
inside IT includes `.W`; LLVM21 rejects that suffix. For only `MUL_T2/T2B` under
its true primary preference, the projection removes the suffix, then checks the
returned narrow instruction's explicit source and implicit destination source,
condition, and suppressed flag behavior. Every projection is recorded in the
manifest; the formatter retains Arm's required width spelling.

This closes the source-alias gate for the pinned A-profile release. It is
representative alias coverage, not exhaustive enumeration of every operand value
or a CPU execution-context validator. Profile, feature, historical, and C/C++
evidence have their own completion gates.
<!-- AARCH32_ALIAS_AUDIT_END -->

## Validation criteria

1. Account for every encoding and preferred alias in a pinned per-profile manifest.
   Mark each with implementation and independent validation evidence; no `unverified`
   entry or unclassified source row may remain for a claimed supported profile.
2. Decode every allocated form into typed operands, exact size, PC behavior, conditions,
   flags, writeback, signedness, scalar/vector types, lanes, lists and system fields.
   Distinguish unallocated/reserved, feature-disabled and constrained-unpredictable
   forms using documented admission policies. Test invalid neighboring patterns.
3. Format with architectural aliases and disambiguating width/type suffixes; validate
   decode/format/assemble bytes with independent toolchains where supported.
   Oracle omissions require architectural fixtures rather than skipping the gate.
4. Provide semantic encoding and operand edits for all operand classes and forms.
   Decode/encode must preserve semantics, including carry behavior. Alternate
   encodings of identical operands may select canonical bytes; changed operands must produce the requested
   instruction or a precise error. Handle branch ranges, IT state and endian modes.
5. Provide profile/feature options with a documented union-of-revisions policy,
   register-access analysis, flags, memory
   access widths and flow metadata with tests for implicit and banked state.
6. Expose complete typed operands, edits, semantic encoding, features and analysis
   through stable C and C++ APIs; test allocation ownership and ABI compatibility.
7. Exhaust narrow Thumb words by profile and IT placement; exercise wide encodings
   with field-boundary, reserved-bit and randomized differential cases. Keep the
   allocation-free/no_std core, MSRV and bare-metal builds verified.

Evidence for these criteria includes the encoding and alias manifests above,
all 695 M-profile and 288 historical diagram witnesses, 29,668 MVE fixtures,
2,657 VFP/NEON fixtures, 480 CDE fixtures, and focused integer/system/DSP tests.
`tests/aarch32_m_branch.rs` exhausts standalone M-profile narrow words and both
last/nonlast IT positions across all three profiles; `tests/aarch32.rs` and the
integer encoder unit tests also exhaust standalone A-profile narrow decoding
and semantic encoding. Reserved neighbors, field boundaries, edits, flags and
implicit memory/register effects have dedicated tests. `tests/no_alloc_audit.rs`
checks the core path, and the C/C++ smoke tests exercise the same typed APIs.
CI covers strict linting/documentation, Rust 1.74.1, freestanding targets and
crate packaging. These finite tests do not claim exhaustive enumeration of all
wide operand combinations or validate a processor's runtime execution state.

## Every A-profile operation and encoding variant

Every A32/T32 `Instruction.Instruction` node from the pinned source appears once
below. The machine-readable inventory additionally lists all aliases and conditions.

| Operation ID | A32 encoding IDs | T32 encoding IDs |
|-|-|-|
| `ADC_i` | `ADCS_i_A1`, `ADC_i_A1` | `ADCS_i_T1`, `ADC_i_T1` |
| `ADC_r` | `ADCS_r_A1`, `ADCS_r_A1_RRX`, `ADC_r_A1`, `ADC_r_A1_RRX` | `ADCS_r_T2`, `ADCS_r_T2_RRX`, `ADC_r_T1`, `ADC_r_T2`, `ADC_r_T2_RRX` |
| `ADC_rr` | `ADCS_rr_A1`, `ADC_rr_A1` | — |
| `ADD_SP_i` | `ADDS_SP_i_A1`, `ADD_SP_i_A1` | `ADDS_SP_i_T3`, `ADD_SP_i_T1`, `ADD_SP_i_T2`, `ADD_SP_i_T3`, `ADD_SP_i_T4` |
| `ADD_SP_r` | `ADDS_SP_r_A1`, `ADDS_SP_r_A1_RRX`, `ADD_SP_r_A1`, `ADD_SP_r_A1_RRX` | `ADDS_SP_r_T3`, `ADDS_SP_r_T3_RRX`, `ADD_SP_r_T1`, `ADD_SP_r_T2`, `ADD_SP_r_T3`, `ADD_SP_r_T3_RRX` |
| `ADD_i` | `ADDS_i_A1`, `ADD_i_A1` | `ADDS_i_T3`, `ADD_i_T1`, `ADD_i_T2`, `ADD_i_T3`, `ADD_i_T4` |
| `ADD_r` | `ADDS_r_A1`, `ADDS_r_A1_RRX`, `ADD_r_A1`, `ADD_r_A1_RRX` | `ADDS_r_T3`, `ADDS_r_T3_RRX`, `ADD_r_T1`, `ADD_r_T2`, `ADD_r_T3`, `ADD_r_T3_RRX` |
| `ADD_rr` | `ADDS_rr_A1`, `ADD_rr_A1` | — |
| `ADR_a32` | `ADR_A1`, `ADR_A2` | `ADR_T1`, `ADR_T2`, `ADR_T3` |
| `AESD` | `AESD_A1` | `AESD_T1` |
| `AESE` | `AESE_A1` | `AESE_T1` |
| `AESIMC` | `AESIMC_A1` | `AESIMC_T1` |
| `AESMC` | `AESMC_A1` | `AESMC_T1` |
| `AND_i` | `ANDS_i_A1`, `AND_i_A1` | `ANDS_i_T1`, `AND_i_T1` |
| `AND_r` | `ANDS_r_A1`, `ANDS_r_A1_RRX`, `AND_r_A1`, `AND_r_A1_RRX` | `ANDS_r_T2`, `ANDS_r_T2_RRX`, `AND_r_T1`, `AND_r_T2`, `AND_r_T2_RRX` |
| `AND_rr` | `ANDS_rr_A1`, `AND_rr_A1` | — |
| `B` | `B_A1` | `B_T1`, `B_T2`, `B_T3`, `B_T4` |
| `BFC` | `BFC_A1` | `BFC_T1` |
| `BFI` | `BFI_A1` | `BFI_T1` |
| `BIC_i` | `BICS_i_A1`, `BIC_i_A1` | `BICS_i_T1`, `BIC_i_T1` |
| `BIC_r` | `BICS_r_A1`, `BICS_r_A1_RRX`, `BIC_r_A1`, `BIC_r_A1_RRX` | `BICS_r_T2`, `BICS_r_T2_RRX`, `BIC_r_T1`, `BIC_r_T2`, `BIC_r_T2_RRX` |
| `BIC_rr` | `BICS_rr_A1`, `BIC_rr_A1` | — |
| `BKPT` | `BKPT_A1` | `BKPT_T1` |
| `BLX_r` | `BLX_r_A1` | `BLX_r_T1` |
| `BL_i` | `BL_i_A1`, `BL_i_A2` | `BL_i_T1`, `BL_i_T2` |
| `BX` | `BX_A1` | `BX_T1` |
| `BXJ` | `BXJ_A1` | `BXJ_T1` |
| `CBNZ_a32` | — | `CBNZ_T1`, `CBZ_T1` |
| `CLRBHB_a32` | `CLRBHB_A1` | `CLRBHB_T1` |
| `CLREX_a32` | `CLREX_A1` | `CLREX_T1` |
| `CLZ` | `CLZ_A1` | `CLZ_T1` |
| `CMN_i` | `CMN_i_A1` | `CMN_i_T1` |
| `CMN_r` | `CMN_r_A1`, `CMN_r_A1_RRX` | `CMN_r_T1`, `CMN_r_T2`, `CMN_r_T2_RRX` |
| `CMN_rr` | `CMN_rr_A1` | — |
| `CMP_i` | `CMP_i_A1` | `CMP_i_T1`, `CMP_i_T2` |
| `CMP_r` | `CMP_r_A1`, `CMP_r_A1_RRX` | `CMP_r_T1`, `CMP_r_T2`, `CMP_r_T3`, `CMP_r_T3_RRX` |
| `CMP_rr` | `CMP_rr_A1` | — |
| `CPS` | `CPSID_A1_AS`, `CPSID_A1_ASM`, `CPSIE_A1_AS`, `CPSIE_A1_ASM`, `CPS_A1_AS` | `CPSID_T1_AS`, `CPSID_T2_AS`, `CPSID_T2_ASM`, `CPSIE_T1_AS`, `CPSIE_T2_AS`, `CPSIE_T2_ASM`, `CPS_T2_AS` |
| `CRC32C_a32` | `CRC32CB_A1`, `CRC32CH_A1`, `CRC32CW_A1` | `CRC32CB_T1`, `CRC32CH_T1`, `CRC32CW_T1` |
| `CRC32_a32` | `CRC32B_A1`, `CRC32H_A1`, `CRC32W_A1` | `CRC32B_T1`, `CRC32H_T1`, `CRC32W_T1` |
| `CSDB_a32` | `CSDB_A1` | `CSDB_T1` |
| `DBG` | `DBG_A1` | `DBG_T1` |
| `DCPS1_a32` | — | `DCPS1_T1` |
| `DCPS2_a32` | — | `DCPS2_T1` |
| `DCPS3_a32` | — | `DCPS3_T1` |
| `DMB_a32` | `DMB_A1` | `DMB_T1` |
| `DSB_a32` | `DSB_A1` | `DSB_T1` |
| `EOR_i` | `EORS_i_A1`, `EOR_i_A1` | `EORS_i_T1`, `EOR_i_T1` |
| `EOR_r` | `EORS_r_A1`, `EORS_r_A1_RRX`, `EOR_r_A1`, `EOR_r_A1_RRX` | `EORS_r_T2`, `EORS_r_T2_RRX`, `EOR_r_T1`, `EOR_r_T2`, `EOR_r_T2_RRX` |
| `EOR_rr` | `EORS_rr_A1`, `EOR_rr_A1` | — |
| `ERET_a32` | `ERET_A1` | `ERET_T1` |
| `ESB_a32` | `ESB_A1` | `ESB_T1` |
| `FLDMX` | `FLDMDBX_A1`, `FLDMIAX_A1` | `FLDMDBX_T1`, `FLDMIAX_T1` |
| `FSTMX` | `FSTMDBX_A1`, `FSTMIAX_A1` | `FSTMDBX_T1`, `FSTMIAX_T1` |
| `HLT_a32` | `HLT_A1` | `HLT_T1` |
| `HVC_a32` | `HVC_A1` | `HVC_T1` |
| `ISB_a32` | `ISB_A1` | `ISB_T1` |
| `IT` | — | `IT_T1` |
| `LDA` | `LDA_A1` | `LDA_T1` |
| `LDAB` | `LDAB_A1` | `LDAB_T1` |
| `LDAEX` | `LDAEX_A1` | `LDAEX_T1` |
| `LDAEXB` | `LDAEXB_A1` | `LDAEXB_T1` |
| `LDAEXD` | `LDAEXD_A1` | `LDAEXD_T1` |
| `LDAEXH` | `LDAEXH_A1` | `LDAEXH_T1` |
| `LDAH` | `LDAH_A1` | `LDAH_T1` |
| `LDC_i` | `LDC_i_A1_off`, `LDC_i_A1_post`, `LDC_i_A1_pre`, `LDC_i_A1_unind` | `LDC_i_T1_off`, `LDC_i_T1_post`, `LDC_i_T1_pre`, `LDC_i_T1_unind` |
| `LDC_l` | `LDC_l_A1` | `LDC_l_T1` |
| `LDM` | `LDM_A1` | `LDM_T1`, `LDM_T2` |
| `LDMDA` | `LDMDA_A1` | — |
| `LDMDB` | `LDMDB_A1` | `LDMDB_T1` |
| `LDMIB` | `LDMIB_A1` | — |
| `LDM_e` | `LDM_e_A1_AS` | — |
| `LDM_u` | `LDM_u_A1_AS` | — |
| `LDRBT` | `LDRBT_A1`, `LDRBT_A2` | `LDRBT_T1` |
| `LDRB_i` | `LDRB_i_A1_off`, `LDRB_i_A1_post`, `LDRB_i_A1_pre` | `LDRB_i_T1`, `LDRB_i_T2`, `LDRB_i_T3_off`, `LDRB_i_T3_post`, `LDRB_i_T3_pre` |
| `LDRB_l` | `LDRB_l_A1` | `LDRB_l_T1` |
| `LDRB_r` | `LDRB_r_A1_off`, `LDRB_r_A1_post`, `LDRB_r_A1_pre` | `LDRB_r_T1`, `LDRB_r_T2` |
| `LDRD_i` | `LDRD_i_A1_off`, `LDRD_i_A1_post`, `LDRD_i_A1_pre` | `LDRD_i_T1_off`, `LDRD_i_T1_post`, `LDRD_i_T1_pre` |
| `LDRD_l` | `LDRD_l_A1` | `LDRD_l_T1` |
| `LDRD_r` | `LDRD_r_A1_off`, `LDRD_r_A1_post`, `LDRD_r_A1_pre` | — |
| `LDREX` | `LDREX_A1` | `LDREX_T1` |
| `LDREXB` | `LDREXB_A1` | `LDREXB_T1` |
| `LDREXD` | `LDREXD_A1` | `LDREXD_T1` |
| `LDREXH` | `LDREXH_A1` | `LDREXH_T1` |
| `LDRHT` | `LDRHT_A1`, `LDRHT_A2` | `LDRHT_T1` |
| `LDRH_i` | `LDRH_i_A1_off`, `LDRH_i_A1_post`, `LDRH_i_A1_pre` | `LDRH_i_T1`, `LDRH_i_T2`, `LDRH_i_T3_off`, `LDRH_i_T3_post`, `LDRH_i_T3_pre` |
| `LDRH_l` | `LDRH_l_A1` | `LDRH_l_T1` |
| `LDRH_r` | `LDRH_r_A1_off`, `LDRH_r_A1_post`, `LDRH_r_A1_pre` | `LDRH_r_T1`, `LDRH_r_T2` |
| `LDRSBT` | `LDRSBT_A1`, `LDRSBT_A2` | `LDRSBT_T1` |
| `LDRSB_i` | `LDRSB_i_A1_off`, `LDRSB_i_A1_post`, `LDRSB_i_A1_pre` | `LDRSB_i_T1`, `LDRSB_i_T2_off`, `LDRSB_i_T2_post`, `LDRSB_i_T2_pre` |
| `LDRSB_l` | `LDRSB_l_A1` | `LDRSB_l_T1` |
| `LDRSB_r` | `LDRSB_r_A1_off`, `LDRSB_r_A1_post`, `LDRSB_r_A1_pre` | `LDRSB_r_T1`, `LDRSB_r_T2` |
| `LDRSHT` | `LDRSHT_A1`, `LDRSHT_A2` | `LDRSHT_T1` |
| `LDRSH_i` | `LDRSH_i_A1_off`, `LDRSH_i_A1_post`, `LDRSH_i_A1_pre` | `LDRSH_i_T1`, `LDRSH_i_T2_off`, `LDRSH_i_T2_post`, `LDRSH_i_T2_pre` |
| `LDRSH_l` | `LDRSH_l_A1` | `LDRSH_l_T1` |
| `LDRSH_r` | `LDRSH_r_A1_off`, `LDRSH_r_A1_post`, `LDRSH_r_A1_pre` | `LDRSH_r_T1`, `LDRSH_r_T2` |
| `LDRT` | `LDRT_A1`, `LDRT_A2` | `LDRT_T1` |
| `LDR_i` | `LDR_i_A1_off`, `LDR_i_A1_post`, `LDR_i_A1_pre` | `LDR_i_T1`, `LDR_i_T2`, `LDR_i_T3`, `LDR_i_T4_off`, `LDR_i_T4_post`, `LDR_i_T4_pre` |
| `LDR_l` | `LDR_l_A1` | `LDR_l_T1`, `LDR_l_T2` |
| `LDR_r` | `LDR_r_A1_off`, `LDR_r_A1_post`, `LDR_r_A1_pre` | `LDR_r_T1`, `LDR_r_T2` |
| `MCR` | `MCR_A1` | `MCR_T1` |
| `MCRR` | `MCRR_A1` | `MCRR_T1` |
| `MLA` | `MLAS_A1`, `MLA_A1` | `MLA_T1` |
| `MLS` | `MLS_A1` | `MLS_T1` |
| `MOVT` | `MOVT_A1` | `MOVT_T1` |
| `MOV_i` | `MOVS_i_A1`, `MOV_i_A1`, `MOV_i_A2` | `MOVS_i_T2`, `MOV_i_T1`, `MOV_i_T2`, `MOV_i_T3` |
| `MOV_r` | `MOVS_r_A1`, `MOVS_r_A1_RRX`, `MOV_r_A1`, `MOV_r_A1_RRX` | `MOVS_r_T3`, `MOVS_r_T3_RRX`, `MOV_r_T1`, `MOV_r_T2`, `MOV_r_T3`, `MOV_r_T3_RRX` |
| `MOV_rr` | `MOVS_rr_A1`, `MOV_rr_A1` | `MOVS_rr_T2`, `MOV_rr_T1_ASR`, `MOV_rr_T1_LSL`, `MOV_rr_T1_LSR`, `MOV_rr_T1_ROR`, `MOV_rr_T2` |
| `MRC` | `MRC_A1` | `MRC_T1` |
| `MRRC` | `MRRC_A1` | `MRRC_T1` |
| `MRS_a32` | `MRS_A1_AS` | `MRS_T1_AS` |
| `MRS_br` | `MRS_br_A1_AS` | `MRS_br_T1_AS` |
| `MSR_br` | `MSR_br_A1_AS` | `MSR_br_T1_AS` |
| `MSR_i` | `MSR_i_A1_AS` | — |
| `MSR_r` | `MSR_r_A1_AS` | `MSR_r_T1_AS` |
| `MUL` | `MULS_A1`, `MUL_A1` | `MUL_T1`, `MUL_T2` |
| `MVN_i` | `MVNS_i_A1`, `MVN_i_A1` | `MVNS_i_T1`, `MVN_i_T1` |
| `MVN_r` | `MVNS_r_A1`, `MVNS_r_A1_RRX`, `MVN_r_A1`, `MVN_r_A1_RRX` | `MVNS_r_T2`, `MVNS_r_T2_RRX`, `MVN_r_T1`, `MVN_r_T2`, `MVN_r_T2_RRX` |
| `MVN_rr` | `MVNS_rr_A1`, `MVN_rr_A1` | — |
| `NOP_a32` | `NOP_A1` | `NOP_T1`, `NOP_T2` |
| `ORN_i` | — | `ORNS_i_T1`, `ORN_i_T1` |
| `ORN_r` | — | `ORNS_r_T1`, `ORNS_r_T1_RRX`, `ORN_r_T1`, `ORN_r_T1_RRX` |
| `ORR_i` | `ORRS_i_A1`, `ORR_i_A1` | `ORRS_i_T1`, `ORR_i_T1` |
| `ORR_r` | `ORRS_r_A1`, `ORRS_r_A1_RRX`, `ORR_r_A1`, `ORR_r_A1_RRX` | `ORRS_r_T2`, `ORRS_r_T2_RRX`, `ORR_r_T1`, `ORR_r_T2`, `ORR_r_T2_RRX` |
| `ORR_rr` | `ORRS_rr_A1`, `ORR_rr_A1` | — |
| `PKH` | `PKHBT_A1`, `PKHTB_A1` | `PKHBT_T1`, `PKHTB_T1` |
| `PLD_i` | `PLDW_i_A1`, `PLD_i_A1` | `PLDW_i_T1`, `PLDW_i_T2`, `PLD_i_T1`, `PLD_i_T2` |
| `PLD_l` | `PLD_l_A1` | `PLD_l_T1` |
| `PLD_r` | `PLDW_r_A1`, `PLDW_r_A1_RRX`, `PLD_r_A1`, `PLD_r_A1_RRX` | `PLDW_r_T1`, `PLD_r_T1` |
| `PLI_i` | `PLI_i_A1` | `PLI_i_T1`, `PLI_i_T2`, `PLI_i_T3` |
| `PLI_r` | `PLI_r_A1`, `PLI_r_A1_RRX` | `PLI_r_T1` |
| `POP` | — | `POP_T1` |
| `PSSBB` | `PSSBB_A1` | `PSSBB_T1` |
| `PUSH` | — | `PUSH_T1` |
| `QADD` | `QADD_A1` | `QADD_T1` |
| `QADD16` | `QADD16_A1` | `QADD16_T1` |
| `QADD8` | `QADD8_A1` | `QADD8_T1` |
| `QASX` | `QASX_A1` | `QASX_T1` |
| `QDADD` | `QDADD_A1` | `QDADD_T1` |
| `QDSUB` | `QDSUB_A1` | `QDSUB_T1` |
| `QSAX` | `QSAX_A1` | `QSAX_T1` |
| `QSUB` | `QSUB_A1` | `QSUB_T1` |
| `QSUB16` | `QSUB16_A1` | `QSUB16_T1` |
| `QSUB8` | `QSUB8_A1` | `QSUB8_T1` |
| `RBIT` | `RBIT_A1` | `RBIT_T1` |
| `REV16` | `REV16_A1` | `REV16_T1`, `REV16_T2` |
| `REVSH` | `REVSH_A1` | `REVSH_T1`, `REVSH_T2` |
| `REV_a32` | `REV_A1` | `REV_T1`, `REV_T2` |
| `RFE` | `RFEDA_A1_AS`, `RFEDB_A1_AS`, `RFEIA_A1_AS`, `RFEIB_A1_AS` | `RFE_T1_AS`, `RFE_T2_AS` |
| `RSB_i` | `RSBS_i_A1`, `RSB_i_A1` | `RSBS_i_T2`, `RSB_i_T1`, `RSB_i_T2` |
| `RSB_r` | `RSBS_r_A1`, `RSBS_r_A1_RRX`, `RSB_r_A1`, `RSB_r_A1_RRX` | `RSBS_r_T1`, `RSBS_r_T1_RRX`, `RSB_r_T1`, `RSB_r_T1_RRX` |
| `RSB_rr` | `RSBS_rr_A1`, `RSB_rr_A1` | — |
| `RSC_i` | `RSCS_i_A1`, `RSC_i_A1` | — |
| `RSC_r` | `RSCS_r_A1`, `RSCS_r_A1_RRX`, `RSC_r_A1`, `RSC_r_A1_RRX` | — |
| `RSC_rr` | `RSCS_rr_A1`, `RSC_rr_A1` | — |
| `SADD16` | `SADD16_A1` | `SADD16_T1` |
| `SADD8` | `SADD8_A1` | `SADD8_T1` |
| `SASX` | `SASX_A1` | `SASX_T1` |
| `SBC_i` | `SBCS_i_A1`, `SBC_i_A1` | `SBCS_i_T1`, `SBC_i_T1` |
| `SBC_r` | `SBCS_r_A1`, `SBCS_r_A1_RRX`, `SBC_r_A1`, `SBC_r_A1_RRX` | `SBCS_r_T2`, `SBCS_r_T2_RRX`, `SBC_r_T1`, `SBC_r_T2`, `SBC_r_T2_RRX` |
| `SBC_rr` | `SBCS_rr_A1`, `SBC_rr_A1` | — |
| `SBFX` | `SBFX_A1` | `SBFX_T1` |
| `SB_a32` | `SB_A1` | `SB_T1` |
| `SDIV_a32` | `SDIV_A1` | `SDIV_T1` |
| `SEL` | `SEL_A1` | `SEL_T1` |
| `SETEND` | `SETEND_A1` | `SETEND_T1` |
| `SETPAN` | `SETPAN_A1` | `SETPAN_T1` |
| `SEVL_a32` | `SEVL_A1` | `SEVL_T1`, `SEVL_T2` |
| `SEV_a32` | `SEV_A1` | `SEV_T1`, `SEV_T2` |
| `SHA1C` | `SHA1C_A1` | `SHA1C_T1` |
| `SHA1H` | `SHA1H_A1` | `SHA1H_T1` |
| `SHA1M` | `SHA1M_A1` | `SHA1M_T1` |
| `SHA1P` | `SHA1P_A1` | `SHA1P_T1` |
| `SHA1SU0` | `SHA1SU0_A1` | `SHA1SU0_T1` |
| `SHA1SU1` | `SHA1SU1_A1` | `SHA1SU1_T1` |
| `SHA256H` | `SHA256H_A1` | `SHA256H_T1` |
| `SHA256H2` | `SHA256H2_A1` | `SHA256H2_T1` |
| `SHA256SU0` | `SHA256SU0_A1` | `SHA256SU0_T1` |
| `SHA256SU1` | `SHA256SU1_A1` | `SHA256SU1_T1` |
| `SHADD16` | `SHADD16_A1` | `SHADD16_T1` |
| `SHADD8` | `SHADD8_A1` | `SHADD8_T1` |
| `SHASX` | `SHASX_A1` | `SHASX_T1` |
| `SHSAX` | `SHSAX_A1` | `SHSAX_T1` |
| `SHSUB16` | `SHSUB16_A1` | `SHSUB16_T1` |
| `SHSUB8` | `SHSUB8_A1` | `SHSUB8_T1` |
| `SMC_a32` | `SMC_A1_AS` | `SMC_T1_AS` |
| `SMLABB` | `SMLABB_A1`, `SMLABT_A1`, `SMLATB_A1`, `SMLATT_A1` | `SMLABB_T1`, `SMLABT_T1`, `SMLATB_T1`, `SMLATT_T1` |
| `SMLAD` | `SMLADX_A1`, `SMLAD_A1` | `SMLADX_T1`, `SMLAD_T1` |
| `SMLAL` | `SMLALS_A1`, `SMLAL_A1` | `SMLAL_T1` |
| `SMLALBB` | `SMLALBB_A1`, `SMLALBT_A1`, `SMLALTB_A1`, `SMLALTT_A1` | `SMLALBB_T1`, `SMLALBT_T1`, `SMLALTB_T1`, `SMLALTT_T1` |
| `SMLALD` | `SMLALDX_A1`, `SMLALD_A1` | `SMLALDX_T1`, `SMLALD_T1` |
| `SMLAWB` | `SMLAWB_A1`, `SMLAWT_A1` | `SMLAWB_T1`, `SMLAWT_T1` |
| `SMLSD` | `SMLSDX_A1`, `SMLSD_A1` | `SMLSDX_T1`, `SMLSD_T1` |
| `SMLSLD` | `SMLSLDX_A1`, `SMLSLD_A1` | `SMLSLDX_T1`, `SMLSLD_T1` |
| `SMMLA` | `SMMLAR_A1`, `SMMLA_A1` | `SMMLAR_T1`, `SMMLA_T1` |
| `SMMLS` | `SMMLSR_A1`, `SMMLS_A1` | `SMMLSR_T1`, `SMMLS_T1` |
| `SMMUL` | `SMMULR_A1`, `SMMUL_A1` | `SMMULR_T1`, `SMMUL_T1` |
| `SMUAD` | `SMUADX_A1`, `SMUAD_A1` | `SMUADX_T1`, `SMUAD_T1` |
| `SMULBB` | `SMULBB_A1`, `SMULBT_A1`, `SMULTB_A1`, `SMULTT_A1` | `SMULBB_T1`, `SMULBT_T1`, `SMULTB_T1`, `SMULTT_T1` |
| `SMULL` | `SMULLS_A1`, `SMULL_A1` | `SMULL_T1` |
| `SMULWB` | `SMULWB_A1`, `SMULWT_A1` | `SMULWB_T1`, `SMULWT_T1` |
| `SMUSD` | `SMUSDX_A1`, `SMUSD_A1` | `SMUSDX_T1`, `SMUSD_T1` |
| `SRS` | `SRSDA_A1_AS`, `SRSDB_A1_AS`, `SRSIA_A1_AS`, `SRSIB_A1_AS` | `SRS_T1_AS`, `SRS_T2_AS` |
| `SSAT` | `SSAT_A1_ASR`, `SSAT_A1_LSL` | `SSAT_T1_ASR`, `SSAT_T1_LSL` |
| `SSAT16` | `SSAT16_A1` | `SSAT16_T1` |
| `SSAX` | `SSAX_A1` | `SSAX_T1` |
| `SSBB` | `SSBB_A1` | `SSBB_T1` |
| `SSUB16` | `SSUB16_A1` | `SSUB16_T1` |
| `SSUB8` | `SSUB8_A1` | `SSUB8_T1` |
| `STC` | `STC_A1_off`, `STC_A1_post`, `STC_A1_pre`, `STC_A1_unind` | `STC_T1_off`, `STC_T1_post`, `STC_T1_pre`, `STC_T1_unind` |
| `STL` | `STL_A1` | `STL_T1` |
| `STLB` | `STLB_A1` | `STLB_T1` |
| `STLEX` | `STLEX_A1` | `STLEX_T1` |
| `STLEXB` | `STLEXB_A1` | `STLEXB_T1` |
| `STLEXD` | `STLEXD_A1` | `STLEXD_T1` |
| `STLEXH` | `STLEXH_A1` | `STLEXH_T1` |
| `STLH` | `STLH_A1` | `STLH_T1` |
| `STM` | `STM_A1` | `STM_T1`, `STM_T2` |
| `STMDA` | `STMDA_A1` | — |
| `STMDB` | `STMDB_A1` | `STMDB_T1` |
| `STMIB` | `STMIB_A1` | — |
| `STM_u` | `STM_u_A1_AS` | — |
| `STRBT` | `STRBT_A1`, `STRBT_A2` | `STRBT_T1` |
| `STRB_i` | `STRB_i_A1_off`, `STRB_i_A1_post`, `STRB_i_A1_pre` | `STRB_i_T1`, `STRB_i_T2`, `STRB_i_T3_offn`, `STRB_i_T3_post`, `STRB_i_T3_pre` |
| `STRB_r` | `STRB_r_A1_off`, `STRB_r_A1_post`, `STRB_r_A1_pre` | `STRB_r_T1`, `STRB_r_T2` |
| `STRD_i` | `STRD_i_A1_off`, `STRD_i_A1_post`, `STRD_i_A1_pre` | `STRD_i_T1_off`, `STRD_i_T1_post`, `STRD_i_T1_pre` |
| `STRD_r` | `STRD_r_A1_off`, `STRD_r_A1_post`, `STRD_r_A1_pre` | — |
| `STREX` | `STREX_A1` | `STREX_T1` |
| `STREXB` | `STREXB_A1` | `STREXB_T1` |
| `STREXD` | `STREXD_A1` | `STREXD_T1` |
| `STREXH` | `STREXH_A1` | `STREXH_T1` |
| `STRHT` | `STRHT_A1`, `STRHT_A2` | `STRHT_T1` |
| `STRH_i` | `STRH_i_A1_off`, `STRH_i_A1_post`, `STRH_i_A1_pre` | `STRH_i_T1`, `STRH_i_T2`, `STRH_i_T3_offn`, `STRH_i_T3_post`, `STRH_i_T3_pre` |
| `STRH_r` | `STRH_r_A1_off`, `STRH_r_A1_post`, `STRH_r_A1_pre` | `STRH_r_T1`, `STRH_r_T2` |
| `STRT` | `STRT_A1`, `STRT_A2` | `STRT_T1` |
| `STR_i` | `STR_i_A1_off`, `STR_i_A1_post`, `STR_i_A1_pre` | `STR_i_T1`, `STR_i_T2`, `STR_i_T3`, `STR_i_T4_off`, `STR_i_T4_post`, `STR_i_T4_pre` |
| `STR_r` | `STR_r_A1_off`, `STR_r_A1_post`, `STR_r_A1_pre` | `STR_r_T1`, `STR_r_T2` |
| `SUB_SP_i` | `SUBS_SP_i_A1`, `SUB_SP_i_A1` | `SUBS_SP_i_T2`, `SUB_SP_i_T1`, `SUB_SP_i_T2`, `SUB_SP_i_T3` |
| `SUB_SP_r` | `SUBS_SP_r_A1`, `SUBS_SP_r_A1_RRX`, `SUB_SP_r_A1`, `SUB_SP_r_A1_RRX` | `SUBS_SP_r_T1`, `SUBS_SP_r_T1_RRX`, `SUB_SP_r_T1`, `SUB_SP_r_T1_RRX` |
| `SUB_i` | `SUBS_i_A1`, `SUB_i_A1` | `SUBS_PC_T5_AS`, `SUBS_i_T3`, `SUB_i_T1`, `SUB_i_T2`, `SUB_i_T3`, `SUB_i_T4` |
| `SUB_r` | `SUBS_r_A1`, `SUBS_r_A1_RRX`, `SUB_r_A1`, `SUB_r_A1_RRX` | `SUBS_r_T2`, `SUBS_r_T2_RRX`, `SUB_r_T1`, `SUB_r_T2`, `SUB_r_T2_RRX` |
| `SUB_rr` | `SUBS_rr_A1`, `SUB_rr_A1` | — |
| `SVC_a32` | `SVC_A1` | `SVC_T1` |
| `SXTAB` | `SXTAB_A1` | `SXTAB_T1` |
| `SXTAB16` | `SXTAB16_A1` | `SXTAB16_T1` |
| `SXTAH` | `SXTAH_A1` | `SXTAH_T1` |
| `SXTB` | `SXTB_A1` | `SXTB_T1`, `SXTB_T2` |
| `SXTB16` | `SXTB16_A1` | `SXTB16_T1` |
| `SXTH` | `SXTH_A1` | `SXTH_T1`, `SXTH_T2` |
| `TBB` | — | `TBB_T1`, `TBH_T1` |
| `TEQ_i` | `TEQ_i_A1` | `TEQ_i_T1` |
| `TEQ_r` | `TEQ_r_A1`, `TEQ_r_A1_RRX` | `TEQ_r_T1`, `TEQ_r_T1_RRX` |
| `TEQ_rr` | `TEQ_rr_A1` | — |
| `TSB_a32` | `TSB_A1` | `TSB_T1` |
| `TST_i` | `TST_i_A1` | `TST_i_T1` |
| `TST_r` | `TST_r_A1`, `TST_r_A1_RRX` | `TST_r_T1`, `TST_r_T2`, `TST_r_T2_RRX` |
| `TST_rr` | `TST_rr_A1` | — |
| `UADD16` | `UADD16_A1` | `UADD16_T1` |
| `UADD8` | `UADD8_A1` | `UADD8_T1` |
| `UASX` | `UASX_A1` | `UASX_T1` |
| `UBFX` | `UBFX_A1` | `UBFX_T1` |
| `UDF` | `UDF_A1` | `UDF_T1`, `UDF_T2` |
| `UDIV_a32` | `UDIV_A1` | `UDIV_T1` |
| `UHADD16` | `UHADD16_A1` | `UHADD16_T1` |
| `UHADD8` | `UHADD8_A1` | `UHADD8_T1` |
| `UHASX` | `UHASX_A1` | `UHASX_T1` |
| `UHSAX` | `UHSAX_A1` | `UHSAX_T1` |
| `UHSUB16` | `UHSUB16_A1` | `UHSUB16_T1` |
| `UHSUB8` | `UHSUB8_A1` | `UHSUB8_T1` |
| `UMAAL` | `UMAAL_A1` | `UMAAL_T1` |
| `UMLAL` | `UMLALS_A1`, `UMLAL_A1` | `UMLAL_T1` |
| `UMULL` | `UMULLS_A1`, `UMULL_A1` | `UMULL_T1` |
| `UQADD16` | `UQADD16_A1` | `UQADD16_T1` |
| `UQADD8` | `UQADD8_A1` | `UQADD8_T1` |
| `UQASX` | `UQASX_A1` | `UQASX_T1` |
| `UQSAX` | `UQSAX_A1` | `UQSAX_T1` |
| `UQSUB16` | `UQSUB16_A1` | `UQSUB16_T1` |
| `UQSUB8` | `UQSUB8_A1` | `UQSUB8_T1` |
| `USAD8` | `USAD8_A1` | `USAD8_T1` |
| `USADA8` | `USADA8_A1` | `USADA8_T1` |
| `USAT` | `USAT_A1_ASR`, `USAT_A1_LSL` | `USAT_T1_ASR`, `USAT_T1_LSL` |
| `USAT16` | `USAT16_A1` | `USAT16_T1` |
| `USAX` | `USAX_A1` | `USAX_T1` |
| `USUB16` | `USUB16_A1` | `USUB16_T1` |
| `USUB8` | `USUB8_A1` | `USUB8_T1` |
| `UXTAB` | `UXTAB_A1` | `UXTAB_T1` |
| `UXTAB16` | `UXTAB16_A1` | `UXTAB16_T1` |
| `UXTAH` | `UXTAH_A1` | `UXTAH_T1` |
| `UXTB` | `UXTB_A1` | `UXTB_T1`, `UXTB_T2` |
| `UXTB16` | `UXTB16_A1` | `UXTB16_T1` |
| `UXTH` | `UXTH_A1` | `UXTH_T1`, `UXTH_T2` |
| `VABA` | `VABA_A1_D`, `VABA_A1_Q` | `VABA_T1_D`, `VABA_T1_Q` |
| `VABAL` | `VABAL_A1` | `VABAL_T1` |
| `VABDL_i` | `VABDL_i_A1` | `VABDL_i_T1` |
| `VABD_f` | `VABD_f_A1_D`, `VABD_f_A1_Q` | `VABD_f_T1_D`, `VABD_f_T1_Q` |
| `VABD_i` | `VABD_i_A1_D`, `VABD_i_A1_Q` | `VABD_i_T1_D`, `VABD_i_T1_Q` |
| `VABS` | `VABS_A1_D`, `VABS_A1_Q`, `VABS_A2_D`, `VABS_A2_H`, `VABS_A2_S` | `VABS_T1_D`, `VABS_T1_Q`, `VABS_T2_D`, `VABS_T2_H`, `VABS_T2_S` |
| `VACGE` | `VACGE_A1_D`, `VACGE_A1_Q` | `VACGE_T1_D`, `VACGE_T1_Q` |
| `VACGT` | `VACGT_A1_D`, `VACGT_A1_Q` | `VACGT_T1_D`, `VACGT_T1_Q` |
| `VADDHN` | `VADDHN_A1` | `VADDHN_T1` |
| `VADDL` | `VADDL_A1` | `VADDL_T1` |
| `VADDW` | `VADDW_A1` | `VADDW_T1` |
| `VADD_f` | `VADD_f_A1_D`, `VADD_f_A1_Q`, `VADD_f_A2_D`, `VADD_f_A2_H`, `VADD_f_A2_S` | `VADD_f_T1_D`, `VADD_f_T1_Q`, `VADD_f_T2_D`, `VADD_f_T2_H`, `VADD_f_T2_S` |
| `VADD_i` | `VADD_i_A1_D`, `VADD_i_A1_Q` | `VADD_i_T1_D`, `VADD_i_T1_Q` |
| `VAND_r` | `VAND_r_A1_D`, `VAND_r_A1_Q` | `VAND_r_T1_D`, `VAND_r_T1_Q` |
| `VBIC_i` | `VBIC_i_A1_D`, `VBIC_i_A1_Q`, `VBIC_i_A2_D`, `VBIC_i_A2_Q` | `VBIC_i_T1_D`, `VBIC_i_T1_Q`, `VBIC_i_T2_D`, `VBIC_i_T2_Q` |
| `VBIC_r` | `VBIC_r_A1_D`, `VBIC_r_A1_Q` | `VBIC_r_T1_D`, `VBIC_r_T1_Q` |
| `VBIF` | `VBIF_A1_D`, `VBIF_A1_Q` | `VBIF_T1_D`, `VBIF_T1_Q` |
| `VBIT` | `VBIT_A1_D`, `VBIT_A1_Q` | `VBIT_T1_D`, `VBIT_T1_Q` |
| `VBSL` | `VBSL_A1_D`, `VBSL_A1_Q` | `VBSL_T1_D`, `VBSL_T1_Q` |
| `VCADD` | `VCADD_A1_D`, `VCADD_A1_Q` | `VCADD_T1_D`, `VCADD_T1_Q` |
| `VCEQ_i` | `VCEQ_i_A1_D`, `VCEQ_i_A1_Q` | `VCEQ_i_T1_D`, `VCEQ_i_T1_Q` |
| `VCEQ_r` | `VCEQ_r_A1_D`, `VCEQ_r_A1_Q`, `VCEQ_r_A2_D`, `VCEQ_r_A2_Q` | `VCEQ_r_T1_D`, `VCEQ_r_T1_Q`, `VCEQ_r_T2_D`, `VCEQ_r_T2_Q` |
| `VCGE_i` | `VCGE_i_A1_D`, `VCGE_i_A1_Q` | `VCGE_i_T1_D`, `VCGE_i_T1_Q` |
| `VCGE_r` | `VCGE_r_A1_D`, `VCGE_r_A1_Q`, `VCGE_r_A2_D`, `VCGE_r_A2_Q` | `VCGE_r_T1_D`, `VCGE_r_T1_Q`, `VCGE_r_T2_D`, `VCGE_r_T2_Q` |
| `VCGT_i` | `VCGT_i_A1_D`, `VCGT_i_A1_Q` | `VCGT_i_T1_D`, `VCGT_i_T1_Q` |
| `VCGT_r` | `VCGT_r_A1_D`, `VCGT_r_A1_Q`, `VCGT_r_A2_D`, `VCGT_r_A2_Q` | `VCGT_r_T1_D`, `VCGT_r_T1_Q`, `VCGT_r_T2_D`, `VCGT_r_T2_Q` |
| `VCLE_i` | `VCLE_i_A1_D`, `VCLE_i_A1_Q` | `VCLE_i_T1_D`, `VCLE_i_T1_Q` |
| `VCLS` | `VCLS_A1_D`, `VCLS_A1_Q` | `VCLS_T1_D`, `VCLS_T1_Q` |
| `VCLT_i` | `VCLT_i_A1_D`, `VCLT_i_A1_Q` | `VCLT_i_T1_D`, `VCLT_i_T1_Q` |
| `VCLZ` | `VCLZ_A1_D`, `VCLZ_A1_Q` | `VCLZ_T1_D`, `VCLZ_T1_Q` |
| `VCMLA` | `VCMLA_A1_D`, `VCMLA_A1_Q` | `VCMLA_T1_D`, `VCMLA_T1_Q` |
| `VCMLA_s` | `VCMLA_s_A1_DH`, `VCMLA_s_A1_DS`, `VCMLA_s_A1_QH`, `VCMLA_s_A1_QS` | `VCMLA_s_T1_DH`, `VCMLA_s_T1_DS`, `VCMLA_s_T1_QH`, `VCMLA_s_T1_QS` |
| `VCMP` | `VCMP_A1_D`, `VCMP_A1_H`, `VCMP_A1_S`, `VCMP_A2_D`, `VCMP_A2_H`, `VCMP_A2_S` | `VCMP_T1_D`, `VCMP_T1_H`, `VCMP_T1_S`, `VCMP_T2_D`, `VCMP_T2_H`, `VCMP_T2_S` |
| `VCMPE` | `VCMPE_A1_D`, `VCMPE_A1_H`, `VCMPE_A1_S`, `VCMPE_A2_D`, `VCMPE_A2_H`, `VCMPE_A2_S` | `VCMPE_T1_D`, `VCMPE_T1_H`, `VCMPE_T1_S`, `VCMPE_T2_D`, `VCMPE_T2_H`, `VCMPE_T2_S` |
| `VCNT` | `VCNT_A1_D`, `VCNT_A1_Q` | `VCNT_T1_D`, `VCNT_T1_Q` |
| `VCVTA_asimd` | `VCVTA_asimd_A1_D`, `VCVTA_asimd_A1_Q` | `VCVTA_asimd_T1_D`, `VCVTA_asimd_T1_Q` |
| `VCVTA_vfp` | `VCVTA_vfp_A1_D`, `VCVTA_vfp_A1_H`, `VCVTA_vfp_A1_S` | `VCVTA_vfp_T1_D`, `VCVTA_vfp_T1_H`, `VCVTA_vfp_T1_S` |
| `VCVTB` | `VCVTB_A1_DH`, `VCVTB_A1_HD`, `VCVTB_A1_HS`, `VCVTB_A1_SH` | `VCVTB_T1_DH`, `VCVTB_T1_HD`, `VCVTB_T1_HS`, `VCVTB_T1_SH` |
| `VCVTB_bfs` | `VCVTB_A1_bfs` | `VCVTB_T1_bfs` |
| `VCVTM_asimd` | `VCVTM_asimd_A1_D`, `VCVTM_asimd_A1_Q` | `VCVTM_asimd_T1_D`, `VCVTM_asimd_T1_Q` |
| `VCVTM_vfp` | `VCVTM_vfp_A1_D`, `VCVTM_vfp_A1_H`, `VCVTM_vfp_A1_S` | `VCVTM_vfp_T1_D`, `VCVTM_vfp_T1_H`, `VCVTM_vfp_T1_S` |
| `VCVTN_asimd` | `VCVTN_asimd_A1_D`, `VCVTN_asimd_A1_Q` | `VCVTN_asimd_T1_D`, `VCVTN_asimd_T1_Q` |
| `VCVTN_vfp` | `VCVTN_vfp_A1_D`, `VCVTN_vfp_A1_H`, `VCVTN_vfp_A1_S` | `VCVTN_vfp_T1_D`, `VCVTN_vfp_T1_H`, `VCVTN_vfp_T1_S` |
| `VCVTP_asimd` | `VCVTP_asimd_A1_D`, `VCVTP_asimd_A1_Q` | `VCVTP_asimd_T1_D`, `VCVTP_asimd_T1_Q` |
| `VCVTP_vfp` | `VCVTP_vfp_A1_D`, `VCVTP_vfp_A1_H`, `VCVTP_vfp_A1_S` | `VCVTP_vfp_T1_D`, `VCVTP_vfp_T1_H`, `VCVTP_vfp_T1_S` |
| `VCVTR_iv` | `VCVTR_siv_A1_D`, `VCVTR_siv_A1_H`, `VCVTR_siv_A1_S`, `VCVTR_uiv_A1_D`, `VCVTR_uiv_A1_H`, `VCVTR_uiv_A1_S` | `VCVTR_siv_T1_D`, `VCVTR_siv_T1_H`, `VCVTR_siv_T1_S`, `VCVTR_uiv_T1_D`, `VCVTR_uiv_T1_H`, `VCVTR_uiv_T1_S` |
| `VCVTT` | `VCVTT_A1_DH`, `VCVTT_A1_HD`, `VCVTT_A1_HS`, `VCVTT_A1_SH` | `VCVTT_T1_DH`, `VCVTT_T1_HD`, `VCVTT_T1_HS`, `VCVTT_T1_SH` |
| `VCVTT_bfs` | `VCVTT_A1_bfs` | `VCVTT_T1_bfs` |
| `VCVT_bfs` | `VCVT_bfs_A1` | `VCVT_bfs_T1` |
| `VCVT_ds` | `VCVT_ds_A1`, `VCVT_sd_A1` | `VCVT_ds_T1`, `VCVT_sd_T1` |
| `VCVT_hs` | `VCVT_hs_A1`, `VCVT_sh_A1` | `VCVT_hs_T1`, `VCVT_sh_T1` |
| `VCVT_is` | `VCVT_is_A1_D`, `VCVT_is_A1_Q` | `VCVT_is_T1_D`, `VCVT_is_T1_Q` |
| `VCVT_iv` | `VCVT_siv_A1_D`, `VCVT_siv_A1_H`, `VCVT_siv_A1_S`, `VCVT_uiv_A1_D`, `VCVT_uiv_A1_H`, `VCVT_uiv_A1_S` | `VCVT_siv_T1_D`, `VCVT_siv_T1_H`, `VCVT_siv_T1_S`, `VCVT_uiv_T1_D`, `VCVT_uiv_T1_H`, `VCVT_uiv_T1_S` |
| `VCVT_vi` | `VCVT_vi_A1_D`, `VCVT_vi_A1_H`, `VCVT_vi_A1_S` | `VCVT_vi_T1_D`, `VCVT_vi_T1_H`, `VCVT_vi_T1_S` |
| `VCVT_xs` | `VCVT_xs_A1_D`, `VCVT_xs_A1_Q` | `VCVT_xs_T1_D`, `VCVT_xs_T1_Q` |
| `VCVT_xv` | `VCVT_toxv_A1_D`, `VCVT_toxv_A1_H`, `VCVT_toxv_A1_S`, `VCVT_xv_A1_D`, `VCVT_xv_A1_H`, `VCVT_xv_A1_S` | `VCVT_toxv_T1_D`, `VCVT_toxv_T1_H`, `VCVT_toxv_T1_S`, `VCVT_xv_T1_D`, `VCVT_xv_T1_H`, `VCVT_xv_T1_S` |
| `VDIV` | `VDIV_A1_D`, `VDIV_A1_H`, `VDIV_A1_S` | `VDIV_T1_D`, `VDIV_T1_H`, `VDIV_T1_S` |
| `VDOT` | `VDOT_A1_D`, `VDOT_A1_Q` | `VDOT_T1_D`, `VDOT_T1_Q` |
| `VDOT_s` | `VDOT_s_A1_D`, `VDOT_s_A1_Q` | `VDOT_s_T1_D`, `VDOT_s_T1_Q` |
| `VDUP_r` | `VDUP_r_A1_D`, `VDUP_r_A1_Q` | `VDUP_r_T1_D`, `VDUP_r_T1_Q` |
| `VDUP_s` | `VDUP_s_A1_D`, `VDUP_s_A1_Q` | `VDUP_s_T1_D`, `VDUP_s_T1_Q` |
| `VEOR` | `VEOR_A1_D`, `VEOR_A1_Q` | `VEOR_T1_D`, `VEOR_T1_Q` |
| `VEXT` | `VEXT_A1_D`, `VEXT_A1_Q` | `VEXT_T1_D`, `VEXT_T1_Q` |
| `VFMA` | `VFMA_A1_D`, `VFMA_A1_Q`, `VFMA_A2_D`, `VFMA_A2_H`, `VFMA_A2_S` | `VFMA_T1_D`, `VFMA_T1_Q`, `VFMA_T2_D`, `VFMA_T2_H`, `VFMA_T2_S` |
| `VFMAL` | `VFMAL_A1_D`, `VFMAL_A1_Q` | `VFMAL_T1_D`, `VFMAL_T1_Q` |
| `VFMAL_s` | `VFMAL_s_A1_D`, `VFMAL_s_A1_Q` | `VFMAL_s_T1_D`, `VFMAL_s_T1_Q` |
| `VFMA_bf` | `VFMA_bf_A1_Q` | `VFMA_bf_T1_Q` |
| `VFMA_bfs` | `VFMA_bfs_A1_Q` | `VFMA_bfs_T1_Q` |
| `VFMS` | `VFMS_A1_D`, `VFMS_A1_Q`, `VFMS_A2_D`, `VFMS_A2_H`, `VFMS_A2_S` | `VFMS_T1_D`, `VFMS_T1_Q`, `VFMS_T2_D`, `VFMS_T2_H`, `VFMS_T2_S` |
| `VFMSL` | `VFMSL_A1_D`, `VFMSL_A1_Q` | `VFMSL_T1_D`, `VFMSL_T1_Q` |
| `VFMSL_s` | `VFMSL_s_A1_D`, `VFMSL_s_A1_Q` | `VFMSL_s_T1_D`, `VFMSL_s_T1_Q` |
| `VFNMA` | `VFNMA_A1_D`, `VFNMA_A1_H`, `VFNMA_A1_S` | `VFNMA_T1_D`, `VFNMA_T1_H`, `VFNMA_T1_S` |
| `VFNMS` | `VFNMS_A1_D`, `VFNMS_A1_H`, `VFNMS_A1_S` | `VFNMS_T1_D`, `VFNMS_T1_H`, `VFNMS_T1_S` |
| `VHADD` | `VHADD_A1_D`, `VHADD_A1_Q` | `VHADD_T1_D`, `VHADD_T1_Q` |
| `VHSUB` | `VHSUB_A1_D`, `VHSUB_A1_Q` | `VHSUB_T1_D`, `VHSUB_T1_Q` |
| `VINS` | `VINS_A1` | `VINS_T1` |
| `VJCVT` | `VJCVT_A1` | `VJCVT_T1` |
| `VLD1_1` | `VLD1_1_A1_nowb`, `VLD1_1_A1_posti`, `VLD1_1_A1_postr`, `VLD1_1_A2_nowb`, `VLD1_1_A2_posti`, `VLD1_1_A2_postr`, `VLD1_1_A3_nowb`, `VLD1_1_A3_posti`, `VLD1_1_A3_postr` | `VLD1_1_T1_nowb`, `VLD1_1_T1_posti`, `VLD1_1_T1_postr`, `VLD1_1_T2_nowb`, `VLD1_1_T2_posti`, `VLD1_1_T2_postr`, `VLD1_1_T3_nowb`, `VLD1_1_T3_posti`, `VLD1_1_T3_postr` |
| `VLD1_a` | `VLD1_a_A1_nowb`, `VLD1_a_A1_posti`, `VLD1_a_A1_postr` | `VLD1_a_T1_nowb`, `VLD1_a_T1_posti`, `VLD1_a_T1_postr` |
| `VLD1_m` | `VLD1_m_A1_nowb`, `VLD1_m_A1_posti`, `VLD1_m_A1_postr`, `VLD1_m_A2_nowb`, `VLD1_m_A2_posti`, `VLD1_m_A2_postr`, `VLD1_m_A3_nowb`, `VLD1_m_A3_posti`, `VLD1_m_A3_postr`, `VLD1_m_A4_nowb`, `VLD1_m_A4_posti`, `VLD1_m_A4_postr` | `VLD1_m_T1_nowb`, `VLD1_m_T1_posti`, `VLD1_m_T1_postr`, `VLD1_m_T2_nowb`, `VLD1_m_T2_posti`, `VLD1_m_T2_postr`, `VLD1_m_T3_nowb`, `VLD1_m_T3_posti`, `VLD1_m_T3_postr`, `VLD1_m_T4_nowb`, `VLD1_m_T4_posti`, `VLD1_m_T4_postr` |
| `VLD2_1` | `VLD2_1_A1_nowb`, `VLD2_1_A1_posti`, `VLD2_1_A1_postr`, `VLD2_1_A2_nowb`, `VLD2_1_A2_posti`, `VLD2_1_A2_postr`, `VLD2_1_A3_nowb`, `VLD2_1_A3_posti`, `VLD2_1_A3_postr` | `VLD2_1_T1_nowb`, `VLD2_1_T1_posti`, `VLD2_1_T1_postr`, `VLD2_1_T2_nowb`, `VLD2_1_T2_posti`, `VLD2_1_T2_postr`, `VLD2_1_T3_nowb`, `VLD2_1_T3_posti`, `VLD2_1_T3_postr` |
| `VLD2_a` | `VLD2_a_A1_nowb`, `VLD2_a_A1_posti`, `VLD2_a_A1_postr` | `VLD2_a_T1_nowb`, `VLD2_a_T1_posti`, `VLD2_a_T1_postr` |
| `VLD2_m` | `VLD2_m_A1_nowb`, `VLD2_m_A1_posti`, `VLD2_m_A1_postr`, `VLD2_m_A2_nowb`, `VLD2_m_A2_posti`, `VLD2_m_A2_postr` | `VLD2_m_T1_nowb`, `VLD2_m_T1_posti`, `VLD2_m_T1_postr`, `VLD2_m_T2_nowb`, `VLD2_m_T2_posti`, `VLD2_m_T2_postr` |
| `VLD3_1` | `VLD3_1_A1_nowb`, `VLD3_1_A1_posti`, `VLD3_1_A1_postr`, `VLD3_1_A2_nowb`, `VLD3_1_A2_posti`, `VLD3_1_A2_postr`, `VLD3_1_A3_nowb`, `VLD3_1_A3_posti`, `VLD3_1_A3_postr` | `VLD3_1_T1_nowb`, `VLD3_1_T1_posti`, `VLD3_1_T1_postr`, `VLD3_1_T2_nowb`, `VLD3_1_T2_posti`, `VLD3_1_T2_postr`, `VLD3_1_T3_nowb`, `VLD3_1_T3_posti`, `VLD3_1_T3_postr` |
| `VLD3_a` | `VLD3_a_A1_nowb`, `VLD3_a_A1_posti`, `VLD3_a_A1_postr` | `VLD3_a_T1_nowb`, `VLD3_a_T1_posti`, `VLD3_a_T1_postr` |
| `VLD3_m` | `VLD3_m_A1_nowb`, `VLD3_m_A1_posti`, `VLD3_m_A1_postr` | `VLD3_m_T1_nowb`, `VLD3_m_T1_posti`, `VLD3_m_T1_postr` |
| `VLD4_1` | `VLD4_1_A1_nowb`, `VLD4_1_A1_posti`, `VLD4_1_A1_postr`, `VLD4_1_A2_nowb`, `VLD4_1_A2_posti`, `VLD4_1_A2_postr`, `VLD4_1_A3_nowb`, `VLD4_1_A3_posti`, `VLD4_1_A3_postr` | `VLD4_1_T1_nowb`, `VLD4_1_T1_posti`, `VLD4_1_T1_postr`, `VLD4_1_T2_nowb`, `VLD4_1_T2_posti`, `VLD4_1_T2_postr`, `VLD4_1_T3_nowb`, `VLD4_1_T3_posti`, `VLD4_1_T3_postr` |
| `VLD4_a` | `VLD4_a_A1_nowb`, `VLD4_a_A1_posti`, `VLD4_a_A1_postr` | `VLD4_a_T1_nowb`, `VLD4_a_T1_posti`, `VLD4_a_T1_postr` |
| `VLD4_m` | `VLD4_m_A1_nowb`, `VLD4_m_A1_posti`, `VLD4_m_A1_postr` | `VLD4_m_T1_nowb`, `VLD4_m_T1_posti`, `VLD4_m_T1_postr` |
| `VLDM` | `VLDMDB_A1`, `VLDMDB_A2`, `VLDM_A1`, `VLDM_A2` | `VLDMDB_T1`, `VLDMDB_T2`, `VLDM_T1`, `VLDM_T2` |
| `VLDR_i` | `VLDR_A1_D`, `VLDR_A1_H`, `VLDR_A1_S` | `VLDR_T1_D`, `VLDR_T1_H`, `VLDR_T1_S` |
| `VLDR_l` | `VLDR_l_A1_D`, `VLDR_l_A1_H`, `VLDR_l_A1_S` | `VLDR_l_T1_D`, `VLDR_l_T1_H`, `VLDR_l_T1_S` |
| `VMAXNM` | `VMAXNM_A1_D`, `VMAXNM_A1_Q`, `VMAXNM_A2_D`, `VMAXNM_A2_H`, `VMAXNM_A2_S` | `VMAXNM_T1_D`, `VMAXNM_T1_Q`, `VMAXNM_T2_D`, `VMAXNM_T2_H`, `VMAXNM_T2_S` |
| `VMAX_f` | `VMAX_f_A1_D`, `VMAX_f_A1_Q` | `VMAX_f_T1_D`, `VMAX_f_T1_Q` |
| `VMAX_i` | `VMAX_i_A1_D`, `VMAX_i_A1_Q` | `VMAX_i_T1_D`, `VMAX_i_T1_Q` |
| `VMINNM` | `VMINNM_A1_D`, `VMINNM_A1_Q`, `VMINNM_A2_D`, `VMINNM_A2_H`, `VMINNM_A2_S` | `VMINNM_T1_D`, `VMINNM_T1_Q`, `VMINNM_T2_D`, `VMINNM_T2_H`, `VMINNM_T2_S` |
| `VMIN_f` | `VMIN_f_A1_D`, `VMIN_f_A1_Q` | `VMIN_f_T1_D`, `VMIN_f_T1_Q` |
| `VMIN_i` | `VMIN_i_A1_D`, `VMIN_i_A1_Q` | `VMIN_i_T1_D`, `VMIN_i_T1_Q` |
| `VMLAL_i` | `VMLAL_i_A1` | `VMLAL_i_T1` |
| `VMLAL_s` | `VMLAL_s_A1` | `VMLAL_s_T1` |
| `VMLA_f` | `VMLA_f_A1_D`, `VMLA_f_A1_Q`, `VMLA_f_A2_D`, `VMLA_f_A2_H`, `VMLA_f_A2_S` | `VMLA_f_T1_D`, `VMLA_f_T1_Q`, `VMLA_f_T2_D`, `VMLA_f_T2_H`, `VMLA_f_T2_S` |
| `VMLA_i` | `VMLA_i_A1_D`, `VMLA_i_A1_Q` | `VMLA_i_T1_D`, `VMLA_i_T1_Q` |
| `VMLA_s` | `VMLA_s_A1_D`, `VMLA_s_A1_Q` | `VMLA_s_T1_D`, `VMLA_s_T1_Q` |
| `VMLSL_i` | `VMLSL_i_A1` | `VMLSL_i_T1` |
| `VMLSL_s` | `VMLSL_s_A1` | `VMLSL_s_T1` |
| `VMLS_f` | `VMLS_f_A1_D`, `VMLS_f_A1_Q`, `VMLS_f_A2_D`, `VMLS_f_A2_H`, `VMLS_f_A2_S` | `VMLS_f_T1_D`, `VMLS_f_T1_Q`, `VMLS_f_T2_D`, `VMLS_f_T2_H`, `VMLS_f_T2_S` |
| `VMLS_i` | `VMLS_i_A1_D`, `VMLS_i_A1_Q` | `VMLS_i_T1_D`, `VMLS_i_T1_Q` |
| `VMLS_s` | `VMLS_s_A1_D`, `VMLS_s_A1_Q` | `VMLS_s_T1_D`, `VMLS_s_T1_Q` |
| `VMMLA` | `VMMLA_A1_Q` | `VMMLA_T1_Q` |
| `VMOVL` | `VMOVL_A1` | `VMOVL_T1` |
| `VMOVN` | `VMOVN_A1` | `VMOVN_T1` |
| `VMOVX` | `VMOVX_A1` | `VMOVX_T1` |
| `VMOV_d` | `VMOV_d_A1`, `VMOV_tod_A1` | `VMOV_d_T1`, `VMOV_tod_T1` |
| `VMOV_h` | `VMOV_h_A1`, `VMOV_toh_A1` | `VMOV_h_T1`, `VMOV_toh_T1` |
| `VMOV_i` | `VMOV_i_A1_D`, `VMOV_i_A1_Q`, `VMOV_i_A2_D`, `VMOV_i_A2_H`, `VMOV_i_A2_S`, `VMOV_i_A3_D`, `VMOV_i_A3_Q`, `VMOV_i_A4_D`, `VMOV_i_A4_Q`, `VMOV_i_A5_D`, `VMOV_i_A5_Q` | `VMOV_i_T1_D`, `VMOV_i_T1_Q`, `VMOV_i_T2_D`, `VMOV_i_T2_H`, `VMOV_i_T2_S`, `VMOV_i_T3_D`, `VMOV_i_T3_Q`, `VMOV_i_T4_D`, `VMOV_i_T4_Q`, `VMOV_i_T5_D`, `VMOV_i_T5_Q` |
| `VMOV_r` | `VMOV_r_A2_D`, `VMOV_r_A2_S` | `VMOV_r_T2_D`, `VMOV_r_T2_S` |
| `VMOV_rs` | `VMOV_rs_A1` | `VMOV_rs_T1` |
| `VMOV_s` | `VMOV_s_A1`, `VMOV_tos_A1` | `VMOV_s_T1`, `VMOV_tos_T1` |
| `VMOV_sr` | `VMOV_sr_A1` | `VMOV_sr_T1` |
| `VMOV_ss` | `VMOV_ss_A1`, `VMOV_toss_A1` | `VMOV_ss_T1`, `VMOV_toss_T1` |
| `VMRS` | `VMRS_A1_AS` | `VMRS_T1_AS` |
| `VMSR` | `VMSR_A1_AS` | `VMSR_T1_AS` |
| `VMULL_i` | `VMULL_i_A1` | `VMULL_i_T1` |
| `VMULL_s` | `VMULL_s_A1` | `VMULL_s_T1` |
| `VMUL_f` | `VMUL_f_A1_D`, `VMUL_f_A1_Q`, `VMUL_f_A2_D`, `VMUL_f_A2_H`, `VMUL_f_A2_S` | `VMUL_f_T1_D`, `VMUL_f_T1_Q`, `VMUL_f_T2_D`, `VMUL_f_T2_H`, `VMUL_f_T2_S` |
| `VMUL_i` | `VMUL_i_A1_D`, `VMUL_i_A1_Q` | `VMUL_i_T1_D`, `VMUL_i_T1_Q` |
| `VMUL_s` | `VMUL_s_A1_D`, `VMUL_s_A1_Q` | `VMUL_s_T1_D`, `VMUL_s_T1_Q` |
| `VMVN_i` | `VMVN_i_A1_D`, `VMVN_i_A1_Q`, `VMVN_i_A2_D`, `VMVN_i_A2_Q`, `VMVN_i_A3_D`, `VMVN_i_A3_Q` | `VMVN_i_T1_D`, `VMVN_i_T1_Q`, `VMVN_i_T2_D`, `VMVN_i_T2_Q`, `VMVN_i_T3_D`, `VMVN_i_T3_Q` |
| `VMVN_r` | `VMVN_r_A1_D`, `VMVN_r_A1_Q` | `VMVN_r_T1_D`, `VMVN_r_T1_Q` |
| `VNEG` | `VNEG_A1_D`, `VNEG_A1_Q`, `VNEG_A2_D`, `VNEG_A2_H`, `VNEG_A2_S` | `VNEG_T1_D`, `VNEG_T1_Q`, `VNEG_T2_D`, `VNEG_T2_H`, `VNEG_T2_S` |
| `VNMLA` | `VNMLA_A1_D`, `VNMLA_A1_H`, `VNMLA_A1_S` | `VNMLA_T1_D`, `VNMLA_T1_H`, `VNMLA_T1_S` |
| `VNMLS` | `VNMLS_A1_D`, `VNMLS_A1_H`, `VNMLS_A1_S` | `VNMLS_T1_D`, `VNMLS_T1_H`, `VNMLS_T1_S` |
| `VNMUL` | `VNMUL_A1_D`, `VNMUL_A1_H`, `VNMUL_A1_S` | `VNMUL_T1_D`, `VNMUL_T1_H`, `VNMUL_T1_S` |
| `VORN_r` | `VORN_r_A1_D`, `VORN_r_A1_Q` | `VORN_r_T1_D`, `VORN_r_T1_Q` |
| `VORR_i` | `VORR_i_A1_D`, `VORR_i_A1_Q`, `VORR_i_A2_D`, `VORR_i_A2_Q` | `VORR_i_T1_D`, `VORR_i_T1_Q`, `VORR_i_T2_D`, `VORR_i_T2_Q` |
| `VORR_r` | `VORR_r_A1_D`, `VORR_r_A1_Q` | `VORR_r_T1_D`, `VORR_r_T1_Q` |
| `VPADAL` | `VPADAL_A1_D`, `VPADAL_A1_Q` | `VPADAL_T1_D`, `VPADAL_T1_Q` |
| `VPADDL` | `VPADDL_A1_D`, `VPADDL_A1_Q` | `VPADDL_T1_D`, `VPADDL_T1_Q` |
| `VPADD_f` | `VPADD_f_A1` | `VPADD_f_T1` |
| `VPADD_i` | `VPADD_i_A1` | `VPADD_i_T1` |
| `VPMAX_f` | `VPMAX_f_A1` | `VPMAX_f_T1` |
| `VPMAX_i` | `VPMAX_i_A1` | `VPMAX_i_T1` |
| `VPMIN_f` | `VPMIN_f_A1` | `VPMIN_f_T1` |
| `VPMIN_i` | `VPMIN_i_A1` | `VPMIN_i_T1` |
| `VQABS` | `VQABS_A1_D`, `VQABS_A1_Q` | `VQABS_T1_D`, `VQABS_T1_Q` |
| `VQADD` | `VQADD_A1_D`, `VQADD_A1_Q` | `VQADD_T1_D`, `VQADD_T1_Q` |
| `VQDMLAL` | `VQDMLAL_A1`, `VQDMLAL_A2` | `VQDMLAL_T1`, `VQDMLAL_T2` |
| `VQDMLSL` | `VQDMLSL_A1`, `VQDMLSL_A2` | `VQDMLSL_T1`, `VQDMLSL_T2` |
| `VQDMULH` | `VQDMULH_A1_D`, `VQDMULH_A1_Q`, `VQDMULH_A2_D`, `VQDMULH_A2_Q` | `VQDMULH_T1_D`, `VQDMULH_T1_Q`, `VQDMULH_T2_D`, `VQDMULH_T2_Q` |
| `VQDMULL` | `VQDMULL_A1`, `VQDMULL_A2` | `VQDMULL_T1`, `VQDMULL_T2` |
| `VQMOVN` | `VQMOVN_A1`, `VQMOVUN_A1` | `VQMOVN_T1`, `VQMOVUN_T1` |
| `VQNEG` | `VQNEG_A1_D`, `VQNEG_A1_Q` | `VQNEG_T1_D`, `VQNEG_T1_Q` |
| `VQRDMLAH` | `VQRDMLAH_A1_D`, `VQRDMLAH_A1_Q`, `VQRDMLAH_A2_D`, `VQRDMLAH_A2_Q` | `VQRDMLAH_T1_D`, `VQRDMLAH_T1_Q`, `VQRDMLAH_T2_D`, `VQRDMLAH_T2_Q` |
| `VQRDMLSH` | `VQRDMLSH_A1_D`, `VQRDMLSH_A1_Q`, `VQRDMLSH_A2_D`, `VQRDMLSH_A2_Q` | `VQRDMLSH_T1_D`, `VQRDMLSH_T1_Q`, `VQRDMLSH_T2_D`, `VQRDMLSH_T2_Q` |
| `VQRDMULH` | `VQRDMULH_A1_D`, `VQRDMULH_A1_Q`, `VQRDMULH_A2_D`, `VQRDMULH_A2_Q` | `VQRDMULH_T1_D`, `VQRDMULH_T1_Q`, `VQRDMULH_T2_D`, `VQRDMULH_T2_Q` |
| `VQRSHL` | `VQRSHL_A1_D`, `VQRSHL_A1_Q` | `VQRSHL_T1_D`, `VQRSHL_T1_Q` |
| `VQRSHRN` | `VQRSHRN_A1`, `VQRSHRUN_A1` | `VQRSHRN_T1`, `VQRSHRUN_T1` |
| `VQSHL_i` | `VQSHLU_i_A1_D`, `VQSHLU_i_A1_Q`, `VQSHL_i_A1_D`, `VQSHL_i_A1_Q` | `VQSHLU_i_T1_D`, `VQSHLU_i_T1_Q`, `VQSHL_i_T1_D`, `VQSHL_i_T1_Q` |
| `VQSHL_r` | `VQSHL_r_A1_D`, `VQSHL_r_A1_Q` | `VQSHL_r_T1_D`, `VQSHL_r_T1_Q` |
| `VQSHRN` | `VQSHRN_A1`, `VQSHRUN_A1` | `VQSHRN_T1`, `VQSHRUN_T1` |
| `VQSUB` | `VQSUB_A1_D`, `VQSUB_A1_Q` | `VQSUB_T1_D`, `VQSUB_T1_Q` |
| `VRADDHN` | `VRADDHN_A1` | `VRADDHN_T1` |
| `VRECPE` | `VRECPE_A1_D`, `VRECPE_A1_Q` | `VRECPE_T1_D`, `VRECPE_T1_Q` |
| `VRECPS` | `VRECPS_A1_D`, `VRECPS_A1_Q` | `VRECPS_T1_D`, `VRECPS_T1_Q` |
| `VREV16` | `VREV16_A1_D`, `VREV16_A1_Q` | `VREV16_T1_D`, `VREV16_T1_Q` |
| `VREV32` | `VREV32_A1_D`, `VREV32_A1_Q` | `VREV32_T1_D`, `VREV32_T1_Q` |
| `VREV64` | `VREV64_A1_D`, `VREV64_A1_Q` | `VREV64_T1_D`, `VREV64_T1_Q` |
| `VRHADD` | `VRHADD_A1_D`, `VRHADD_A1_Q` | `VRHADD_T1_D`, `VRHADD_T1_Q` |
| `VRINTA_asimd` | `VRINTA_asimd_A1_D`, `VRINTA_asimd_A1_Q` | `VRINTA_asimd_T1_D`, `VRINTA_asimd_T1_Q` |
| `VRINTA_vfp` | `VRINTA_vfp_A1_D`, `VRINTA_vfp_A1_H`, `VRINTA_vfp_A1_S` | `VRINTA_vfp_T1_D`, `VRINTA_vfp_T1_H`, `VRINTA_vfp_T1_S` |
| `VRINTM_asimd` | `VRINTM_asimd_A1_D`, `VRINTM_asimd_A1_Q` | `VRINTM_asimd_T1_D`, `VRINTM_asimd_T1_Q` |
| `VRINTM_vfp` | `VRINTM_vfp_A1_D`, `VRINTM_vfp_A1_H`, `VRINTM_vfp_A1_S` | `VRINTM_vfp_T1_D`, `VRINTM_vfp_T1_H`, `VRINTM_vfp_T1_S` |
| `VRINTN_asimd` | `VRINTN_asimd_A1_D`, `VRINTN_asimd_A1_Q` | `VRINTN_asimd_T1_D`, `VRINTN_asimd_T1_Q` |
| `VRINTN_vfp` | `VRINTN_vfp_A1_D`, `VRINTN_vfp_A1_H`, `VRINTN_vfp_A1_S` | `VRINTN_vfp_T1_D`, `VRINTN_vfp_T1_H`, `VRINTN_vfp_T1_S` |
| `VRINTP_asimd` | `VRINTP_asimd_A1_D`, `VRINTP_asimd_A1_Q` | `VRINTP_asimd_T1_D`, `VRINTP_asimd_T1_Q` |
| `VRINTP_vfp` | `VRINTP_vfp_A1_D`, `VRINTP_vfp_A1_H`, `VRINTP_vfp_A1_S` | `VRINTP_vfp_T1_D`, `VRINTP_vfp_T1_H`, `VRINTP_vfp_T1_S` |
| `VRINTR_vfp` | `VRINTR_vfp_A1_D`, `VRINTR_vfp_A1_H`, `VRINTR_vfp_A1_S` | `VRINTR_vfp_T1_D`, `VRINTR_vfp_T1_H`, `VRINTR_vfp_T1_S` |
| `VRINTX_asimd` | `VRINTX_asimd_A1_D`, `VRINTX_asimd_A1_Q` | `VRINTX_asimd_T1_D`, `VRINTX_asimd_T1_Q` |
| `VRINTX_vfp` | `VRINTX_vfp_A1_D`, `VRINTX_vfp_A1_H`, `VRINTX_vfp_A1_S` | `VRINTX_vfp_T1_D`, `VRINTX_vfp_T1_H`, `VRINTX_vfp_T1_S` |
| `VRINTZ_asimd` | `VRINTZ_asimd_A1_D`, `VRINTZ_asimd_A1_Q` | `VRINTZ_asimd_T1_D`, `VRINTZ_asimd_T1_Q` |
| `VRINTZ_vfp` | `VRINTZ_vfp_A1_D`, `VRINTZ_vfp_A1_H`, `VRINTZ_vfp_A1_S` | `VRINTZ_vfp_T1_D`, `VRINTZ_vfp_T1_H`, `VRINTZ_vfp_T1_S` |
| `VRSHL` | `VRSHL_A1_D`, `VRSHL_A1_Q` | `VRSHL_T1_D`, `VRSHL_T1_Q` |
| `VRSHR` | `VRSHR_A1_D`, `VRSHR_A1_Q` | `VRSHR_T1_D`, `VRSHR_T1_Q` |
| `VRSHRN` | `VRSHRN_A1` | `VRSHRN_T1` |
| `VRSQRTE` | `VRSQRTE_A1_D`, `VRSQRTE_A1_Q` | `VRSQRTE_T1_D`, `VRSQRTE_T1_Q` |
| `VRSQRTS` | `VRSQRTS_A1_D`, `VRSQRTS_A1_Q` | `VRSQRTS_T1_D`, `VRSQRTS_T1_Q` |
| `VRSRA` | `VRSRA_A1_D`, `VRSRA_A1_Q` | `VRSRA_T1_D`, `VRSRA_T1_Q` |
| `VRSUBHN` | `VRSUBHN_A1` | `VRSUBHN_T1` |
| `VSDOT` | `VSDOT_A1_D`, `VSDOT_A1_Q` | `VSDOT_T1_D`, `VSDOT_T1_Q` |
| `VSDOT_s` | `VSDOT_s_A1_D`, `VSDOT_s_A1_Q` | `VSDOT_s_T1_D`, `VSDOT_s_T1_Q` |
| `VSEL` | `VSELEQ_A1_D`, `VSELEQ_A1_H`, `VSELEQ_A1_S`, `VSELGE_A1_D`, `VSELGE_A1_H`, `VSELGE_A1_S`, `VSELGT_A1_D`, `VSELGT_A1_H`, `VSELGT_A1_S`, `VSELVS_A1_D`, `VSELVS_A1_H`, `VSELVS_A1_S` | `VSELEQ_T1_D`, `VSELEQ_T1_H`, `VSELEQ_T1_S`, `VSELGE_T1_D`, `VSELGE_T1_H`, `VSELGE_T1_S`, `VSELGT_T1_D`, `VSELGT_T1_H`, `VSELGT_T1_S`, `VSELVS_T1_D`, `VSELVS_T1_H`, `VSELVS_T1_S` |
| `VSHLL` | `VSHLL_A1`, `VSHLL_A2` | `VSHLL_T1`, `VSHLL_T2` |
| `VSHL_i` | `VSHL_i_A1_D`, `VSHL_i_A1_Q` | `VSHL_i_T1_D`, `VSHL_i_T1_Q` |
| `VSHL_r` | `VSHL_r_A1_D`, `VSHL_r_A1_Q` | `VSHL_r_T1_D`, `VSHL_r_T1_Q` |
| `VSHR` | `VSHR_A1_D`, `VSHR_A1_Q` | `VSHR_T1_D`, `VSHR_T1_Q` |
| `VSHRN` | `VSHRN_A1` | `VSHRN_T1` |
| `VSLI` | `VSLI_A1_D`, `VSLI_A1_Q` | `VSLI_T1_D`, `VSLI_T1_Q` |
| `VSMMLA` | `VSMMLA_A1_Q` | `VSMMLA_T1_Q` |
| `VSQRT` | `VSQRT_A1_D`, `VSQRT_A1_H`, `VSQRT_A1_S` | `VSQRT_T1_D`, `VSQRT_T1_H`, `VSQRT_T1_S` |
| `VSRA` | `VSRA_A1_D`, `VSRA_A1_Q` | `VSRA_T1_D`, `VSRA_T1_Q` |
| `VSRI` | `VSRI_A1_D`, `VSRI_A1_Q` | `VSRI_T1_D`, `VSRI_T1_Q` |
| `VST1_1` | `VST1_1_A1_nowb`, `VST1_1_A1_posti`, `VST1_1_A1_postr`, `VST1_1_A2_nowb`, `VST1_1_A2_posti`, `VST1_1_A2_postr`, `VST1_1_A3_nowb`, `VST1_1_A3_posti`, `VST1_1_A3_postr` | `VST1_1_T1_nowb`, `VST1_1_T1_posti`, `VST1_1_T1_postr`, `VST1_1_T2_nowb`, `VST1_1_T2_posti`, `VST1_1_T2_postr`, `VST1_1_T3_nowb`, `VST1_1_T3_posti`, `VST1_1_T3_postr` |
| `VST1_m` | `VST1_m_A1_nowb`, `VST1_m_A1_posti`, `VST1_m_A1_postr`, `VST1_m_A2_nowb`, `VST1_m_A2_posti`, `VST1_m_A2_postr`, `VST1_m_A3_nowb`, `VST1_m_A3_posti`, `VST1_m_A3_postr`, `VST1_m_A4_nowb`, `VST1_m_A4_posti`, `VST1_m_A4_postr` | `VST1_m_T1_nowb`, `VST1_m_T1_posti`, `VST1_m_T1_postr`, `VST1_m_T2_nowb`, `VST1_m_T2_posti`, `VST1_m_T2_postr`, `VST1_m_T3_nowb`, `VST1_m_T3_posti`, `VST1_m_T3_postr`, `VST1_m_T4_nowb`, `VST1_m_T4_posti`, `VST1_m_T4_postr` |
| `VST2_1` | `VST2_1_A1_nowb`, `VST2_1_A1_posti`, `VST2_1_A1_postr`, `VST2_1_A2_nowb`, `VST2_1_A2_posti`, `VST2_1_A2_postr`, `VST2_1_A3_nowb`, `VST2_1_A3_posti`, `VST2_1_A3_postr` | `VST2_1_T1_nowb`, `VST2_1_T1_posti`, `VST2_1_T1_postr`, `VST2_1_T2_nowb`, `VST2_1_T2_posti`, `VST2_1_T2_postr`, `VST2_1_T3_nowb`, `VST2_1_T3_posti`, `VST2_1_T3_postr` |
| `VST2_m` | `VST2_m_A1_nowb`, `VST2_m_A1_posti`, `VST2_m_A1_postr`, `VST2_m_A2_nowb`, `VST2_m_A2_posti`, `VST2_m_A2_postr` | `VST2_m_T1_nowb`, `VST2_m_T1_posti`, `VST2_m_T1_postr`, `VST2_m_T2_nowb`, `VST2_m_T2_posti`, `VST2_m_T2_postr` |
| `VST3_1` | `VST3_1_A1_nowb`, `VST3_1_A1_posti`, `VST3_1_A1_postr`, `VST3_1_A2_nowb`, `VST3_1_A2_posti`, `VST3_1_A2_postr`, `VST3_1_A3_nowb`, `VST3_1_A3_posti`, `VST3_1_A3_postr` | `VST3_1_T1_nowb`, `VST3_1_T1_posti`, `VST3_1_T1_postr`, `VST3_1_T2_nowb`, `VST3_1_T2_posti`, `VST3_1_T2_postr`, `VST3_1_T3_nowb`, `VST3_1_T3_posti`, `VST3_1_T3_postr` |
| `VST3_m` | `VST3_m_A1_nowb`, `VST3_m_A1_posti`, `VST3_m_A1_postr` | `VST3_m_T1_nowb`, `VST3_m_T1_posti`, `VST3_m_T1_postr` |
| `VST4_1` | `VST4_1_A1_nowb`, `VST4_1_A1_posti`, `VST4_1_A1_postr`, `VST4_1_A2_nowb`, `VST4_1_A2_posti`, `VST4_1_A2_postr`, `VST4_1_A3_nowb`, `VST4_1_A3_posti`, `VST4_1_A3_postr` | `VST4_1_T1_nowb`, `VST4_1_T1_posti`, `VST4_1_T1_postr`, `VST4_1_T2_nowb`, `VST4_1_T2_posti`, `VST4_1_T2_postr`, `VST4_1_T3_nowb`, `VST4_1_T3_posti`, `VST4_1_T3_postr` |
| `VST4_m` | `VST4_m_A1_nowb`, `VST4_m_A1_posti`, `VST4_m_A1_postr` | `VST4_m_T1_nowb`, `VST4_m_T1_posti`, `VST4_m_T1_postr` |
| `VSTM` | `VSTMDB_A1`, `VSTMDB_A2`, `VSTM_A1`, `VSTM_A2` | `VSTMDB_T1`, `VSTMDB_T2`, `VSTM_T1`, `VSTM_T2` |
| `VSTR` | `VSTR_A1_D`, `VSTR_A1_H`, `VSTR_A1_S` | `VSTR_T1_D`, `VSTR_T1_H`, `VSTR_T1_S` |
| `VSUBHN` | `VSUBHN_A1` | `VSUBHN_T1` |
| `VSUBL` | `VSUBL_A1` | `VSUBL_T1` |
| `VSUBW` | `VSUBW_A1` | `VSUBW_T1` |
| `VSUB_f` | `VSUB_f_A1_D`, `VSUB_f_A1_Q`, `VSUB_f_A2_D`, `VSUB_f_A2_H`, `VSUB_f_A2_S` | `VSUB_f_T1_D`, `VSUB_f_T1_Q`, `VSUB_f_T2_D`, `VSUB_f_T2_H`, `VSUB_f_T2_S` |
| `VSUB_i` | `VSUB_i_A1_D`, `VSUB_i_A1_Q` | `VSUB_i_T1_D`, `VSUB_i_T1_Q` |
| `VSUDOT_s` | `VSUDOT_s_A1_D`, `VSUDOT_s_A1_Q` | `VSUDOT_s_T1_D`, `VSUDOT_s_T1_Q` |
| `VSWP` | `VSWP_A1_D`, `VSWP_A1_Q` | `VSWP_T1_D`, `VSWP_T1_Q` |
| `VTBL` | `VTBL_A1`, `VTBX_A1` | `VTBL_T1`, `VTBX_T1` |
| `VTRN` | `VTRN_A1_D`, `VTRN_A1_Q` | `VTRN_T1_D`, `VTRN_T1_Q` |
| `VTST` | `VTST_A1_D`, `VTST_A1_Q` | `VTST_T1_D`, `VTST_T1_Q` |
| `VUDOT` | `VUDOT_A1_D`, `VUDOT_A1_Q` | `VUDOT_T1_D`, `VUDOT_T1_Q` |
| `VUDOT_s` | `VUDOT_s_A1_D`, `VUDOT_s_A1_Q` | `VUDOT_s_T1_D`, `VUDOT_s_T1_Q` |
| `VUMMLA` | `VUMMLA_A1_Q` | `VUMMLA_T1_Q` |
| `VUSDOT` | `VUSDOT_A1_D`, `VUSDOT_A1_Q` | `VUSDOT_T1_D`, `VUSDOT_T1_Q` |
| `VUSDOT_s` | `VUSDOT_s_A1_D`, `VUSDOT_s_A1_Q` | `VUSDOT_s_T1_D`, `VUSDOT_s_T1_Q` |
| `VUSMMLA` | `VUSMMLA_A1_Q` | `VUSMMLA_T1_Q` |
| `VUZP` | `VUZP_A1_D`, `VUZP_A1_Q` | `VUZP_T1_D`, `VUZP_T1_Q` |
| `VZIP` | `VZIP_A1_D`, `VZIP_A1_Q` | `VZIP_T1_D`, `VZIP_T1_Q` |
| `WFE_a32` | `WFE_A1` | `WFE_T1`, `WFE_T2` |
| `WFI_a32` | `WFI_A1` | `WFI_T1`, `WFI_T2` |
| `YIELD_a32` | `YIELD_A1` | `YIELD_T1`, `YIELD_T2` |

## Arm BSD 3-clause notice

```text
Copyright (c) 2010-2026 Arm Limited or its affiliates. All rights reserved.

Redistribution and use in source and binary forms, with or without modification,
are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this
   list of conditions and the following disclaimer.
2. Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.
3. Neither the name of the copyright holder nor the names of its contributors
   may be used to endorse or promote products derived from this software without
   specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR
ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON
ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```
