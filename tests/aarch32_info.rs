use fARM64::arm32::{
    Decoder, DecoderOptions, Feature, FeatureSet, FlagAccess as F, ImmediateCarry as C,
    Instruction, Isa, Mnemonic as M, Operand as O, Register as R, SystemRegister as S,
};
use fARM64::{Condition, OpAccess as A};
fn arm(word: u32) -> Instruction {
    Decoder::new(&word.to_le_bytes(), 0, DecoderOptions::ARM).decode()
}
#[test]
fn overlapping_fp_names_follow_physical_banks() {
    assert!(R::S0.overlaps(R::D0));
    assert!(R::S1.overlaps(R::D0));
    assert!(!R::S2.overlaps(R::D0));
    assert!(R::Q15.overlaps(R::D31));
    assert!(!R::Q15.overlaps(R::D29));
    assert!(!R::R0.overlaps(R::S0));
    for id in 0..103 {
        assert_eq!(R::from_id(id).unwrap() as u8, id);
    }
    assert!(R::from_id(103).is_none());
    assert!(R::Vpr.overlaps(R::P0));
    assert_eq!(R::P0.width_bits(), 16);
}
#[test]
fn memory_and_writeback_have_separate_access() {
    let i = arm(0xe5b1_000c);
    let info = i.info();
    assert_eq!(info.op_access(0), A::Write);
    assert_eq!(info.used_memory()[0].size_bytes, 4);
    assert!(info
        .used_registers()
        .iter()
        .any(|u| u.register == R::R1 && u.access == A::ReadWrite));
    let i = arm(0xe891_0105);
    let info = i.info();
    assert!(info
        .used_registers()
        .iter()
        .any(|u| u.register == R::R1 && u.access == A::Read));
    assert_eq!(info.used_memory()[0].size_bytes, 12);
    let i = arm(0xe92d_4010);
    let info = i.info();
    assert_eq!(info.used_memory()[0].displacement, -8);
    assert!(info
        .used_registers()
        .iter()
        .any(|u| u.register == R::Sp && u.access == A::ReadWrite));
}
#[test]
fn integer_multiple_memory_direction_is_opposite_to_register_list_access() {
    // A32 P/U select IA/IB/DA/DB; L selects loads versus stores.
    for pre in [false, true] {
        for up in [false, true] {
            for load in [false, true] {
                for writeback in [false, true] {
                    let word = 0xe801000c
                        | ((pre as u32) << 24)
                        | ((up as u32) << 23)
                        | ((load as u32) << 20)
                        | ((writeback as u32) << 21);
                    let i = arm(word);
                    assert!(!i.is_invalid(), "{word:08x}");
                    let info = i.info();
                    let memory = info.used_memory()[0];
                    assert_eq!(
                        memory.access,
                        if load { A::Read } else { A::Write },
                        "{word:08x}"
                    );
                    assert_eq!(memory.base, R::R1);
                    assert_eq!(memory.size_bytes, 8);
                    assert_eq!(
                        memory.displacement,
                        match (pre, up) {
                            (false, true) => 0,
                            (true, true) => 4,
                            (false, false) => -4,
                            (true, false) => -8,
                        }
                    );
                    let list_access = if load { A::Write } else { A::Read };
                    assert_eq!(info.op_access(1), list_access);
                    assert_eq!(register_access(&i, R::R2), list_access);
                    assert_eq!(register_access(&i, R::R3), list_access);
                    assert_eq!(
                        register_access(&i, R::R1),
                        if writeback { A::ReadWrite } else { A::Read }
                    );
                }
            }
        }
    }
    for (data, load) in [([0x09, 0xb5], false), ([0x09, 0xbd], true)] {
        let i = Decoder::new(&data, 0, DecoderOptions::THUMB).decode();
        assert_eq!(i.mnemonic(), if load { M::Pop } else { M::Push });
        let info = i.info();
        assert_eq!(
            info.used_memory()[0].access,
            if load { A::Read } else { A::Write }
        );
        assert_eq!(info.used_memory()[0].base, R::Sp);
        assert_eq!(info.used_memory()[0].size_bytes, 12);
        assert_eq!(
            info.used_memory()[0].displacement,
            if load { 0 } else { -12 }
        );
        assert_eq!(info.op_access(0), if load { A::Write } else { A::Read });
        assert_eq!(register_access(&i, R::Sp), A::ReadWrite);
    }
}
#[test]
fn condition_carry_q_and_ge_are_independent() {
    let i = arm(0x0081_0002);
    assert_eq!(i.flag_access().read, F::Z);
    assert_eq!(i.flag_access().written, 0);
    let i = arm(0xe0b1_0002);
    assert_eq!(
        i.flag_access(),
        F {
            read: F::C,
            written: F::NZCV
        }
    );
    let mut i = Instruction::new(Isa::Arm, M::Qadd, 0);
    i.push_op(O::Register(R::R0));
    i.push_op(O::Register(R::R1));
    i.push_op(O::Register(R::R2));
    assert_eq!(
        i.flag_access(),
        F {
            read: F::Q,
            written: F::Q
        }
    );
    i.set_mnemonic(M::Sadd16);
    assert_eq!(
        i.flag_access(),
        F {
            read: 0,
            written: F::GE
        }
    );
    i.set_mnemonic(M::Sel);
    i.set_condition(Condition::Gt);
    assert_eq!(i.flag_access().read, F::GE | F::N | F::V | F::Z);
    i.set_mnemonic(M::Qadd16);
    i.set_condition(Condition::Al);
    assert_eq!(i.flag_access(), F::default());
}
#[test]
fn runtime_features_gate_extensions_without_losing_width() {
    let word = 0xe710_f211u32;
    let i = arm(word);
    assert_eq!(i.mnemonic(), M::Sdiv);
    assert!(i.required_features().contains(Feature::Divide));
    let options = DecoderOptions {
        features: FeatureSet::BASE,
        ..DecoderOptions::ARM
    };
    let bytes = word.to_le_bytes();
    let mut d = Decoder::new(&bytes, 0, options);
    assert!(d.decode().is_invalid());
    assert_eq!(d.position(), 4);
    let options = DecoderOptions {
        features: FeatureSet::BASE.with(Feature::Divide),
        ..options
    };
    assert_eq!(
        Decoder::new(&bytes, 0, options).decode().mnemonic(),
        M::Sdiv
    );
    let bytes = 0x2001u16.to_le_bytes();
    let options = DecoderOptions {
        features: FeatureSet::BASE.with(Feature::Thumb),
        ..DecoderOptions::THUMB
    };
    assert_eq!(Decoder::new(&bytes, 0, options).decode().mnemonic(), M::Mov);
}
#[test]
fn logical_modified_immediates_preserve_carry_semantics() {
    let plain = arm(0xe3b0_0001);
    let rotated = arm(0xe3b0_0104);
    assert_eq!(plain.op(1), rotated.op(1));
    assert_eq!(plain.immediate_carry(), C::Preserve);
    assert_eq!(rotated.immediate_carry(), C::Clear);
    assert_eq!(plain.encode().unwrap(), 0xe3b0_0001);
    assert_eq!(rotated.encode().unwrap(), 0xe3b0_0104);
    let mut edited = rotated;
    edited.set_op_immediate(1, 2);
    let reparsed = arm(edited.encode().unwrap());
    assert_eq!(reparsed.immediate_carry(), C::Clear);
    assert_eq!(reparsed.op(1), O::Immediate(2));
}
#[test]
fn vector_lanes_lists_and_scalar_memory_have_precise_sizes() {
    let list = arm(0xf421_020d);
    assert_eq!(list.info().used_memory()[0].size_bytes, 32);
    let scalar = arm(0xee30_0a81);
    let info = scalar.info();
    assert!(info
        .used_registers()
        .iter()
        .any(|u| u.register == R::S0 && u.access == A::Write));
    assert!(info
        .used_registers()
        .iter()
        .any(|u| u.register == R::Fpscr && u.access == A::ReadWrite));
    assert!(scalar.required_features().contains(Feature::Vfp));
    assert!(!scalar.required_features().contains(Feature::AdvancedSimd));
    let crypto = arm(0xf3b0_0302);
    assert!(crypto.required_features().contains(Feature::Aes));
    assert!(crypto
        .info()
        .used_registers()
        .iter()
        .any(|u| u.register == R::Q0 && u.access == A::ReadWrite));
}
#[test]
fn analysis_is_total_for_malformed_edited_memory_operands() {
    let mut i = Instruction::new(Isa::Arm, M::Ldr, 0);
    for _ in 0..8 {
        i.push_op(O::Memory(fARM64::arm32::MemoryOperand {
            base: R::R0,
            index: None,
            displacement: 0,
            shift: None,
            add: true,
            mode: fARM64::arm32::IndexMode::Offset,
        }));
    }
    assert_eq!(i.info().used_memory().len(), 8);
    assert!(i.encode().is_err());
}

