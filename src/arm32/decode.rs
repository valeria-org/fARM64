use super::{
    IndexMode, Instruction, MemoryOperand, Mnemonic as M, Operand as O, Register as R, Shift,
    ShiftKind as S,
};
use crate::Condition;

fn reg(n: u32) -> R {
    R::from_u8((n & 15) as u8).unwrap_or(R::R0)
}
fn r(n: u32) -> O {
    O::Register(reg(n))
}
fn imm(n: u32) -> O {
    O::Immediate(n)
}
fn sign(n: u32, bits: u32) -> u32 {
    ((n << (32 - bits)) as i32 >> (32 - bits)) as u32
}
fn target(i: &Instruction, offset: u32, bias: u32) -> O {
    O::Label(i.ip.wrapping_add(bias).wrapping_add(offset))
}
fn shift(kind: u32, amount: u32) -> Option<Shift> {
    let (kind, amount) = match (kind, amount) {
        (0, 0) => return None,
        (0, n) => (S::Lsl, n),
        (1, 0) => (S::Lsr, 32),
        (1, n) => (S::Lsr, n),
        (2, 0) => (S::Asr, 32),
        (2, n) => (S::Asr, n),
        (3, 0) => (S::Rrx, 0),
        (_, n) => (S::Ror, n),
    };
    Some(Shift::Immediate(kind, amount as u8))
}
fn shifted(n: u32, s: Option<Shift>) -> O {
    match s {
        Some(s) => O::ShiftedRegister(reg(n), s),
        None => r(n),
    }
}
fn mem(base: u32, displacement: i32) -> O {
    O::Memory(MemoryOperand {
        base: reg(base),
        index: None,
        displacement,
        add: true,
        shift: None,
        mode: IndexMode::Offset,
    })
}
fn hint(n: u32) -> Option<M> {
    Some(match n {
        0 => M::Nop,
        1 => M::Yield,
        2 => M::Wfe,
        3 => M::Wfi,
        4 => M::Sev,
        _ => return None,
    })
}
fn multiple(i: &mut Instruction, load: bool, pre: bool, up: bool, base: u32, wb: bool, list: u16) {
    if list == 0 {
        return;
    }
    if base == 13 && wb && ((!load && pre && !up) || (load && !pre && up)) {
        i.build(
            if load { M::Pop } else { M::Push },
            &[O::RegisterList(list)],
        );
    } else {
        let m = match (load, pre, up) {
            (true, false, true) => M::Ldmia,
            (false, false, true) => M::Stmia,
            (true, true, true) => M::Ldmib,
            (false, true, true) => M::Stmib,
            (true, false, false) => M::Ldmda,
            (false, false, false) => M::Stmda,
            (true, true, false) => M::Ldmdb,
            (false, true, false) => M::Stmdb,
        };
        i.build(
            m,
            &[
                if wb {
                    O::WritebackRegister(reg(base))
                } else {
                    r(base)
                },
                O::RegisterList(list),
            ],
        );
    }
}

