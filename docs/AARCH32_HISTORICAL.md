# Historical AArch32 source witnesses

The July 2005 [Arm Architecture Reference Manual DDI0100I](https://documentation-service.arm.com/static/5f8dacc8f86e16515cdb865a)
is pinned by SHA-256 `c441eb7f981f3beb5ad901716808cd54d86e9b41aa68b42a2ce9701831b0b7ea`.
Its instruction specifications cover Armv4 through initial Armv6, including
Thumb and the contemporary VFP instruction spellings.

| Specification chapter | Headings | Diagrams |
|-|-|-|
| A4.1 ARM | 147 | 148 |
| A7.1 Thumb | 73 | 73 |
| C4.1 VFP | 67 | 67 |
| Total | 287 | 288 |

`tools/extract_legacy_diagrams.py` extracts every diagram using PDF drawing
coordinates, fixed-bit cells and variable-field boundaries. All 287 headings
have a diagram; there are no unresolved geometries. Equivalent ARM
illustrations in Thumb descriptions are excluded. The paired pre-Thumb2 BL/BLX
encoding is represented as one four-byte instruction with its first-halfword
source mask retained.

`tools/audit_legacy_coverage.py --strict --write-fixtures` corroborates one
ordinary operand assignment per diagram with LLVM 21, checks fARM64's width
and canonical mnemonic, and verifies semantic encoding. All 288 witnesses pass.
The committed compact witnesses are `tests/fixtures/aarch32_legacy.rs`;
`tests/aarch32_legacy_inventory.rs` checks the source masks, exact formatting,
and reconstruction into fresh instructions whose source words are zero.
The local ignored report `refs/legacy_coverage_audit.json` retains source IDs,
pages, mask/value pairs, bytes, LLVM output, canonical names and outcomes.

The decoder emits modern aliases. CPY becomes MOV, SWI becomes SVC, Thumb NEG
becomes RSBS, and the manual's Thumb MOV (2) remains ADDS with immediate zero,
preserving its arithmetic flag behavior. Parallel ADDSUBX/SUBADDX spellings
become ASX/SAX. Load/store-multiple and exception-frame names include their
addressing-mode suffixes. The VFP mapping is explicit in the audit script:
FABS/FADD/FDIV/FSUB/FMUL map to VABS/VADD/VDIV/VSUB/VMUL; FCPY and register
bit transfers map to VMOV; comparisons, conversions and system transfers map
to VCMP/VCMPE, VCVT/VCVTR and VMRS/VMSR. FMAC maps to VMLA, FMSC to VNMLS,
FNMAC to VMLS and FNMSC to VNMLA. FLDMX/FSTMX preserve the legacy X context
format instead of becoming ordinary VLDM/VSTM.

These are representative diagram witnesses, not exhaustive field coverage.
The following scope remains separate:

- All combinations inside shifter/addressing-mode fields, register lists,
  immediate ranges, alias-selection fields and constrained-unpredictable cases.
- Runtime privilege, processor mode, SPSR availability, security state,
  coprocessor enable state and VFP vector LEN/STRIDE behavior.
- A processor-version selector: extension admission is a union of supported
  encodings and does not emulate the exact configuration of an Armv4 processor.

Focused architectural tests cover additional boundaries, including all 2,048
pre-Thumb2 BL/BLX high fields with five low-field boundaries and two alignments
in `tests/aarch32_legacy.rs`. ENTERX/LEAVEX are separately witnessed from
DDI0406C.b A9.3.1 because modern LLVM removed their spellings; they require
Application profile and `Feature::ThumbEe`. ThumbEE-specific and Jazelle
bytecode instruction sets are outside the A32/Thumb instruction-stream scope.

The manual and full extracted review cache stay in ignored `refs/`; no
redistribution permission for the proprietary PDF or its prose is inferred.
