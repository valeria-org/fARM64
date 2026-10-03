use fARM64::arm32::{
    Decoder, DecoderOptions, Formatter, Instruction, Mnemonic as M, Operand as O, Profile,
    Register as R, SystemRegister as SR,
};
use fARM64::Condition;

fn arm(word: u32) -> Instruction {
    Decoder::new(&word.to_le_bytes(), 0x1000, DecoderOptions::ARM).decode()
}
fn thumb(word: u32) -> Instruction {
    let a = (word >> 16) as u16;
    let b = word as u16;
    let bytes = [a.to_le_bytes(), b.to_le_bytes()].concat();
    Decoder::new(&bytes, 0x1000, DecoderOptions::THUMB).decode()
}
fn thumb_m(word: u32) -> Instruction {
    let bytes = [
        ((word >> 16) as u16).to_le_bytes(),
        (word as u16).to_le_bytes(),
    ]
    .concat();
    let mut options = DecoderOptions::THUMB;
    options.profile = Profile::Microcontroller;
    Decoder::new(&bytes, 0x1000, options).decode()
}
fn text(i: &Instruction) -> String {
    let mut s = String::new();
    Formatter::new().format(i, &mut s).unwrap();
    s
}

// Produced independently by LLVM 21 llvm-mc -triple=armv8a-none-eabi
// -show-encoding. The canonical words store the first Thumb halfword high.
const ARM_FIXTURES: &[(u32, M)] = &[
    (0xf1100000, M::Setpan),
    (0xf1100200, M::Setpan),
    (0xe320f012, M::Tsb),
    (0xe320f016, M::Clrbhb),
    (0xf57ff040, M::Ssbb),
    (0xf57ff044, M::Pssbb),
    (0xf57ff070, M::Sb),
    (0xe320f010, M::Esb),
    (0xe320f014, M::Csdb),
    (0xe1012374, M::Hlt),
    (0xe10f0000, M::Mrs),
    (0xe14f1000, M::Mrs),
    (0xe12ff002, M::Msr),
    (0xe36ff4ff, M::Msr),
    (0xe1921f9f, M::Ldrex),
    (0xe1d43f9f, M::Ldrexb),
    (0xe1f65f9f, M::Ldrexh),
    (0xe1ba8f9f, M::Ldrexd),
    (0xe1820f91, M::Strex),
    (0xe1c53f94, M::Strexb),
    (0xe1e86f97, M::Strexh),
    (0xe1a4af92, M::Strexd),
    (0xe1921c9f, M::Lda),
    (0xe1d43c9f, M::Ldab),
    (0xe1f65c9f, M::Ldah),
    (0xe1921e9f, M::Ldaex),
    (0xe1d43e9f, M::Ldaexb),
    (0xe1f65e9f, M::Ldaexh),
    (0xe1ba8e9f, M::Ldaexd),
    (0xe182fc91, M::Stl),
    (0xe1c4fc93, M::Stlb),
    (0xe1e6fc95, M::Stlh),
    (0xe1820e91, M::Stlex),
    (0xe1c53e94, M::Stlexb),
    (0xe1e86e97, M::Stlexh),
    (0xe1a4ae92, M::Stlexd),
    (0xf57ff01f, M::Clrex),
    (0xf10801c0, M::Cpsie),
    (0xf10e00d3, M::Cpsid),
    (0xf1020012, M::Cps),
    (0xf1010200, M::Setend),
    (0xe1412374, M::Hvc),
    (0xe1600073, M::Smc),
    (0xe160006e, M::Eret),
    (0xe12fff22, M::Bxj),
    (0xf8b20a00, M::Rfeia),
    (0xf96d0513, M::Srsdb),
    (0xee742fd5, M::Mrc),
    (0xee473e38, M::Mcr),
    (0xec510f34, M::Mrrc),
    (0xec432e56, M::Mcrr),
    (0xeec437c5, M::Cdp),
    (0xedb43508, M::Ldc),
    (0xec632604, M::Stcl),
    (0xfc94270d, M::Ldc2),
    (0xe320f005, M::Sevl),
    (0xe320f0f3, M::Dbg),
    (0xf5d2f014, M::Pld),
    (0xf793f104, M::Pldw),
    (0xf455f00c, M::Pli),
    (0xe1031092, M::Swp),
    (0xe1464095, M::Swpb),
    (0xe1051200, M::Mrs),
    (0xe14e2300, M::Mrs),
    (0xe120f303, M::Msr),
    (0xe162f304, M::Msr),
];
const THUMB_FIXTURES: &[(u32, M)] = &[
    (0xf3af8012, M::Tsb),
    (0xf3af8016, M::Clrbhb),
    (0xf78f8001, M::Dcps1),
    (0xf78f8002, M::Dcps2),
    (0xf78f8003, M::Dcps3),
    (0xe85def00, M::Ldrex),
    (0xe84d0e00, M::Strex),
    (0xe8ddef4f, M::Ldrexb),
    (0xe8dde07f, M::Ldrexd),
    (0xf3ef8e00, M::Mrs),
    (0xf3ef8d00, M::Mrs),
    (0xf38e8800, M::Msr),
    (0xf3e58e20, M::Mrs),
    (0xf810f00e, M::Pld),
    (0xf38d8800, M::Msr),
    (0xf3e58d20, M::Mrs),
    (0xf38d8520, M::Msr),
    (0xe850df00, M::Ldrex),
    (0xe8410d00, M::Strex),
    (0xe8d0df8f, M::Ldab),
    (0xe8d0dfaf, M::Lda),
    (0xf810f00d, M::Pld),
    (0xf3bf8f40, M::Ssbb),
    (0xf3bf8f44, M::Pssbb),
    (0xf3bf8f70, M::Sb),
    (0xf3af8010, M::Esb),
    (0xf3af8014, M::Csdb),
    (0xf3ef8000, M::Mrs),
    (0xf3ff8100, M::Mrs),
    (0xf3828800, M::Msr),
    (0xf3838f00, M::Msr),
    (0xe8521f03, M::Ldrex),
    (0xe8d43f4f, M::Ldrexb),
    (0xe8d65f5f, M::Ldrexh),
    (0xe8da897f, M::Ldrexd),
    (0xe8421003, M::Strex),
    (0xe8c54f43, M::Strexb),
    (0xe8c87f56, M::Strexh),
    (0xe8c4237a, M::Strexd),
    (0xe8d21faf, M::Lda),
    (0xe8d43f8f, M::Ldab),
    (0xe8d65f9f, M::Ldah),
    (0xe8d21fef, M::Ldaex),
    (0xe8d43fcf, M::Ldaexb),
    (0xe8d65fdf, M::Ldaexh),
    (0xe8da89ff, M::Ldaexd),
    (0xe8c21faf, M::Stl),
    (0xe8c43f8f, M::Stlb),
    (0xe8c65f9f, M::Stlh),
    (0xe8c21fe0, M::Stlex),
    (0xe8c54fc3, M::Stlexb),
    (0xe8c87fd6, M::Stlexh),
    (0xe8c423fa, M::Stlexd),
    (0xf3bf8f2f, M::Clrex),
    (0xf3af8773, M::Cpsid),
    (0xf3af8112, M::Cps),
    (0xf7e18234, M::Hvc),
    (0xf7f38000, M::Smc),
    (0xf3de8f00, M::Eret),
    (0xf3c28f00, M::Bxj),
    (0xe9b2c000, M::Rfeia),
    (0xe82dc013, M::Srsdb),
    (0xee742fd5, M::Mrc),
    (0xee473e38, M::Mcr),
    (0xec510f34, M::Mrrc),
    (0xec432e56, M::Mcrr),
    (0xeec437c5, M::Cdp),
    (0xedb43508, M::Ldc),
    (0xec632604, M::Stcl),
    (0xfc94270d, M::Ldc2),
    (0xf3af8005, M::Sevl),
    (0xf3af80f3, M::Dbg),
    (0xf3e58120, M::Mrs),
    (0xf3fe8230, M::Mrs),
    (0xf3838030, M::Msr),
    (0xf3948230, M::Msr),
    (0xf892f014, M::Pld),
    (0xf813fc0c, M::Pld),
    (0xf89ff014, M::Pld),
    (0xf81ff00c, M::Pld),
    (0xf812f023, M::Pld),
    (0xf8b2f014, M::Pldw),
    (0xf833fc0c, M::Pldw),
    (0xf832f023, M::Pldw),
    (0xf992f014, M::Pli),
    (0xf913fc0c, M::Pli),
    (0xf99ff014, M::Pli),
    (0xf91ff00c, M::Pli),
    (0xf912f023, M::Pli),
];