pub(super) fn arm(i: &mut Instruction) {
    let w = i.word;
    let cond = w >> 28;
    i.condition = Condition::from_bits(cond as u8);
    if cond == 15 {
        // Unconditional space is a separate decode tree, never ordinary DP.
        i.condition = Condition::Al;
        if w & 0xfe00_0000 == 0xfa00_0000 {
            i.build(
                M::Blx,
                &[target(
                    i,
                    sign(((w & 0xffffff) << 2) | ((w >> 23) & 2), 26),
                    8,
                )],
            );
        } else if w & 0xffff_fff0 == 0xf57f_f040 {
            i.build(M::Dsb, &[imm(w & 15)]);
        } else if w & 0xffff_fff0 == 0xf57f_f050 {
            i.build(M::Dmb, &[imm(w & 15)]);
        } else if w & 0xffff_fff0 == 0xf57f_f060 {
            i.build(M::Isb, &[imm(w & 15)]);
        }
        return;
    }
    let rn = (w >> 16) & 15;
    let rd = (w >> 12) & 15;
    let reverse = match w & 0x0fff_0ff0 {
        0x06bf_0f30 => Some(M::Rev),
        0x06bf_0fb0 => Some(M::Rev16),
        0x06ff_0f30 => Some(M::Rbit),
        0x06ff_0fb0 => Some(M::Revsh),
        _ => None,
    };
    if let Some(m) = reverse {
        if rd == 15 || w & 15 == 15 {
            return;
        }
        i.build(m, &[r(rd), r(w)]);
        return;
    }
    let extend = match w & 0x0fff_03f0 {
        0x06bf_0070 => Some(M::Sxth),
        0x06af_0070 => Some(M::Sxtb),
        0x06ff_0070 => Some(M::Uxth),
        0x06ef_0070 => Some(M::Uxtb),
        _ => None,
    };
    if let Some(m) = extend {
        if rd == 15 || w & 15 == 15 {
            return;
        }
        let amount = ((w >> 10) & 3) * 8;
        i.build(
            m,
            &[
                r(rd),
                shifted(w, if amount == 0 { None } else { shift(3, amount) }),
            ],
        );
        return;
    }
    if w & 0x0fd0_f0f0 == 0x0710_f010 {
        if [rn, (w >> 8) & 15, w & 15].contains(&15) {
            return;
        }
        i.build(
            if w & (1 << 21) == 0 { M::Sdiv } else { M::Udiv },
            &[r(rn), r(w), r(w >> 8)],
        );
        return;
    }
    if w & 0x0fe0_0070 == 0x07c0_0010 {
        let lsb = (w >> 7) & 31;
        let msb = (w >> 16) & 31;
        if rd == 15 || msb < lsb {
            return;
        }
        if w & 15 == 15 {
            i.build(M::Bfc, &[r(rd), imm(lsb), imm(msb - lsb + 1)]);
        } else {
            i.build(M::Bfi, &[r(rd), r(w), imm(lsb), imm(msb - lsb + 1)]);
        }
        return;
    }
    if w & 0x0fa0_0070 == 0x07a0_0050 {
        let lsb = (w >> 7) & 31;
        let width = ((w >> 16) & 31) + 1;
        if rd == 15 || w & 15 == 15 || lsb + width > 32 {
            return;
        }
        i.build(
            if w & (1 << 22) == 0 { M::Sbfx } else { M::Ubfx },
            &[r(rd), r(w), imm(lsb), imm(width)],
        );
        return;
    }
    if w & 0x0fff_fff0 == 0x012f_ff10 || w & 0x0fff_fff0 == 0x012f_ff30 {
        if w & 15 == 15 {
            return;
        }
        i.build(if w & 0x20 == 0 { M::Bx } else { M::Blx }, &[r(w)]);
        return;
    }
    if w & 0x0ff0_00f0 == 0x0120_0070 {
        if cond != 14 {
            return;
        }
        i.build(M::Bkpt, &[imm(((w >> 4) & 0xfff0) | (w & 15))]);
        return;
    }
    if w & 0x0ff0_00f0 == 0x07f0_00f0 {
        i.build(M::Udf, &[imm(((w >> 4) & 0xfff0) | (w & 15))]);
        return;
    }
    if w & 0x0fff_0ff0 == 0x016f_0f10 {
        if rd == 15 || w & 15 == 15 {
            return;
        }
        i.build(M::Clz, &[r(rd), r(w)]);
        return;
    }
    if w & 0x0fff_ff00 == 0x0320_f000 {
        if let Some(m) = hint(w & 255) {
            i.build(m, &[]);
        }
        return;
    }
    if w & 0x0ff0_0000 == 0x0300_0000 || w & 0x0ff0_0000 == 0x0340_0000 {
        if rd == 15 {
            return;
        }
        i.build(
            if w & 0x0040_0000 == 0 {
                M::Movw
            } else {
                M::Movt
            },
            &[r(rd), imm(((w >> 4) & 0xf000) | (w & 0xfff))],
        );
        return;
    }
    // Multiply encodings overlap extra load/store and DP register space.
    if w & 0x0fc0_00f0 == 0x0000_0090 {
        let dest = (w >> 16) & 15;
        let acc = (w >> 12) & 15;
        let rs = (w >> 8) & 15;
        if dest == 15 || rs == 15 || w & 15 == 15 {
            return;
        }
        i.set_flags = w & (1 << 20) != 0;
        if w & (1 << 21) != 0 {
            if acc == 15 {
                return;
            }
            i.build(M::Mla, &[r(dest), r(w), r(rs), r(acc)]);
        } else if acc == 0 {
            i.build(M::Mul, &[r(dest), r(w), r(rs)]);
        }
        return;
    }
    if w & 0x0ff0_00f0 == 0x0060_0090 {
        if [rn, rd, (w >> 8) & 15, w & 15].contains(&15) {
            return;
        }
        i.build(M::Mls, &[r(rn), r(w), r(w >> 8), r(rd)]);
        return;
    }
    if w & 0x0f80_00f0 == 0x0080_0090 {
        if [rn, rd, (w >> 8) & 15, w & 15].contains(&15) || rn == rd {
            return;
        }
        i.set_flags = w & (1 << 20) != 0;
        let m = match (w >> 21) & 3 {
            0 => M::Umull,
            1 => M::Umlal,
            2 => M::Smull,
            _ => M::Smlal,
        };
        i.build(m, &[r(rd), r(rn), r(w), r(w >> 8)]);
        return;
    }
    if w & 0x0e00_0090 == 0x0000_0090 {
        let op = (w >> 5) & 3;
        if op == 0 {
            return;
        } // SWP/exclusives are not extra loads.
        let load = w & (1 << 20) != 0;
        let m = match (load, op) {
            (true, 1) => M::Ldrh,
            (false, 1) => M::Strh,
            (true, 2) => M::Ldrsb,
            (true, 3) => M::Ldrsh,
            (false, 2) => M::Ldrd,
            (false, 3) => M::Strd,
            _ => return,
        };
        let immediate = w & (1 << 22) != 0;
        if !immediate && w & 0xf00 != 0 {
            return;
        }
        let pre = w & (1 << 24) != 0;
        let wb = w & (1 << 21) != 0;
        if !pre && wb {
            return;
        } // unprivileged halfword/signed variants
        let up = w & (1 << 23) != 0;
        let off = (((w >> 4) & 0xf0) | (w & 15)) as i32;
        let memory = O::Memory(MemoryOperand {
            base: reg(rn),
            index: if immediate { None } else { Some(reg(w)) },
            displacement: if immediate {
                if up {
                    off
                } else {
                    -off
                }
            } else {
                0
            },
            add: up,
            shift: None,
            mode: if !pre {
                IndexMode::PostIndex
            } else if wb {
                IndexMode::PreIndex
            } else {
                IndexMode::Offset
            },
        });
        if rd == 15 || (rn == 15 && (!immediate || !pre || wb)) {
            return;
        }
        if matches!(m, M::Ldrd | M::Strd) {
            if rd & 1 != 0 || rd >= 14 {
                return;
            }
            i.build(m, &[r(rd), r(rd + 1), memory]);
        } else {
            i.build(m, &[r(rd), memory]);
        }
        return;
    }
    if w & 0x0e00_0000 == 0x0a00_0000 {
        i.build(
            if w & (1 << 24) != 0 { M::Bl } else { M::B },
            &[target(i, sign((w & 0xffffff) << 2, 26), 8)],
        );
        return;
    }
    if w & 0x0f00_0000 == 0x0f00_0000 {
        i.build(M::Svc, &[imm(w & 0xffffff)]);
        return;
    }
    if w & 0x0e00_0000 == 0x0800_0000 {
        if w & (1 << 22) != 0 || rn == 15 {
            return;
        } // user/exception banks
        multiple(
            i,
            w & (1 << 20) != 0,
            w & (1 << 24) != 0,
            w & (1 << 23) != 0,
            rn,
            w & (1 << 21) != 0,
            w as u16,
        );
        return;
    }
    if w & 0x0c00_0000 == 0x0400_0000 {
        let register = w & (1 << 25) != 0;
        if register && w & 16 != 0 {
            return;
        } // media instruction space
        let pre = w & (1 << 24) != 0;
        let wb = w & (1 << 21) != 0;
        let load = w & (1 << 20) != 0;
        let byte = w & (1 << 22) != 0;
        if (rn == 15 && (!pre || wb || register || !load)) || (byte && rd == 15) {
            return;
        }
        if (wb || !pre) && rn == rd {
            return;
        }
        let m = match (load, byte, !pre && wb) {
            (true, false, false) => M::Ldr,
            (false, false, false) => M::Str,
            (true, true, false) => M::Ldrb,
            (false, true, false) => M::Strb,
            (true, false, true) => M::Ldrt,
            (false, false, true) => M::Strt,
            (true, true, true) => M::Ldrbt,
            (false, true, true) => M::Strbt,
        };
        let up = w & (1 << 23) != 0;
        let off = (w & 0xfff) as i32;
        i.build(
            m,
            &[
                r(rd),
                O::Memory(MemoryOperand {
                    base: reg(rn),
                    index: if register { Some(reg(w)) } else { None },
                    displacement: if register {
                        0
                    } else if up {
                        off
                    } else {
                        -off
                    },
                    add: up,
                    shift: if register {
                        shift((w >> 5) & 3, (w >> 7) & 31)
                    } else {
                        None
                    },
                    mode: if !pre {
                        IndexMode::PostIndex
                    } else if wb {
                        IndexMode::PreIndex
                    } else {
                        IndexMode::Offset
                    },
                }),
            ],
        );
        return;
    }
    if w & 0x0c00_0000 == 0 {
        let op = (w >> 21) & 15;
        let flags = w & (1 << 20) != 0;
        let test = (8..=11).contains(&op);
        if test && (!flags || rd != 0) {
            return;
        } // misc/status space
        if (op == 13 || op == 15) && rn != 0 {
            return;
        }
        let immediate = w & (1 << 25) != 0;
        let src = if immediate {
            imm((w & 255).rotate_right(((w >> 8) & 15) * 2))
        } else if w & 16 == 0 {
            shifted(w, shift((w >> 5) & 3, (w >> 7) & 31))
        } else {
            if w & 128 != 0 || [rn, rd, (w >> 8) & 15, w & 15].contains(&15) {
                return;
            }
            shifted(
                w,
                Some(Shift::Register(
                    match (w >> 5) & 3 {
                        0 => S::Lsl,
                        1 => S::Lsr,
                        2 => S::Asr,
                        _ => S::Ror,
                    },
                    reg(w >> 8),
                )),
            )
        };
        i.set_flags = flags;
        let m = [
            M::And,
            M::Eor,
            M::Sub,
            M::Rsb,
            M::Add,
            M::Adc,
            M::Sbc,
            M::Rsc,
            M::Tst,
            M::Teq,
            M::Cmp,
            M::Cmn,
            M::Orr,
            M::Mov,
            M::Bic,
            M::Mvn,
        ][op as usize];
        if test {
            i.build(m, &[r(rn), src]);
        } else if op == 13 || op == 15 {
            i.build(m, &[r(rd), src]);
        } else {
            i.build(m, &[r(rd), r(rn), src]);
        }
    }
}

