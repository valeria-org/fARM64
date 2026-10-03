use fARM64::arm32::{
    Decoder, DecoderOptions, Endianness, Formatter, IndexMode, Isa, Mnemonic as M, Operand as O,
    Register as R, Shift, ShiftKind,
};
use fARM64::{Condition, DecodeError, FlowControl};

fn arm(word: u32, ip: u32) -> fARM64::arm32::Instruction {
    Decoder::new(&word.to_le_bytes(), ip, DecoderOptions::ARM).decode()
}
fn thumb(halves: &[u16], ip: u32) -> Vec<fARM64::arm32::Instruction> {
    let bytes: Vec<_> = halves.iter().flat_map(|h| h.to_le_bytes()).collect();
    Decoder::new(&bytes, ip, DecoderOptions::THUMB).collect()
}
fn text(i: &fARM64::arm32::Instruction) -> String {
    let mut result = String::new();
    Formatter::new().format(i, &mut result).unwrap();
    result
}

#[test]
fn arm_operands_conditions_and_barrel_shifter() {
    let i = arm(0xe281_0001, 0x1000);
    assert_eq!((i.mnemonic(), i.isa(), i.len()), (M::Add, Isa::Arm, 4));
    assert_eq!(
        i.operands(),
        &[O::Register(R::R0), O::Register(R::R1), O::Immediate(1)]
    );
    assert_eq!(i.next_ip(), 0x1004);
    assert_eq!(text(&i), "add r0, r1, #0x1");
    assert_eq!(text(&arm(0x1281_0001, 0)), "addne r0, r1, #0x1");
    assert_eq!(text(&arm(0xe3a0_04ff, 0)), "mov r0, #0xff000000");
    assert_eq!(
        arm(0xe1a0_0021, 0).op(1),
        O::ShiftedRegister(R::R1, Shift::Immediate(ShiftKind::Lsr, 32))
    );
    assert_eq!(text(&arm(0xe1a0_0061, 0)), "rrx r0, r1");
    assert_eq!(
        arm(0xe1a0_0311, 0).op(1),
        O::ShiftedRegister(R::R1, Shift::Register(ShiftKind::Lsl, R::R3))
    );
    assert_eq!(text(&arm(0xe30a_0bcd, 0)), "movw r0, #0xabcd");
    assert_eq!(text(&arm(0xe34a_0bcd, 0)), "movt r0, #0xabcd");
}

#[test]
fn source_preferred_aliases_preserve_underlying_semantics() {
    // AARCHMRS shifted-MOV and single-register stack aliases. LLVM retains
    // STR/LDR spellings for the latter, while Arm prefers PUSH/POP.
    for (word, assembly) in [
        (0xe1a02083, "lsl r2, r3, #0x1"),
        (0xe1a020a3, "lsr r2, r3, #0x1"),
        (0xe1a020c3, "asr r2, r3, #0x1"),
        (0xe1a020e3, "ror r2, r3, #0x1"),
        (0xe1a02413, "lsl r2, r3, r4"),
        (0x11b02083, "lslsne r2, r3, #0x1"),
        (0x052d2004, "pusheq {r2}"),
        (0x049d2004, "popeq {r2}"),
    ] {
        let i = arm(word, 0);
        assert_eq!(text(&i), assembly);
        assert_eq!(i.encode().unwrap(), word);
    }
}

#[test]
fn plain_wide_add_sub_have_typed_mnemonics_and_pc_aliases() {
    for (word, mnemonic, assembly) in [
        (0xf2010103, M::Addw, "addw r1, r1, #0x3"),
        (0xf20d0d03, M::Addw, "addw sp, sp, #0x3"),
        (0xf2a10103, M::Subw, "subw r1, r1, #0x3"),
        (0xf2ad0d03, M::Subw, "subw sp, sp, #0x3"),
        (0xf2af0200, M::Subw, "subw r2, pc, #0x0"),
    ] {
        let i = thumb(&[(word >> 16) as u16, word as u16], 0x1000)[0];
        assert_eq!(i.mnemonic(), mnemonic);
        assert_eq!(text(&i), assembly);
        let mut fresh = fARM64::arm32::Instruction::new(Isa::Thumb, mnemonic, i.ip());
        for operand in i.operands() {
            assert!(fresh.push_op(*operand));
        }
        assert_eq!(fresh.word(), 0);
        assert_eq!(fresh.encode().unwrap(), word);
        assert!(fresh.set_op_immediate(2, 0xfff));
        assert!(fresh.encode().is_ok());
    }
    let mut pc_add = fARM64::arm32::Instruction::new(Isa::Thumb, M::Addw, 0x1002);
    for operand in [O::Register(R::R2), O::Register(R::Pc), O::Immediate(3)] {
        assert!(pc_add.push_op(operand));
    }
    assert_eq!(pc_add.encode().unwrap(), 0xf20f0203);
    let decoded = thumb(&[0xf20f, 0x0203], 0x1002)[0];
    assert_eq!(decoded.op(1), O::Label(0x1007));
    pc_add.set_flags(true);
    assert!(pc_add.encode().is_err());
}

