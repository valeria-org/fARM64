use fARM64::arm32::{
    Decoder, DecoderOptions, Formatter, Instruction, Isa, Mnemonic as M, Operand as O,
    Register as R, Shift, ShiftKind as S,
};
use fARM64::{Condition, EncodeError, FlowControl};

fn decode(word: u32, isa: Isa) -> Instruction {
    let bytes = if isa == Isa::Arm {
        word.to_le_bytes()
    } else {
        let a = ((word >> 16) as u16).to_le_bytes();
        let b = (word as u16).to_le_bytes();
        [a[0], a[1], b[0], b[1]]
    };
    Decoder::new(
        &bytes,
        0x1000,
        if isa == Isa::Arm {
            DecoderOptions::ARM
        } else {
            DecoderOptions::THUMB
        },
    )
    .decode()
}

// Generated using LLVM 21 llvm-mc, independently checked against Arm's
// AARCHMRS fixed opcode/field definitions. Each row covers a distinct source
// encoding variant, including ASR/LSL saturation and all multiply selectors.
// FIXTURES_START
const FIXTURES: &[(u32, Isa, &str)] = &[
    (0xe68f1472, Isa::Arm, "sxtb16"),
    (0xe6af1472, Isa::Arm, "sxtb"),
    (0xe6bf1472, Isa::Arm, "sxth"),
    (0xe6cf1472, Isa::Arm, "uxtb16"),
    (0xe6ef1472, Isa::Arm, "uxtb"),
    (0xe6ff1472, Isa::Arm, "uxth"),
    (0xe6221f13, Isa::Arm, "qadd16"),
    (0xe6221f93, Isa::Arm, "qadd8"),
    (0xe1031052, Isa::Arm, "qadd"),
    (0xe6221f33, Isa::Arm, "qasx"),
    (0xe1431052, Isa::Arm, "qdadd"),
    (0xe1631052, Isa::Arm, "qdsub"),
    (0xe6221f53, Isa::Arm, "qsax"),
    (0xe6221f73, Isa::Arm, "qsub16"),
    (0xe6221ff3, Isa::Arm, "qsub8"),
    (0xe1231052, Isa::Arm, "qsub"),
    (0xe6121f13, Isa::Arm, "sadd16"),
    (0xe6121f93, Isa::Arm, "sadd8"),
    (0xe6121f33, Isa::Arm, "sasx"),
    (0xe6821fb3, Isa::Arm, "sel"),
    (0xe6321f13, Isa::Arm, "shadd16"),
    (0xe6321f93, Isa::Arm, "shadd8"),
    (0xe6321f33, Isa::Arm, "shasx"),
    (0xe6321f53, Isa::Arm, "shsax"),
    (0xe6321f73, Isa::Arm, "shsub16"),
    (0xe6321ff3, Isa::Arm, "shsub8"),
    (0xe751f332, Isa::Arm, "smmulr"),
    (0xe751f312, Isa::Arm, "smmul"),
    (0xe701f332, Isa::Arm, "smuadx"),
    (0xe701f312, Isa::Arm, "smuad"),
    (0xe1610382, Isa::Arm, "smulbb"),
    (0xe16103c2, Isa::Arm, "smulbt"),
    (0xe16103a2, Isa::Arm, "smultb"),
    (0xe16103e2, Isa::Arm, "smultt"),
    (0xe12103a2, Isa::Arm, "smulwb"),
    (0xe12103e2, Isa::Arm, "smulwt"),
    (0xe701f372, Isa::Arm, "smusdx"),
    (0xe701f352, Isa::Arm, "smusd"),
    (0xe6ae1f32, Isa::Arm, "ssat16"),
    (0xe6121f53, Isa::Arm, "ssax"),
    (0xe6121f73, Isa::Arm, "ssub16"),
    (0xe6121ff3, Isa::Arm, "ssub8"),
    (0xe6521f13, Isa::Arm, "uadd16"),
    (0xe6521f93, Isa::Arm, "uadd8"),
    (0xe6521f33, Isa::Arm, "uasx"),
    (0xe6721f13, Isa::Arm, "uhadd16"),
    (0xe6721f93, Isa::Arm, "uhadd8"),
    (0xe6721f33, Isa::Arm, "uhasx"),
    (0xe6721f53, Isa::Arm, "uhsax"),
    (0xe6721f73, Isa::Arm, "uhsub16"),
    (0xe6721ff3, Isa::Arm, "uhsub8"),
    (0xe6621f13, Isa::Arm, "uqadd16"),
    (0xe6621f93, Isa::Arm, "uqadd8"),
    (0xe6621f33, Isa::Arm, "uqasx"),
    (0xe6621f53, Isa::Arm, "uqsax"),
    (0xe6621f73, Isa::Arm, "uqsub16"),
    (0xe6621ff3, Isa::Arm, "uqsub8"),
    (0xe781f312, Isa::Arm, "usad8"),
    (0xe6ef1f32, Isa::Arm, "usat16"),
    (0xe6521f53, Isa::Arm, "usax"),
    (0xe6521f73, Isa::Arm, "usub16"),
    (0xe6521ff3, Isa::Arm, "usub8"),
    (0xe6821473, Isa::Arm, "sxtab16"),
    (0xe6a21473, Isa::Arm, "sxtab"),
    (0xe6b21473, Isa::Arm, "sxtah"),
    (0xe6c21473, Isa::Arm, "uxtab16"),
    (0xe6e21473, Isa::Arm, "uxtab"),
    (0xe6f21473, Isa::Arm, "uxtah"),
    (0xe1014382, Isa::Arm, "smlabb"),
    (0xe10143c2, Isa::Arm, "smlabt"),
    (0xe7014332, Isa::Arm, "smladx"),
    (0xe7014312, Isa::Arm, "smlad"),
    (0xe1421483, Isa::Arm, "smlalbb"),
    (0xe14214c3, Isa::Arm, "smlalbt"),
    (0xe7421433, Isa::Arm, "smlaldx"),
    (0xe7421413, Isa::Arm, "smlald"),
    (0xe14214a3, Isa::Arm, "smlaltb"),
    (0xe14214e3, Isa::Arm, "smlaltt"),
    (0xe10143a2, Isa::Arm, "smlatb"),
    (0xe10143e2, Isa::Arm, "smlatt"),
    (0xe1214382, Isa::Arm, "smlawb"),
    (0xe12143c2, Isa::Arm, "smlawt"),
    (0xe7014372, Isa::Arm, "smlsdx"),
    (0xe7014352, Isa::Arm, "smlsd"),
    (0xe7421473, Isa::Arm, "smlsldx"),
    (0xe7421453, Isa::Arm, "smlsld"),
    (0xe7514332, Isa::Arm, "smmlar"),
    (0xe7514312, Isa::Arm, "smmla"),
    (0xe75143f2, Isa::Arm, "smmlsr"),
    (0xe75143d2, Isa::Arm, "smmls"),
    (0xe7814312, Isa::Arm, "usada8"),
    (0xe6821413, Isa::Arm, "pkhbt"),
    (0xe6821453, Isa::Arm, "pkhtb"),
    (0xe6ae1452, Isa::Arm, "ssat"),
    (0xe6ae1412, Isa::Arm, "ssat"),
    (0xe6ef1452, Isa::Arm, "usat"),
    (0xe6ef1412, Isa::Arm, "usat"),
    (0xe8d1f002, Isa::Thumb, "tbb"),
    (0xe8d1f012, Isa::Thumb, "tbh"),
    (0xfa2ff192, Isa::Thumb, "sxtb16"),
    (0xfa4ff192, Isa::Thumb, "sxtb"),
    (0xfa0ff192, Isa::Thumb, "sxth"),
    (0xfa3ff192, Isa::Thumb, "uxtb16"),
    (0xfa5ff192, Isa::Thumb, "uxtb"),
    (0xfa1ff192, Isa::Thumb, "uxth"),
    (0xfa92f113, Isa::Thumb, "qadd16"),
    (0xfa82f113, Isa::Thumb, "qadd8"),
    (0xfa83f182, Isa::Thumb, "qadd"),
    (0xfaa2f113, Isa::Thumb, "qasx"),
    (0xfa83f192, Isa::Thumb, "qdadd"),
    (0xfa83f1b2, Isa::Thumb, "qdsub"),
    (0xfae2f113, Isa::Thumb, "qsax"),
    (0xfad2f113, Isa::Thumb, "qsub16"),
    (0xfac2f113, Isa::Thumb, "qsub8"),
    (0xfa83f1a2, Isa::Thumb, "qsub"),
    (0xfa92f103, Isa::Thumb, "sadd16"),
    (0xfa82f103, Isa::Thumb, "sadd8"),
    (0xfaa2f103, Isa::Thumb, "sasx"),
    (0xfaa2f183, Isa::Thumb, "sel"),
    (0xfa92f123, Isa::Thumb, "shadd16"),
    (0xfa82f123, Isa::Thumb, "shadd8"),
    (0xfaa2f123, Isa::Thumb, "shasx"),
    (0xfae2f123, Isa::Thumb, "shsax"),
    (0xfad2f123, Isa::Thumb, "shsub16"),
    (0xfac2f123, Isa::Thumb, "shsub8"),
    (0xfb52f113, Isa::Thumb, "smmulr"),
    (0xfb52f103, Isa::Thumb, "smmul"),
    (0xfb22f113, Isa::Thumb, "smuadx"),
    (0xfb22f103, Isa::Thumb, "smuad"),
    (0xfb12f103, Isa::Thumb, "smulbb"),
    (0xfb12f113, Isa::Thumb, "smulbt"),
    (0xfb12f123, Isa::Thumb, "smultb"),
    (0xfb12f133, Isa::Thumb, "smultt"),
    (0xfb32f103, Isa::Thumb, "smulwb"),
    (0xfb32f113, Isa::Thumb, "smulwt"),
    (0xfb42f113, Isa::Thumb, "smusdx"),
    (0xfb42f103, Isa::Thumb, "smusd"),
    (0xf322010e, Isa::Thumb, "ssat16"),
    (0xfae2f103, Isa::Thumb, "ssax"),
    (0xfad2f103, Isa::Thumb, "ssub16"),
    (0xfac2f103, Isa::Thumb, "ssub8"),
    (0xfa92f143, Isa::Thumb, "uadd16"),
    (0xfa82f143, Isa::Thumb, "uadd8"),
    (0xfaa2f143, Isa::Thumb, "uasx"),
    (0xfa92f163, Isa::Thumb, "uhadd16"),
    (0xfa82f163, Isa::Thumb, "uhadd8"),
    (0xfaa2f163, Isa::Thumb, "uhasx"),
    (0xfae2f163, Isa::Thumb, "uhsax"),
    (0xfad2f163, Isa::Thumb, "uhsub16"),
    (0xfac2f163, Isa::Thumb, "uhsub8"),
    (0xfa92f153, Isa::Thumb, "uqadd16"),
    (0xfa82f153, Isa::Thumb, "uqadd8"),
    (0xfaa2f153, Isa::Thumb, "uqasx"),
    (0xfae2f153, Isa::Thumb, "uqsax"),
    (0xfad2f153, Isa::Thumb, "uqsub16"),
    (0xfac2f153, Isa::Thumb, "uqsub8"),
    (0xfb72f103, Isa::Thumb, "usad8"),
    (0xf3a2010f, Isa::Thumb, "usat16"),
    (0xfae2f143, Isa::Thumb, "usax"),
    (0xfad2f143, Isa::Thumb, "usub16"),
    (0xfac2f143, Isa::Thumb, "usub8"),
    (0xfa22f193, Isa::Thumb, "sxtab16"),
    (0xfa42f193, Isa::Thumb, "sxtab"),
    (0xfa02f193, Isa::Thumb, "sxtah"),
    (0xfa32f193, Isa::Thumb, "uxtab16"),
    (0xfa52f193, Isa::Thumb, "uxtab"),
    (0xfa12f193, Isa::Thumb, "uxtah"),
    (0xfb124103, Isa::Thumb, "smlabb"),
    (0xfb124113, Isa::Thumb, "smlabt"),
    (0xfb224113, Isa::Thumb, "smladx"),
    (0xfb224103, Isa::Thumb, "smlad"),
    (0xfbc31284, Isa::Thumb, "smlalbb"),
    (0xfbc31294, Isa::Thumb, "smlalbt"),
    (0xfbc312d4, Isa::Thumb, "smlaldx"),
    (0xfbc312c4, Isa::Thumb, "smlald"),
    (0xfbc312a4, Isa::Thumb, "smlaltb"),
    (0xfbc312b4, Isa::Thumb, "smlaltt"),
    (0xfb124123, Isa::Thumb, "smlatb"),
    (0xfb124133, Isa::Thumb, "smlatt"),
    (0xfb324103, Isa::Thumb, "smlawb"),
    (0xfb324113, Isa::Thumb, "smlawt"),
    (0xfb424113, Isa::Thumb, "smlsdx"),
    (0xfb424103, Isa::Thumb, "smlsd"),
    (0xfbd312d4, Isa::Thumb, "smlsldx"),
    (0xfbd312c4, Isa::Thumb, "smlsld"),
    (0xfb524113, Isa::Thumb, "smmlar"),
    (0xfb524103, Isa::Thumb, "smmla"),
    (0xfb624113, Isa::Thumb, "smmlsr"),
    (0xfb624103, Isa::Thumb, "smmls"),
    (0xfb724103, Isa::Thumb, "usada8"),
    (0xeac22103, Isa::Thumb, "pkhbt"),
    (0xeac22123, Isa::Thumb, "pkhtb"),
    (0xf322210e, Isa::Thumb, "ssat"),
    (0xf302210e, Isa::Thumb, "ssat"),
    (0xf3a2210f, Isa::Thumb, "usat"),
    (0xf382210f, Isa::Thumb, "usat"),
];
// FIXTURES_END

