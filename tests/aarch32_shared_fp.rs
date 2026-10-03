use fARM64::arm32::{
    Decoder, DecoderOptions, Feature as F, FeatureSet, Instruction, Isa, Mnemonic as M,
    Operand as O, Profile, Register as R, SystemRegister as S,
};
use fARM64::OpAccess;

fn bytes(word: u32) -> [u8; 4] {
    [
        (word >> 16) as u8,
        (word >> 24) as u8,
        word as u8,
        (word >> 8) as u8,
    ]
}
fn decode(word: u32, features: FeatureSet) -> Instruction {
    Decoder::new(
        &bytes(word),
        0,
        DecoderOptions {
            profile: Profile::Microcontroller,
            features,
            ..DecoderOptions::THUMB
        },
    )
    .decode()
}
fn rebuild(i: &Instruction) -> Instruction {
    let mut built = Instruction::new(Isa::Thumb, i.mnemonic(), i.ip());
    built.set_profile(Profile::Microcontroller);
    built.set_vector_suffix(i.vector_suffix());
    for &op in i.operands() {
        assert!(built.push_op(op));
    }
    built
}
// LLVM 21 fixtures plus the two deprecated extra-state forms and FPCXT state
// transfers reconstructed from the pinned Arm diagrams (LLVM omits them).
const SHARED: &[u32] = &[
    0xecb00b03, 0xeca00b03, // FLDMIAX/FSTMIAX.
    0xecb00b04, 0xecb00a02, // VLDM D/S.
    0xed900b00, 0xed900a00, 0xed900900, // VLDR 64/32/16.
    0xed902f80, // VLDR FPSCR.
    0xee000a10, 0xec410b10, 0xec410a10, // Core/S/D VMOVs.
    0xee000b10, 0xeeb00a60, 0xee100b10, // .32 lane writes/reads; scalar F32.
    0xeef10a10, 0xeee10a10, // VMRS/VMSR FPSCR.
    0xeca00b04, 0xeca00a02, // VSTM D/S.
    0xed800b00, 0xed800a00, 0xed800900, 0xed802f80, // VSTR 64/32/16/FPSCR.
    0xed2d0b04, 0xecbd0a02, // VPUSH/VPOP aliases.
    0xeef20a10, 0xeee20a10, // FPSCR_nzcvqc.
    0xeefe0a10, 0xeeef0a10, // VMRS FPCXT_NS/VMSR FPCXT_S.
];
#[test]
fn every_shared_primary_family_accepts_either_capability_and_rebuilds() {
    let base = FeatureSet::ALL
        .without(F::Vfp)
        .without(F::Mve)
        .without(F::MveFloat)
        .without(F::FpDouble)
        .without(F::Fp16);
    for &word in SHARED {
        assert!(
            decode(word, base).is_invalid(),
            "{word:08x} without either implementation"
        );
        for features in [base.with(F::Vfp), base.with(F::Mve)] {
            let i = decode(word, features);
            assert!(!i.is_invalid(), "{word:08x} features={features:?}");
            let rebuilt = rebuild(&i);
            assert!(rebuilt.is_supported_by(features), "{word:08x}");
            let encoded = rebuilt
                .encode()
                .unwrap_or_else(|e| panic!("{word:08x} {e:?}"));
            let again = decode(encoded, features);
            assert_eq!(again.mnemonic(), i.mnemonic(), "{word:08x}");
            assert_eq!(again.operands(), i.operands(), "{word:08x}");
        }
    }
}
#[test]
fn double_precision_scalar_move_and_register_bank_are_separate_capabilities() {
    let base = FeatureSet::ALL
        .without(F::Vfp)
        .without(F::Mve)
        .without(F::MveFloat)
        .without(F::FpDouble);
    assert!(decode(0xeeb00b41, base.with(F::Vfp)).is_invalid());
    assert!(!decode(0xeeb00b41, base.with(F::Vfp).with(F::FpDouble)).is_invalid());
    assert!(!decode(0xeeb00b41, base.with(F::Mve)).is_invalid());
    // VMOV.F64 D16,D17 uses the upper D bank, regardless of capability alternative.
    for features in [base.with(F::Mve), base.with(F::Vfp).with(F::FpDouble)] {
        assert!(!decode(0xeef00b61, features).is_invalid());
        assert!(decode(0xeef00b61, features.without(F::FpD32)).is_invalid());
    }
}
#[test]
fn byte_halfword_lanes_predicates_and_arithmetic_remain_mve_specific() {
    let fp_only = FeatureSet::ALL.without(F::Mve).without(F::MveFloat);
    for word in [0xee400b10, 0xee000b30, 0xee500b10, 0xee100b30, 0xef220844] {
        assert!(decode(word, fp_only).is_invalid(), "{word:08x}");
    }
    assert!(decode(0xeefc0a10, fp_only).is_invalid()); // VMRS VPR.
    assert!(decode(0xeeed0a10, fp_only).is_invalid()); // VMSR P0.
}
#[test]
fn fp_context_state_transfers_validate_operands_security_and_implicit_state() {
    let features = FeatureSet::ALL.without(F::Vfp).without(F::MveFloat);
    for (word, sys) in [(0xeefe0a10, S::FpcxtNs), (0xeeff0a10, S::FpcxtS)] {
        let i = decode(word, features);
        assert_eq!(i.mnemonic(), M::Vmrs);
        assert_eq!(i.op(1), O::SystemRegister(sys));
        assert!(decode(word, features.without(F::Security)).is_invalid());
        assert!(i
            .info()
            .used_system_registers()
            .iter()
            .any(|r| r.register == S::Fpscr && r.access == OpAccess::ReadWrite));
        let mut bad = rebuild(&i);
        bad.set_op(0, O::Register(R::Sp));
        assert!(bad.encode().is_err());
        bad.set_op(0, O::Register(R::Pc));
        assert!(bad.encode().is_err());
    }
    let i = decode(0xeef1fa10, features); // VMRS APSR_nzcv,FPSCR is permitted.
    assert_eq!(i.op(0), O::SystemRegister(S::ApsrNzcv));
    assert_eq!(rebuild(&i).encode().unwrap(), 0xeef1fa10);
    assert!(decode(0xeef2fa10, features).is_invalid());
    assert!(decode(0xeee1fa10, features).is_invalid());
    for code in [0, 3, 4, 5, 6, 7, 8, 9, 10, 11] {
        assert!(decode(0xeef00a10 | code << 16, features).is_invalid());
        assert!(decode(0xeee00a10 | code << 16, features).is_invalid());
    }
    let data = bytes(0xeef00a10);
    assert!(!Decoder::new(&data, 0, DecoderOptions::THUMB)
        .decode()
        .is_invalid());
}
