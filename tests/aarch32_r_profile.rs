use fARM64::arm32::{
    Decoder, DecoderOptions, Feature as F, FeatureSet, Formatter, Instruction, Isa, Mnemonic as M,
    Profile, Register as R,
};
fn decode(word: u32, isa: Isa, profile: Profile, features: FeatureSet) -> Instruction {
    let bytes = if isa == Isa::Arm {
        word.to_le_bytes()
    } else {
        let a = ((word >> 16) as u16).to_le_bytes();
        let b = (word as u16).to_le_bytes();
        [a[0], a[1], b[0], b[1]]
    };
    Decoder::new(
        &bytes,
        0,
        DecoderOptions {
            isa,
            profile,
            features,
            ..DecoderOptions::ARM
        },
    )
    .decode()
}
#[test]
fn dfb_is_the_r_profile_preferred_alias_in_both_instruction_sets() {
    // Arm DDI0568A.b D2.2.1; independently assembled by LLVM21 for armv8r/thumbv8r.
    for (isa, word) in [(Isa::Arm, 0xf57ff04c), (Isa::Thumb, 0xf3bf8f4c)] {
        let i = decode(word, isa, Profile::RealTime, FeatureSet::ALL);
        assert_eq!(i.mnemonic(), M::Dfb);
        assert_eq!(i.op_count(), 0);
        let mut output = String::new();
        Formatter::new().format(&i, &mut output).unwrap();
        assert_eq!(output, "dfb");
        let mut n = Instruction::new(isa, M::Dfb, 0);
        n.set_profile(Profile::RealTime);
        assert_eq!(n.encode().unwrap(), word);
        n.set_profile(Profile::Application);
        assert!(n.encode().is_err());
        assert_eq!(
            decode(word, isa, Profile::Application, FeatureSet::ALL).mnemonic(),
            M::Dsb
        );
    }
}
#[test]
fn r_profile_does_not_admit_el3_or_monitor_register_encodings() {
    for (isa, word) in [(Isa::Arm, 0xe1600070), (Isa::Thumb, 0xf78f8003)] {
        assert!(decode(word, isa, Profile::RealTime, FeatureSet::ALL).is_invalid());
        assert!(!decode(word, isa, Profile::Application, FeatureSet::ALL).is_invalid());
    }
}
#[test]
fn optional_single_precision_d16_configuration_preserves_doubleword_transfers() {
    let small = FeatureSet::ALL
        .without(F::AdvancedSimd)
        .without(F::FpDouble)
        .without(F::FpD32);
    // Arithmetic precision and physical bank availability are independent.
    assert!(!decode(0xee300a81, Isa::Arm, Profile::RealTime, small).is_invalid()); // vadd.f32 s0,s1,s2
    assert!(decode(0xee310b02, Isa::Arm, Profile::RealTime, small).is_invalid()); // vadd.f64 d0,d1,d2
    let transfer = decode(0xed910b00, Isa::Arm, Profile::RealTime, small); // vldr d0,[r1]
    assert_eq!(transfer.mnemonic(), M::Vldr);
    assert_eq!(transfer.info().used_memory()[0].size_bytes, 8);
    assert!(decode(0xeddf0b00, Isa::Arm, Profile::RealTime, small).is_invalid()); // upper D-bank load
    assert_eq!(R::D16.number(), 16);
}