#[test]
fn architectural_variants_decode_format_semantically_encode_and_edit() {
    for &(word, isa, mnemonic) in FIXTURES {
        let instruction = decode(word, isa);
        assert!(!instruction.is_invalid(), "{isa:?} {word:08x} {mnemonic}");
        assert_eq!(instruction.mnemonic().name(), mnemonic);
        assert!(
            !instruction.sets_flags(),
            "DSP does not have an NZCV S suffix"
        );
        assert_eq!(instruction.len(), 4);
        let mut text = String::new();
        Formatter::new().format(&instruction, &mut text).unwrap();
        assert!(text.starts_with(mnemonic), "{text}");
        assert_eq!(instruction.encode(), Ok(word), "{text}");

        // Construct a fresh instruction whose stored raw encoding is zero.
        let mut semantic = Instruction::new(isa, instruction.mnemonic(), instruction.ip());
        assert!(semantic.set_len(4));
        for &operand in instruction.operands() {
            assert!(semantic.push_op(operand));
        }
        assert_eq!(semantic.encode(), Ok(word), "{text}");
        if matches!(semantic.op(0), O::Register(_)) {
            assert!(semantic.set_op_register(0, R::R7));
            let edited = semantic.encode().unwrap();
            assert_ne!(edited, word, "{text}");
            let decoded = decode(edited, isa);
            assert_eq!(decoded.mnemonic(), instruction.mnemonic());
            assert_eq!(decoded.op(0), O::Register(R::R7));
        }
        if isa == Isa::Arm {
            let conditional = decode((word & 0x0fff_ffff) | 0x1000_0000, isa);
            assert_eq!(conditional.condition(), Condition::Ne);
            assert_eq!(conditional.mnemonic(), instruction.mnemonic());
            assert_eq!(conditional.encode(), Ok((word & 0x0fff_ffff) | 0x1000_0000));
        }
    }
}

