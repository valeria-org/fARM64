# AArch32 profile and historical source inventory

The implemented A-profile denominator is pinned separately in
[AARCH32_COVERAGE.md](AARCH32_COVERAGE.md). Its 2,220 AARCHMRS variants do not
establish R-profile, M-profile or historical-version coverage. This document
pins the additional authoritative sources and identifies finite implementation
and validation work for those profiles. Counts below describe manual instruction
families; they are not additional opcode counts or implementation percentages.

## Pinned official editions

| Scope | Official Arm edition | Instruction-family sections | Local source status |
|-|-|-|-|
| Historical Armv4/Armv4T/Armv5/Armv5TE/Armv5TEJ/Armv6 | [DDI0100I, July 2005](https://documentation-service.arm.com/static/5f8dacc8f86e16515cdb865a) | 147 A32 (`A4.1`), 73 Thumb (`A7.1`), 67 VFP (`C4.1`) | Hash-verified PDF, 1,138 pages |
| Armv6-M | [DDI0419E, July 2018](https://documentation-service.arm.com/static/5f8ff05ef86e16515cdbf826) | 77 application (`A6.7`), 3 system (`B4.2`) | Hash-verified PDF, 374 pages |
| Armv7-M/Armv7E-M | [DDI0403E.b, December 2014](https://documentation-service.arm.com/static/5f8fef3af86e16515cdbf816) | 260 application (`A7.7`), 3 system (`B5.2`) | Hash-verified PDF, 916 pages |
| Armv7-A/Armv7-R | [DDI0406C.b, July 2012](https://documentation-service.arm.com/static/5f8dc043f86e16515cdbbc92) | 426 application (`A8.8`), 22 system (`B9.3`), one ThumbEE transition family (`A9.3`) | Hash-verified PDF, 2,734 pages |
| Armv8-M Baseline/Mainline and Armv8.1-M | [DDI0553B.s, April 2022](https://documentation-service.arm.com/static/62501530caabfd7b3c13e9d2) | 493 instruction families (`C2.4`) | Hash-verified PDF, 2,147 pages |
| Armv8-R AArch32 | [DDI0568A.b, March 2017](https://documentation-service.arm.com/static/5fad51cbca04df4095c1c905) | Two redefined barriers and one new preferred alias, DFB (`D2.1`, `D2.2`), plus the A-profile baseline | Hash-verified original Arm PDF obtained from a byte-preserving mirror, 354 pages |

Each counted heading matches its exact numbered section prefix followed by one
section number. General-notes headings are excluded. Families often combine
aliases, instruction widths, types or addressing modes. Application and system
chapters can overlap; their counts must not be summed into unique opcode totals.
The historical manual covers initial Armv6, not every later Armv6 extension.
These are explicit revision pins, not claims about the newest published editions.

The SHA-256 pins for the six downloaded PDFs are:

```text
DDI0100I   c441eb7f981f3beb5ad901716808cd54d86e9b41aa68b42a2ce9701831b0b7ea
DDI0419E   7a61a708b40748219991145090ad7dd8ee41474ff89f4e45219a32f5ea93632f
DDI0403Eb  2d4af213859ed4650066b28937e3fc7a62974e521d0ff6df965bb3766d171f2c
DDI0406Cb  6e9a92622187c84ef1ea0e1aedfa5ce897e10562fca64e95c9a721b09af01099
DDI0553Bs  8252cbe135e65d9dafe715e590223221e6e2c894250225786f6c3b5436440313
DDI0568Ab  320367c6ec4c13949fde2153862580d9915510a92410e23652b1fd103f26a0a0
```

The [R supplement mirror](https://kib.kiev.ua/x86docs/ARM/ARMARMv8/DDI0568A_b_armv8_r_supplement.pdf)
retains the original Arm authorship and edition. The official A.b and newer A.c
download endpoints return HTTP 404; A.c remains a separate source-verification
item rather than being silently substituted into this edition's coverage.

Reproduce downloads and the exact heading/page index with:

```text
python tools/inventory_aarch32_profiles.py --fetch
python tools/extract_mve_diagrams.py
python tools/extract_mve_diagrams.py --all
```

The PDF-index tools use PyMuPDF (`fitz`) as a development dependency. Neither the
library nor these manuals are runtime/build dependencies. The first tool writes
`refs/aarch32_profile_sources.json`; cached manuals are `refs/profile_*.pdf`.
The second writes geometric encoding-cell data, masks, field positions and page
provenance to `refs/mve_diagram_inventory.json`. Every extracted diagram starts
with status `geometry_extracted_constraints_unreviewed`; geometry does not prove
that a field combination is legal. Decode restrictions require architectural
review and independent witnesses.

The complete `--all` cache is `refs/m_profile_diagram_inventory.json`: 695
diagrams, comprising 91 narrow and 604 wide forms. Every one of the 493
instruction-family headings is represented, with no incomplete rectangular
geometry. Complete page-spanning decoder extraction classifies 217 MVE-only
diagrams, 22 shared MVE/FP, 12 Custom Dataproc Extension (CDE), and 444 other
profile instruction diagrams. Alias diagrams can share canonical allocations.
Aliases and type/profile specializations can share opcodes, so this is a diagram
denominator rather than a deduplicated opcode count. Each record retains a stable
section/variant/page ID, fixed mask/value, named field ranges and VPT/IT
compatibility declarations where the manual supplies them. All semantic and
architectural admission statuses in this geometric cache preserve the
extractor's unreviewed label; the guard reviews and semantic witness manifests
below supply the separate implementation/admission evidence.

The manuals have proprietary Arm notices. Their text, diagrams, pseudocode and
extracted review caches remain in gitignored `refs/`; the AARCHMRS BSD grant does
not extend to these manuals. No public, hash-pinned M-profile or historical
AARCHMRS encoding package was located in this audit. The complete R supplement
is byte-verified from the mirror above. Its Part D delta is covered by the
DFB/barrier and EL3-exclusion tests in `tests/aarch32_r_profile.rs`.

## Finite implementation and validation checklist

The following items are engineering validation criteria inferred from the pinned
manuals and the current A-profile implementation.

1. **Profile and feature admission.** Application, RealTime and Microcontroller
   profiles, M Baseline/Mainline and extension choices are exposed through
   Rust/C/C++. Decoding supports the union of legal architectural revisions;
   it does not validate a selected processor revision or runtime execution
   state. Register-file capabilities have explicit `FpDouble`/`FpD32` bits.
   Verify profile collisions before interpreting coprocessor/system fields.
2. **M-profile system registers and control.** Account for MRS/MSR selectors,
   APSR/IPSR/EPSR views, MSP/PSP, interrupt masks, CONTROL, stack-limit and
   secure/nonsecure register banks. Validate security transitions, SG,
   BXNS/BLXNS, TT/TTT/TTA/TTAT and CLRM with legal and reserved selectors.
3. **M-profile loops, future branches and PACBTI.** Cover DLS/WLS/LE, tail
   variants DLSTP/WLSTP/LETP, BF/BFX/BFL/BFLX/BFCSEL and the M-profile
   PAC/AUT/BTI families. Check branch ranges, implicit LR/state access, security
   and feature requirements. The [Arm PACBTI introduction](https://developer.arm.com/community/arm-community-blogs/b/architectures-and-processors-blog/posts/armv8-1-m-pointer-authentication-and-branch-target-identification-extension)
   distinguishes this profile's mechanism from A-profile pointer authentication.
4. **MVE/Helium.** Inventory each diagram variant under the 493-family manual
   index. Cover integer and floating-point arithmetic, widen/narrow/reduce,
   scalar/lane forms, gather/scatter and contiguous transfers, predicates and
   fault/beat behavior. VPT/VPST and tail predicates require their own state;
   they cannot reuse IT condition state. Test vector register bounds, element
   sizes, operand/list/lane edits, predication and implicit predicate/loop
   metadata. Shared V-prefixed mnemonics require profile-specific decoding.
   Account separately for the six CX1/CX1D/CX2/CX2D/CX3/CX3D integer diagrams and
   six VCX1/VCX2/VCX3 scalar/vector CDE diagrams, including custom-coprocessor
   selection and feature admission.
5. **R-profile deltas.** The pinned DDI0568 Part D accounts for
   its redefined instructions and excluded A-profile functionality. Include
   the preferred DFB alias of DSB #12, barrier metadata, single-precision-only
   and D16 configurations, and required EL2/absent EL3 restrictions. The
   [official indexed R supplement](https://documentation-service.arm.com/static/5fb68421ca04df4095c1cc35)
   defines R-specific floating-point configurations and memory-ordering changes.
6. **Historical encodings.** Cover pre-Thumb-2 BL/BLX halves and stream/truncation
   behavior, revision-specific interworking/PC rules, condition-1111 meanings,
   SWP/SWPB, legacy coprocessor forms, CPSR/SPSR and exception-return semantics.
   Separately classify ThumbEE/Jazelle and old VFP aliases; their presence in
   an older manual does not establish current support. Version-specific tests
   must retain the old R13/PC and constrained-unpredictable policies.
7. **Close each profile manifest.** Expand family indexes into explicit variant
   IDs, widths, fixed fields, optional conditions and preferred aliases. Give
   every variant a legal architectural witness, independent assembly evidence,
   typed decode, semantic encoding/edit tests and reserved-neighbor checks.
   Exhaust narrow Thumb spaces per profile and predication state. Complete
   metadata and C/C++ tests against the same manifests. No profile is complete
   merely because its family names or masks appear in an index.

## Current evidence boundary

The A-profile witness audit and the 130 LLVM-derived LR/SP boundary fixtures are
complete for their documented scope. The added FP feature tests distinguish all
20 old binary16 conversion variants, six halfword transfers, scalar half
arithmetic, 16 widening-multiply variants and four bfloat conversion variants.
The M-profile audit has independent witnesses and successful semantic encoding
for all 695 diagrams, including VLLDM/VLSTM T1/T2, with no unresolved variant.
It examined 6,011 trial encodings. This count includes canonical aliases and
certifies one legal parameter point per diagram. Broader MVE parameter fixtures
and reserved-neighbor tests remain
separate evidence. The CDE implementation covers all 12 diagrams and 18 mnemonic
forms with 480 independent LLVM fixtures across CP0-7, paired integer results,
S/D/Q registers, accumulator access, NZCV operands, IT/VPT rules and fresh
semantic construction.

The generated M-profile allocation guard contains 1,113 parsed checks. It follows
source redirects before choosing a specific allocation, gives CDE and MVE their
architectural allocation precedence, and applies canonical-operation legality to
aliases. ASL integer arithmetic uses signed values, including the legal
VPR-only VSCCLRM list. Tests check legal LR and SP aliases, forbidden SP operands,
profile-only exclusions, baseline system feature admission, and every one of
the 22 explicit source MVE extension requirements.

The remaining 110 source conditions are reviewed separately. Of these, 22 MVE
conditions and one conditional Mainline MSR restriction have tested feature
admission; 17 revision conditions follow from MVE's Armv8.1-M requirement. Five
CLRM/CSEL/CSINC/CSINV/CSNEG revision checks, 54 FP-bank checks and 11 execution
security-state checks depend on configuration that `DecoderOptions` does not
select. The decoder supports the union of legal encodings for those
configurations. It does not validate an instruction against a chosen revision,
D16/large FP register bank or current secure execution state. These reviewed
conditions contain no remaining unclassified static register/bit restriction.

Reproduce the inventory, guard review and witness manifests with:

```text
python tools/extract_mve_diagrams.py --all
python tools/generate_m_profile_guards.py
python tools/review_m_profile_guards.py
python tools/audit_m_profile_coverage.py --verify-encode --strict-encodings
python tools/generate_cde_fixtures.py
cargo test --test aarch32_cde --test aarch32_profile_guards
```

`refs/m_profile_coverage_manifest.json` retains every exact variant ID, selected
word, independent spelling, semantic encoding result and guard review category.
`--strict-encodings` fails for an unresolved witness or unreviewed static guard.
The more conservative `--strict` additionally fails for all configuration and
context conditions not compiled into the static guard, including those handled
by typed feature admission. This distinction is intentional and explicit; an
encoding witness does not certify every execution configuration. R/M and
historical completion remains tied to their exact manifests and stated scope.
