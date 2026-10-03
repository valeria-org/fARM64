//! AArch32 synchronization, exception, status and coprocessor encodings.
use super::{
    Endianness, IndexMode, Instruction, Isa, MemoryOperand, Mnemonic as M, Operand as O, Profile,
    Register as R, Shift, ShiftKind, SystemRegister as SR,
};
use crate::{Condition, EncodeError};

fn r(n: u32) -> O {
    O::Register(R::from_u8((n & 15) as u8).unwrap_or(R::R0))
}
fn imm(n: u32) -> O {
    O::Immediate(n)
}
fn mem(n: u32, d: i32) -> O {
    O::Memory(MemoryOperand {
        base: R::from_u8((n & 15) as u8).unwrap_or(R::R0),
        index: None,
        displacement: d,
        add: true,
        shift: None,
        mode: IndexMode::Offset,
    })
}
fn base(n: u32, wb: bool) -> O {
    if wb {
        O::WritebackRegister(R::from_u8(n as u8).unwrap_or(R::R0))
    } else {
        r(n)
    }
}
fn mprofile(n: u32) -> Option<SR> {
    Some(match n {
        0 => SR::Apsr,
        1 => SR::Iapsr,
        2 => SR::Eapsr,
        3 => SR::Xpsr,
        5 => SR::Ipsr,
        6 => SR::Epsr,
        7 => SR::Iepsr,
        8 => SR::Msp,
        9 => SR::Psp,
        16 => SR::Primask,
        17 => SR::Basepri,
        18 => SR::BasepriMax,
        19 => SR::Faultmask,
        20 => SR::Control,
        _ => return None,
    })
}
fn bank_valid(spsr: bool, encoding: u8) -> bool {
    if spsr {
        matches!(encoding, 14 | 16 | 18 | 20 | 22 | 28 | 30)
    } else {
        matches!(encoding,0..=6|8..=14|16..=23|28..=31)
    }
}

/// Decode A32. A recognized reserved member is handled without building it.
pub(super) fn arm(i: &mut Instruction) -> bool {
    let w = i.word;
    let cond = w >> 28;
    i.condition = if cond == 15 {
        Condition::Al
    } else {
        Condition::from_bits(cond as u8)
    };
    let rn = (w >> 16) & 15;
    let rt = (w >> 12) & 15;
    if cond == 15 {
        if w & 0xffff_fdff == 0xf110_0000 {
            i.build(M::Setpan, &[imm((w >> 9) & 1)]);
            return true;
        }
        if w == 0xf57f_f01f {
            i.build(M::Clrex, &[]);
            return true;
        }
        if w == 0xf57f_f040 || w == 0xf57f_f044 || w == 0xf57f_f070 {
            i.build(
                match w & 255 {
                    0x40 => M::Ssbb,
                    0x44 => M::Pssbb,
                    _ => M::Sb,
                },
                &[],
            );
            return true;
        }
        if w & 0xffff_fff0 == 0xf57f_f040
            || w & 0xffff_fff0 == 0xf57f_f050
            || w & 0xffff_fff0 == 0xf57f_f060
        {
            i.build(
                match (w >> 4) & 15 {
                    4 => M::Dsb,
                    5 => M::Dmb,
                    _ => M::Isb,
                },
                &[O::BarrierOption((w & 15) as u8)],
            );
            return true;
        }
        if w & 0xffff_fdff == 0xf101_0000 {
            i.build(
                M::Setend,
                &[O::Endianness(if w & 512 == 0 {
                    Endianness::Little
                } else {
                    Endianness::Big
                })],
            );
            return true;
        }
        if w & 0xfff1_fe20 == 0xf100_0000 {
            let imod = (w >> 18) & 3;
            let mode = w & 31;
            let change = w & 0x20000 != 0;
            let mask = (w >> 6) & 7;
            if imod == 1
                || (!change && mode != 0)
                || (imod == 0 && mask != 0)
                || (imod >= 2 && mask == 0)
            {
                return true;
            }
            match imod {
                0 if change => i.build(M::Cps, &[imm(mode)]),
                2 | 3 if change => i.build(
                    if imod == 2 { M::Cpsie } else { M::Cpsid },
                    &[O::InterruptMask(mask as u8), imm(mode)],
                ),
                2 | 3 => i.build(
                    if imod == 2 { M::Cpsie } else { M::Cpsid },
                    &[O::InterruptMask(mask as u8)],
                ),
                _ => (),
            }
            return true;
        }
        if w & 0xfe50_ffff == 0xf810_0a00 {
            if rn == 15 {
                return true;
            }
            let m = match ((w >> 24) & 1, (w >> 23) & 1) {
                (0, 1) => M::Rfeia,
                (1, 1) => M::Rfeib,
                (0, 0) => M::Rfeda,
                _ => M::Rfedb,
            };
            i.build(m, &[base(rn, w & 0x200000 != 0)]);
            return true;
        }
        if w & 0xfe5f_ffe0 == 0xf84d_0500 {
            let m = match ((w >> 24) & 1, (w >> 23) & 1) {
                (0, 1) => M::Srsia,
                (1, 1) => M::Srsib,
                (0, 0) => M::Srsda,
                _ => M::Srsdb,
            };
            i.build(m, &[base(13, w & 0x200000 != 0), imm(w & 31)]);
            return true;
        }
        // Memory hints share the ordinary load/store address representation.
        if w & 0xfc10_f000 == 0xf410_f000 {
            let m = match w & 0xff70_f000 {
                0xf450_f000 | 0xf650_f000 => M::Pli,
                0xf550_f000 | 0xf750_f000 => M::Pld,
                0xf510_f000 | 0xf710_f000 => M::Pldw,
                _ => return true,
            };
            if w & 0x00200000 != 0 {
                return true;
            }
            let mut a = match mem(rn, 0) {
                O::Memory(a) => a,
                _ => unreachable!(),
            };
            a.add = w & 0x00800000 != 0;
            if w & 0x02000000 == 0 {
                a.displacement = (w & 0xfff) as i32 * if a.add { 1 } else { -1 };
            } else {
                if w & 0x10 != 0 || w & 15 == 15 {
                    return true;
                }
                a.index = R::from_u8((w & 15) as u8);
                let amount = ((w >> 7) & 31) as u8;
                a.shift = match ((w >> 5) & 3, amount) {
                    (0, 0) => None,
                    (0, n) => Some(Shift::Immediate(ShiftKind::Lsl, n)),
                    (1, 0) => Some(Shift::Immediate(ShiftKind::Lsr, 32)),
                    (1, n) => Some(Shift::Immediate(ShiftKind::Lsr, n)),
                    (2, 0) => Some(Shift::Immediate(ShiftKind::Asr, 32)),
                    (2, n) => Some(Shift::Immediate(ShiftKind::Asr, n)),
                    (3, 0) => Some(Shift::Immediate(ShiftKind::Rrx, 0)),
                    (_, n) => Some(Shift::Immediate(ShiftKind::Ror, n)),
                };
            }
            i.build(m, &[O::Memory(a)]);
            return true;
        }
        return coprocessor(i, w, true);
    }
    if w & 0x0fbf_0fff == 0x010f_0000 {
        if rt != 15 {
            i.build(
                M::Mrs,
                &[
                    r(rt),
                    O::StatusRegister {
                        spsr: w & 0x400000 != 0,
                        mask: 0,
                    },
                ],
            );
        }
        return true;
    }
    if w & 0x0fb0_fff0 == 0x0120_f000 || w & 0x0fb0_f000 == 0x0320_f000 {
        let mask = (w >> 16) & 15;
        // Zero masks encode architectural hints, handled separately below.
        if mask != 0 {
            let src = if w & 0x2000000 != 0 {
                imm((w & 255).rotate_right(((w >> 8) & 15) * 2))
            } else {
                r(w)
            };
            if w & 0x2000000 != 0 || w & 15 != 15 {
                i.build(
                    M::Msr,
                    &[
                        O::StatusRegister {
                            spsr: w & 0x400000 != 0,
                            mask: mask as u8,
                        },
                        src,
                    ],
                );
            }
            return true;
        }
    }
    if w & 0x0fb0_0eff == 0x0100_0200 {
        let encoding = (rn | ((w >> 4) & 16)) as u8;
        if rt != 15 && bank_valid(w & 0x400000 != 0, encoding) {
            i.build(
                M::Mrs,
                &[
                    r(rt),
                    O::SystemRegister(SR::Banked {
                        spsr: w & 0x400000 != 0,
                        encoding,
                    }),
                ],
            );
        }
        return true;
    }
    if w & 0x0fb0_fef0 == 0x0120_f200 {
        let encoding = (rn | ((w >> 4) & 16)) as u8;
        if w & 15 != 15 && bank_valid(w & 0x400000 != 0, encoding) {
            i.build(
                M::Msr,
                &[
                    O::SystemRegister(SR::Banked {
                        spsr: w & 0x400000 != 0,
                        encoding,
                    }),
                    r(w),
                ],
            );
        }
        return true;
    }
    if w & 0x0fff_ff00 == 0x0320_f000 {
        if w & 255 == 5 {
            i.build(M::Sevl, &[]);
        } else if w & 255 == 16 {
            i.build(M::Esb, &[]);
        } else if w & 255 == 20 {
            i.build(M::Csdb, &[]);
        } else if w & 255 == 18 {
            i.build(M::Tsb, &[O::BarrierOption(16)]);
        } else if w & 255 == 22 {
            i.build(M::Clrbhb, &[]);
        } else if w & 0xf0 == 0xf0 {
            i.build(M::Dbg, &[imm(w & 15)]);
        } else {
            return false;
        }
        return true;
    }
    if w & 0x0fff_fff0 == 0x012f_ff20 {
        if w & 15 != 15 {
            i.build(M::Bxj, &[r(w)]);
        }
        return true;
    }
    if w & 0x0ff0_00f0 == 0x0140_0070 {
        if cond == 14 {
            i.build(M::Hvc, &[imm(((w >> 4) & 0xfff0) | (w & 15))]);
        }
        return true;
    }
    if w & 0x0ff0_00f0 == 0x0100_0070 {
        if cond == 14 {
            i.build(M::Hlt, &[imm(((w >> 4) & 0xfff0) | (w & 15))]);
        }
        return true;
    }
    if w & 0x0fff_fff0 == 0x0160_0070 {
        i.build(M::Smc, &[imm(w & 15)]);
        return true;
    }
    if w & 0x0fff_ffff == 0x0160_006e {
        i.build(M::Eret, &[]);
        return true;
    }
    if w & 0x0fb0_0ff0 == 0x0100_0090 {
        if rn != 15 && rt != 15 && w & 15 != 15 {
            i.build(
                if w & 0x400000 == 0 { M::Swp } else { M::Swpb },
                &[r(rt), r(w), mem(rn, 0)],
            );
        }
        return true;
    }
    if w & 0x0f80_00f0 == 0x0180_0090 {
        return arm_atomic(i, w);
    }
    coprocessor(i, w, false)
}