#[test]
fn saturation_rotation_pack_and_table_operands_have_semantic_shapes() {
    let ssat = decode(0xe6ae_1412, Isa::Arm); // ssat r1,#15,r2,lsl #8
    assert_eq!(ssat.mnemonic(), M::Ssat);
    assert_eq!(
        ssat.operands(),
        &[
            O::Register(R::R1),
            O::Immediate(15),
            O::ShiftedRegister(R::R2, Shift::Immediate(S::Lsl, 8))
        ]
    );
    let sxtab = decode(0xe6a2_1473, Isa::Arm); // sxtab r1,r2,r3,ror #8
    assert_eq!(sxtab.mnemonic(), M::Sxtab);
    assert_eq!(
        sxtab.op(2),
        O::ShiftedRegister(R::R3, Shift::Immediate(S::Ror, 8))
    );
    let tbh = decode(0xe8d1_f012, Isa::Thumb);
    assert_eq!(tbh.mnemonic(), M::Tbh);
    assert_eq!(tbh.flow_control(), FlowControl::IndirectBranch);
    match tbh.op(0) {
        O::Memory(mem) => {
            assert_eq!(mem.base, R::R1);
            assert_eq!(mem.index, Some(R::R2));
            assert_eq!(mem.shift, Some(Shift::Immediate(S::Lsl, 1)));
        }
        _ => panic!("missing table branch memory operand"),
    }
    let pc = decode(0xe8df_f002, Isa::Thumb);
    assert_eq!(pc.mnemonic(), M::Tbb);
    assert_eq!(pc.encode(), Ok(0xe8df_f002));
}