#[test]
fn llvm_system_and_atomic_fixtures() {
    for &(word, m) in ARM_FIXTURES {
        let i = arm(word);
        assert_eq!(i.mnemonic(), m, "ARM {word:08x}: {}", text(&i));
        assert_eq!(i.condition(), Condition::Al);
        assert_eq!(i.encode(), Ok(word), "ARM encode {word:08x}");
    }
    for &(word, m) in THUMB_FIXTURES {
        let i = thumb(word);
        assert_eq!(i.mnemonic(), m, "Thumb {word:08x}: {}", text(&i));
        assert_eq!(i.len(), 4);
        assert_eq!(i.encode(), Ok(word), "Thumb encode {word:08x}");
    }
}

#[test]
fn register_pairs_and_coprocessor_fields_are_typed() {
    let i = arm(0xe1a4af92);
    assert_eq!(
        &i.operands()[..3],
        &[O::Register(R::R10), O::Register(R::R2), O::Register(R::R3)]
    );
    let i = thumb(0xe8da897f);
    assert_eq!(
        &i.operands()[..2],
        &[O::Register(R::R8), O::Register(R::R9)]
    );
    assert_eq!(
        arm(0xee742fd5).operands(),
        &[
            O::Coprocessor(15),
            O::Immediate(3),
            O::Register(R::R2),
            O::CoprocessorRegister(4),
            O::CoprocessorRegister(5),
            O::Immediate(6)
        ]
    );
    assert_eq!(arm(0xfc94270d).op(3), O::CoprocessorOption(13));
    assert_eq!(
        arm(0xe1051200).op(1),
        O::SystemRegister(SR::Banked {
            spsr: false,
            encoding: 5
        })
    );
    assert_eq!(
        thumb(0xf3fe8230).op(1),
        O::SystemRegister(SR::Banked {
            spsr: true,
            encoding: 30
        })
    );
}