fn arm_atomic(i: &mut Instruction, w: u32) -> bool {
    let load = w & 0x100000 != 0;
    let size = (w >> 21) & 3;
    let flavor = (w >> 8) & 15;
    let rn = (w >> 16) & 15;
    let rd = (w >> 12) & 15;
    let rt = w & 15;
    if !matches!(flavor, 12 | 14 | 15) || rn == 15 {
        return true;
    }
    let plain = flavor == 12;
    let acquire = flavor == 14;
    if plain && size == 1 {
        return true;
    }
    let m = match (load, plain, acquire, size) {
        (true, true, _, 0) => M::Lda,
        (true, true, _, 2) => M::Ldab,
        (true, true, _, 3) => M::Ldah,
        (false, true, _, 0) => M::Stl,
        (false, true, _, 2) => M::Stlb,
        (false, true, _, 3) => M::Stlh,
        (true, false, false, 0) => M::Ldrex,
        (true, false, false, 1) => M::Ldrexd,
        (true, false, false, 2) => M::Ldrexb,
        (true, false, false, 3) => M::Ldrexh,
        (true, false, true, 0) => M::Ldaex,
        (true, false, true, 1) => M::Ldaexd,
        (true, false, true, 2) => M::Ldaexb,
        (true, false, true, 3) => M::Ldaexh,
        (false, false, false, 0) => M::Strex,
        (false, false, false, 1) => M::Strexd,
        (false, false, false, 2) => M::Strexb,
        (false, false, false, 3) => M::Strexh,
        (false, false, true, 0) => M::Stlex,
        (false, false, true, 1) => M::Stlexd,
        (false, false, true, 2) => M::Stlexb,
        (false, false, true, 3) => M::Stlexh,
        _ => return true,
    };
    if load {
        if rt != 15 || rd == 15 || (size == 1 && (rd & 1 != 0 || rd >= 14)) {
            return true;
        }
        if size == 1 {
            i.build(m, &[r(rd), r(rd + 1), mem(rn, 0)]);
        } else {
            i.build(m, &[r(rd), mem(rn, 0)]);
        }
    } else {
        if rt == 15
            || (plain && rd != 15)
            || (!plain && (rd == 15 || rd == rn || rd == rt))
            || (size == 1 && (rt & 1 != 0 || rt >= 14 || rd == rt + 1))
        {
            return true;
        }
        if plain {
            i.build(m, &[r(rt), mem(rn, 0)]);
        } else if size == 1 {
            i.build(m, &[r(rd), r(rt), r(rt + 1), mem(rn, 0)]);
        } else {
            i.build(m, &[r(rd), r(rt), mem(rn, 0)]);
        }
    }
    true
}