#[test]
fn saturation_endpoints_and_invalid_operand_edits() {
    for isa in [Isa::Arm, Isa::Thumb] {
        for mnemonic in [M::Ssat, M::Usat, M::Ssat16, M::Usat16] {
            let signed = matches!(mnemonic, M::Ssat | M::Ssat16);
            let max = if matches!(mnemonic, M::Ssat16 | M::Usat16) {
                15
            } else {
                31
            } + u32::from(signed);
            let mut instruction = Instruction::new(isa, mnemonic, 0);
            assert!(instruction.set_len(4));
            for op in [
                O::Register(R::R3),
                O::Immediate(u32::from(signed)),
                O::Register(R::R4),
            ] {
                assert!(instruction.push_op(op));
            }
            for value in [u32::from(signed), max] {
                assert!(instruction.set_op_immediate(1, u64::from(value)));
                let encoded = instruction.encode().unwrap();
                assert_eq!(decode(encoded, isa).op(1), O::Immediate(value));
            }
            assert!(instruction.set_op_immediate(1, u64::from(max + 1)));
            assert_eq!(instruction.encode(), Err(EncodeError::InvalidImmediate));
        }
        let word = if isa == Isa::Arm {
            0xe6a2_1473
        } else {
            0xfa42_f193
        };
        let mut extend = decode(word, isa);
        assert!(extend.set_op(2, O::ShiftedRegister(R::R3, Shift::Immediate(S::Ror, 7))));
        assert_eq!(extend.encode(), Err(EncodeError::InvalidImmediate));
        assert!(extend.set_op(2, O::Register(R::Pc)));
        assert_eq!(extend.encode(), Err(EncodeError::InvalidOperand));
    }
}

