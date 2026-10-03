use fARM64::arm32::{
    Decoder, DecoderOptions, Formatter, IndexMode, Instruction, Isa, Mnemonic as M, Operand as O,
    Register as R, Shift, ShiftKind as S,
};
use fARM64::{Condition, EncodeError};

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

// Independent LLVM21 assembler output, including immediate/shift boundaries.
const FIXTURES: &[(Isa, u32, &str)] = &[
    (Isa::Arm, 0xe0432491, "umaal r2,r3,r1,r4"),
    (Isa::Arm, 0xe1012043, "crc32b r2,r1,r3"),
    (Isa::Arm, 0xe1212043, "crc32h r2,r1,r3"),
    (Isa::Arm, 0xe1412043, "crc32w r2,r1,r3"),
    (Isa::Arm, 0xe1012243, "crc32cb r2,r1,r3"),
    (Isa::Arm, 0xe1212243, "crc32ch r2,r1,r3"),
    (Isa::Arm, 0xe1412243, "crc32cw r2,r1,r3"),
    (Isa::Arm, 0xe0e120b0, "strht r2,[r1],#0"),
    (Isa::Arm, 0xe0e121b1, "strht r2,[r1],#17"),
    (Isa::Arm, 0xe06121b1, "strht r2,[r1],#-17"),
    (Isa::Arm, 0xe0e12fbf, "strht r2,[r1],#255"),
    (Isa::Arm, 0xe0612fbf, "strht r2,[r1],#-255"),
    (Isa::Arm, 0xe0a120b3, "strht r2,[r1],r3"),
    (Isa::Arm, 0xe02120b3, "strht r2,[r1],-r3"),
    (Isa::Arm, 0xe0f120b0, "ldrht r2,[r1],#0"),
    (Isa::Arm, 0xe0f121b1, "ldrht r2,[r1],#17"),
    (Isa::Arm, 0xe07121b1, "ldrht r2,[r1],#-17"),
    (Isa::Arm, 0xe0f12fbf, "ldrht r2,[r1],#255"),
    (Isa::Arm, 0xe0712fbf, "ldrht r2,[r1],#-255"),
    (Isa::Arm, 0xe0b120b3, "ldrht r2,[r1],r3"),
    (Isa::Arm, 0xe03120b3, "ldrht r2,[r1],-r3"),
    (Isa::Arm, 0xe0f120d0, "ldrsbt r2,[r1],#0"),
    (Isa::Arm, 0xe0f121d1, "ldrsbt r2,[r1],#17"),
    (Isa::Arm, 0xe07121d1, "ldrsbt r2,[r1],#-17"),
    (Isa::Arm, 0xe0f12fdf, "ldrsbt r2,[r1],#255"),
    (Isa::Arm, 0xe0712fdf, "ldrsbt r2,[r1],#-255"),
    (Isa::Arm, 0xe0b120d3, "ldrsbt r2,[r1],r3"),
    (Isa::Arm, 0xe03120d3, "ldrsbt r2,[r1],-r3"),
    (Isa::Arm, 0xe0f120f0, "ldrsht r2,[r1],#0"),
    (Isa::Arm, 0xe0f121f1, "ldrsht r2,[r1],#17"),
    (Isa::Arm, 0xe07121f1, "ldrsht r2,[r1],#-17"),
    (Isa::Arm, 0xe0f12fff, "ldrsht r2,[r1],#255"),
    (Isa::Arm, 0xe0712fff, "ldrsht r2,[r1],#-255"),
    (Isa::Arm, 0xe0b120f3, "ldrsht r2,[r1],r3"),
    (Isa::Arm, 0xe03120f3, "ldrsht r2,[r1],-r3"),
    (Isa::Arm, 0xe8c1000c, "stmia r1,{r2,r3}^"),
    (Isa::Arm, 0xe9c1000c, "stmib r1,{r2,r3}^"),
    (Isa::Arm, 0xe841000c, "stmda r1,{r2,r3}^"),
    (Isa::Arm, 0xe941000c, "stmdb r1,{r2,r3}^"),
    (Isa::Arm, 0xe8d1000c, "ldmia r1,{r2,r3}^"),
    (Isa::Arm, 0xe9d1000c, "ldmib r1,{r2,r3}^"),
    (Isa::Arm, 0xe851000c, "ldmda r1,{r2,r3}^"),
    (Isa::Arm, 0xe951000c, "ldmdb r1,{r2,r3}^"),
    (Isa::Arm, 0xe8f18004, "ldmia r1!,{r2,pc}^"),
    (Isa::Arm, 0xe9f18004, "ldmib r1!,{r2,pc}^"),
    (Isa::Arm, 0xe8718004, "ldmda r1!,{r2,pc}^"),
    (Isa::Arm, 0xe9718004, "ldmdb r1!,{r2,pc}^"),
    (Isa::Thumb, 0xfbe12364, "umaal r2,r3,r1,r4"),
    (Isa::Thumb, 0xfac1f283, "crc32b r2,r1,r3"),
    (Isa::Thumb, 0xfac1f293, "crc32h r2,r1,r3"),
    (Isa::Thumb, 0xfac1f2a3, "crc32w r2,r1,r3"),
    (Isa::Thumb, 0xfad1f283, "crc32cb r2,r1,r3"),
    (Isa::Thumb, 0xfad1f293, "crc32ch r2,r1,r3"),
    (Isa::Thumb, 0xfad1f2a3, "crc32cw r2,r1,r3"),
    (Isa::Thumb, 0xf8212e00, "strht r2,[r1,#0]"),
    (Isa::Thumb, 0xf8212e11, "strht r2,[r1,#17]"),
    (Isa::Thumb, 0xf8212eff, "strht r2,[r1,#255]"),
    (Isa::Thumb, 0xf8312e00, "ldrht r2,[r1,#0]"),
    (Isa::Thumb, 0xf8312e11, "ldrht r2,[r1,#17]"),
    (Isa::Thumb, 0xf8312eff, "ldrht r2,[r1,#255]"),
    (Isa::Thumb, 0xf9112e00, "ldrsbt r2,[r1,#0]"),
    (Isa::Thumb, 0xf9112e11, "ldrsbt r2,[r1,#17]"),
    (Isa::Thumb, 0xf9112eff, "ldrsbt r2,[r1,#255]"),
    (Isa::Thumb, 0xf9312e00, "ldrsht r2,[r1,#0]"),
    (Isa::Thumb, 0xf9312e11, "ldrsht r2,[r1,#17]"),
    (Isa::Thumb, 0xf9312eff, "ldrsht r2,[r1,#255]"),
    (Isa::Thumb, 0xf8412e00, "strt r2,[r1,#0]"),
    (Isa::Thumb, 0xf8412e11, "strt r2,[r1,#17]"),
    (Isa::Thumb, 0xf8412eff, "strt r2,[r1,#255]"),
    (Isa::Thumb, 0xf8512e00, "ldrt r2,[r1,#0]"),
    (Isa::Thumb, 0xf8512e11, "ldrt r2,[r1,#17]"),
    (Isa::Thumb, 0xf8512eff, "ldrt r2,[r1,#255]"),
    (Isa::Thumb, 0xf8012e00, "strbt r2,[r1,#0]"),
    (Isa::Thumb, 0xf8012e11, "strbt r2,[r1,#17]"),
    (Isa::Thumb, 0xf8012eff, "strbt r2,[r1,#255]"),
    (Isa::Thumb, 0xf8112e00, "ldrbt r2,[r1,#0]"),
    (Isa::Thumb, 0xf8112e11, "ldrbt r2,[r1,#17]"),
    (Isa::Thumb, 0xf8112eff, "ldrbt r2,[r1,#255]"),
    (Isa::Thumb, 0xf0610200, "orn r2,r1,#0"),
    (Isa::Thumb, 0xf0610201, "orn r2,r1,#1"),
    (Isa::Thumb, 0xf06102ff, "orn r2,r1,#255"),
    (Isa::Thumb, 0xf06122ff, "orn r2,r1,#4278255360"),
    (Isa::Thumb, 0xf06112ff, "orn r2,r1,#16711935"),
    (Isa::Thumb, 0xf06132ff, "orn r2,r1,#4294967295"),
    (Isa::Thumb, 0xf0614200, "orn r2,r1,#2147483648"),
    (Isa::Thumb, 0xea610203, "orn r2,r1,r3"),
    (Isa::Thumb, 0xea610243, "orn r2,r1,r3,lsl #1"),
    (Isa::Thumb, 0xea612203, "orn r2,r1,r3,lsl #8"),
    (Isa::Thumb, 0xea6172c3, "orn r2,r1,r3,lsl #31"),
    (Isa::Thumb, 0xea610253, "orn r2,r1,r3,lsr #1"),
    (Isa::Thumb, 0xea612213, "orn r2,r1,r3,lsr #8"),
    (Isa::Thumb, 0xea6172d3, "orn r2,r1,r3,lsr #31"),
    (Isa::Thumb, 0xea610263, "orn r2,r1,r3,asr #1"),
    (Isa::Thumb, 0xea612223, "orn r2,r1,r3,asr #8"),
    (Isa::Thumb, 0xea6172e3, "orn r2,r1,r3,asr #31"),
    (Isa::Thumb, 0xea610273, "orn r2,r1,r3,ror #1"),
    (Isa::Thumb, 0xea612233, "orn r2,r1,r3,ror #8"),
    (Isa::Thumb, 0xea6172f3, "orn r2,r1,r3,ror #31"),
    (Isa::Thumb, 0xea610233, "orn r2,r1,r3,rrx"),
    (Isa::Thumb, 0xea610223, "orn r2,r1,r3,asr #32"),
    (Isa::Thumb, 0xea610213, "orn r2,r1,r3,lsr #32"),
    (Isa::Thumb, 0xf0710200, "orns r2,r1,#0"),
    (Isa::Thumb, 0xf0710201, "orns r2,r1,#1"),
    (Isa::Thumb, 0xf07102ff, "orns r2,r1,#255"),
    (Isa::Thumb, 0xf07122ff, "orns r2,r1,#4278255360"),
    (Isa::Thumb, 0xf07112ff, "orns r2,r1,#16711935"),
    (Isa::Thumb, 0xf07132ff, "orns r2,r1,#4294967295"),
    (Isa::Thumb, 0xf0714200, "orns r2,r1,#2147483648"),
    (Isa::Thumb, 0xea710203, "orns r2,r1,r3"),
    (Isa::Thumb, 0xea710243, "orns r2,r1,r3,lsl #1"),
    (Isa::Thumb, 0xea712203, "orns r2,r1,r3,lsl #8"),
    (Isa::Thumb, 0xea7172c3, "orns r2,r1,r3,lsl #31"),
    (Isa::Thumb, 0xea710253, "orns r2,r1,r3,lsr #1"),
    (Isa::Thumb, 0xea712213, "orns r2,r1,r3,lsr #8"),
    (Isa::Thumb, 0xea7172d3, "orns r2,r1,r3,lsr #31"),
    (Isa::Thumb, 0xea710263, "orns r2,r1,r3,asr #1"),
    (Isa::Thumb, 0xea712223, "orns r2,r1,r3,asr #8"),
    (Isa::Thumb, 0xea7172e3, "orns r2,r1,r3,asr #31"),
    (Isa::Thumb, 0xea710273, "orns r2,r1,r3,ror #1"),
    (Isa::Thumb, 0xea712233, "orns r2,r1,r3,ror #8"),
    (Isa::Thumb, 0xea7172f3, "orns r2,r1,r3,ror #31"),
    (Isa::Thumb, 0xea710233, "orns r2,r1,r3,rrx"),
    (Isa::Thumb, 0xea710223, "orns r2,r1,r3,asr #32"),
    (Isa::Thumb, 0xea710213, "orns r2,r1,r3,lsr #32"),
];