#[test]
fn architectural_pc_bias_and_address_wrapping() {
    assert_eq!(arm(0xeaff_fffe, 0x1000).near_branch_target(), Some(0x1000));
    assert_eq!(arm(0xeb00_0000, 0xffff_fffc).near_branch_target(), Some(4));
    assert_eq!(arm(0xfa00_0000, 0x1000).near_branch_target(), Some(0x1008));
    assert_eq!(arm(0xfb00_0000, 0x1000).near_branch_target(), Some(0x100a));
    assert_eq!(
        thumb(&[0xe7fe], 0x1000)[0].near_branch_target(),
        Some(0x1000)
    );
    assert_eq!(thumb(&[0xd0fe], 0x1000)[0].condition(), Condition::Eq);
    assert_eq!(
        thumb(&[0xf000, 0xf800], 0x1000)[0].near_branch_target(),
        Some(0x1004)
    );
    assert_eq!(
        thumb(&[0xf7ff, 0xfffe], 0x1000)[0].near_branch_target(),
        Some(0x1000)
    );
    assert_eq!(
        thumb(&[0xf000, 0xe800], 0x1002)[0].near_branch_target(),
        Some(0x1004)
    );
    assert_eq!(
        thumb(&[0xb100], 0x1000)[0].near_branch_target(),
        Some(0x1004)
    );
    assert_eq!(
        thumb(&[0xa001], 0x1002)[0].near_branch_target(),
        Some(0x1008)
    );
    // LLVM-generated minimum/maximum offsets exercise both J-bit inversions
    // and sign extension, independently of the small zero-offset fixtures.
    for (a, b, offset) in [
        (0xf3ff, 0x97ff, 16_777_214i32),
        (0xf400, 0x9000, -16_777_216),
        (0xf03f, 0xafff, 1_048_574),
        (0xf400, 0x8000, -1_048_576),
        (0xf3ff, 0xd7ff, 16_777_214),
        (0xf400, 0xd000, -16_777_216),
        (0xf3ff, 0xc7fe, 16_777_212),
        (0xf400, 0xc000, -16_777_216),
    ] {
        assert_eq!(
            thumb(&[a, b], 0x1000)[0].near_branch_target(),
            Some(0x1004u32.wrapping_add(offset as u32))
        );
    }
}

#[test]
fn memory_lists_and_control_flow() {
    let load = arm(0xe531_000c, 0);
    assert_eq!(text(&load), "ldr r0, [r1, #-0xc]!");
    assert!(
        matches!(load.op(1), O::Memory(m) if m.mode == IndexMode::PreIndex && m.displacement == -12)
    );
    assert_eq!(text(&arm(0xe491_0004, 0)), "ldr r0, [r1], #0x4");
    assert_eq!(text(&arm(0xe92d_4009, 0)), "push {r0, r3, lr}");
    assert_eq!(arm(0xe8bd_8009, 0).flow_control(), FlowControl::Return);
    assert_eq!(arm(0xe12f_ff1e, 0).flow_control(), FlowControl::Return);
    assert_eq!(
        arm(0xe12f_ff33, 0).flow_control(),
        FlowControl::IndirectCall
    );
    assert_eq!(arm(0xeb00_0000, 0).flow_control(), FlowControl::Call);
    assert_eq!(
        arm(0x0a00_0000, 0).flow_control(),
        FlowControl::ConditionalBranch
    );
    assert_eq!(
        arm(0xe591_f000, 0).flow_control(),
        FlowControl::IndirectBranch
    );
    assert_eq!(thumb(&[0xbd09], 0)[0].flow_control(), FlowControl::Return);
    assert_eq!(thumb(&[0x4770], 0)[0].flow_control(), FlowControl::Return);
    assert_eq!(
        thumb(&[0xdf2a], 0)[0].flow_control(),
        FlowControl::Exception
    );
}

