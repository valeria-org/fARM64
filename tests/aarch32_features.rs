use fARM64::arm32::{Decoder, DecoderOptions, Feature as F, FeatureSet, Instruction, Isa};

fn decode(word: u32, isa: Isa, features: FeatureSet) -> Instruction {
    let bytes = if isa == Isa::Arm {
        word.to_le_bytes()
    } else {
        let a = ((word >> 16) as u16).to_le_bytes();
        let b = (word as u16).to_le_bytes();
        [a[0], a[1], b[0], b[1]]
    };
    let options = DecoderOptions {
        features,
        ..if isa == Isa::Arm {
            DecoderOptions::ARM
        } else {
            DecoderOptions::THUMB
        }
    };
    Decoder::new(&bytes, 0, options).decode()
}

// Independent LLVM21 witnesses matched to the pinned Arm AARCHMRS source IDs.
const OLD_HALF_CONVERSION: &[(Isa, u32, &str)] = &[
    (Isa::Arm, 0xeeb20a40, "VCVTB_A1_SH"),
    (Isa::Arm, 0xeeb20b40, "VCVTB_A1_DH"),
    (Isa::Arm, 0xeeb30a40, "VCVTB_A1_HS"),
    (Isa::Arm, 0xeeb30b40, "VCVTB_A1_HD"),
    (Isa::Arm, 0xeeb20ac0, "VCVTT_A1_SH"),
    (Isa::Arm, 0xeeb20bc0, "VCVTT_A1_DH"),
    (Isa::Arm, 0xeeb30ac0, "VCVTT_A1_HS"),
    (Isa::Arm, 0xeeb30bc0, "VCVTT_A1_HD"),
    (Isa::Arm, 0xf3b60700, "VCVT_sh_A1"),
    (Isa::Arm, 0xf3b60600, "VCVT_hs_A1"),
    (Isa::Thumb, 0xffb60700, "VCVT_sh_T1"),
    (Isa::Thumb, 0xffb60600, "VCVT_hs_T1"),
    (Isa::Thumb, 0xeeb20a40, "VCVTB_T1_SH"),
    (Isa::Thumb, 0xeeb20b40, "VCVTB_T1_DH"),
    (Isa::Thumb, 0xeeb30a40, "VCVTB_T1_HS"),
    (Isa::Thumb, 0xeeb30b40, "VCVTB_T1_HD"),
    (Isa::Thumb, 0xeeb20ac0, "VCVTT_T1_SH"),
    (Isa::Thumb, 0xeeb20bc0, "VCVTT_T1_DH"),
    (Isa::Thumb, 0xeeb30ac0, "VCVTT_T1_HS"),
    (Isa::Thumb, 0xeeb30bc0, "VCVTT_T1_HD"),
];

const FULL_HALF: &[(Isa, u32, &str)] = &[
    (Isa::Arm, 0xed810903, "VSTR_A1_H"),
    (Isa::Arm, 0xed9f0903, "VLDR_l_A1_H"),
    (Isa::Arm, 0xee300900, "VADD_f_A2_H"),
    (Isa::Thumb, 0xed810903, "VSTR_T1_H"),
    (Isa::Thumb, 0xed9f0903, "VLDR_l_T1_H"),
    (Isa::Thumb, 0xee300900, "VADD_f_T2_H"),
    (Isa::Arm, 0xed9f0903, "VLDR_l_A1_H"),
    (Isa::Thumb, 0xed9f0903, "VLDR_l_T1_H"),
];

const FHM: &[(Isa, u32, &str)] = &[
    (Isa::Arm, 0xfc200810, "VFMAL_A1_D"),
    (Isa::Arm, 0xfc200850, "VFMAL_A1_Q"),
    (Isa::Arm, 0xfca00810, "VFMSL_A1_D"),
    (Isa::Arm, 0xfca00850, "VFMSL_A1_Q"),
    (Isa::Arm, 0xfe000810, "VFMAL_s_A1_D"),
    (Isa::Arm, 0xfe000850, "VFMAL_s_A1_Q"),
    (Isa::Arm, 0xfe100810, "VFMSL_s_A1_D"),
    (Isa::Arm, 0xfe100850, "VFMSL_s_A1_Q"),
    (Isa::Thumb, 0xfc200810, "VFMAL_T1_D"),
    (Isa::Thumb, 0xfc200850, "VFMAL_T1_Q"),
    (Isa::Thumb, 0xfca00810, "VFMSL_T1_D"),
    (Isa::Thumb, 0xfca00850, "VFMSL_T1_Q"),
    (Isa::Thumb, 0xfe000810, "VFMAL_s_T1_D"),
    (Isa::Thumb, 0xfe000850, "VFMAL_s_T1_Q"),
    (Isa::Thumb, 0xfe100810, "VFMSL_s_T1_D"),
    (Isa::Thumb, 0xfe100850, "VFMSL_s_T1_Q"),
];

const BFLOAT_CONVERSION: &[(Isa, u32, &str)] = &[
    (Isa::Arm, 0xeeb30940, "VCVTB_A1_bfs"),
    (Isa::Arm, 0xeeb309c0, "VCVTT_A1_bfs"),
    (Isa::Thumb, 0xeeb30940, "VCVTB_T1_bfs"),
    (Isa::Thumb, 0xeeb309c0, "VCVTT_T1_bfs"),
];