#[test]
fn llvm_fixture_decode_format_fresh_semantic_encode_and_edits() {
    for &(isa, word, assembly) in FIXTURES {
        let i = decode(word, isa);
        assert!(!i.is_invalid(), "{word:08x} {assembly}");
        let name = assembly.split_whitespace().next().unwrap();
        assert_eq!(
            i.mnemonic().name(),
            if name == "orns" { "orn" } else { name },
            "{assembly}"
        );
        assert_eq!(i.sets_flags(), name == "orns");
        assert_eq!(i.encode(), Ok(word), "{assembly}");
        let mut text = String::new();
        Formatter::new().format(&i, &mut text).unwrap();
        assert!(text.starts_with(name), "{text}");
        if assembly.ends_with('^') {
            assert!(text.ends_with('^'), "{text}");
        }
        let mut fresh = Instruction::new(isa, i.mnemonic(), i.ip());
        assert!(fresh.set_len(4));
        for &op in i.operands() {
            assert!(fresh.push_op(op));
        }
        fresh.set_flags(i.sets_flags());
        assert_eq!(fresh.encode(), Ok(word), "fresh {assembly}");
        if matches!(i.op(0), O::Register(_)) {
            assert!(fresh.set_op_register(0, R::R7));
            let edited = fresh.encode().unwrap();
            assert_ne!(edited, word);
            assert_eq!(decode(edited, isa).op(0), O::Register(R::R7));
        }
        if isa == Isa::Arm {
            let conditional = decode(word & 0x0fff_ffff | 0x1000_0000, isa);
            assert_eq!(conditional.condition(), Condition::Ne);
            assert_eq!(conditional.mnemonic(), i.mnemonic());
            assert_eq!(conditional.encode(), Ok(word & 0x0fff_ffff | 0x1000_0000));
        }
    }
}