fn register_access(i: &Instruction, register: R) -> A {
    i.info()
        .used_registers()
        .iter()
        .find(|u| u.register == register)
        .map_or(A::None, |u| u.access)
}
fn system_access(i: &Instruction, register: S) -> A {
    i.info()
        .used_system_registers()
        .iter()
        .find(|u| u.register == register)
        .map_or(A::None, |u| u.access)
}
fn bank(encoding: u8) -> S {
    S::Banked {
        spsr: false,
        encoding,
    }
}

#[test]
fn status_reads_and_exception_returns_restore_all_cpsr_fields() {
    let mrs = arm(0xe10f_0000);
    assert_eq!(mrs.flag_access().read, u32::MAX);
    assert_eq!(system_access(&mrs, S::Cpsr), A::Read);
    assert_eq!(register_access(&mrs, R::R0), A::Write);
    let spsr = arm(0xe14f_1000);
    assert_eq!(spsr.flag_access(), F::default());
    assert_eq!(system_access(&spsr, S::Spsr), A::Read);

    let rfe = arm(0xf8b2_0a00); // rfeia r2!
    assert_eq!(rfe.mnemonic(), M::Rfeia);
    assert_eq!(rfe.flag_access().written, u32::MAX);
    assert_eq!(register_access(&rfe, R::R2), A::ReadWrite);
    assert_eq!(register_access(&rfe, R::Pc), A::Write);
    assert_eq!(system_access(&rfe, S::Cpsr), A::Write);
    assert_eq!(rfe.info().used_memory()[0].size_bytes, 8);
    assert_eq!(rfe.info().used_memory()[0].access, A::Read);

    let eret = arm(0xe160_006e);
    assert_eq!(eret.flag_access().written, u32::MAX);
    assert_eq!(system_access(&eret, bank(30)), A::Read);
    assert_eq!(
        system_access(
            &eret,
            S::Banked {
                spsr: true,
                encoding: 30
            }
        ),
        A::Read
    );

    let ldm_return = arm(0xe8d0_8002); // ldmia r0, {r1, pc}^
    assert_eq!(ldm_return.op(1), O::UserRegisterList(0x8002));
    assert_eq!(ldm_return.flag_access().written, u32::MAX);
    assert_eq!(system_access(&ldm_return, S::Spsr), A::Read);
    assert_eq!(system_access(&ldm_return, S::Cpsr), A::Write);
}