#[test]
fn thumb_dsp_retains_it_condition_without_nzcv_suffix() {
    // it ne; qadd r1,r2,r3. The Q flag effect is separate from NZCV.
    let bytes = [0x18, 0xbf, 0x83, 0xfa, 0x82, 0xf1];
    let mut decoder = Decoder::new(&bytes, 0, DecoderOptions::THUMB);
    assert_eq!(decoder.decode().mnemonic(), M::It);
    let instruction = decoder.decode();
    assert_eq!(instruction.mnemonic(), M::Qadd);
    assert_eq!(instruction.condition(), Condition::Ne);
    assert!(!instruction.sets_flags());
    let mut text = String::new();
    Formatter::new().format(&instruction, &mut text).unwrap();
    assert_eq!(text, "qaddne r1, r2, r3");
}

#[test]
fn invalid_dsp_registers_do_not_fall_through_to_generic_encodings() {
    assert!(decode(0xe6ae_f412, Isa::Arm).is_invalid()); // SSAT destination PC
    assert!(decode(0xe101_005f, Isa::Arm).is_invalid()); // QADD operand PC
    assert!(decode(0xe8d1_f00f, Isa::Thumb).is_invalid()); // TBB index PC
    let mut i = Instruction::new(Isa::Arm, M::Smlald, 0);
    for op in [
        O::Register(R::R1),
        O::Register(R::R1),
        O::Register(R::R2),
        O::Register(R::R3),
    ] {
        assert!(i.push_op(op));
    }
    assert_eq!(i.encode(), Err(EncodeError::InvalidOperand));
}

#[test]
fn unshifted_pkhtb_alias_and_explicit_asr32_are_distinct() {
    for (isa, unshifted, asr32) in [
        (Isa::Arm, 0xe683_1012, 0xe682_1053),
        (Isa::Thumb, 0xeac3_0102, 0xeac2_0123),
    ] {
        let mut i = Instruction::new(isa, M::Pkhtb, 0);
        for op in [O::Register(R::R1), O::Register(R::R2), O::Register(R::R3)] {
            assert!(i.push_op(op));
        }
        assert_eq!(i.encode(), Ok(unshifted));
        assert!(i.set_op(2, O::ShiftedRegister(R::R3, Shift::Immediate(S::Asr, 32))));
        assert_eq!(i.encode(), Ok(asr32));
        assert_eq!(
            decode(asr32, isa).op(2),
            O::ShiftedRegister(R::R3, Shift::Immediate(S::Asr, 32))
        );
    }
}