#[test]
fn memory_modes_register_sign_and_userbank_are_preserved() {
    let immediate = decode(0xe0f1_21b1, Isa::Arm);
    assert_eq!(immediate.mnemonic(), M::Ldrht);
    match immediate.op(1) {
        O::Memory(m) => {
            assert_eq!(m.base, R::R1);
            assert_eq!(m.displacement, 17);
            assert_eq!(m.mode, IndexMode::PostIndex);
        }
        _ => panic!("missing memory"),
    }
    let register = decode(0xe031_20d3, Isa::Arm);
    assert_eq!(register.mnemonic(), M::Ldrsbt);
    match register.op(1) {
        O::Memory(m) => {
            assert_eq!(m.index, Some(R::R3));
            assert!(!m.add);
            assert_eq!(m.mode, IndexMode::PostIndex);
        }
        _ => panic!("missing memory"),
    }
    let thumb = decode(0xf831_2eff, Isa::Thumb);
    match thumb.op(1) {
        O::Memory(m) => {
            assert_eq!(m.displacement, 255);
            assert_eq!(m.mode, IndexMode::Offset);
        }
        _ => panic!("missing memory"),
    }
    let user = decode(0xe8c1_000c, Isa::Arm);
    assert_eq!(user.mnemonic(), M::Stmia);
    assert_eq!(user.op(1), O::UserRegisterList(12));
}