pub(super) fn thumb16(i: &mut Instruction, in_it: bool) {
    let w = i.word;
    let rd = w & 7;
    let rn = (w >> 3) & 7;
    let rm = (w >> 6) & 7;
    if w & 0xe000 == 0 {
        i.set_flags = !in_it;
        if w & 0x1800 != 0x1800 {
            let op = (w >> 11) & 3;
            let amount = (w >> 6) & 31;
            if op == 0 && amount == 0 {
                i.build(M::Mov, &[r(rd), r(rn)]);
            } else {
                i.build(
                    [M::Lsl, M::Lsr, M::Asr][op as usize],
                    &[r(rd), r(rn), imm(if amount == 0 { 32 } else { amount })],
                );
            }
        } else {
            i.build(
                if w & 0x200 == 0 { M::Add } else { M::Sub },
                &[r(rd), r(rn), if w & 0x400 == 0 { r(rm) } else { imm(rm) }],
            );
        }
    } else if w & 0xe000 == 0x2000 {
        let op = (w >> 11) & 3;
        i.set_flags = op == 1 || !in_it;
        i.build(
            [M::Mov, M::Cmp, M::Add, M::Sub][op as usize],
            &[r((w >> 8) & 7), imm(w & 255)],
        );
    } else if w & 0xfc00 == 0x4000 {
        let op = (w >> 6) & 15;
        i.set_flags = matches!(op, 8 | 10 | 11) || !in_it;
        let m = [
            M::And,
            M::Eor,
            M::Lsl,
            M::Lsr,
            M::Asr,
            M::Adc,
            M::Sbc,
            M::Ror,
            M::Tst,
            M::Rsb,
            M::Cmp,
            M::Cmn,
            M::Orr,
            M::Mul,
            M::Bic,
            M::Mvn,
        ][op as usize];
        if op == 9 {
            i.build(m, &[r(rd), r(rn), imm(0)]);
        } else {
            i.build(m, &[r(rd), r(rn)]);
        }
    } else if w & 0xfc00 == 0x4400 {
        let dest = rd | ((w >> 4) & 8);
        let src = (w >> 3) & 15;
        match (w >> 8) & 3 {
            0 => i.build(M::Add, &[r(dest), r(src)]),
            1 => {
                if dest == 15 || src == 15 || (dest < 8 && src < 8) {
                    return;
                }
                i.set_flags = true;
                i.build(M::Cmp, &[r(dest), r(src)]);
            }
            2 => i.build(M::Mov, &[r(dest), r(src)]),
            _ => {
                if w & 7 != 0 || src == 15 {
                    return;
                }
                i.build(if w & 128 == 0 { M::Bx } else { M::Blx }, &[r(src)]);
            }
        }
    } else if w & 0xf800 == 0x4800 {
        i.build(M::Ldr, &[r((w >> 8) & 7), mem(15, ((w & 255) * 4) as i32)]);
    } else if w & 0xf000 == 0x5000 {
        let m = [
            M::Str,
            M::Strh,
            M::Strb,
            M::Ldrsb,
            M::Ldr,
            M::Ldrh,
            M::Ldrb,
            M::Ldrsh,
        ][((w >> 9) & 7) as usize];
        i.build(
            m,
            &[
                r(rd),
                O::Memory(MemoryOperand {
                    base: reg(rn),
                    index: Some(reg(rm)),
                    displacement: 0,
                    add: true,
                    shift: None,
                    mode: IndexMode::Offset,
                }),
            ],
        );
    } else if w & 0xe000 == 0x6000 {
        let byte = w & 0x1000 != 0;
        let load = w & 0x800 != 0;
        let m = match (byte, load) {
            (false, false) => M::Str,
            (false, true) => M::Ldr,
            (true, false) => M::Strb,
            (true, true) => M::Ldrb,
        };
        i.build(
            m,
            &[
                r(rd),
                mem(rn, (((w >> 6) & 31) << if byte { 0 } else { 2 }) as i32),
            ],
        );
    } else if w & 0xf000 == 0x8000 {
        i.build(
            if w & 0x800 == 0 { M::Strh } else { M::Ldrh },
            &[r(rd), mem(rn, (((w >> 6) & 31) * 2) as i32)],
        );
    } else if w & 0xf000 == 0x9000 {
        i.build(
            if w & 0x800 == 0 { M::Str } else { M::Ldr },
            &[r((w >> 8) & 7), mem(13, ((w & 255) * 4) as i32)],
        );
    } else if w & 0xf000 == 0xa000 {
        if w & 0x800 == 0 {
            i.build(
                M::Adr,
                &[
                    r((w >> 8) & 7),
                    O::Label((i.ip.wrapping_add(4) & !3).wrapping_add((w & 255) * 4)),
                ],
            );
        } else {
            i.build(M::Add, &[r((w >> 8) & 7), r(13), imm((w & 255) * 4)]);
        }
    } else if w & 0xff00 == 0xb000 {
        i.build(
            if w & 128 == 0 { M::Add } else { M::Sub },
            &[r(13), imm((w & 127) * 4)],
        );
    } else if w & 0xf500 == 0xb100 {
        if in_it {
            return;
        }
        i.build(
            if w & 0x800 == 0 { M::Cbz } else { M::Cbnz },
            &[
                r(rd),
                target(i, ((w >> 3) & 31) * 2 + ((w >> 9) & 1) * 64, 4),
            ],
        );
    } else if w & 0xff00 == 0xb200 {
        i.build(
            [M::Sxth, M::Sxtb, M::Uxth, M::Uxtb][((w >> 6) & 3) as usize],
            &[r(rd), r(rn)],
        );
    } else if w & 0xf600 == 0xb400 {
        let load = w & 0x800 != 0;
        let list = (w & 255) as u16
            | if w & 0x100 != 0 {
                if load {
                    0x8000
                } else {
                    0x4000
                }
            } else {
                0
            };
        if list != 0 {
            i.build(
                if load { M::Pop } else { M::Push },
                &[O::RegisterList(list)],
            );
        }
    } else if w & 0xffe8 == 0xb660 {
        if w & 7 == 0 || in_it {
            return;
        }
        i.build(if w & 16 == 0 { M::Cpsie } else { M::Cpsid }, &[imm(w & 7)]);
    } else if w & 0xfff7 == 0xb650 {
        if in_it {
            return;
        }
        i.build(M::Setend, &[imm((w >> 3) & 1)]);
    } else if w & 0xff00 == 0xba00 {
        let m = match (w >> 6) & 3 {
            0 => M::Rev,
            1 => M::Rev16,
            3 => M::Revsh,
            _ => return,
        };
        i.build(m, &[r(rd), r(rn)]);
    } else if w & 0xff00 == 0xbe00 {
        i.build(M::Bkpt, &[imm(w & 255)]);
    } else if w & 0xff00 == 0xbf00 {
        let mask = (w & 15) as u8;
        let cond = ((w >> 4) & 15) as u8;
        if mask == 0 {
            if let Some(m) = hint(cond as u32) {
                i.build(m, &[]);
            }
        } else {
            if cond == 15 || (cond == 14 && mask.count_ones() != 1) {
                return;
            }
            i.it_mask = mask;
            i.condition = Condition::from_bits(cond);
            i.build(M::It, &[O::Condition(i.condition)]);
        }
    } else if w & 0xf000 == 0xc000 {
        let load = w & 0x800 != 0;
        let base = (w >> 8) & 7;
        let list = (w & 255) as u16;
        multiple(
            i,
            load,
            false,
            true,
            base,
            !load || list & (1 << base) == 0,
            list,
        );
    } else if w & 0xf000 == 0xd000 {
        let cond = (w >> 8) & 15;
        if cond == 14 {
            i.build(M::Udf, &[imm(w & 255)]);
        } else if cond == 15 {
            i.build(M::Svc, &[imm(w & 255)]);
        } else if !in_it {
            i.condition = Condition::from_bits(cond as u8);
            i.build(M::B, &[target(i, sign((w & 255) << 1, 9), 4)]);
        }
    } else if w & 0xf800 == 0xe000 {
        i.build(M::B, &[target(i, sign((w & 0x7ff) << 1, 12), 4)]);
    }
}