fn coprocessor(i: &mut Instruction, w: u32, unconditional: bool) -> bool {
    let cp = ((w >> 8) & 15) as u8;
    if cp == 10 || cp == 11 {
        return false;
    }
    let p = O::Coprocessor(cp);
    let cr = |n: u32| O::CoprocessorRegister((n & 15) as u8);
    let rn = (w >> 16) & 15;
    let rt = (w >> 12) & 15;
    if w & 0x0fe00000 == 0x0c400000 {
        let load = w & 0x100000 != 0;
        if rn != 15 && rt != 15 && (!load || rn != rt) {
            i.build(
                match (load, unconditional) {
                    (true, false) => M::Mrrc,
                    (false, false) => M::Mcrr,
                    (true, true) => M::Mrrc2,
                    _ => M::Mcrr2,
                },
                &[p, imm((w >> 4) & 15), r(rt), r(rn), cr(w)],
            );
        }
        return true;
    }
    if w & 0x0f000010 == 0x0e000010 {
        i.build(
            match (w & 0x100000 != 0, unconditional) {
                (true, false) => M::Mrc,
                (false, false) => M::Mcr,
                (true, true) => M::Mrc2,
                _ => M::Mcr2,
            },
            &[
                p,
                imm((w >> 21) & 7),
                if w & 0x100000 != 0 && rt == 15 {
                    O::SystemRegister(SR::ApsrNzcv)
                } else {
                    r(rt)
                },
                cr(rn),
                cr(w),
                imm((w >> 5) & 7),
            ],
        );
        return true;
    }
    if w & 0x0f000010 == 0x0e000000 {
        i.build(
            if unconditional { M::Cdp2 } else { M::Cdp },
            &[
                p,
                imm((w >> 20) & 15),
                cr(rt),
                cr(rn),
                cr(w),
                imm((w >> 5) & 7),
            ],
        );
        return true;
    }
    if w & 0x0e000000 == 0x0c000000 {
        let pre = w & 0x1000000 != 0;
        let up = w & 0x800000 != 0;
        let wb = w & 0x200000 != 0;
        let long = w & 0x400000 != 0;
        let load = w & 0x100000 != 0;
        if (!pre && !wb && !up) || (wb && rn == 15) || (!load && rn == 15) {
            return true;
        }
        let m = match (load, long, unconditional) {
            (true, false, false) => M::Ldc,
            (true, true, false) => M::Ldcl,
            (false, false, false) => M::Stc,
            (false, true, false) => M::Stcl,
            (true, false, true) => M::Ldc2,
            (true, true, true) => M::Ldc2l,
            (false, false, true) => M::Stc2,
            _ => M::Stc2l,
        };
        let mut a = match mem(rn, 0) {
            O::Memory(a) => a,
            _ => unreachable!(),
        };
        if !pre && !wb {
            i.build(
                m,
                &[
                    p,
                    cr(rt),
                    O::Memory(a),
                    O::CoprocessorOption((w & 255) as u8),
                ],
            );
        } else {
            a.displacement = (w & 255) as i32 * 4 * if up { 1 } else { -1 };
            a.add = up;
            a.mode = if !pre {
                IndexMode::PostIndex
            } else if wb {
                IndexMode::PreIndex
            } else {
                IndexMode::Offset
            };
            i.build(m, &[p, cr(rt), O::Memory(a)]);
        }
        return true;
    }
    false
}