#[test]
fn crc_and_umaal_operand_shapes_and_orn_rrx() {
    let umaal = decode(0xe043_2491, Isa::Arm);
    assert_eq!(
        umaal.operands(),
        &[
            O::Register(R::R2),
            O::Register(R::R3),
            O::Register(R::R1),
            O::Register(R::R4)
        ]
    );
    let crc = decode(0xfad1_f2a3, Isa::Thumb);
    assert_eq!(crc.mnemonic(), M::Crc32cw);
    assert_eq!(
        crc.operands(),
        &[O::Register(R::R2), O::Register(R::R1), O::Register(R::R3)]
    );
    let orn = decode(0xea61_0233, Isa::Thumb);
    assert_eq!(
        orn.op(2),
        O::ShiftedRegister(R::R3, Shift::Immediate(S::Rrx, 0))
    );
}

#[test]
fn invalid_edits_fail_and_negative_zero_keeps_transfer_direction() {
    let mut crc = decode(0xe101_2043, Isa::Arm);
    assert!(crc.set_op(2, O::Register(R::Pc)));
    assert_eq!(crc.encode(), Err(EncodeError::InvalidOperand));
    let mut orn = decode(0xf061_0201, Isa::Thumb);
    assert!(orn.set_op_immediate(2, 0x1234_5678));
    assert_eq!(orn.encode(), Err(EncodeError::InvalidImmediate));
    let mut transfer = decode(0xf831_2e01, Isa::Thumb);
    assert!(transfer.set_memory_displacement64(-1));
    assert_eq!(transfer.encode(), Err(EncodeError::InvalidImmediate));
    let zero = decode(0xe071_20b0, Isa::Arm);
    assert_eq!(zero.mnemonic(), M::Ldrht);
    assert_eq!(zero.encode(), Ok(0xe071_20b0));
    let mut long = decode(0xe043_2491, Isa::Arm);
    assert!(long.set_op_register(1, R::R2));
    assert_eq!(long.encode(), Err(EncodeError::InvalidOperand));
}