#[test]
fn srs_addresses_selected_mode_stack_and_reads_current_return_state() {
    // SRSFD SP!,#SVC saves the current LR/SPSR to the SVC stack.
    let i = arm(0xf96d_0513);
    assert_eq!(i.mnemonic(), M::Srsdb);
    let info = i.info();
    let memory = info.used_memory()[0];
    assert_eq!(memory.banked_base, Some(bank(19)));
    assert_eq!(memory.displacement, -8);
    assert_eq!(memory.size_bytes, 8);
    assert_eq!(memory.access, A::Write);
    assert_eq!(system_access(&i, bank(19)), A::ReadWrite);
    assert_eq!(register_access(&i, R::Sp), A::None);
    assert_eq!(register_access(&i, R::Lr), A::Read);
    assert_eq!(system_access(&i, S::Spsr), A::Read);
    for (mode, encoding) in [
        (0x10, 5),
        (0x1f, 5),
        (0x11, 13),
        (0x12, 17),
        (0x13, 19),
        (0x16, 29),
        (0x17, 21),
        (0x1a, 31),
        (0x1b, 23),
    ] {
        let mut edited = i;
        edited.set_op_immediate(1, mode);
        assert_eq!(
            edited.info().used_memory()[0].banked_base,
            Some(bank(encoding))
        );
    }
}

