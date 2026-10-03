use fARM64::arm32::{
    Decoder, DecoderOptions, Feature as F, FeatureSet, Formatter, IndexMode, Instruction,
    Operand as O, Profile, Register as R, SystemRegister as S,
};
use fARM64::{Condition, EncodeError, OpAccess as A};
fn thumb(word: u32) -> Instruction {
    let bytes = [
        (word >> 16) as u8,
        (word >> 24) as u8,
        word as u8,
        (word >> 8) as u8,
    ];
    Decoder::new(
        &bytes,
        0x1000,
        DecoderOptions {
            profile: Profile::Microcontroller,
            ..DecoderOptions::THUMB
        },
    )
    .decode()
}
// LLVM21 thumbv8.1m.main +pacbti,+mve,+fp-armv8d16sp independent fixtures.
const FIXTURES:&[(u32,&str)]=&[
    (0xf3af801d,"pac r12, lr, sp"),(0xf3af802d,"aut r12, lr, sp"),
    (0xf3af800d,"pacbti r12, lr, sp"),(0xf3af800f,"bti"),
    (0xfb61f002,"pacg r0, r1, r2"),(0xfb543f05,"autg r3, r4, r5"),
    (0xfb510f12,"bxaut r0, r1, r2"),
    (0xed902f84,"vldr fpscr, [r0, #0x10]"),
    (0xed214f85,"vstr fpscr_nzcvqc, [r1, #-0x14]!"),
    (0xecf28f82,"vldr vpr, [r2], #0x8"),
    (0xedcdaf80,"vstr p0, [sp]"),
    (0xedd3ef83,"vldr fpcxts, [r3, #0xc]"),
    (0xedc4cf80,"vstr fpcxtns, [r4]"),
    (0xec9f0a00,"vscclrm {vpr}"),
    (0xec9f0a04,"vscclrm {s0, s1, s2, s3, vpr}"),
    (0xec9f1b06,"vscclrm {d1, d2, d3, vpr}"),
    (0xecdffa21,"vscclrm {s31, d16, d17, d18, d19, d20, d21, d22, d23, d24, d25, d26, d27, d28, d29, d30, d31, vpr}"),
];
#[test]
fn lazy_fp_context_encodings_rebuild_and_reject_reserved_neighbors() {
    use fARM64::arm32::{Isa, Mnemonic as M, VectorElement as E};
    // Independent LLVM21 +8msecext fixtures, DDI0553B.s C2.4.367/368.
    for (base, m) in [(0xec300a00, M::Vlldm), (0xec200a00, M::Vlstm)] {
        for count in [16, 32] {
            for n in 0..15 {
                let word = base | (n << 16) | if count == 32 { 128 } else { 0 };
                let i = thumb(word);
                assert_eq!(i.mnemonic(), m, "{word:08x}");
                assert_eq!(i.encode().unwrap(), word);
                let mut fresh = Instruction::new(Isa::Thumb, m, 0x1000);
                fresh.set_profile(Profile::Microcontroller);
                fresh.push_op(O::Register(R::from_u8(n as u8).unwrap()));
                fresh.push_op(O::VectorList {
                    first: R::D0,
                    count,
                    element: E::None,
                    lanes: 0,
                    lane: None,
                    stride: 1,
                    all_lanes: false,
                });
                assert_eq!(fresh.encode().unwrap(), word);
                assert!(i
                    .required_features()
                    .contains_all(FeatureSet::BASE.with(F::Security).with(F::MMain)));
            }
        }
        assert!(thumb(base | 0xf0000).is_invalid());
        for word in [base | 1, base | 0x100, base | 0x400000, base | 0x1000000] {
            assert_ne!(thumb(word).mnemonic(), m, "{word:08x}");
        }
        let mut i = thumb(base);
        i.set_condition(Condition::Ne);
        assert!(i.encode().is_err());
        i.set_in_it_block(true);
        assert_eq!(i.encode().unwrap(), base);
    }
}
#[test]
fn lazy_context_analysis_tracks_conditional_regions_and_real_registers() {
    use fARM64::arm32::Mnemonic as M;
    for base in [0xec330a00, 0xec230a00] {
        for high in [false, true] {
            let i = thumb(base | if high { 128 } else { 0 });
            let info = i.info();
            let memory = info.used_memory();
            let load = i.mnemonic() == M::Vlldm;
            assert_eq!(memory.len(), if high { 5 } else { 4 });
            for (index, (offset, size)) in [(0, 64), (0x40, 4), (0x44, 4), (0x48, 64), (0x88, 128)]
                .iter()
                .enumerate()
                .take(memory.len())
            {
                assert_eq!(memory[index].base, R::R3);
                assert_eq!(memory[index].displacement, *offset);
                assert_eq!(memory[index].size_bytes, *size);
                assert_eq!(memory[index].mode, IndexMode::Offset);
                assert_eq!(
                    memory[index].access,
                    if load { A::CondRead } else { A::CondWrite }
                );
            }
            assert!(info
                .used_registers()
                .iter()
                .any(|r| r.register == R::R3 && r.access == A::Read));
            assert!(info.used_registers().iter().all(|r| r.register.class()
                != fARM64::arm32::RegisterClass::ScalarFloat
                || r.register.number() < 16));
            for n in 0..16 {
                assert!(info
                    .used_registers()
                    .iter()
                    .any(|r| r.register == R::d(n).unwrap()
                        && r.access == if load { A::CondWrite } else { A::ReadWrite }));
            }
            assert!(info
                .used_system_registers()
                .iter()
                .any(|r| r.register == S::Fpccr && r.access == A::ReadWrite));
            if !load {
                assert!(info
                    .used_system_registers()
                    .iter()
                    .any(|r| r.register == S::Fpcar && r.access == A::CondWrite));
            }
            assert_eq!(i.flag_access().written, 0);
            let bytes = [
                (i.word() >> 16) as u8,
                (i.word() >> 24) as u8,
                i.word() as u8,
                (i.word() >> 8) as u8,
            ];
            let without_high_bank = DecoderOptions {
                profile: Profile::Microcontroller,
                features: FeatureSet::ALL.without(F::FpD32),
                ..DecoderOptions::THUMB
            };
            assert!(!Decoder::new(&bytes, 0, without_high_bank)
                .decode()
                .is_invalid());
            let no_fp_or_mve = DecoderOptions {
                profile: Profile::Microcontroller,
                features: FeatureSet::BASE
                    .with(F::Thumb)
                    .with(F::Thumb2)
                    .with(F::MMain)
                    .with(F::Security),
                ..DecoderOptions::THUMB
            };
            let nop_compatible = Decoder::new(&bytes, 0, no_fp_or_mve).decode();
            assert!(!nop_compatible.is_invalid());
            assert_eq!(nop_compatible.encode().unwrap(), i.word());
        }
    }
}
#[test]
fn llvm_fp_system_and_authentication_fixtures_format_and_rebuild() {
    for &(word, text) in FIXTURES {
        let i = thumb(word);
        assert!(!i.is_invalid(), "{word:08x}");
        let mut output = String::new();
        Formatter::new().format(&i, &mut output).unwrap();
        assert_eq!(output, text, "{word:08x}");
        assert_eq!(i.encode().unwrap(), word);
    }
}
#[test]
fn every_fp_system_register_and_address_mode_has_semantic_encoding() {
    for (number, register) in [
        (1, S::Fpscr),
        (2, S::FpscrNzcvqc),
        (12, S::Vpr),
        (13, S::P0),
        (14, S::FpcxtNs),
        (15, S::FpcxtS),
    ] {
        for load in [false, true] {
            for (pre, wb, mode) in [
                (true, false, IndexMode::Offset),
                (true, true, IndexMode::PreIndex),
                (false, true, IndexMode::PostIndex),
            ] {
                for add in [false, true] {
                    let word = 0xec000f80
                        | ((load as u32) << 20)
                        | ((pre as u32) << 24)
                        | ((wb as u32) << 21)
                        | ((add as u32) << 23)
                        | (number & 8) << 19
                        | (number & 7) << 13
                        | 127;
                    let i = thumb(word);
                    assert!(!i.is_invalid(), "{word:08x}");
                    assert_eq!(i.op(0), O::SystemRegister(register));
                    let O::Memory(mem) = i.op(1) else { panic!() };
                    assert_eq!(mem.mode, mode);
                    assert_eq!(mem.displacement, if add { 508 } else { -508 });
                    assert_eq!(i.encode().unwrap(), word);
                    assert_eq!(i.info().used_memory()[0].size_bytes, 4);
                    assert_eq!(
                        i.info().used_memory()[0].access,
                        if load { A::Read } else { A::Write }
                    );
                }
            }
        }
    }
}
#[test]
fn reserved_system_registers_list_edges_and_pac_registers_are_rejected() {
    for word in [
        0xed9f2f80, 0xed900f80, 0xed906f80, 0xed908f80, 0xed90af80, 0xedc00f80, 0xec9f0a41,
        0xec9f0a21, 0xec9f0b42, 0xec9f0b03, 0xfb51df02, 0xfb5f0f02, 0xfb510f0f, 0xfb5d0f12,
        0xfb51df12, 0xfb61fd02, 0xfb61ff02, 0xfb6ff002, 0xfb61f00f,
    ] {
        assert!(thumb(word).is_invalid(), "{word:08x}");
    }
    let mut i = thumb(0xedd3ef83);
    i.set_memory_displacement64(510);
    assert_eq!(i.encode(), Err(EncodeError::InvalidImmediate));
    i.set_memory_displacement64(-512);
    assert_eq!(i.encode(), Err(EncodeError::InvalidImmediate));
    let mut i = thumb(0xf3af801d);
    i.set_op_register(0, R::R11);
    assert_eq!(i.encode(), Err(EncodeError::InvalidOperand));
}
#[test]
fn pac_hints_are_nop_compatible_and_authentication_is_it_constrained() {
    for word in [0xf3af801d, 0xf3af800d, 0xf3af802d, 0xf3af800f] {
        let i = thumb(word);
        assert!(i.required_features().contains(F::MMain));
        assert!(!i.required_features().contains(F::PacBti));
        let mut i = i;
        i.set_in_it_block(true);
        i.set_last_in_it(true);
        i.set_condition(Condition::Eq);
        assert_eq!(i.encode(), Err(EncodeError::InvalidOperand));
    }
    let mut i = thumb(0xfb510f12);
    i.set_in_it_block(true);
    i.set_condition(Condition::Eq);
    assert_eq!(i.encode(), Err(EncodeError::InvalidOperand));
    i.set_last_in_it(true);
    assert_eq!(i.encode().unwrap(), 0xfb510f12);
    for word in [0xfb61f002, 0xfb543f05, 0xfb510f12] {
        let i = thumb(word);
        assert!(i.required_features().contains(F::PacBti));
        let bytes = [
            (word >> 16) as u8,
            (word >> 24) as u8,
            word as u8,
            (word >> 8) as u8,
        ];
        assert!(Decoder::new(
            &bytes,
            0,
            DecoderOptions {
                profile: Profile::Microcontroller,
                features: FeatureSet::ALL.without(F::PacBti),
                ..DecoderOptions::THUMB
            }
        )
        .decode()
        .is_invalid());
    }
}
#[test]
fn secure_clear_reports_register_writes_without_memory_or_arithmetic_flags() {
    let i = thumb(0xecdffa21);
    let info = i.info();
    assert!(info.used_memory().is_empty());
    assert_eq!(i.flag_access().written, 0);
    assert!(info
        .used_registers()
        .iter()
        .any(|u| u.register == R::S31 && u.access == A::Write));
    for n in 16..32 {
        assert!(info
            .used_registers()
            .iter()
            .any(|u| u.register == R::d(n).unwrap() && u.access == A::Write));
    }
    assert!(info
        .used_system_registers()
        .iter()
        .any(|u| u.register == S::Vpr && u.access == A::Write));
    assert!(i.required_features().contains(F::Security));
    assert!(!i.required_features().contains(F::Vfp));
    assert_eq!(thumb(0xfb543f05).info().op_access(0), A::Read);
    assert_eq!(thumb(0xfb61f002).info().op_access(0), A::Write);
}