#[test]
fn fresh_wide_shift_aliases_and_arm_adr_encode_architectural_forms() {
    for (mnemonic, amount, arm_word, thumb_word) in [
        (M::Lsl, 8, 0xe1a02403, 0xea4f2203),
        (M::Lsr, 32, 0xe1a02023, 0xea4f0213),
        (M::Asr, 32, 0xe1a02043, 0xea4f0223),
        (M::Ror, 8, 0xe1a02463, 0xea4f2233),
        (M::Rrx, 0, 0xe1a02063, 0xea4f0233),
    ] {
        for (isa, word) in [(Isa::Arm, arm_word), (Isa::Thumb, thumb_word)] {
            let mut i = Instruction::new(isa, mnemonic, 0);
            assert!(i.set_len(4));
            assert!(i.push_op(O::Register(R::R2)));
            assert!(i.push_op(O::Register(R::R3)));
            if mnemonic != M::Rrx {
                assert!(i.push_op(O::Immediate(amount)));
            }
            assert_eq!(i.encode(), Ok(word));
            let decoded = decode(word, isa);
            assert_eq!(decoded.mnemonic(), M::Mov);
            assert_eq!(decoded.op(0), O::Register(R::R2));
            i.set_flags(true);
            assert_eq!(i.encode(), Ok(word | 0x00100000));
        }
    }
    for (label, word) in [(0x1019, 0xe28f2011), (0x0ff7, 0xe24f2011)] {
        let mut adr = Instruction::new(Isa::Arm, M::Adr, 0x1000);
        assert!(adr.push_op(O::Register(R::R2)));
        assert!(adr.push_op(O::Label(label)));
        assert_eq!(adr.encode(), Ok(word));
    }
}