#[test]
fn user_bank_multiple_transfers_and_coproc_flags_have_distinct_roles() {
    for (word, access) in [(0xe8c0_6100, A::Read), (0xe8d0_6100, A::Write)] {
        let i = arm(word); // stmia/ldmia r0, {r8,sp,lr}^
        assert_eq!(i.op(1), O::UserRegisterList(0x6100));
        assert_eq!(i.info().used_memory()[0].size_bytes, 12);
        assert_eq!(
            i.info().used_memory()[0].access,
            if access == A::Read { A::Write } else { A::Read }
        );
        for encoding in [0, 5, 6] {
            assert_eq!(system_access(&i, bank(encoding)), access);
        }
        for r in [R::R8, R::Sp, R::Lr] {
            assert_eq!(register_access(&i, r), A::None);
        }
    }
    let mrc = arm(0xee74_ffd5); // mrc p15,3,pc,c4,c5,6
    assert_eq!(mrc.mnemonic(), M::Mrc);
    assert_eq!(mrc.op(2), O::SystemRegister(S::ApsrNzcv));
    assert_eq!(mrc.flag_access().written, F::NZCV);
    assert_eq!(register_access(&mrc, R::Pc), A::None);
    assert_eq!(system_access(&mrc, S::ApsrNzcv), A::Write);
    assert_eq!(mrc.encode().unwrap(), 0xee74_ffd5);
    let mut synonym = mrc;
    synonym.set_op(2, O::Register(R::Pc));
    assert_eq!(synonym.encode().unwrap(), 0xee74_ffd5);
    let cps = arm(0xf10c_0080); // cpsid i
    assert_eq!(system_access(&cps, S::Cpsr), A::ReadWrite);
}

#[test]
fn exclusive_transfers_separate_status_data_and_memory() {
    for (word, size) in [(0xe192_1f9f, 4), (0xe1d4_3f9f, 1), (0xe1f4_3f9f, 2)] {
        let i = arm(word);
        assert!(!i.is_invalid());
        assert_eq!(i.info().used_memory()[0].size_bytes, size);
        assert_eq!(i.info().used_memory()[0].access, A::Read);
        assert_eq!(i.info().op_access(0), A::Write);
    }
    let i = arm(0xe1a4_af92); // strexd r10,r2,r3,[r4]
    assert_eq!(i.mnemonic(), M::Strexd);
    assert_eq!(register_access(&i, R::R10), A::Write);
    assert_eq!(register_access(&i, R::R2), A::Read);
    assert_eq!(register_access(&i, R::R3), A::Read);
    assert_eq!(register_access(&i, R::R4), A::Read);
    assert_eq!(i.info().used_memory()[0].size_bytes, 8);
    assert_eq!(i.info().used_memory()[0].access, A::Write);
}

#[test]
fn analysis_is_total_for_malformed_mixed_banked_operands() {
    let mut i = Instruction::new(Isa::Arm, M::Eret, 0);
    for s in [
        S::Msp,
        S::Psp,
        S::Primask,
        S::Basepri,
        S::Faultmask,
        S::Control,
        S::Fpsid,
    ] {
        i.push_op(O::SystemRegister(s));
    }
    i.push_op(O::UserRegisterList(0x7f00));
    assert_eq!(i.info().used_system_registers().len(), 17);
    assert!(i.encode().is_err());
}

#[cfg(feature = "no-alloc-audit")]
mod allocation {
    use super::*;
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;
    thread_local! {
        static TRACK: Cell<bool> = const { Cell::new(false) };
        static ALLOCS: Cell<usize> = const { Cell::new(0) };
    }
    struct Audit;
    unsafe impl GlobalAlloc for Audit {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            if TRACK.with(Cell::get) {
                ALLOCS.with(|n| n.set(n.get() + 1));
            }
            unsafe { System.alloc(layout) }
        }
        unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
            unsafe { System.dealloc(pointer, layout) }
        }
    }
    #[global_allocator]
    static ALLOCATOR: Audit = Audit;
    #[test]
    fn system_and_banked_analysis_allocates_nothing() {
        ALLOCS.with(|n| n.set(0));
        TRACK.with(|v| v.set(true));
        for word in [
            0xe10f_0000,
            0xf8b2_0a00,
            0xf96d_0513,
            0xe160_006e,
            0xe8d0_8002,
            0xe8c0_6100,
            0xe8d0_6100,
            0xee74_ffd5,
            0xe1a4_af92,
        ] {
            std::hint::black_box(arm(word).info());
        }
        TRACK.with(|v| v.set(false));
        assert_eq!(ALLOCS.with(Cell::get), 0);
    }
}
