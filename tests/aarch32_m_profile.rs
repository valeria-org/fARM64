use fARM64::arm32::{
    Decoder, DecoderOptions, Formatter, Instruction, Isa, Mnemonic as M, Operand as O, Profile,
    Register as R, SystemRegister as S,
};
use fARM64::{Condition, EncodeError};
fn thumb(word: u32, ip: u32) -> Instruction {
    let bytes = if word <= 0xffff {
        [word as u8, (word >> 8) as u8, 0, 0]
    } else {
        [
            (word >> 16) as u8,
            (word >> 24) as u8,
            word as u8,
            (word >> 8) as u8,
        ]
    };
    let n = if word <= 0xffff { 2 } else { 4 };
    Decoder::new(
        &bytes[..n],
        ip,
        DecoderOptions {
            profile: Profile::Microcontroller,
            ..DecoderOptions::THUMB
        },
    )
    .decode()
}
// Encodings independently assembled by LLVM 21 thumbv8.1m.main +dsp,+lob.
const FIXTURES: &[(u32, &str)] = &[
    (0xf3ef800a, "mrs r0, msplim"),
    (0xf3ef800b, "mrs r0, psplim"),
    (0xf3ef8088, "mrs r0, msp_ns"),
    (0xf3ef8089, "mrs r0, psp_ns"),
    (0xf3ef808a, "mrs r0, msplim_ns"),
    (0xf3ef808b, "mrs r0, psplim_ns"),
    (0xf3ef8090, "mrs r0, primask_ns"),
    (0xf3ef8091, "mrs r0, basepri_ns"),
    (0xf3ef8093, "mrs r0, faultmask_ns"),
    (0xf3ef8094, "mrs r0, control_ns"),
    (0xf3ef8098, "mrs r0, sp_ns"),
    (0xf3808400, "msr apsr_g, r0"),
    (0xf3828c00, "msr apsr_nzcvqg, r2"),
    (0xe97fe97f, "sg"),
    (0x471c, "bxns r3"),
    (0x47f4, "blxns lr"),
    (0xe842f100, "tt r1, r2"),
    (0xe844f340, "ttt r3, r4"),
    (0xe846f580, "tta r5, r6"),
    (0xe848f7c0, "ttat r7, r8"),
    (0xe89fd00f, "clrm {r0, r1, r2, r3, r12, lr, apsr}"),
    (0xf041e001, "dls lr, r1"),
];
#[test]
fn llvm_m_profile_fixtures_format_and_rebuild() {
    for &(word, text) in FIXTURES {
        let i = thumb(word, 0x1000);
        assert!(!i.is_invalid(), "{word:08x}");
        let mut output = String::new();
        Formatter::new().format(&i, &mut output).unwrap();
        assert_eq!(output, text, "{word:08x}");
        assert_eq!(i.encode().unwrap(), word, "{text}");
    }
}
#[test]
fn every_special_register_has_semantic_read_and_write_encoding() {
    for (sys, s) in [
        (10, S::Msplim),
        (11, S::Psplim),
        (0x88, S::MspNs),
        (0x89, S::PspNs),
        (0x8a, S::MsplimNs),
        (0x8b, S::PsplimNs),
        (0x90, S::PrimaskNs),
        (0x91, S::BasepriNs),
        (0x93, S::FaultmaskNs),
        (0x94, S::ControlNs),
        (0x98, S::SpNs),
    ] {
        let i = thumb(0xf3ef8000 | sys, 0);
        assert_eq!(i.op(1), O::SystemRegister(s));
        assert_eq!(i.encode().unwrap(), 0xf3ef8000 | sys);
        let i = thumb(0xf3868800 | sys, 0);
        assert_eq!(i.op(0), O::SystemRegister(s));
        assert_eq!(i.encode().unwrap(), 0xf3868800 | sys);
    }
    for sys in (0x20..=0x27).chain(0xa0..=0xa7) {
        let s = S::PacKey {
            unprivileged: sys & 4 != 0,
            non_secure: sys & 0x80 != 0,
            index: (sys & 3) as u8,
        };
        let i = thumb(0xf3ef8100 | sys, 0);
        assert_eq!(i.op(1), O::SystemRegister(s));
        assert_eq!(i.encode().unwrap(), 0xf3ef8100 | sys);
        let i = thumb(0xf3828800 | sys, 0);
        assert_eq!(i.op(0), O::SystemRegister(s));
        assert_eq!(i.encode().unwrap(), 0xf3828800 | sys);
    }
    for sys in 0..=3 {
        for mask in 1..=3 {
            let word = 0xf3818000 | mask << 10 | sys;
            let i = thumb(word, 0);
            assert!(!i.is_invalid());
            assert_eq!(i.encode().unwrap(), word);
        }
    }
}
#[test]
fn loop_labels_relocate_and_keep_operand_arity() {
    for (word, offset) in [
        (0xf042c001, 0),
        (0xf042c801, 2),
        (0xf042c009, 16),
        (0xf042cbff, 2046),
        (0xf042c401, 2048),
        (0xf042cfff, 4094),
    ] {
        let mut i = thumb(word, 0x1000);
        assert_eq!(i.mnemonic(), M::Wls);
        assert_eq!(i.op(2), O::Label(0x1004 + offset));
        assert_eq!(i.encode().unwrap(), word);
        i.set_ip(0x1002);
        if offset == 0 {
            assert_eq!(i.encode(), Err(EncodeError::InvalidImmediate));
        } else {
            assert_eq!(
                thumb(i.encode().unwrap(), 0x1002).op(2),
                O::Label(0x1004 + offset)
            );
        }
        for forever in [false, true] {
            let word = (word & 0x0000ffff) | if forever { 0xf02f0000 } else { 0xf00f0000 };
            let mut end = thumb(word, 0x2000);
            assert_eq!(end.mnemonic(), M::Le);
            let n = if forever { 0 } else { 1 };
            assert_eq!(end.op(n), O::Label(0x2004 - offset));
            assert_eq!(end.encode().unwrap(), word);
            end.set_ip(0x2002);
            if offset == 4094 {
                assert_eq!(end.encode(), Err(EncodeError::InvalidImmediate));
            } else {
                assert_eq!(
                    thumb(end.encode().unwrap(), 0x2002).op(n),
                    O::Label(0x2004 - offset)
                );
            }
        }
    }
}
#[test]
fn reserved_registers_and_fields_remain_invalid() {
    for word in [
        0xf3ef8d0a, 0xf3ef8f0a, 0xf3ed800a, 0xf3ef8092, 0xf3ef808c, 0xf38d880a, 0xf38f880a,
        0xf380800a, 0xf380840a, 0xe84ff100, 0xe842fd00, 0xe842ff00, 0xe842f001, 0xe89f2001,
        0xe89f0000, 0xf04de001, 0xf04fe001, 0xf04dc009, 0xf04fc009, 0x476c, 0x477c, 0x47ec, 0x47fc,
    ] {
        assert!(thumb(word, 0).is_invalid(), "{word:08x}");
    }
    let mut i = thumb(0xf042c009, 0x1000);
    i.set_near_branch_target(0x1005);
    assert_eq!(i.encode(), Err(EncodeError::InvalidImmediate));
    let mut i = thumb(0xe842f100, 0);
    i.set_op_register(0, R::Sp);
    assert_eq!(i.encode(), Err(EncodeError::InvalidOperand));
}
#[test]
fn loop_it_rejection_and_unconditional_gateway_follow_architecture() {
    for word in [0xf041e001, 0xf042c009, 0xf00fc009, 0xf02fc009] {
        let mut i = thumb(word, 0);
        i.set_in_it_block(true);
        i.set_condition(Condition::Eq);
        assert_eq!(i.encode(), Err(EncodeError::InvalidOperand));
        let bytes = [
            0x08,
            0xbf,
            (word >> 16) as u8,
            (word >> 24) as u8,
            word as u8,
            (word >> 8) as u8,
        ];
        let mut d = Decoder::new(
            &bytes,
            0,
            DecoderOptions {
                profile: Profile::Microcontroller,
                ..DecoderOptions::THUMB
            },
        );
        assert_eq!(d.decode().mnemonic(), M::It);
        assert!(d.decode().is_invalid());
    }
    let bytes = [0x08, 0xbf, 0x7f, 0xe9, 0x7f, 0xe9];
    let mut d = Decoder::new(
        &bytes,
        0,
        DecoderOptions {
            profile: Profile::Microcontroller,
            ..DecoderOptions::THUMB
        },
    );
    d.decode();
    let i = d.decode();
    assert_eq!(i.mnemonic(), M::Sg);
    assert_eq!(i.condition(), Condition::Al);
    assert_eq!(i.encode().unwrap(), 0xe97fe97f);
}
#[test]
fn fresh_instruction_encoding_does_not_need_original_word() {
    let mut i = Instruction::new(Isa::Thumb, M::Wls, 0x1000);
    i.set_profile(Profile::Microcontroller);
    i.push_op(O::Register(R::Lr));
    i.push_op(O::Register(R::R2));
    i.push_op(O::Label(0x1014));
    assert_eq!(i.encode().unwrap(), 0xf042c009);
    i.set_profile(Profile::Application);
    assert_eq!(i.encode(), Err(EncodeError::InvalidOperand));
}

