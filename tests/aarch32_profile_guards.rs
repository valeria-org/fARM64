use fARM64::arm32::{
    Decoder, DecoderOptions, Feature, FeatureSet, Instruction, Mnemonic as M, Operand as O,
    Profile, Register as R,
};

fn decode(word: u32, profile: Profile, features: FeatureSet) -> Instruction {
    let a = ((word >> 16) as u16).to_le_bytes();
    let b = (word as u16).to_le_bytes();
    Decoder::new(
        &[a[0], a[1], b[0], b[1]],
        0,
        DecoderOptions {
            profile,
            features,
            ..DecoderOptions::THUMB
        },
    )
    .decode()
}
// Independent LLVM21 thumbv8.1m.main encodings, legal LR boundaries.
// SP mutations are forbidden by the corresponding DDI0553B.s register guards.
const FORBIDDEN_SP: &[(u32, &[u8])] = &[
    (0xeb4e_0e0e, &[16, 8, 0]), // ADC register
    (0xeb5e_0e0e, &[16, 8, 0]), // ADCS register
    (0xea0e_0e0e, &[16, 8, 0]), // AND register
    (0xea2e_0e0e, &[16, 8, 0]), // BIC register
    (0xea8e_0e0e, &[16, 8, 0]), // EOR register
    (0xea4e_0e0e, &[16, 8, 0]), // ORR register
    (0xea6e_0e0e, &[16, 8, 0]), // ORN register
    (0xea6f_0e0e, &[8, 0]),     // MVN register
    (0xea4f_0e4e, &[8, 0]),     // LSL immediate
    (0xf36e_0e50, &[16, 8]),    // BFI
    (0xf3ce_0e4f, &[16, 8]),    // UBFX
    (0xfb0e_fe0e, &[16, 8, 0]), // MUL
];

#[test]
fn m_profile_register_guards_preserve_lr_and_reject_sp() {
    for &(word, shifts) in FORBIDDEN_SP {
        let i = decode(word, Profile::Microcontroller, FeatureSet::ALL);
        assert!(!i.is_invalid(), "LR {word:08x}");
        assert_eq!(i.encode(), Ok(word));
        for &shift in shifts {
            let bad = word & !(15 << shift) | 13 << shift;
            assert!(
                decode(bad, Profile::Microcontroller, FeatureSet::ALL).is_invalid(),
                "SP {bad:08x}"
            );
        }
    }
    // The A/R Armv8 relaxation is profile-specific.
    assert!(!decode(0xeb4d_0e0e, Profile::Application, FeatureSet::ALL).is_invalid());
    let mut edit = decode(0xeb4e_0e0e, Profile::Microcontroller, FeatureSet::ALL);
    assert!(edit.set_op(0, O::Register(R::Sp)));
    assert!(edit.encode().is_err());
}

#[test]
fn specific_sp_aliases_and_shared_baseline_encodings_remain_legal() {
    for word in [
        0xf10d_0010,
        0xf10d_0d10,
        0xeb0d_0001,
        0xf1ad_0010,
        0xf1ad_0d10,
        0xf1bd_0f01,
        0xf85d_e02e,
        0xea4f_000d, // MOV r0, SP: no-shift source branch permits one SP.
        0xea4f_0d00, // MOV SP, r0.
    ] {
        let i = decode(word, Profile::Microcontroller, FeatureSet::ALL);
        assert!(!i.is_invalid(), "SP alias {word:08x}");
        let encoded = i.encode().unwrap();
        let canonical = decode(encoded, Profile::Microcontroller, FeatureSet::ALL);
        assert_eq!(canonical.mnemonic(), i.mnemonic());
        assert_eq!(canonical.operands(), i.operands());
    }
    assert!(decode(0xea4f_0d0d, Profile::Microcontroller, FeatureSet::ALL).is_invalid());
    for word in [
        0xf380_8800,
        0xf3ef_8000,
        0xf3bf_8f5f,
        0xf3bf_8f4f,
        0xf3bf_8f6f,
    ] {
        let i = decode(
            word,
            Profile::Microcontroller,
            FeatureSet::ALL
                .without(Feature::Thumb2)
                .without(Feature::MMain),
        );
        assert!(!i.is_invalid(), "baseline {word:08x}");
        assert!(!i.required_features().contains(Feature::Thumb2));
        assert!(!i.required_features().contains(Feature::MMain));
    }
    let add = decode(0xf10d_0010, Profile::Microcontroller, FeatureSet::ALL);
    assert_eq!(add.mnemonic(), M::Add);
    assert!(add.required_features().contains(Feature::MMain));
    assert!(decode(
        0xf10d_0010,
        Profile::Microcontroller,
        FeatureSet::ALL.without(Feature::MMain)
    )
    .is_invalid());
}

#[test]
fn m_profile_allocation_excludes_a_profile_exception_and_crypto_families() {
    for word in [
        0xf7e0_8000,
        0xf7f0_8000,
        0xf3de_8f00,
        0xffb0_0340,
        0xffb0_0380,
    ] {
        assert!(
            decode(word, Profile::Microcontroller, FeatureSet::ALL).is_invalid(),
            "{word:08x}"
        );
    }
}

// Witnesses keyed to every primary explicit HaveMve guard.
#[test]
fn every_explicit_primary_mve_requirement_is_gated() {
    let cases: &[(u32, &str)] = &[
        (0xea50012f, "C2.4.13.T1.p563.y219"),
        (0xea50212d, "C2.4.14.T1.p564.y231"),
        (0xf00fe001, "C2.4.67.T1.p654.y219"),
        (0xf01fc001, "C2.4.103.T3.p722.y156"),
        (0xea50010f, "C2.4.106.T1.p727.y207"),
        (0xea50210d, "C2.4.107.T1.p728.y219"),
        (0xea50011f, "C2.4.112.T1.p737.y219"),
        (0xea502f2d, "C2.4.203.T1.p888.y231"),
        (0xea51212d, "C2.4.204.T1.p889.y231"),
        (0xea500f3f, "C2.4.205.T1.p890.y219"),
        (0xea51013f, "C2.4.206.T1.p891.y219"),
        (0xea500f2f, "C2.4.207.T1.p892.y219"),
        (0xea51012f, "C2.4.208.T1.p893.y219"),
        (0xea502f0d, "C2.4.273.T1.p995.y231"),
        (0xea51210d, "C2.4.274.T1.p996.y231"),
        (0xea500f0f, "C2.4.276.T1.p998.y219"),
        (0xea51010f, "C2.4.277.T1.p999.y219"),
        (0xea500f1f, "C2.4.280.T1.p1002.y219"),
        (0xea51011f, "C2.4.281.T1.p1003.y219"),
        (0xf000e801, "C2.4.322.T1.p1080.y297"),
        (0xf001c001, "C2.4.492.?.p1443.y138"),
        (0xf001e001, "C2.4.492.T4.p1443.y421"),
    ];
    for &(word, id) in cases {
        let i = decode(word, Profile::Microcontroller, FeatureSet::ALL);
        assert!(!i.is_invalid(), "{id}");
        assert!(i.required_features().contains(Feature::Mve), "{id}");
        assert!(
            decode(
                word,
                Profile::Microcontroller,
                FeatureSet::ALL.without(Feature::Mve)
            )
            .is_invalid(),
            "{id}"
        );
    }
    assert!(decode(
        0xf380_8400,
        Profile::Microcontroller,
        FeatureSet::ALL.without(Feature::MMain)
    )
    .is_invalid());
}