#[test]
fn m_profile_registers_do_not_leak_into_application_profile() {
    for (n, s) in [
        (0, SR::Apsr),
        (1, SR::Iapsr),
        (2, SR::Eapsr),
        (3, SR::Xpsr),
        (5, SR::Ipsr),
        (6, SR::Epsr),
        (7, SR::Iepsr),
        (8, SR::Msp),
        (9, SR::Psp),
        (16, SR::Primask),
        (17, SR::Basepri),
        (18, SR::BasepriMax),
        (19, SR::Faultmask),
        (20, SR::Control),
    ] {
        let word = 0xf3ef8000 | n;
        assert_eq!(thumb_m(word).op(1), O::SystemRegister(s));
        if n != 0 {
            assert!(thumb(word).is_invalid(), "A-profile SYSm {n}");
        }
    }
    assert_eq!(
        thumb_m(0xf3898814).operands(),
        &[O::SystemRegister(SR::Control), O::Register(R::R9)]
    );
    assert_eq!(thumb_m(0xf3878812).op(0), O::SystemRegister(SR::BasepriMax));
    assert!(thumb_m(0xf3ff8000).is_invalid());
    assert!(thumb_m(0xf3ef8004).is_invalid());
}

#[test]
fn reserved_neighbors_stay_invalid() {
    for w in [
        0xe1921d9f, 0xe1921f9e, 0xe192ff9f, 0xe19f1f9f, 0xe1ba9f9f, 0xe1baef9f, 0xe1822f91,
        0xe1821f91, 0xe1a42f92, 0xe1a43f92, 0xe1b21c9f, 0xe1070200, 0xe1470200, 0xf57ff01e,
        0xf1080000, 0xf1020040, 0xf1010201,
    ] {
        assert!(arm(w).is_invalid(), "ARM {w:08x}: {}", text(&arm(w)));
    }
    for w in [
        0xe8521003, 0xe85f1f03, 0xe852ff03, 0xe8421203, 0xe8d43f4e, 0xe8d43e4f, 0xe8da887f,
        0xe8ca8978, 0xe8c54f44, 0xe8c54f45, 0xf3bf8f2e, 0xf3ef8f00, 0xf3ef8004, 0xf3af8400,
        0xf3af8140, 0xf8bff014, 0xf812f040,
    ] {
        assert!(thumb(w).is_invalid(), "Thumb {w:08x}: {}", text(&thumb(w)));
    }
}

#[test]
fn conditional_arm_system_forms_keep_condition() {
    for &(w, m) in ARM_FIXTURES {
        if w >> 28 == 14 && !matches!(m, M::Hvc | M::Hlt) {
            let i = arm((w & 0xfffffff) | 0x10000000);
            assert_eq!(i.mnemonic(), m);
            assert_eq!(i.condition(), Condition::Ne);
        }
    }
}

#[test]
fn compact_system_forms_have_typed_operands_and_encode() {
    for (word, m) in [
        (0xb667u16, M::Cpsie),
        (0xb673, M::Cpsid),
        (0xb658, M::Setend),
        (0xbf50, M::Sevl),
        (0xba92, M::Hlt),
    ] {
        let i = Decoder::new(&word.to_le_bytes(), 0, DecoderOptions::THUMB).decode();
        assert_eq!(i.mnemonic(), m);
        assert_eq!(i.encode(), Ok(word as u32));
        assert_eq!(i.len(), 2);
    }
}