#[test]
fn secure_register_branches_are_valid_only_in_final_it_slot() {
    for word in [0x471c, 0x47f4] {
        let mut i = thumb(word, 0);
        i.set_in_it_block(true);
        i.set_condition(Condition::Eq);
        assert_eq!(i.encode(), Err(EncodeError::InvalidOperand));
        i.set_last_in_it(true);
        assert_eq!(i.encode().unwrap(), word);
        for (mask, valid) in [(8, true), (4, false)] {
            let bytes = [mask, 0xbf, word as u8, (word >> 8) as u8];
            let mut d = Decoder::new(
                &bytes,
                0,
                DecoderOptions {
                    profile: Profile::Microcontroller,
                    ..DecoderOptions::THUMB
                },
            );
            d.decode();
            assert_eq!(!d.decode().is_invalid(), valid);
        }
    }
}

#[test]
fn profile_features_and_loop_analysis_follow_semantics() {
    use fARM64::arm32::{Feature as F, FeatureSet, FlagAccess};
    use fARM64::OpAccess as A;
    for (word, feature) in [
        (0xf041e001, F::LowOverheadBranch),
        (0xe89fd00f, F::MMain),
        (0xf3ef808a, F::Security),
        (0xf3ef8020, F::PacBti),
        (0xf3808400, F::Dsp),
    ] {
        let i = thumb(word, 0);
        assert!(i.required_features().contains(feature));
        let bytes = [
            (word >> 16) as u8,
            (word >> 24) as u8,
            word as u8,
            (word >> 8) as u8,
        ];
        let opts = DecoderOptions {
            profile: Profile::Microcontroller,
            features: FeatureSet::ALL.without(feature),
            ..DecoderOptions::THUMB
        };
        assert!(Decoder::new(&bytes, 0, opts).decode().is_invalid());
    }
    assert!(!thumb(0xe97fe97f, 0)
        .required_features()
        .contains(F::Security));
    assert_eq!(thumb(0xf041e001, 0).info().op_access(0), A::Write);
    assert_eq!(thumb(0xf042c009, 0).info().op_access(1), A::Read);
    assert_eq!(thumb(0xf00fc009, 0).info().op_access(0), A::ReadWrite);
    let bits = FlagAccess::NZCV | FlagAccess::Q | FlagAccess::GE;
    assert_eq!(thumb(0xf3ef8000, 0).flag_access().read, bits);
    assert_eq!(thumb(0xf3808400, 0).flag_access().written, FlagAccess::GE);
    assert_eq!(thumb(0xe89fd00f, 0).flag_access().written, bits);
    assert!(thumb(0xe89fd00f, 0).info().used_memory().is_empty());
}

#[cfg(feature = "no-alloc-audit")]
mod allocation {
    use super::*;
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;
    thread_local! {static TRACK:Cell<bool>=const{Cell::new(false)};static COUNT:Cell<usize>=const{Cell::new(0)};}
    struct Audit;
    unsafe impl GlobalAlloc for Audit {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            if TRACK.with(Cell::get) {
                COUNT.with(|n| n.set(n.get() + 1));
            }
            unsafe { System.alloc(layout) }
        }
        unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
            unsafe { System.dealloc(pointer, layout) }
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
    fn microcontroller_decode_encode_analysis_and_format_allocate_nothing() {
        COUNT.with(|n| n.set(0));
        TRACK.with(|v| v.set(true));
        for &(word, _) in FIXTURES {
            let i = thumb(word, 0x1000);
            std::hint::black_box(i.encode().unwrap());
            std::hint::black_box(i.info());
            Formatter::new().format(&i, &mut Sink).unwrap();
        }
        TRACK.with(|v| v.set(false));
        assert_eq!(COUNT.with(Cell::get), 0);
    }
}