#[test]
fn thumb_mixed_width_and_it_state() {
    let decoded = thumb(&[0x2001, 0xf64a, 0x30cd, 0x4770], 0x1000);
    assert_eq!(
        decoded.iter().map(|i| i.len()).collect::<Vec<_>>(),
        [2, 4, 2]
    );
    assert_eq!(
        decoded.iter().map(|i| i.ip()).collect::<Vec<_>>(),
        [0x1000, 0x1002, 0x1006]
    );
    assert_eq!(text(&decoded[0]), "movs r0, #0x1");
    assert_eq!(text(&decoded[1]), "movw r0, #0xabcd");
    let decoded = thumb(&[0xbf0c, 0x2001, 0x2102, 0x2203], 0);
    assert_eq!(text(&decoded[0]), "ite eq");
    assert_eq!(decoded[1].condition(), Condition::Eq);
    assert!(!decoded[1].sets_flags());
    assert_eq!(decoded[2].condition(), Condition::Ne);
    assert_eq!(decoded[3].condition(), Condition::Al);
    assert!(decoded[3].sets_flags());
    let decoded = thumb(&[0xbf1a, 0x2001, 0x2102, 0x2203, 0x2304], 0);
    assert_eq!(text(&decoded[0]), "itte ne");
    assert_eq!(decoded[1].condition(), Condition::Ne);
    assert_eq!(decoded[2].condition(), Condition::Ne);
    assert_eq!(decoded[3].condition(), Condition::Eq);
    assert_eq!(decoded[4].condition(), Condition::Al);
}

#[test]
fn endian_and_cursor_state_are_explicit() {
    for (options, bytes) in [
        (
            DecoderOptions {
                endianness: Endianness::Big,
                ..DecoderOptions::ARM
            },
            vec![0xe2, 0x81, 0x00, 0x01],
        ),
        (DecoderOptions::ARM, vec![0x01, 0x00, 0x81, 0xe2]),
    ] {
        assert_eq!(
            text(&Decoder::new(&bytes, 0, options).decode()),
            "add r0, r1, #0x1"
        );
    }
    let be = DecoderOptions {
        endianness: Endianness::Big,
        ..DecoderOptions::THUMB
    };
    assert_eq!(
        text(&Decoder::new(&[0xf6, 0x4a, 0x30, 0xcd], 0, be).decode()),
        "movw r0, #0xabcd"
    );
    let bytes = [0x08, 0xbf, 0x01, 0x20, 0x02, 0x21];
    let mut decoder = Decoder::new(&bytes, 0xffff_fffe, DecoderOptions::THUMB);
    decoder.decode();
    let state = decoder.state();
    let mut resumed = Decoder::new(&bytes, 0, DecoderOptions::THUMB);
    resumed.restore_state(state);
    assert_eq!(decoder.decode(), resumed.decode());
    assert_eq!(decoder.ip(), 2);
    decoder.set_position(2);
    assert_eq!(decoder.ip(), 0);
    assert_eq!(decoder.decode().condition(), Condition::Al);
    decoder.set_position(usize::MAX);
    assert!(!decoder.can_decode());
    assert!(decoder.decode().is_invalid());
    assert_eq!(decoder.last_error(), DecodeError::EndOfInstruction);
}

#[test]
fn truncated_and_unsupported_instructions_do_not_lose_width() {
    for bytes in [
        &[][..],
        &[0x00][..],
        &[0x00, 0xf0][..],
        &[0x00, 0xf0, 0x00][..],
    ] {
        let mut decoder = Decoder::new(bytes, 0x1000, DecoderOptions::THUMB);
        assert!(!decoder.can_decode());
        let i = decoder.decode();
        assert!(i.is_invalid());
        assert_eq!(i.len(), 0);
        assert_eq!(i.ip(), 0x1000);
        assert_eq!(decoder.position(), 0);
        assert_eq!(decoder.last_error(), DecodeError::EndOfInstruction);
    }
    // Unsupported coprocessor instruction followed by a valid narrow MOV.
    let bytes = [0x00, 0xec, 0x00, 0x00, 0x01, 0x20];
    let mut decoder = Decoder::new(&bytes, 0, DecoderOptions::THUMB);
    assert!(decoder.decode().is_invalid());
    assert_eq!(decoder.position(), 4);
    assert_eq!(decoder.last_error(), DecodeError::Unmatched);
    assert_eq!(decoder.decode().mnemonic(), M::Mov);
    assert_eq!(decoder.last_error(), DecodeError::None);
    // Reserved status and data-processing encodings must not become DP.
    for word in [0xe10f_f000, 0xe100_f090, 0xe1a0_f311, 0xe350_1000] {
        assert!(arm(word, 0).is_invalid(), "{word:08x}");
    }
}

