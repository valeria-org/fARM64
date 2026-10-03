use fARM64::arm32::{
    Decoder, DecoderOptions, Feature, FeatureSet, Formatter, Instruction, Isa, Mnemonic as M,
    Operand as O, Profile, Register as R, SystemRegister as SR, VectorPredicate,
};
use fARM64::{Condition, EncodeError, OpAccess};

include!("fixtures/aarch32_cde.rs");

fn bytes(word: u32) -> [u8; 4] {
    let a = ((word >> 16) as u16).to_le_bytes();
    let b = (word as u16).to_le_bytes();
    [a[0], a[1], b[0], b[1]]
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
fn normalized(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

#[test]
fn every_cde_form_coprocessor_bank_and_immediate_boundary_matches_llvm() {
    for &(word, assembly) in FIXTURES {
        let i = decode(word, FeatureSet::ALL);
        assert!(!i.is_invalid(), "{word:08x}: {assembly}");
        let mut formatted = String::new();
        Formatter::new().format(&i, &mut formatted).unwrap();
        assert_eq!(
            normalized(&formatted),
            normalized(&format!(
                "{}#0x{:x}",
                assembly.split('#').next().unwrap(),
                assembly.split('#').nth(1).unwrap().parse::<u32>().unwrap()
            )),
            "{word:08x}"
        );
        assert_eq!(i.encode(), Ok(word), "{assembly}");
        let mut fresh = Instruction::new(Isa::Thumb, i.mnemonic(), 0);
        fresh.set_profile(Profile::Microcontroller);
        assert!(fresh.set_len(4));
        for &op in i.operands() {
            assert!(fresh.push_op(op));
        }
        assert_eq!(fresh.encode(), Ok(word), "fresh {assembly}");
        assert!(i.required_features().contains(Feature::Cde));
        assert!(decode(word, FeatureSet::ALL.without(Feature::Cde)).is_invalid());
        let access = if i.mnemonic().name().ends_with('a') {
            OpAccess::ReadWrite
        } else {
            OpAccess::Write
        };
        assert_eq!(i.info().op_access(1), access, "{assembly}");
        assert_eq!(i.info().op_access(0), OpAccess::None);
        assert_eq!(i.info().op_access(i.op_count() - 1), OpAccess::None);
    }
}

#[test]
fn cde_reserved_register_encodings_and_semantic_edits_are_rejected() {
    for word in [
        0xee00_d000,
        0xee4d_0000,
        0xee80_d000,
        0xee00_1040,
        0xee00_c040,
        0xec20_1040,
        0xec60_0040,
        0xec30_0041,
        0xec30_0060,
        0xec81_0040,
        0xec80_00c0,
    ] {
        assert!(decode(word, FeatureSet::ALL).is_invalid(), "{word:08x}");
    }
    let mut i = decode(0xee00_0000, FeatureSet::ALL);
    assert!(i.set_op(1, O::Register(R::Sp)));
    assert_eq!(i.encode(), Err(EncodeError::InvalidOperand));
    assert!(i.set_op(1, O::SystemRegister(SR::ApsrNzcv)));
    assert_eq!(i.encode(), Ok(0xee00_f000));
    assert!(i.set_op(0, O::Coprocessor(8)));
    assert_eq!(i.encode(), Err(EncodeError::InvalidOperand));
    assert!(i.set_op(0, O::Coprocessor(7)));
    assert!(i.set_op_immediate(2, 8192));
    assert_eq!(i.encode(), Err(EncodeError::InvalidImmediate));
    let mut pair = decode(0xee00_a040, FeatureSet::ALL);
    assert!(pair.set_op(2, O::Register(R::R12)));
    assert_eq!(pair.encode(), Err(EncodeError::InvalidOperand));
    let mut vector = decode(0xec30_0040, FeatureSet::ALL);
    assert!(vector.set_op(2, O::Register(R::S0)));
    assert_eq!(vector.encode(), Err(EncodeError::InvalidOperand));
}

#[test]
fn it_vpt_profile_and_storage_features_follow_architectural_rules() {
    for (word, allowed) in [
        (0xee00_0000, false),
        (0xfe00_0000, true),
        (0xfe00_0040, true),
        (0xec20_0000, false),
        (0xfc20_0040, false),
    ] {
        let mut code = vec![0x08, 0xbf];
        code.extend(bytes(word));
        let mut decoder = Decoder::new(
            &code,
            0,
            DecoderOptions {
                profile: Profile::Microcontroller,
                ..DecoderOptions::THUMB
            },
        );
        decoder.decode();
        let i = decoder.decode();
        assert_eq!(!i.is_invalid(), allowed, "{word:08x}");
        if allowed {
            assert_eq!(i.condition(), Condition::Eq);
            assert_eq!(i.encode(), Ok(word));
        }
    }
    let mut vector = decode(0xec20_0040, FeatureSet::ALL);
    vector.set_vector_predicate(VectorPredicate::Then);
    assert_eq!(vector.encode(), Ok(0xec20_0040));
    assert_eq!(vector.info().op_access(1), OpAccess::ReadWrite);
    let mut scalar = decode(0xec20_0000, FeatureSet::ALL);
    scalar.set_vector_predicate(VectorPredicate::Then);
    assert!(scalar.encode().is_err());
    let neither = FeatureSet::ALL.without(Feature::Vfp).without(Feature::Mve);
    assert!(decode(0xec20_0000, neither).is_invalid());
    assert!(!decode(0xec20_0000, FeatureSet::ALL.without(Feature::Vfp)).is_invalid());
    assert!(!decode(0xec20_0000, FeatureSet::ALL.without(Feature::Mve)).is_invalid());
    assert!(decode(0xec20_0040, FeatureSet::ALL.without(Feature::Mve)).is_invalid());
    let mut integer = decode(0xee00_0000, FeatureSet::ALL);
    integer.set_profile(Profile::Application);
    assert!(integer.encode().is_err());
}

#[test]
fn apsr_custom_operands_expose_flags_and_accumulator_access() {
    let output = decode(0xee00_f000, FeatureSet::ALL);
    assert_eq!(output.op(1), O::SystemRegister(SR::ApsrNzcv));
    assert_ne!(output.flag_access().written, 0);
    let acc = decode(0xfe00_f000, FeatureSet::ALL);
    assert_ne!(acc.flag_access().read, 0);
    assert_ne!(acc.flag_access().written, 0);
    let input = decode(0xee4f_0000, FeatureSet::ALL);
    assert_ne!(input.flag_access().read, 0);
    assert_eq!(input.flag_access().written, 0);
    assert_eq!(input.mnemonic(), M::Cx2);
}