#[test]
fn context_transfers_expose_implicit_control_and_default_state() {
    for (word, control, fpscr, default) in [
        (0xedd3ef83, A::ReadWrite, A::Write, A::None),
        (0xedc3ef80, A::ReadWrite, A::ReadWrite, A::Read),
        (0xedc4cf80, A::Read, A::ReadWrite, A::Read),
    ] {
        let info = thumb(word).info();
        for (register, access) in [
            (S::Control, control),
            (S::Fpscr, fpscr),
            (S::FpdscrNs, default),
        ] {
            let actual = info
                .used_system_registers()
                .iter()
                .find(|u| u.register == register)
                .map_or(A::None, |u| u.access);
            assert_eq!(actual, access, "{word:08x} {register:?}");
        }
    }
}

#[test]
fn empty_double_clear_and_fresh_construction_preserve_semantics() {
    let double = thumb(0xec9f0b00);
    assert!(!double.is_invalid());
    assert_eq!(double.encode().unwrap(), 0xec9f0b00);
    assert!(double.info().used_memory().is_empty());
    for &(word, _) in FIXTURES {
        let decoded = thumb(word);
        let mut fresh =
            Instruction::new(fARM64::arm32::Isa::Thumb, decoded.mnemonic(), decoded.ip());
        fresh.set_profile(Profile::Microcontroller);
        for operand in decoded.operands() {
            fresh.push_op(*operand);
        }
        assert_eq!(fresh.word(), 0);
        assert_eq!(fresh.encode().unwrap(), word);
    }
}
#[cfg(feature = "no-alloc-audit")]
mod allocation {
    use super::*;
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;
    thread_local! {static TRACK:Cell<bool>=const{Cell::new(false)};static COUNT:Cell<usize>=const{Cell::new(0)};}
    struct Audit;
    unsafe impl GlobalAlloc for Audit {
        unsafe fn alloc(&self, l: Layout) -> *mut u8 {
            if TRACK.with(Cell::get) {
                COUNT.with(|n| n.set(n.get() + 1));
            }
            unsafe { System.alloc(l) }
        }
        unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
            unsafe { System.dealloc(p, l) }
        }
    }
    #[global_allocator]
    static ALLOCATOR: Audit = Audit;
    struct Sink;
    impl std::fmt::Write for Sink {
        fn write_str(&mut self, _: &str) -> std::fmt::Result {
            Ok(())
        }
    }
    #[test]
    fn fp_system_decode_encode_analysis_format_allocate_nothing() {
        COUNT.with(|n| n.set(0));
        TRACK.with(|v| v.set(true));
        for &(word, _) in FIXTURES {
            let i = thumb(word);
            std::hint::black_box(i.encode().unwrap());
            std::hint::black_box(i.info());
            Formatter::new().format(&i, &mut Sink).unwrap();
        }
        for word in [0xec300a00, 0xec300a80, 0xec200a00, 0xec200a80] {
            let i = thumb(word);
            std::hint::black_box(i.encode().unwrap());
            std::hint::black_box(i.info());
            Formatter::new().format(&i, &mut Sink).unwrap();
        }
        TRACK.with(|v| v.set(false));
        assert_eq!(COUNT.with(Cell::get), 0);
    }
}