#[test]
fn thumb_lr_and_armv8_sp_boundaries_decode_and_fresh_encode() {
    // LLVM21 thumbv8a assembler fixtures. Arm A32/T32 ISA 2024-03 explicitly
    // removes the old R13 restrictions; LR14 is valid in all these operand fields.
    let fixtures: &[(u32, &str)] = &[
        (0xf3421e07, "sbfx lr,r2,#4,#8"),
        (0xf3c21e07, "ubfx lr,r2,#4,#8"),
        (0xf3621e0b, "bfi lr,r2,#4,#8"),
        (0xf34e1207, "sbfx r2,lr,#4,#8"),
        (0xf3ce1207, "ubfx r2,lr,#4,#8"),
        (0xf36e120b, "bfi r2,lr,#4,#8"),
        (0xf36f1e0b, "bfc lr,#4,#8"),
        (0xfa02fe03, "lsl.w lr,r2,r3"),
        (0xfa0ef203, "lsl.w r2,lr,r3"),
        (0xfa03f20e, "lsl.w r2,r3,lr"),
        (0xfa22fe03, "lsr.w lr,r2,r3"),
        (0xfa2ef203, "lsr.w r2,lr,r3"),
        (0xfa23f20e, "lsr.w r2,r3,lr"),
        (0xfa42fe03, "asr.w lr,r2,r3"),
        (0xfa4ef203, "asr.w r2,lr,r3"),
        (0xfa43f20e, "asr.w r2,r3,lr"),
        (0xfa62fe03, "ror.w lr,r2,r3"),
        (0xfa6ef203, "ror.w r2,lr,r3"),
        (0xfa63f20e, "ror.w r2,r3,lr"),
        (0xfb83e204, "smull lr,r2,r3,r4"),
        (0xfb832e04, "smull r2,lr,r3,r4"),
        (0xfb8e2304, "smull r2,r3,lr,r4"),
        (0xfb84230e, "smull r2,r3,r4,lr"),
        (0xfba3e204, "umull lr,r2,r3,r4"),
        (0xfba32e04, "umull r2,lr,r3,r4"),
        (0xfbae2304, "umull r2,r3,lr,r4"),
        (0xfba4230e, "umull r2,r3,r4,lr"),
        (0xfbc3e204, "smlal lr,r2,r3,r4"),
        (0xfbc32e04, "smlal r2,lr,r3,r4"),
        (0xfbce2304, "smlal r2,r3,lr,r4"),
        (0xfbc4230e, "smlal r2,r3,r4,lr"),
        (0xfbe3e204, "umlal lr,r2,r3,r4"),
        (0xfbe32e04, "umlal r2,lr,r3,r4"),
        (0xfbee2304, "umlal r2,r3,lr,r4"),
        (0xfbe4230e, "umlal r2,r3,r4,lr"),
        (0xf851202e, "ldr.w r2,[r1,lr,lsl #2]"),
        (0xf841202e, "str.w r2,[r1,lr,lsl #2]"),
        (0xf811202e, "ldrb.w r2,[r1,lr,lsl #2]"),
        (0xf801202e, "strb.w r2,[r1,lr,lsl #2]"),
        (0xf831202e, "ldrh.w r2,[r1,lr,lsl #2]"),
        (0xf821202e, "strh.w r2,[r1,lr,lsl #2]"),
        (0xf911202e, "ldrsb.w r2,[r1,lr,lsl #2]"),
        (0xf931202e, "ldrsh.w r2,[r1,lr,lsl #2]"),
        (0xe9d1e201, "ldrd lr,r2,[r1,#4]"),
        (0xe9d12e01, "ldrd r2,lr,[r1,#4]"),
        (0xe9c1e201, "strd lr,r2,[r1,#4]"),
        (0xe9c12e01, "strd r2,lr,[r1,#4]"),
        (0xfa92fe82, "rev.w lr,r2"),
        (0xfa9ef28e, "rev.w r2,lr"),
        (0xfa92fe92, "rev16.w lr,r2"),
        (0xfa9ef29e, "rev16.w r2,lr"),
        (0xfa92feb2, "revsh.w lr,r2"),
        (0xfa9ef2be, "revsh.w r2,lr"),
        (0xfa4ffe82, "sxtb.w lr,r2"),
        (0xfa4ff28e, "sxtb.w r2,lr"),
        (0xfa0ffe82, "sxth.w lr,r2"),
        (0xfa0ff28e, "sxth.w r2,lr"),
        (0xfa5ffe82, "uxtb.w lr,r2"),
        (0xfa5ff28e, "uxtb.w r2,lr"),
        (0xfa1ffe82, "uxth.w lr,r2"),
        (0xfa1ff28e, "uxth.w r2,lr"),
        (0xf3421d07, "sbfx sp,r2,#4,#8"),
        (0xf3c21d07, "ubfx sp,r2,#4,#8"),
        (0xf3621d0b, "bfi sp,r2,#4,#8"),
        (0xf34d1207, "sbfx r2,sp,#4,#8"),
        (0xf3cd1207, "ubfx r2,sp,#4,#8"),
        (0xf36d120b, "bfi r2,sp,#4,#8"),
        (0xf36f1d0b, "bfc sp,#4,#8"),
        (0xfa02fd03, "lsl.w sp,r2,r3"),
        (0xfa0df203, "lsl.w r2,sp,r3"),
        (0xfa03f20d, "lsl.w r2,r3,sp"),
        (0xfa22fd03, "lsr.w sp,r2,r3"),
        (0xfa2df203, "lsr.w r2,sp,r3"),
        (0xfa23f20d, "lsr.w r2,r3,sp"),
        (0xfa42fd03, "asr.w sp,r2,r3"),
        (0xfa4df203, "asr.w r2,sp,r3"),
        (0xfa43f20d, "asr.w r2,r3,sp"),
        (0xfa62fd03, "ror.w sp,r2,r3"),
        (0xfa6df203, "ror.w r2,sp,r3"),
        (0xfa63f20d, "ror.w r2,r3,sp"),
        (0xfb83d204, "smull sp,r2,r3,r4"),
        (0xfb832d04, "smull r2,sp,r3,r4"),
        (0xfb8d2304, "smull r2,r3,sp,r4"),
        (0xfb84230d, "smull r2,r3,r4,sp"),
        (0xfba3d204, "umull sp,r2,r3,r4"),
        (0xfba32d04, "umull r2,sp,r3,r4"),
        (0xfbad2304, "umull r2,r3,sp,r4"),
        (0xfba4230d, "umull r2,r3,r4,sp"),
        (0xfbc3d204, "smlal sp,r2,r3,r4"),
        (0xfbc32d04, "smlal r2,sp,r3,r4"),
        (0xfbcd2304, "smlal r2,r3,sp,r4"),
        (0xfbc4230d, "smlal r2,r3,r4,sp"),
        (0xfbe3d204, "umlal sp,r2,r3,r4"),
        (0xfbe32d04, "umlal r2,sp,r3,r4"),
        (0xfbed2304, "umlal r2,r3,sp,r4"),
        (0xfbe4230d, "umlal r2,r3,r4,sp"),
        (0xf851202d, "ldr.w r2,[r1,sp,lsl #2]"),
        (0xf841202d, "str.w r2,[r1,sp,lsl #2]"),
        (0xf811202d, "ldrb.w r2,[r1,sp,lsl #2]"),
        (0xf801202d, "strb.w r2,[r1,sp,lsl #2]"),
        (0xf831202d, "ldrh.w r2,[r1,sp,lsl #2]"),
        (0xf821202d, "strh.w r2,[r1,sp,lsl #2]"),
        (0xf911202d, "ldrsb.w r2,[r1,sp,lsl #2]"),
        (0xf931202d, "ldrsh.w r2,[r1,sp,lsl #2]"),
        (0xe9d1d201, "ldrd sp,r2,[r1,#4]"),
        (0xe9d12d01, "ldrd r2,sp,[r1,#4]"),
        (0xe9c1d201, "strd sp,r2,[r1,#4]"),
        (0xe9c12d01, "strd r2,sp,[r1,#4]"),
        (0xfa92fd82, "rev.w sp,r2"),
        (0xfa9df28d, "rev.w r2,sp"),
        (0xfa92fd92, "rev16.w sp,r2"),
        (0xfa9df29d, "rev16.w r2,sp"),
        (0xfa92fdb2, "revsh.w sp,r2"),
        (0xfa9df2bd, "revsh.w r2,sp"),
        (0xfa4ffd82, "sxtb.w sp,r2"),
        (0xfa4ff28d, "sxtb.w r2,sp"),
        (0xfa0ffd82, "sxth.w sp,r2"),
        (0xfa0ff28d, "sxth.w r2,sp"),
        (0xfa5ffd82, "uxtb.w sp,r2"),
        (0xfa5ff28d, "uxtb.w r2,sp"),
        (0xfa1ffd82, "uxth.w sp,r2"),
        (0xfa1ff28d, "uxth.w r2,sp"),
        (0xfa92fea2, "rbit lr,r2"),
        (0xfa9ef2ae, "rbit r2,lr"),
        (0xfab2fe82, "clz lr,r2"),
        (0xfabef28e, "clz r2,lr"),
        (0xfa92fda2, "rbit sp,r2"),
        (0xfa9df2ad, "rbit r2,sp"),
        (0xfab2fd82, "clz sp,r2"),
        (0xfabdf28d, "clz r2,sp"),
    ];
    for &(word, assembly) in fixtures {
        let i = decode(word, Isa::Thumb);
        assert!(!i.is_invalid(), "{assembly}: {word:08x}");
        assert_eq!(i.len(), 4, "{assembly}");
        let mut fresh = Instruction::new(Isa::Thumb, i.mnemonic(), i.ip());
        assert!(fresh.set_len(4));
        fresh.set_flags(i.sets_flags());
        for &op in i.operands() {
            assert!(fresh.push_op(op));
        }
        assert_eq!(fresh.encode(), Ok(word), "fresh {assembly}");
    }
    // PC and duplicate destination restrictions survive the R13 relaxation.
    for word in [0xf34e1f07, 0xf34f1207, 0xfa02f20f, 0xfb83ee04, 0xfa92fe83] {
        assert!(decode(word, Isa::Thumb).is_invalid(), "reserved {word:08x}");
    }
}