pub(super) fn thumb32(i: &mut Instruction) -> bool {
    if matches!(i.word, 0xf3bf8f0f | 0xf3bf8f1f) {
        if i.profile == Profile::Application && !i.in_it {
            i.build(
                if i.word & 16 != 0 {
                    M::Enterx
                } else {
                    M::Leavex
                },
                &[],
            );
        }
        return true;
    }
    let w = i.word;
    let a = w >> 16;
    let b = w & 0xffff;
    if b & 0xf000 == 0xf000
        && matches!(
            a & 0xfff0,
            0xf890 | 0xf810 | 0xf8b0 | 0xf830 | 0xf990 | 0xf910
        )
    {
        let rn = a & 15;
        let m = if a & 0x100 != 0 {
            M::Pli
        } else if a & 0x20 != 0 {
            M::Pldw
        } else {
            M::Pld
        };
        if m == M::Pldw && rn == 15 {
            return true;
        }
        let mut address = match mem(rn, 0) {
            O::Memory(a) => a,
            _ => unreachable!(),
        };
        if a & 0x80 != 0 {
            address.displacement = (b & 4095) as i32;
        } else if rn == 15 {
            address.displacement = -((b & 4095) as i32);
            address.add = false;
        } else if b & 0xff00 == 0xfc00 {
            address.displacement = -((b & 255) as i32);
            address.add = false;
        } else if b & 0xffc0 == 0xf000 && b & 15 != 15 {
            address.index = R::from_u8((b & 15) as u8);
            let shift = ((b >> 4) & 3) as u8;
            if shift != 0 {
                address.shift = Some(Shift::Immediate(ShiftKind::Lsl, shift));
            }
        } else {
            return true;
        }
        i.build(m, &[O::Memory(address)]);
        return true;
    }
    if a & 0xfff0 == 0xe850 || a & 0xfff0 == 0xe840 {
        let load = a & 16 != 0;
        let rn = a & 15;
        let rt = b >> 12;
        let rd = (b >> 8) & 15;
        if rn == 15
            || rt == 15
            || (!load && (rd == 15 || rd == rn || rd == rt))
            || (load && rd != 15)
        {
            return true;
        }
        if load {
            i.build(M::Ldrex, &[r(rt), mem(rn, ((b & 255) * 4) as i32)]);
        } else {
            i.build(M::Strex, &[r(rd), r(rt), mem(rn, ((b & 255) * 4) as i32)]);
        }
        return true;
    }
    if a & 0xffe0 == 0xe8c0 {
        return thumb_atomic(i, a, b);
    }
    if a & 0xffff == 0xf3bf && b & 0xff00 == 0x8f00 {
        let op = (b >> 4) & 15;
        match op {
            2 if b & 15 == 15 => i.build(M::Clrex, &[]),
            4 if b & 15 == 0 => i.build(M::Ssbb, &[]),
            4 if b & 15 == 4 => i.build(M::Pssbb, &[]),
            4 => i.build(M::Dsb, &[O::BarrierOption((b & 15) as u8)]),
            5 => i.build(M::Dmb, &[O::BarrierOption((b & 15) as u8)]),
            6 => i.build(M::Isb, &[O::BarrierOption((b & 15) as u8)]),
            7 if b & 15 == 0 => i.build(M::Sb, &[]),
            _ => (),
        };
        return true;
    }
    if a & 0xffef == 0xf3ef && b & 0xf000 == 0x8000 {
        let rt = (b >> 8) & 15;
        let sys = b & 255;
        if rt == 15 {
            return true;
        }
        if i.profile == Profile::Microcontroller {
            if a & 16 == 0 {
                if let Some(s) = mprofile(sys) {
                    i.build(M::Mrs, &[r(rt), O::SystemRegister(s)]);
                }
            }
        } else if sys == 0 {
            i.build(
                M::Mrs,
                &[
                    r(rt),
                    O::StatusRegister {
                        spsr: a & 16 != 0,
                        mask: 0,
                    },
                ],
            );
        }
        return true;
    }
    if a & 0xffe0 == 0xf3e0 && b & 0xf0ef == 0x8020 {
        let rt = (b >> 8) & 15;
        let encoding = ((a & 15) | (b & 16)) as u8;
        if rt != 15 && i.profile != Profile::Microcontroller && bank_valid(a & 16 != 0, encoding) {
            i.build(
                M::Mrs,
                &[
                    r(rt),
                    O::SystemRegister(SR::Banked {
                        spsr: a & 16 != 0,
                        encoding,
                    }),
                ],
            );
        }
        return true;
    }
    if a & 0xffe0 == 0xf380 && b & 0xf0ef == 0x8020 {
        let rn = a & 15;
        let encoding = (((b >> 8) & 15) | (b & 16)) as u8;
        if rn != 15 && i.profile != Profile::Microcontroller && bank_valid(a & 16 != 0, encoding) {
            i.build(
                M::Msr,
                &[
                    O::SystemRegister(SR::Banked {
                        spsr: a & 16 != 0,
                        encoding,
                    }),
                    r(rn),
                ],
            );
        }
        return true;
    }
    if a & 0xffe0 == 0xf380 && b & 0xf000 == 0x8000 {
        let rn = a & 15;
        let mask = (b >> 8) & 15;
        let sys = b & 255;
        if rn == 15 || mask == 0 {
            return true;
        }
        if i.profile == Profile::Microcontroller {
            if a & 16 == 0 && mask == 8 {
                if let Some(s) = mprofile(sys) {
                    if sys == 0 || sys >= 8 {
                        i.build(M::Msr, &[O::SystemRegister(s), r(rn)]);
                    }
                }
            }
        } else if sys == 0 {
            i.build(
                M::Msr,
                &[
                    O::StatusRegister {
                        spsr: a & 16 != 0,
                        mask: mask as u8,
                    },
                    r(rn),
                ],
            );
        }
        return true;
    }
    if a == 0xf3af && b & 0xf800 == 0x8000 {
        let imod = (b >> 9) & 3;
        let change = b & 0x100 != 0;
        let mask = (b >> 5) & 7;
        let mode = b & 31;
        if imod == 0 && !change {
            if b == 0x8005 {
                i.build(M::Sevl, &[]);
            } else if b == 0x8010 {
                i.build(M::Esb, &[]);
            } else if b == 0x8014 {
                i.build(M::Csdb, &[]);
            } else if b == 0x8012 {
                i.build(M::Tsb, &[O::BarrierOption(16)]);
            } else if b == 0x8016 {
                i.build(M::Clrbhb, &[]);
            } else if b & 0xfff0 == 0x80f0 {
                i.build(M::Dbg, &[imm(b & 15)]);
            } else {
                return false;
            }
        } else if imod == 0 && mask == 0 {
            i.build(M::Cps, &[imm(mode)]);
        } else if imod >= 2 && mask != 0 && (change || mode == 0) {
            let m = if imod == 2 { M::Cpsie } else { M::Cpsid };
            if change {
                i.build(m, &[O::InterruptMask(mask as u8), imm(mode)]);
            } else {
                i.build(m, &[O::InterruptMask(mask as u8)]);
            }
        }
        return true;
    }
    if a & 0xfff0 == 0xf7e0 && b & 0xf000 == 0x8000 {
        i.build(M::Hvc, &[imm(((a & 15) << 12) | (b & 0xfff))]);
        return true;
    }
    if a & 0xfff0 == 0xf7f0 && b == 0x8000 {
        i.build(M::Smc, &[imm(a & 15)]);
        return true;
    }
    if a == 0xf3de && b == 0x8f00 {
        i.build(M::Eret, &[]);
        return true;
    }
    if a == 0xf3de && b & 0xff00 == 0x8f00 {
        i.set_flags = true;
        i.build(M::Sub, &[r(15), r(14), imm(b & 255)]);
        return true;
    }
    if a == 0xf78f && b & 0xfffc == 0x8000 {
        match b & 3 {
            1 => i.build(M::Dcps1, &[]),
            2 => i.build(M::Dcps2, &[]),
            3 => i.build(M::Dcps3, &[]),
            _ => (),
        };
        return true;
    }
    if a & 0xfff0 == 0xf3c0 && b == 0x8f00 {
        if a & 15 != 15 {
            i.build(M::Bxj, &[r(a)]);
        }
        return true;
    }
    if a & 0xfe50 == 0xe810 && b == 0xc000 {
        let rn = a & 15;
        if rn != 15 {
            i.build(
                if a & 0x180 == 0x180 {
                    M::Rfeia
                } else if a & 0x180 == 0 {
                    M::Rfedb
                } else {
                    return true;
                },
                &[base(rn, a & 32 != 0)],
            );
        }
        return true;
    }
    if a & 0xfe5f == 0xe80d && b & 0xffe0 == 0xc000 {
        i.build(
            if a & 0x180 == 0x180 {
                M::Srsia
            } else if a & 0x180 == 0 {
                M::Srsdb
            } else {
                return true;
            },
            &[base(13, a & 32 != 0), imm(b & 31)],
        );
        return true;
    }
    if a & 0xec00 == 0xec00 {
        return coprocessor(i, (w & 0x0fffffff) | 0xe0000000, a & 0x1000 != 0);
    }
    false
}

pub(super) fn thumb16(i: &mut Instruction) -> bool {
    let w = i.word;
    if w & 0xfff7 == 0xb610 {
        i.build(M::Setpan, &[imm((w >> 3) & 1)]);
        return true;
    }
    if w & 0xffe8 == 0xb660 {
        let mask = (w & 7) as u8;
        if mask != 0 {
            i.build(
                if w & 16 == 0 { M::Cpsie } else { M::Cpsid },
                &[O::InterruptMask(mask)],
            );
        }
        return true;
    }
    if w & 0xfff7 == 0xb650 {
        i.build(
            M::Setend,
            &[O::Endianness(if w & 8 == 0 {
                Endianness::Little
            } else {
                Endianness::Big
            })],
        );
        return true;
    }
    if w == 0xbf50 {
        i.build(M::Sevl, &[]);
        return true;
    }
    if w & 0xffc0 == 0xba80 {
        i.build(M::Hlt, &[imm(w & 63)]);
        return true;
    }
    false
}

fn thumb_atomic(i: &mut Instruction, a: u32, b: u32) -> bool {
    let load = a & 16 != 0;
    let rn = a & 15;
    let rt = b >> 12;
    let rt2 = (b >> 8) & 15;
    let rd = b & 15;
    let op = (b >> 4) & 15;
    // TBB/TBH share the first halfword, and belong to the branch decoder.
    if load && b & 0xffe0 == 0xf000 {
        return false;
    }
    let (m, double, plain) = match (load, op) {
        (true, 4) => (M::Ldrexb, false, false),
        (true, 5) => (M::Ldrexh, false, false),
        (true, 7) => (M::Ldrexd, true, false),
        (false, 4) => (M::Strexb, false, false),
        (false, 5) => (M::Strexh, false, false),
        (false, 7) => (M::Strexd, true, false),
        (true, 8) => (M::Ldab, false, true),
        (true, 9) => (M::Ldah, false, true),
        (true, 10) => (M::Lda, false, true),
        (false, 8) => (M::Stlb, false, true),
        (false, 9) => (M::Stlh, false, true),
        (false, 10) => (M::Stl, false, true),
        (true, 12) => (M::Ldaexb, false, false),
        (true, 13) => (M::Ldaexh, false, false),
        (true, 14) => (M::Ldaex, false, false),
        (true, 15) => (M::Ldaexd, true, false),
        (false, 12) => (M::Stlexb, false, false),
        (false, 13) => (M::Stlexh, false, false),
        (false, 14) => (M::Stlex, false, false),
        (false, 15) => (M::Stlexd, true, false),
        _ => return false,
    };
    if rn == 15
        || rt == 15
        || (!double && rt2 != 15)
        || (double && (rt2 == 15 || rt2 == rt))
        || ((load || plain) && rd != 15)
        || (!load && !plain && (rd == 15 || rd == rt || rd == rn || (double && rd == rt2)))
    {
        return true;
    }
    if load || plain {
        if double {
            i.build(m, &[r(rt), r(rt2), mem(rn, 0)]);
        } else {
            i.build(m, &[r(rt), mem(rn, 0)]);
        }
    } else if double {
        i.build(m, &[r(rd), r(rt), r(rt2), mem(rn, 0)]);
    } else {
        i.build(m, &[r(rd), r(rt), mem(rn, 0)]);
    }
    true
}