#[test]
fn edits_rebuild_system_fields_and_reject_reserved_registers() {
    let mut i = arm(0xe1921f9f);
    assert!(i.set_op(0, O::Register(R::R7)));
    assert_eq!(i.encode(), Ok(0xe1927f9f));
    assert!(i.set_op(0, O::Register(R::Pc)));
    assert_eq!(i.encode(), Err(fARM64::EncodeError::InvalidOperand));
    let mut i = arm(0xee742fd5);
    assert!(i.set_op(1, O::Immediate(5)));
    assert!(i.set_op(4, O::CoprocessorRegister(7)));
    assert_eq!(i.encode(), Ok(0xeeb42fd7));
    let mut i = thumb(0xe8521f03);
    assert!(i.set_memory_displacement64(1020));
    assert_eq!(i.encode(), Ok(0xe8521fff));
    assert!(i.set_memory_displacement64(1024));
    assert_eq!(i.encode(), Err(fARM64::EncodeError::InvalidImmediate));
    let mut i = arm(0xe1051200);
    assert!(i.set_op(
        1,
        O::SystemRegister(SR::Banked {
            spsr: false,
            encoding: 7
        })
    ));
    assert_eq!(i.encode(), Err(fARM64::EncodeError::InvalidOperand));
}

#[test]
fn new_system_encodings_and_exception_return() {
    for word in [0xb610u16, 0xb618] {
        let i = Decoder::new(&word.to_le_bytes(), 0, DecoderOptions::THUMB).decode();
        assert_eq!(i.mnemonic(), M::Setpan);
        assert_eq!(i.encode(), Ok(word as u32));
    }
    for amount in [1, 4, 255] {
        let word = 0xf3de8f00 | amount;
        let i = thumb(word);
        assert_eq!(i.mnemonic(), M::Sub);
        assert!(i.sets_flags());
        assert_eq!(
            i.operands(),
            &[O::Register(R::Pc), O::Register(R::Lr), O::Immediate(amount)]
        );
        assert_eq!(i.encode(), Ok(word));
    }
    assert!(thumb(0xf78f8000).is_invalid());
    assert!(thumb(0xf78f8005).is_invalid());
    assert!(arm(0xf1100201).is_invalid());
}

#[cfg(feature = "no-alloc-audit")]
mod allocation {
    use super::*;
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;
    std::thread_local! {
        static ENABLED:Cell<bool>=const{Cell::new(false)};
        static CALLS:Cell<usize>=const{Cell::new(0)};
    }
    struct Counting;
    #[global_allocator]
    static ALLOCATOR: Counting = Counting;
    fn record() {
        let _ = ENABLED.try_with(|enabled| {
            if enabled.get() {
                let _ = CALLS.try_with(|calls| calls.set(calls.get() + 1));
            }
        });
    }
    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, l: Layout) -> *mut u8 {
            record();
            unsafe { System.alloc(l) }
        }
        unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
            record();
            unsafe { System.alloc_zeroed(l) }
        }
        unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
            record();
            unsafe { System.realloc(p, l, n) }
        }
        unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
            unsafe { System.dealloc(p, l) }
        }
    }
    struct Guard;
    impl Drop for Guard {
        fn drop(&mut self) {
            ENABLED.with(|e| e.set(false));
        }
    }
    #[test]
    fn every_system_fixture_decodes_encodes_and_formats_without_allocation() {
        use fARM64::format::BufSink;
        let mut failures = 0;
        CALLS.with(|c| c.set(0));
        ENABLED.with(|e| e.set(true));
        let guard = Guard;
        for (options, fixtures) in [
            (DecoderOptions::ARM, ARM_FIXTURES),
            (DecoderOptions::THUMB, THUMB_FIXTURES),
        ] {
            for &(word, _) in fixtures {
                let bytes = if options.isa == fARM64::arm32::Isa::Arm {
                    word.to_le_bytes()
                } else {
                    let a = ((word >> 16) as u16).to_le_bytes();
                    let b = (word as u16).to_le_bytes();
                    [a[0], a[1], b[0], b[1]]
                };
                let mut i = Instruction::default();
                let mut decoder = Decoder::new(&bytes, 0, options);
                decoder.decode_into(&mut i);
                if i.encode() != Ok(word) {
                    failures += 1;
                }
                let mut storage = [0u8; 192];
                let mut sink = BufSink::new(&mut storage);
                if Formatter::new().format(&i, &mut sink).is_err() {
                    failures += 1;
                }
            }
        }
        drop(guard);
        assert_eq!(CALLS.with(Cell::get), 0);
        assert_eq!(failures, 0);
    }
}