fn thumb_imm(n: u32) -> Option<u32> {
    if n >> 10 == 0 {
        let v = n & 255;
        if (n >> 8) & 3 != 0 && v == 0 {
            return None;
        }
        Some(match (n >> 8) & 3 {
            0 => v,
            1 => (v << 16) | v,
            2 => (v << 24) | (v << 8),
            _ => v * 0x01010101,
        })
    } else {
        Some((0x80 | (n & 127)).rotate_right((n >> 7) & 31))
    }
}

pub(super) fn thumb32(i: &mut Instruction) {
    let a = i.word >> 16;
    let b = i.word & 0xffff;
    let rn = a & 15;
    let rd = (b >> 8) & 15;
    let rm = b & 15;
    if b & 0x8000 == 0 && (a & 0xfff0 == 0xf340 || a & 0xfff0 == 0xf3c0 || a & 0xfff0 == 0xf360) {
        // Armv8-A permits R13; R14 has always been an ordinary operand here.
        if b & 0x8020 != 0 || rd == 15 {
            return;
        }
        let lsb = (((b >> 12) & 7) << 2) | ((b >> 6) & 3);
        let top = b & 31;
        if a & 0xfff0 == 0xf360 {
            if top < lsb {
                return;
            }
            if rn == 15 {
                i.build(M::Bfc, &[r(rd), imm(lsb), imm(top - lsb + 1)]);
            } else {
                i.build(M::Bfi, &[r(rd), r(rn), imm(lsb), imm(top - lsb + 1)]);
            }
        } else {
            if rn == 15 || lsb + top + 1 > 32 {
                return;
            }
            i.build(
                if a & 128 == 0 { M::Sbfx } else { M::Ubfx },
                &[r(rd), r(rn), imm(lsb), imm(top + 1)],
            );
        }
        return;
    }
    if a & 0xff8f == 0xfa0f && b & 0xf0c0 == 0xf080 {
        let m = match (a >> 4) & 7 {
            0 => M::Sxth,
            1 => M::Uxth,
            4 => M::Sxtb,
            5 => M::Uxtb,
            _ => return,
        };
        if rd == 15 || rm == 15 {
            return;
        }
        let amount = ((b >> 4) & 3) * 8;
        i.build(
            m,
            &[
                r(rd),
                shifted(rm, if amount == 0 { None } else { shift(3, amount) }),
            ],
        );
        return;
    }
    if a & 0xff80 == 0xfa00 && b & 0xf0f0 == 0xf000 {
        if [rn, rd, rm].contains(&15) {
            return;
        }
        i.set_flags = a & 16 != 0;
        i.build(
            [M::Lsl, M::Lsr, M::Asr, M::Ror][((a >> 5) & 3) as usize],
            &[r(rd), r(rn), r(rm)],
        );
        return;
    }
    if a & 0xff90 == 0xfb80 && b & 0xf0 == 0 {
        let lo = b >> 12;
        if [lo, rd, rn, rm].contains(&15) || lo == rd {
            return;
        }
        let m = match (a >> 5) & 3 {
            0 => M::Smull,
            1 => M::Umull,
            2 => M::Smlal,
            _ => M::Umlal,
        };
        i.build(m, &[r(lo), r(rd), r(rn), r(rm)]);
        return;
    }
    if a & 0xfe40 == 0xe840 {
        let pre = a & 0x100 != 0;
        let up = a & 128 != 0;
        let wb = a & 32 != 0;
        let load = a & 16 != 0;
        let first = b >> 12;
        if !pre && !wb
            || [first, rd].contains(&15)
            || first == rd
            || (rn == 15 && (!load || wb || !pre))
            || (wb && (rn == first || rn == rd))
        {
            return;
        }
        let off = ((b & 255) * 4) as i32;
        let memory = O::Memory(MemoryOperand {
            base: reg(rn),
            index: None,
            displacement: if up { off } else { -off },
            add: up,
            shift: None,
            mode: if !pre {
                IndexMode::PostIndex
            } else if wb {
                IndexMode::PreIndex
            } else {
                IndexMode::Offset
            },
        });
        i.build(
            if load { M::Ldrd } else { M::Strd },
            &[r(first), r(rd), memory],
        );
        return;
    }
    if a & 0xf800 == 0xf000 && b & 0x8000 != 0 {
        let s = (a >> 10) & 1;
        let j1 = (b >> 13) & 1;
        let j2 = (b >> 11) & 1;
        let i1 = (!(j1 ^ s)) & 1;
        let i2 = (!(j2 ^ s)) & 1;
        let offset = (s << 24) | (i1 << 23) | (i2 << 22) | ((a & 0x3ff) << 12) | ((b & 0x7ff) << 1);
        match b & 0xd000 {
            0xd000 => i.build(M::Bl, &[target(i, sign(offset, 25), 4)]),
            0xc000 => {
                if b & 1 != 0 {
                    return;
                }
                i.build(
                    M::Blx,
                    &[O::Label(
                        (i.ip.wrapping_add(4) & !3).wrapping_add(sign(offset & !3, 25)),
                    )],
                );
            }
            0x9000 => i.build(M::B, &[target(i, sign(offset, 25), 4)]),
            _ => {
                let cond = (a >> 6) & 15;
                if cond < 14 {
                    if i.condition != Condition::Al {
                        return;
                    }
                    i.condition = Condition::from_bits(cond as u8);
                    let off =
                        (s << 20) | (j2 << 19) | (j1 << 18) | ((a & 63) << 12) | ((b & 0x7ff) << 1);
                    i.build(M::B, &[target(i, sign(off, 21), 4)]);
                } else if a == 0xf3af && b & 0xff00 == 0x8000 {
                    if let Some(m) = hint(b & 255) {
                        i.build(m, &[]);
                    }
                } else if a == 0xf3bf && b & 0xff00 == 0x8f00 {
                    let m = match (b >> 4) & 15 {
                        4 => M::Dsb,
                        5 => M::Dmb,
                        6 => M::Isb,
                        _ => return,
                    };
                    i.build(m, &[imm(b & 15)]);
                } else if a & 0xfff0 == 0xf7f0 && b & 0xf000 == 0xa000 {
                    i.build(M::Udf, &[imm(((a & 15) << 12) | (b & 0xfff))]);
                }
            }
        }
        return;
    }
    if a & 0xfbf0 == 0xf240 || a & 0xfbf0 == 0xf2c0 {
        if b & 0x8000 != 0 || rd == 15 {
            return;
        }
        let value = ((a & 15) << 12) | (((a >> 10) & 1) << 11) | (((b >> 12) & 7) << 8) | (b & 255);
        i.build(
            if a & 128 == 0 { M::Movw } else { M::Movt },
            &[r(rd), imm(value)],
        );
        return;
    }
    if a & 0xfbf0 == 0xf200 || a & 0xfbf0 == 0xf2a0 {
        if b & 0x8000 != 0 || rd == 15 {
            return;
        }
        let value = (((a >> 10) & 1) << 11) | (((b >> 12) & 7) << 8) | (b & 255);
        let sub = a & 128 != 0;
        if rn == 15 && !(sub && value == 0) {
            let base = i.ip.wrapping_add(4) & !3;
            i.build(
                M::Adr,
                &[
                    r(rd),
                    O::Label(if sub {
                        base.wrapping_sub(value)
                    } else {
                        base.wrapping_add(value)
                    }),
                ],
            );
        } else {
            i.build(
                if sub { M::Subw } else { M::Addw },
                &[r(rd), r(rn), imm(value)],
            );
        }
        return;
    }
    if a & 0xfa00 == 0xf000 && b & 0x8000 == 0 {
        let op = (a >> 5) & 15;
        let flags = a & 16 != 0;
        let n = (((a >> 10) & 1) << 11) | (((b >> 12) & 7) << 8) | (b & 255);
        let Some(value) = thumb_imm(n) else {
            return;
        };
        let m = match op {
            0 => M::And,
            1 => M::Bic,
            2 => M::Orr,
            3 => M::Mvn,
            4 => M::Eor,
            8 => M::Add,
            10 => M::Adc,
            11 => M::Sbc,
            13 => M::Sub,
            14 => M::Rsb,
            _ => return,
        };
        // ORN is currently accepted only through its MVN alias.
        if op == 3 && rn != 15 {
            return;
        }
        i.set_flags = flags;
        dp_thumb(i, m, rn, rd, imm(value));
        return;
    }
    if a & 0xfe00 == 0xea00 && b & 0x8000 == 0 {
        let op = (a >> 5) & 15;
        let m = match op {
            0 => M::And,
            1 => M::Bic,
            2 => M::Orr,
            3 => M::Mvn,
            4 => M::Eor,
            8 => M::Add,
            10 => M::Adc,
            11 => M::Sbc,
            13 => M::Sub,
            14 => M::Rsb,
            _ => return,
        };
        if rm == 15 || (op == 3 && rn != 15) {
            return;
        }
        i.set_flags = a & 16 != 0;
        dp_thumb(
            i,
            m,
            rn,
            rd,
            shifted(
                rm,
                shift((b >> 4) & 3, (((b >> 12) & 7) << 2) | ((b >> 6) & 3)),
            ),
        );
        return;
    }
    if a & 0xff00 == 0xf800 || a & 0xff00 == 0xf900 {
        let op = (a >> 4) & 31;
        let m = match op {
            0 | 8 => M::Strb,
            1 | 9 => M::Ldrb,
            2 | 10 => M::Strh,
            3 | 11 => M::Ldrh,
            4 | 12 => M::Str,
            5 | 13 => M::Ldr,
            17 | 25 => M::Ldrsb,
            19 | 27 => M::Ldrsh,
            _ => return,
        };
        let dest = b >> 12;
        if dest == 15 && m != M::Ldr {
            return;
        } // preload aliases
        let memory = if rn == 15 {
            if !matches!(m, M::Ldr | M::Ldrb | M::Ldrh | M::Ldrsb | M::Ldrsh) {
                return;
            }
            mem(
                15,
                if op & 8 != 0 {
                    (b & 0xfff) as i32
                } else {
                    -((b & 0xfff) as i32)
                },
            )
        } else if op & 8 != 0 {
            mem(rn, (b & 0xfff) as i32)
        } else if b & 0x800 == 0 {
            if b & 0xfc0 != 0 || rm == 15 {
                return;
            }
            O::Memory(MemoryOperand {
                base: reg(rn),
                index: Some(reg(rm)),
                displacement: 0,
                add: true,
                shift: shift(0, (b >> 4) & 3),
                mode: IndexMode::Offset,
            })
        } else {
            let pre = b & 0x400 != 0;
            let up = b & 0x200 != 0;
            let wb = b & 0x100 != 0;
            if (!pre && !wb) || (pre && up && !wb) || (wb && rn == dest) {
                return;
            }
            let offset = (b & 255) as i32;
            O::Memory(MemoryOperand {
                base: reg(rn),
                index: None,
                displacement: if up { offset } else { -offset },
                add: up,
                shift: None,
                mode: if !pre {
                    IndexMode::PostIndex
                } else if wb {
                    IndexMode::PreIndex
                } else {
                    IndexMode::Offset
                },
            })
        };
        i.build(m, &[r(dest), memory]);
        return;
    }
    if a & 0xffd0 == 0xe880 || a & 0xffd0 == 0xe890 || a & 0xffd0 == 0xe900 || a & 0xffd0 == 0xe910
    {
        if rn == 15 || b.count_ones() < 2 || b & 0x2000 != 0 {
            return;
        }
        let load = a & 16 != 0;
        if (load && b & 0xc000 == 0xc000) || (!load && b & 0x8000 != 0) {
            return;
        }
        multiple(
            i,
            load,
            a & 0x100 != 0,
            a & 0x100 == 0,
            rn,
            a & 32 != 0,
            b as u16,
        );
        return;
    }
    if a & 0xfff0 == 0xfb00 && b & 0xf0 == 0 {
        let acc = b >> 12;
        if [rn, rd, rm].contains(&15) {
            return;
        }
        if acc == 15 {
            i.build(M::Mul, &[r(rd), r(rn), r(rm)]);
        } else {
            i.build(M::Mla, &[r(rd), r(rn), r(rm), r(acc)]);
        }
        return;
    }
    if a & 0xfff0 == 0xfb00 && b & 0xf0 == 0x10 && b >> 12 != 15 {
        if [rn, rd, rm].contains(&15) {
            return;
        }
        i.build(M::Mls, &[r(rd), r(rn), r(rm), r(b >> 12)]);
        return;
    }
    if (a & 0xfff0 == 0xfb90 || a & 0xfff0 == 0xfbb0) && b & 0xf0f0 == 0xf0f0 {
        if [rn, rd, rm].contains(&15) {
            return;
        }
        i.build(
            if a & 32 == 0 { M::Sdiv } else { M::Udiv },
            &[r(rd), r(rn), r(rm)],
        );
        return;
    }
    if a & 0xfff0 == 0xfa90 && b & 0xf0c0 == 0xf080 {
        if rm != rn || rd == 15 || rn == 15 {
            return;
        }
        i.build(
            [M::Rev, M::Rev16, M::Rbit, M::Revsh][((b >> 4) & 3) as usize],
            &[r(rd), r(rn)],
        );
        return;
    }
    if a & 0xfff0 == 0xfab0 && b & 0xf0f0 == 0xf080 {
        if rm != rn || rd == 15 || rn == 15 {
            return;
        }
        i.build(M::Clz, &[r(rd), r(rn)]);
    }
}

fn dp_thumb(i: &mut Instruction, m: M, rn: u32, rd: u32, src: O) {
    if rd == 15 {
        if !i.set_flags {
            return;
        }
        let test = match m {
            M::And => M::Tst,
            M::Eor => M::Teq,
            M::Add => M::Cmn,
            M::Sub => M::Cmp,
            _ => return,
        };
        if rn == 15 {
            return;
        }
        i.build(test, &[r(rn), src]);
    } else if rn == 15 {
        match m {
            M::Orr => i.build(M::Mov, &[r(rd), src]),
            M::Mvn => i.build(M::Mvn, &[r(rd), src]),
            _ => {}
        }
    } else {
        i.build(m, &[r(rd), r(rn), src]);
    }
}