fn reg_op(i: &Instruction, n: usize) -> Result<u32, EncodeError> {
    match i.op(n) {
        O::Register(r) => Ok(r.number() as u32),
        _ => Err(EncodeError::InvalidOperand),
    }
}
fn imm_op(i: &Instruction, n: usize, max: u32) -> Result<u32, EncodeError> {
    match i.op(n) {
        O::Immediate(v) if v <= max => Ok(v),
        O::Immediate(_) => Err(EncodeError::InvalidImmediate),
        _ => Err(EncodeError::InvalidOperand),
    }
}
fn memory(i: &Instruction, n: usize) -> Result<MemoryOperand, EncodeError> {
    match i.op(n) {
        O::Memory(a) => Ok(a),
        _ => Err(EncodeError::InvalidOperand),
    }
}
fn base_op(i: &Instruction, n: usize) -> Result<(u32, bool), EncodeError> {
    match i.op(n) {
        O::Register(r) => Ok((r.number() as u32, false)),
        O::WritebackRegister(r) => Ok((r.number() as u32, true)),
        _ => Err(EncodeError::InvalidOperand),
    }
}
fn mprofile_number(s: SR) -> Result<u32, EncodeError> {
    Ok(match s {
        SR::Apsr => 0,
        SR::Iapsr => 1,
        SR::Eapsr => 2,
        SR::Xpsr => 3,
        SR::Ipsr => 5,
        SR::Epsr => 6,
        SR::Iepsr => 7,
        SR::Msp => 8,
        SR::Psp => 9,
        SR::Primask => 16,
        SR::Basepri => 17,
        SR::BasepriMax => 18,
        SR::Faultmask => 19,
        SR::Control => 20,
        _ => return Err(EncodeError::InvalidOperand),
    })
}
fn rotate_imm(v: u32) -> Result<u32, EncodeError> {
    for n in 0..16 {
        let b = v.rotate_left(n * 2);
        if b <= 255 {
            return Ok((n << 8) | b);
        }
    }
    Err(EncodeError::InvalidImmediate)
}
// (load, size A32: word/double/byte/half, kind: exclusive/acquire/plain).
fn atomic_kind(m: M) -> Option<(bool, u32, u32)> {
    Some(match m {
        M::Ldrex => (true, 0, 0),
        M::Ldrexd => (true, 1, 0),
        M::Ldrexb => (true, 2, 0),
        M::Ldrexh => (true, 3, 0),
        M::Strex => (false, 0, 0),
        M::Strexd => (false, 1, 0),
        M::Strexb => (false, 2, 0),
        M::Strexh => (false, 3, 0),
        M::Ldaex => (true, 0, 1),
        M::Ldaexd => (true, 1, 1),
        M::Ldaexb => (true, 2, 1),
        M::Ldaexh => (true, 3, 1),
        M::Stlex => (false, 0, 1),
        M::Stlexd => (false, 1, 1),
        M::Stlexb => (false, 2, 1),
        M::Stlexh => (false, 3, 1),
        M::Lda => (true, 0, 2),
        M::Ldab => (true, 2, 2),
        M::Ldah => (true, 3, 2),
        M::Stl => (false, 0, 2),
        M::Stlb => (false, 2, 2),
        M::Stlh => (false, 3, 2),
        _ => return None,
    })
}
fn encode_atomic(i: &Instruction, load: bool, size: u32, kind: u32) -> Result<u32, EncodeError> {
    let double = size == 1;
    let plain = kind == 2;
    let start = if load || plain { 0 } else { 1 };
    let rt = reg_op(i, start)?;
    let rt2 = if double { reg_op(i, start + 1)? } else { 15 };
    let rd = if load || plain { 15 } else { reg_op(i, 0)? };
    let a = memory(i, start + if double { 2 } else { 1 })?;
    if a.index.is_some() || a.shift.is_some() || a.mode != IndexMode::Offset {
        return Err(EncodeError::InvalidOperand);
    }
    let rn = a.base.number() as u32;
    if i.isa == Isa::Arm {
        if a.displacement != 0 || double && rt2 != rt + 1 {
            return Err(EncodeError::InvalidOperand);
        }
        let flavor = match kind {
            0 => 15,
            1 => 14,
            _ => 12,
        };
        Ok(0x01800090
            | (size << 21)
            | ((load as u32) << 20)
            | (rn << 16)
            | ((if load { rt } else { rd }) << 12)
            | (flavor << 8)
            | if load { 15 } else { rt })
    } else if size == 0 && kind == 0 {
        if a.displacement < 0 || a.displacement > 1020 || a.displacement % 4 != 0 {
            return Err(EncodeError::InvalidImmediate);
        }
        Ok((if load { 0xe8500000 } else { 0xe8400000 })
            | (rn << 16)
            | (rt << 12)
            | (rd << 8)
            | ((a.displacement as u32) >> 2))
    } else {
        if a.displacement != 0 {
            return Err(EncodeError::InvalidImmediate);
        }
        let op = match (kind, size) {
            (0, 2) => 4,
            (0, 3) => 5,
            (0, 1) => 7,
            (1, 2) => 12,
            (1, 3) => 13,
            (1, 0) => 14,
            (1, 1) => 15,
            (2, 2) => 8,
            (2, 3) => 9,
            (2, 0) => 10,
            _ => return Err(EncodeError::InvalidOperand),
        };
        Ok((if load { 0xe8d00000 } else { 0xe8c00000 })
            | (rn << 16)
            | (rt << 12)
            | (rt2 << 8)
            | (op << 4)
            | rd)
    }
}
fn cp_op(i: &Instruction, n: usize, register: bool) -> Result<u32, EncodeError> {
    match (i.op(n), register) {
        (O::Coprocessor(v), false) | (O::CoprocessorRegister(v), true) if v < 16 => Ok(v as u32),
        _ => Err(EncodeError::InvalidOperand),
    }
}
fn encode_coprocessor(i: &Instruction) -> Result<u32, EncodeError> {
    let m = i.mnemonic;
    let (load, long, unconditional, group) = match m {
        M::Mrc => (true, false, false, 0),
        M::Mcr => (false, false, false, 0),
        M::Mrc2 => (true, false, true, 0),
        M::Mcr2 => (false, false, true, 0),
        M::Mrrc => (true, false, false, 1),
        M::Mcrr => (false, false, false, 1),
        M::Mrrc2 => (true, false, true, 1),
        M::Mcrr2 => (false, false, true, 1),
        M::Cdp => (false, false, false, 2),
        M::Cdp2 => (false, false, true, 2),
        M::Ldc => (true, false, false, 3),
        M::Ldcl => (true, true, false, 3),
        M::Ldc2 => (true, false, true, 3),
        M::Ldc2l => (true, true, true, 3),
        M::Stc => (false, false, false, 3),
        M::Stcl => (false, true, false, 3),
        M::Stc2 => (false, false, true, 3),
        M::Stc2l => (false, true, true, 3),
        _ => return Err(EncodeError::Unsupported),
    };
    let cp = cp_op(i, 0, false)?;
    let mut w = cp << 8;
    match group {
        0 => {
            let rt = if load && i.op(2) == O::SystemRegister(SR::ApsrNzcv) {
                15
            } else {
                reg_op(i, 2)?
            };
            w |= 0x0e000010
                | ((load as u32) << 20)
                | (imm_op(i, 1, 7)? << 21)
                | (rt << 12)
                | (cp_op(i, 3, true)? << 16)
                | cp_op(i, 4, true)?
                | (imm_op(i, 5, 7)? << 5);
        }
        1 => {
            w |= 0x0c400000
                | ((load as u32) << 20)
                | (imm_op(i, 1, 15)? << 4)
                | (reg_op(i, 2)? << 12)
                | (reg_op(i, 3)? << 16)
                | cp_op(i, 4, true)?;
        }
        2 => {
            w |= 0x0e000000
                | (imm_op(i, 1, 15)? << 20)
                | (cp_op(i, 2, true)? << 12)
                | (cp_op(i, 3, true)? << 16)
                | cp_op(i, 4, true)?
                | (imm_op(i, 5, 7)? << 5);
        }
        _ => {
            let a = memory(i, 2)?;
            if a.index.is_some() || a.shift.is_some() {
                return Err(EncodeError::InvalidOperand);
            }
            w |= 0x0c000000
                | ((load as u32) << 20)
                | ((long as u32) << 22)
                | ((a.base.number() as u32) << 16)
                | (cp_op(i, 1, true)? << 12);
            if let O::CoprocessorOption(v) = i.op(3) {
                if a.mode != IndexMode::Offset || a.displacement != 0 {
                    return Err(EncodeError::InvalidOperand);
                }
                w |= 0x800000 | v as u32;
            } else {
                let d = a.displacement;
                let magnitude = d.unsigned_abs();
                if magnitude > 1020 || magnitude % 4 != 0 {
                    return Err(EncodeError::InvalidImmediate);
                }
                w |= (magnitude / 4) | ((if d == 0 { a.add } else { d > 0 }) as u32) << 23;
                w |= match a.mode {
                    IndexMode::Offset => 0x1000000,
                    IndexMode::PreIndex => 0x1200000,
                    IndexMode::PostIndex => 0x200000,
                };
            }
        }
    }
    Ok(w | if unconditional {
        0xf0000000
    } else if i.isa == Isa::Thumb {
        0xe0000000
    } else {
        (i.condition as u32) << 28
    })
}