#[test]
fn historical_half_conversions_do_not_require_half_arithmetic() {
    assert_eq!(OLD_HALF_CONVERSION.len(), 20);
    let conversion_only = FeatureSet::ALL.without(F::Fp16);
    for &(isa, word, source_id) in OLD_HALF_CONVERSION {
        let i = decode(word, isa, conversion_only);
        assert!(!i.is_invalid(), "{source_id}");
        assert!(
            i.required_features().contains(F::HalfConvert),
            "{source_id}"
        );
        assert!(!i.required_features().contains(F::Fp16), "{source_id}");
        assert!(
            decode(word, isa, conversion_only.without(F::HalfConvert)).is_invalid(),
            "{source_id}"
        );
    }
}

#[test]
fn half_integer_and_fixed_point_conversions_require_full_fp16() {
    // Arm ACLE's FP16 arithmetic conversions include S16/U16 and fixed point;
    // the older interchange extension only supplies FP16 <-> FP32 vectors.
    let mut witnesses = 0;
    for (arm, thumb) in [
        (0xf3b70600, 0xffb70600), // F16 <- S16.
        (0xf3b70680, 0xffb70680), // F16 <- U16.
        (0xf3b70700, 0xffb70700), // S16 <- F16.
        (0xf3b70780, 0xffb70780), // U16 <- F16.
        (0xf2b70c10, 0xefb70c10), // F16 <- signed fixed point.
        (0xf3b70c10, 0xffb70c10), // F16 <- unsigned fixed point.
        (0xf2b70d10, 0xefb70d10), // Signed fixed point <- F16.
        (0xf3b70d10, 0xffb70d10), // Unsigned fixed point <- F16.
    ] {
        for q in [0, 0x40] {
            for (isa, word) in [(Isa::Arm, arm | q), (Isa::Thumb, thumb | q)] {
                let i = decode(word, isa, FeatureSet::ALL);
                assert!(!i.is_invalid(), "{word:08x}");
                assert!(i.required_features().contains(F::Fp16), "{word:08x}");
                assert!(
                    decode(word, isa, FeatureSet::ALL.without(F::Fp16)).is_invalid(),
                    "{word:08x}"
                );
                witnesses += 1;
            }
        }
    }
    for word in [0xeeba0944, 0xeebb0944, 0xeebe0944, 0xeebf0944] {
        for isa in [Isa::Arm, Isa::Thumb] {
            let i = decode(word, isa, FeatureSet::ALL);
            assert!(!i.is_invalid(), "{word:08x}");
            assert!(i.required_features().contains(F::Fp16), "{word:08x}");
            assert!(
                decode(word, isa, FeatureSet::ALL.without(F::Fp16)).is_invalid(),
                "{word:08x}"
            );
            witnesses += 1;
        }
    }
    assert_eq!(witnesses, 40);
}
#[test]
fn half_arithmetic_and_half_transfers_require_full_fp16() {
    assert_eq!(FULL_HALF.len(), 8);
    for &(isa, word, source_id) in FULL_HALF {
        let i = decode(word, isa, FeatureSet::ALL);
        assert!(!i.is_invalid(), "{source_id}");
        assert!(i.required_features().contains(F::Fp16), "{source_id}");
        assert!(
            decode(word, isa, FeatureSet::ALL.without(F::Fp16)).is_invalid(),
            "{source_id}"
        );
    }
    let full = FeatureSet::BASE.with(F::Fp16);
    assert!(full.contains(F::Fp16));
    assert!(full.contains(F::HalfConvert));
    assert!(!FeatureSet::BASE.with(F::HalfConvert).contains(F::Fp16));
}

#[test]
fn widening_half_multiply_is_a_separate_extension() {
    assert_eq!(FHM.len(), 16);
    let widening_only = FeatureSet::ALL.without(F::Fp16).without(F::HalfConvert);
    for &(isa, word, source_id) in FHM {
        let i = decode(word, isa, widening_only);
        assert!(!i.is_invalid(), "{source_id}");
        assert!(i.required_features().contains(F::Fhm), "{source_id}");
        assert!(!i.required_features().contains(F::Fp16), "{source_id}");
        assert!(
            !i.required_features().contains(F::HalfConvert),
            "{source_id}"
        );
        assert!(
            decode(word, isa, widening_only.without(F::Fhm)).is_invalid(),
            "{source_id}"
        );
    }
}

#[test]
fn bfloat_conversion_does_not_depend_on_binary16_conversion() {
    assert_eq!(BFLOAT_CONVERSION.len(), 4);
    let bfloat_only = FeatureSet::ALL.without(F::Fp16).without(F::HalfConvert);
    for &(isa, word, source_id) in BFLOAT_CONVERSION {
        let i = decode(word, isa, bfloat_only);
        assert!(!i.is_invalid(), "{source_id}");
        assert!(i.required_features().contains(F::Bf16), "{source_id}");
        assert!(
            !i.required_features().contains(F::HalfConvert),
            "{source_id}"
        );
        assert!(
            decode(word, isa, bfloat_only.without(F::Bf16)).is_invalid(),
            "{source_id}"
        );
    }
}

#[test]
fn thumb_instruction_requirements_remain_present_with_half_features() {
    for &(isa, word, source_id) in OLD_HALF_CONVERSION {
        if isa != Isa::Thumb {
            continue;
        }
        let i = decode(word, isa, FeatureSet::ALL);
        assert!(i.required_features().contains(F::Thumb), "{source_id}");
        assert!(i.required_features().contains(F::Thumb2), "{source_id}");
        for feature in [F::Thumb, F::Thumb2] {
            assert!(
                decode(word, isa, FeatureSet::ALL.without(feature)).is_invalid(),
                "{source_id}"
            );
        }
    }
}