#[test]
fn all_thumb_halfwords_and_sampled_arm_words_are_total() {
    let mut buffer = [0u8; 512];
    for half in 0..=u16::MAX {
        let mut bytes = [0; 4];
        bytes[..2].copy_from_slice(&half.to_le_bytes());
        let i = Decoder::new(&bytes, 0xffff_fffc, DecoderOptions::THUMB).decode();
        assert_eq!(i.len(), if half >> 11 >= 29 { 4 } else { 2 });
        let mut sink = fARM64::format::BufSink::new(&mut buffer);
        Formatter::new().format(&i, &mut sink).unwrap();
        assert!(!sink.overflowed());
    }
    let mut word = 0xa5a5_1234u32;
    for _ in 0..100_000 {
        word ^= word << 13;
        word ^= word >> 17;
        word ^= word << 5;
        for options in [DecoderOptions::ARM, DecoderOptions::THUMB] {
            let i = Decoder::new(&word.to_le_bytes(), 0, options).decode();
            let mut sink = fARM64::format::BufSink::new(&mut buffer);
            Formatter::new().format(&i, &mut sink).unwrap();
            assert!(!sink.overflowed());
        }
    }
}

#[test]
fn wide_bitfield_extend_divide_multiply_and_doubleword_fixtures() {
    for (word, expected) in [
        (0xe710_f211, "sdiv r0, r1, r2"),
        (0xe730_f211, "udiv r0, r1, r2"),
        (0xe6bf_0f31, "rev r0, r1"),
        (0xe6bf_0fb1, "rev16 r0, r1"),
        (0xe6ff_0fb1, "revsh r0, r1"),
        (0xe6ff_0f31, "rbit r0, r1"),
        (0xe6bf_0471, "sxth r0, r1, ror #0x8"),
        (0xe6af_0071, "sxtb r0, r1"),
        (0xe7c7_0191, "bfi r0, r1, #0x3, #0x5"),
        (0xe7c7_019f, "bfc r0, #0x3, #0x5"),
        (0xe7a4_01d1, "sbfx r0, r1, #0x3, #0x5"),
        (0xe7e4_01d1, "ubfx r0, r1, #0x3, #0x5"),
    ] {
        assert_eq!(text(&arm(word, 0)), expected, "{word:08x}");
    }
    for (a, b, expected) in [
        (0xfa0f, 0xf091, "sxth.w r0, r1, ror #0x8"),
        (0xfa34, 0xf305, "lsrs.w r3, r4, r5"),
        (0xfb82, 0x0103, "smull r0, r1, r2, r3"),
        (0xfba2, 0x0103, "umull r0, r1, r2, r3"),
        (0xfbc2, 0x0103, "smlal r0, r1, r2, r3"),
        (0xfbe2, 0x0103, "umlal r0, r1, r2, r3"),
        (0xf361, 0x00c7, "bfi r0, r1, #0x3, #0x5"),
        (0xf36f, 0x00c7, "bfc r0, #0x3, #0x5"),
        (0xf341, 0x00c4, "sbfx r0, r1, #0x3, #0x5"),
        (0xf3c1, 0x00c4, "ubfx r0, r1, #0x3, #0x5"),
        (0xe9d2, 0x0103, "ldrd r0, r1, [r2, #0xc]"),
        (0xe962, 0x0103, "strd r0, r1, [r2, #-0xc]!"),
        (0xf141, 0x0001, "adc r0, r1, #0x1"),
        (0xfb01, 0xf002, "mul r0, r1, r2"),
    ] {
        assert_eq!(text(&thumb(&[a, b], 0)[0]), expected, "{a:04x}{b:04x}");
    }
    // Reserved bitfield widths and duplicate long-multiply destinations.
    for word in [0xe7c0_0f91, 0xe7bf_0fd1, 0xe7ff_0fd1] {
        assert!(arm(word, 0).is_invalid());
    }
    for (a, b) in [(0xf361, 0x00c1), (0xfb82, 0x0003), (0xf341, 0x70df)] {
        assert!(thumb(&[a, b], 0)[0].is_invalid());
    }
}