/// Reconstruct these encoding families using semantic operands only.
pub(super) fn encode(i: &Instruction) -> Result<u32, EncodeError> {
    if matches!(i.mnemonic, M::Enterx | M::Leavex) {
        if i.profile != Profile::Application
            || i.isa != Isa::Thumb
            || i.len != 4
            || i.op_count() != 0
            || i.set_flags
            || i.in_it
            || i.condition != Condition::Al
            || !i.vector_suffix.is_empty()
            || i.vector_predicate != super::VectorPredicate::None
            || i.vpt_mask != 0
        {
            return Err(EncodeError::InvalidOperand);
        }
        return Ok(if i.mnemonic == M::Enterx {
            0xf3bf8f1f
        } else {
            0xf3bf8f0f
        });
    }
    if i.mnemonic == M::Dfb {
        if i.profile != Profile::RealTime
            || i.len != 4
            || i.op_count() != 0
            || i.set_flags
            || i.vector_predicate != super::VectorPredicate::None
            || i.vpt_mask != 0
            || !i.vector_suffix.is_empty()
            || i.condition != Condition::Al && (i.isa == Isa::Arm || !i.in_it)
        {
            return Err(EncodeError::InvalidOperand);
        }
        return Ok(if i.isa == Isa::Arm {
            0xf57ff04c
        } else {
            0xf3bf8f4c
        });
    }
    let thumb = i.isa == Isa::Thumb;
    let c = (i.condition as u32) << 28;
    let m = i.mnemonic;
    if thumb && i.len == 2 {
        return Ok(match m {
            M::Cpsie | M::Cpsid if i.op_count() == 1 => {
                let mask = match i.op(0) {
                    O::InterruptMask(v) if v > 0 && v < 8 => v as u32,
                    _ => return Err(EncodeError::InvalidOperand),
                };
                0xb660 | ((m == M::Cpsid) as u32) << 4 | mask
            }
            M::Setend => match i.op(0) {
                O::Endianness(e) => 0xb650 | ((e == Endianness::Big) as u32) << 3,
                _ => return Err(EncodeError::InvalidOperand),
            },
            M::Sevl if i.op_count() == 0 => 0xbf50,
            M::Hlt => 0xba80 | imm_op(i, 0, 63)?,
            M::Setpan => 0xb610 | (imm_op(i, 0, 1)? << 3),
            _ => return Err(EncodeError::Unsupported),
        });
    }
    let w = if let Some((load, size, kind)) = atomic_kind(m) {
        let w = encode_atomic(i, load, size, kind)?;
        if thumb {
            w
        } else {
            w | c
        }
    } else {
        match m {
            M::Setpan if !thumb => 0xf1100000 | (imm_op(i, 0, 1)? << 9),
            M::Tsb => {
                if i.op(0) != O::BarrierOption(16) {
                    return Err(EncodeError::InvalidOperand);
                }
                if thumb {
                    0xf3af8012
                } else {
                    c | 0x0320f012
                }
            }
            M::Clrbhb => {
                if thumb {
                    0xf3af8016
                } else {
                    c | 0x0320f016
                }
            }
            M::Dcps1 | M::Dcps2 | M::Dcps3 if thumb => {
                0xf78f8000
                    | match m {
                        M::Dcps1 => 1,
                        M::Dcps2 => 2,
                        _ => 3,
                    }
            }
            M::Sub if thumb && i.set_flags && i.op(0) == r(15) && i.op(1) == r(14) => {
                0xf3de8f00 | imm_op(i, 2, 255)?
            }
            M::Mrs | M::Msr => {
                let read = m == M::Mrs;
                let sys = i.op(if read { 1 } else { 0 });
                let rt = reg_op(i, if read { 0 } else { 1 }).ok();
                match sys {
                    O::StatusRegister { spsr, mask } => {
                        if mask > 15 || (!read && mask == 0) {
                            return Err(EncodeError::InvalidOperand);
                        }
                        if thumb {
                            let rt = rt.ok_or(EncodeError::InvalidOperand)?;
                            if read {
                                0xf3ef8000 | ((spsr as u32) << 20) | (rt << 8)
                            } else {
                                0xf3808000
                                    | ((spsr as u32) << 20)
                                    | (rt << 16)
                                    | ((mask as u32) << 8)
                            }
                        } else if read {
                            c | 0x010f0000
                                | ((spsr as u32) << 22)
                                | (rt.ok_or(EncodeError::InvalidOperand)? << 12)
                        } else {
                            let src = match i.op(1) {
                                O::Register(_) => rt.ok_or(EncodeError::InvalidOperand)?,
                                O::Immediate(v) => 0x2000000 | rotate_imm(v)?,
                                _ => return Err(EncodeError::InvalidOperand),
                            };
                            c | 0x0120f000 | ((spsr as u32) << 22) | ((mask as u32) << 16) | src
                        }
                    }
                    O::SystemRegister(SR::Banked { spsr, encoding }) => {
                        if !bank_valid(spsr, encoding) {
                            return Err(EncodeError::InvalidOperand);
                        }
                        let rt = rt.ok_or(EncodeError::InvalidOperand)?;
                        let sys = encoding as u32;
                        if thumb {
                            if read {
                                0xf3e08020
                                    | ((spsr as u32) << 20)
                                    | ((sys & 15) << 16)
                                    | (rt << 8)
                                    | (sys & 16)
                            } else {
                                0xf3808020
                                    | ((spsr as u32) << 20)
                                    | (rt << 16)
                                    | ((sys & 15) << 8)
                                    | (sys & 16)
                            }
                        } else {
                            c | if read {
                                0x01000200 | (rt << 12)
                            } else {
                                0x0120f200 | rt
                            } | ((spsr as u32) << 22)
                                | ((sys & 15) << 16)
                                | ((sys & 16) << 4)
                        }
                    }
                    O::SystemRegister(s) if thumb => {
                        let sys = mprofile_number(s)?;
                        let rt = rt.ok_or(EncodeError::InvalidOperand)?;
                        if read {
                            0xf3ef8000 | (rt << 8) | sys
                        } else {
                            0xf3808800 | (rt << 16) | sys
                        }
                    }
                    _ => return Err(EncodeError::InvalidOperand),
                }
            }
            M::Clrex => {
                if thumb {
                    0xf3bf8f2f
                } else {
                    0xf57ff01f
                }
            }
            M::Ssbb | M::Pssbb | M::Sb => {
                let byte = match m {
                    M::Ssbb => 0x40,
                    M::Pssbb => 0x44,
                    _ => 0x70,
                };
                if thumb {
                    0xf3bf8f00 | byte
                } else {
                    0xf57ff000 | byte
                }
            }
            M::Esb | M::Csdb => {
                let byte = if m == M::Esb { 16 } else { 20 };
                if thumb {
                    0xf3af8000 | byte
                } else {
                    c | 0x0320f000 | byte
                }
            }
            M::Dmb | M::Dsb | M::Isb => {
                let option = match i.op(0) {
                    O::BarrierOption(v) if v < 16 => v as u32,
                    O::Immediate(v) if v < 16 => v,
                    _ => return Err(EncodeError::InvalidImmediate),
                };
                let op = match m {
                    M::Dsb => 4,
                    M::Dmb => 5,
                    _ => 6,
                };
                if thumb {
                    0xf3bf8f00 | (op << 4) | option
                } else {
                    0xf57ff000 | (op << 4) | option
                }
            }
            M::Swp | M::Swpb if !thumb => {
                let a = memory(i, 2)?;
                if a.displacement != 0
                    || a.index.is_some()
                    || a.shift.is_some()
                    || a.mode != IndexMode::Offset
                {
                    return Err(EncodeError::InvalidOperand);
                }
                c | 0x01000090
                    | ((m == M::Swpb) as u32) << 22
                    | ((a.base.number() as u32) << 16)
                    | (reg_op(i, 0)? << 12)
                    | reg_op(i, 1)?
            }
            M::Hvc => {
                let v = imm_op(i, 0, 65535)?;
                if thumb {
                    0xf7e08000 | ((v >> 12) << 16) | (v & 4095)
                } else {
                    c | 0x01400070 | ((v & 0xfff0) << 4) | (v & 15)
                }
            }
            M::Hlt if !thumb => {
                let v = imm_op(i, 0, 65535)?;
                c | 0x01000070 | ((v & 0xfff0) << 4) | (v & 15)
            }
            M::Smc => {
                let v = imm_op(i, 0, 15)?;
                if thumb {
                    0xf7f08000 | (v << 16)
                } else {
                    c | 0x01600070 | v
                }
            }
            M::Eret => {
                if thumb {
                    0xf3de8f00
                } else {
                    c | 0x0160006e
                }
            }
            M::Bxj => {
                if thumb {
                    0xf3c08f00 | (reg_op(i, 0)? << 16)
                } else {
                    c | 0x012fff20 | reg_op(i, 0)?
                }
            }
            M::Sevl => {
                if thumb {
                    0xf3af8005
                } else {
                    c | 0x0320f005
                }
            }
            M::Dbg => {
                let v = imm_op(i, 0, 15)?;
                if thumb {
                    0xf3af80f0 | v
                } else {
                    c | 0x0320f0f0 | v
                }
            }
            M::Cps | M::Cpsie | M::Cpsid => {
                let imod = match m {
                    M::Cps => 0,
                    M::Cpsie => 2,
                    _ => 3,
                };
                let mask = if m == M::Cps {
                    0
                } else {
                    match i.op(0) {
                        O::InterruptMask(v) if v > 0 && v < 8 => v as u32,
                        _ => return Err(EncodeError::InvalidOperand),
                    }
                };
                let change = m == M::Cps || i.op_count() == 2;
                let mode = if change {
                    imm_op(i, if m == M::Cps { 0 } else { 1 }, 31)?
                } else {
                    0
                };
                if thumb {
                    0xf3af8000 | (imod << 9) | ((change as u32) << 8) | (mask << 5) | mode
                } else {
                    0xf1000000 | (imod << 18) | ((change as u32) << 17) | (mask << 6) | mode
                }
            }
            M::Setend if !thumb => {
                let big = match i.op(0) {
                    O::Endianness(e) => e == Endianness::Big,
                    _ => return Err(EncodeError::InvalidOperand),
                };
                0xf1010000 | ((big as u32) << 9)
            }
            M::Rfeia
            | M::Rfeib
            | M::Rfeda
            | M::Rfedb
            | M::Srsia
            | M::Srsib
            | M::Srsda
            | M::Srsdb => {
                let srs = matches!(m, M::Srsia | M::Srsib | M::Srsda | M::Srsdb);
                let pre = matches!(m, M::Rfeib | M::Rfedb | M::Srsib | M::Srsdb);
                let up = matches!(m, M::Rfeia | M::Rfeib | M::Srsia | M::Srsib);
                let (rn, wb) = base_op(i, 0)?;
                if srs && rn != 13 {
                    return Err(EncodeError::InvalidOperand);
                }
                let mode = if srs { imm_op(i, 1, 31)? } else { 0 };
                if thumb {
                    if pre == up {
                        return Err(EncodeError::InvalidOperand);
                    }
                    0xe800c000
                        | ((if up { 3 } else { 0 }) << 23)
                        | ((wb as u32) << 21)
                        | (rn << 16)
                        | if srs { mode } else { 0x100000 }
                } else {
                    0xf8000000
                        | ((pre as u32) << 24)
                        | ((up as u32) << 23)
                        | ((wb as u32) << 21)
                        | (rn << 16)
                        | if srs { 0x400500 | mode } else { 0x100a00 }
                }
            }
            M::Pld | M::Pldw | M::Pli if thumb => {
                let a = memory(i, 0)?;
                if a.mode != IndexMode::Offset {
                    return Err(EncodeError::InvalidOperand);
                }
                let mut w = match m {
                    M::Pld => 0xf810f000,
                    M::Pldw => 0xf830f000,
                    _ => 0xf910f000,
                };
                w |= (a.base.number() as u32) << 16;
                if let Some(index) = a.index {
                    let shift = match a.shift {
                        None => 0,
                        Some(Shift::Immediate(ShiftKind::Lsl, n)) if n < 4 => n as u32,
                        _ => return Err(EncodeError::InvalidOperand),
                    };
                    if !a.add || a.displacement != 0 {
                        return Err(EncodeError::InvalidOperand);
                    }
                    w | (shift << 4) | index.number() as u32
                } else {
                    let magnitude = a.displacement.unsigned_abs();
                    if a.shift.is_some() || magnitude > 4095 {
                        return Err(EncodeError::InvalidImmediate);
                    }
                    if a.displacement > 0 || a.displacement == 0 && a.add {
                        w | 0x800000 | magnitude
                    } else if a.base == R::Pc {
                        w | magnitude
                    } else if magnitude <= 255 {
                        w | 0xc00 | magnitude
                    } else {
                        return Err(EncodeError::InvalidImmediate);
                    }
                }
            }
            M::Pld | M::Pldw | M::Pli => {
                let a = memory(i, 0)?;
                if a.mode != IndexMode::Offset {
                    return Err(EncodeError::InvalidOperand);
                }
                let mut w = match m {
                    M::Pld => 0xf550f000,
                    M::Pldw => 0xf510f000,
                    _ => 0xf450f000,
                };
                w |= (a.base.number() as u32) << 16;
                if let Some(index) = a.index {
                    let (kind, amount) = match a.shift {
                        None => (0, 0),
                        Some(Shift::Immediate(ShiftKind::Lsl, n)) if n < 32 => (0, n),
                        Some(Shift::Immediate(ShiftKind::Lsr, n)) if n > 0 && n <= 32 => {
                            (1, n & 31)
                        }
                        Some(Shift::Immediate(ShiftKind::Asr, n)) if n > 0 && n <= 32 => {
                            (2, n & 31)
                        }
                        Some(Shift::Immediate(ShiftKind::Ror, n)) if n > 0 && n < 32 => (3, n),
                        Some(Shift::Immediate(ShiftKind::Rrx, 0)) => (3, 0),
                        _ => return Err(EncodeError::InvalidOperand),
                    };
                    if a.displacement != 0 {
                        return Err(EncodeError::InvalidOperand);
                    }
                    w |= 0x2000000
                        | ((a.add as u32) << 23)
                        | (kind << 5)
                        | ((amount as u32) << 7)
                        | index.number() as u32;
                } else {
                    if a.shift.is_some() || a.displacement.unsigned_abs() > 4095 {
                        return Err(EncodeError::InvalidImmediate);
                    }
                    w |= ((if a.displacement == 0 {
                        a.add
                    } else {
                        a.displacement > 0
                    }) as u32)
                        << 23
                        | a.displacement.unsigned_abs();
                }
                w
            }
            _ => encode_coprocessor(i)?,
        }
    };
    // Enforce reserved register combinations and operand arity through the same
    // architecture decoder without inspecting the source encoding.
    let mut check = Instruction {
        word: w,
        isa: i.isa,
        profile: i.profile,
        len: 4,
        ..Instruction::default()
    };
    if thumb {
        check.condition = i.condition;
        thumb32(&mut check);
    } else {
        arm(&mut check);
    }
    let operands_match = check.op_count == i.op_count
        && check.operands().iter().enumerate().all(|(n, op)| {
            *op == i.op(n)
                || n == 2
                    && matches!(m, M::Mrc | M::Mrc2)
                    && *op == O::SystemRegister(SR::ApsrNzcv)
                    && i.op(n) == O::Register(R::Pc)
        });
    if check.mnemonic != m
        || !operands_match
        || check.condition != i.condition
        || check.set_flags != i.set_flags
    {
        return Err(EncodeError::InvalidOperand);
    }
    Ok(w)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn encoder_rebuilds_without_source_word() {
        for (isa, words) in [
            (
                Isa::Arm,
                &[
                    0xe10f0000, 0xe14f1000, 0xe12ff002, 0xe36ff4ff, 0xe1921f9f, 0xe1ba8f9f,
                    0xe1a4af92, 0xe1921c9f, 0xe182fc91, 0xe1ba8e9f, 0xe1a4ae92, 0xf57ff01f,
                    0xf10801c0, 0xf10e00d3, 0xf1020012, 0xf1010200, 0xe1412374, 0xe1600073,
                    0xe160006e, 0xe12fff22, 0xf8b20a00, 0xf96d0513, 0xee742fd5, 0xee473e38,
                    0xec510f34, 0xec432e56, 0xeec437c5, 0xedb43508, 0xec632604, 0xfc94270d,
                    0xe320f005, 0xe320f0f3, 0xf5d2f014, 0xf793f104, 0xf455f00c, 0xe1031092,
                    0xe1464095, 0xe1051200, 0xe14e2300, 0xe120f303, 0xe162f304,
                ][..],
            ),
            (
                Isa::Thumb,
                &[
                    0xf3ef8000, 0xf3ff8100, 0xf3828800, 0xf3838f00, 0xe8521f03, 0xe8da897f,
                    0xe8c4237a, 0xe8d21faf, 0xe8c21faf, 0xe8da89ff, 0xe8c423fa, 0xf3bf8f2f,
                    0xf3af8773, 0xf3af8112, 0xf7e18234, 0xf7f38000, 0xf3de8f00, 0xf3c28f00,
                    0xe9b2c000, 0xe82dc013, 0xee742fd5, 0xee473e38, 0xec510f34, 0xec432e56,
                    0xeec437c5, 0xedb43508, 0xec632604, 0xfc94270d, 0xf3af8005, 0xf3af80f3,
                    0xf3e58120, 0xf3fe8230, 0xf3838030, 0xf3948230, 0xf892f014, 0xf813fc0c,
                    0xf89ff014, 0xf81ff00c, 0xf812f023, 0xf8b2f014, 0xf833fc0c, 0xf832f023,
                    0xf992f014, 0xf913fc0c,
                ][..],
            ),
        ] {
            for &word in words {
                let mut i = Instruction {
                    word,
                    isa,
                    ..Instruction::default()
                };
                if isa == Isa::Arm {
                    arm(&mut i);
                } else {
                    thumb32(&mut i);
                }
                assert!(!i.is_invalid(), "{isa:?} {word:08x}");
                i.word = 0;
                assert_eq!(encode(&i), Ok(word), "{isa:?} {word:08x} {i:?}");
            }
        }
    }
}
