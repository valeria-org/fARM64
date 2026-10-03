//! Remaining base integer forms: ORN, UMAAL, CRC, translated transfers,
//! and A32 user-bank/exception-return multiple transfers.
use super::{
    IndexMode, Instruction, Isa, MemoryOperand, Mnemonic as M, Operand as O, Register as R,
    RegisterClass, Shift, ShiftKind as S,
};
use crate::{Condition, EncodeError as E};

fn r(n: u32) -> O {
    O::Register(R::from_u8((n & 15) as u8).unwrap_or(R::R0))
}
fn reg(n: u32) -> R {
    R::from_u8((n & 15) as u8).unwrap_or(R::R0)
}
fn crc(n: u32) -> Option<M> {
    Some(match n {
        0 => M::Crc32b,
        1 => M::Crc32h,
        2 => M::Crc32w,
        4 => M::Crc32cb,
        5 => M::Crc32ch,
        6 => M::Crc32cw,
        _ => return None,
    })
}
fn crc_index(m: M) -> Option<u32> {
    Some(match m {
        M::Crc32b => 0,
        M::Crc32h => 1,
        M::Crc32w => 2,
        M::Crc32cb => 4,
        M::Crc32ch => 5,
        M::Crc32cw => 6,
        _ => return None,
    })
}
fn transferred(m: M) -> Option<(bool, u32)> {
    Some(match m {
        M::Strht => (false, 1),
        M::Ldrht => (true, 1),
        M::Ldrsbt => (true, 2),
        M::Ldrsht => (true, 3),
        _ => return None,
    })
}
fn multiple(load: bool, pre: bool, up: bool) -> M {
    match (load, pre, up) {
        (true, false, true) => M::Ldmia,
        (false, false, true) => M::Stmia,
        (true, true, true) => M::Ldmib,
        (false, true, true) => M::Stmib,
        (true, false, false) => M::Ldmda,
        (false, false, false) => M::Stmda,
        (true, true, false) => M::Ldmdb,
        (false, true, false) => M::Stmdb,
    }
}
fn multi_index(m: M) -> Option<(bool, bool, bool)> {
    Some(match m {
        M::Ldmia => (true, false, true),
        M::Stmia => (false, false, true),
        M::Ldmib => (true, true, true),
        M::Stmib => (false, true, true),
        M::Ldmda => (true, false, false),
        M::Stmda => (false, false, false),
        M::Ldmdb => (true, true, false),
        M::Stmdb => (false, true, false),
        _ => return None,
    })
}

pub(super) fn arm(i: &mut Instruction) -> bool {
    let w = i.word;
    if w >> 28 == 15 {
        return false;
    }
    let rn = w >> 16 & 15;
    let rd = w >> 12 & 15;
    let rm = w & 15;
    if w & 0x0ff000f0 == 0x00400090 {
        let hi = rn;
        let second = w >> 8 & 15;
        if [rd, hi, rm, second].contains(&15) || rd == hi {
            return true;
        }
        i.build(M::Umaal, &[r(rd), r(hi), r(rm), r(second)]);
    } else if w & 0x0f900df0 == 0x01000040 {
        let index = ((w >> 21) & 3) | ((w >> 7) & 4);
        let Some(m) = crc(index) else {
            return true;
        };
        if [rn, rd, rm].contains(&15) {
            return true;
        }
        i.build(m, &[r(rd), r(rn), r(rm)]);
    } else if w & 0x0f200090 == 0x00200090 {
        // P=0/W=1 extra transfers are translated accesses with writeback.
        let op = w >> 5 & 3;
        let load = w & 0x00100000 != 0;
        let m = match (load, op) {
            (false, 1) => M::Strht,
            (true, 1) => M::Ldrht,
            (true, 2) => M::Ldrsbt,
            (true, 3) => M::Ldrsht,
            _ => return false,
        };
        if rn == 15 || rd == 15 || rn == rd {
            return true;
        }
        let immediate = w & 0x00400000 != 0;
        let up = w & 0x00800000 != 0;
        if !immediate && (w & 0xf00 != 0 || rm == 15) {
            return true;
        }
        let off = ((w >> 4) & 0xf0) | (w & 15);
        i.build(
            m,
            &[
                r(rd),
                O::Memory(MemoryOperand {
                    base: reg(rn),
                    index: if immediate { None } else { Some(reg(rm)) },
                    displacement: if !immediate {
                        0
                    } else if up {
                        off as i32
                    } else {
                        -(off as i32)
                    },
                    add: up,
                    shift: None,
                    mode: IndexMode::PostIndex,
                }),
            ],
        );
    } else if w & 0x0e400000 == 0x08400000 {
        let load = w & 0x00100000 != 0;
        let wb = w & 0x00200000 != 0;
        let list = w as u16;
        if rn == 15 || list == 0 || (wb && (!load || list & 0x8000 == 0)) {
            return true;
        }
        i.build(
            multiple(load, w & 0x01000000 != 0, w & 0x00800000 != 0),
            &[
                if wb {
                    O::WritebackRegister(reg(rn))
                } else {
                    r(rn)
                },
                O::UserRegisterList(list),
            ],
        );
    } else {
        return false;
    }
    i.condition = Condition::from_bits((w >> 28) as u8);
    true
}

pub(super) fn thumb16(_i: &mut Instruction) -> bool {
    false
}

fn modified(n: u32) -> Option<u32> {
    let imm = n & 255;
    if n >> 10 == 0 {
        if n >> 8 != 0 && imm == 0 {
            return None;
        }
        Some(match n >> 8 {
            0 => imm,
            1 => (imm << 16) | imm,
            2 => (imm << 24) | (imm << 8),
            _ => imm * 0x01010101,
        })
    } else {
        Some((128 | (n & 127)).rotate_right((n >> 7) & 31))
    }
}
fn shifted(register: u32, kind: u32, amount: u32) -> O {
    let (kind, n) = match (kind, amount) {
        (0, 0) => return r(register),
        (0, n) => (S::Lsl, n),
        (1, 0) => (S::Lsr, 32),
        (1, n) => (S::Lsr, n),
        (2, 0) => (S::Asr, 32),
        (2, n) => (S::Asr, n),
        (3, 0) => (S::Rrx, 0),
        (_, n) => (S::Ror, n),
    };
    O::ShiftedRegister(reg(register), Shift::Immediate(kind, n as u8))
}

pub(super) fn thumb32(i: &mut Instruction) -> bool {
    let w = i.word;
    let rn = w >> 16 & 15;
    let rd = w >> 8 & 15;
    let rm = w & 15;
    if w & 0xfff000f0 == 0xfbe00060 {
        let lo = w >> 12 & 15;
        if [rn, rd, rm, lo].contains(&15) || lo == rd {
            return true;
        }
        i.build(M::Umaal, &[r(lo), r(rd), r(rn), r(rm)]);
    } else if w & 0xffe0f0c0 == 0xfac0f080 {
        let index = (w >> 4 & 3) | (w >> 18 & 4);
        let Some(m) = crc(index) else {
            return true;
        };
        if [rn, rd, rm].contains(&15) {
            return true;
        }
        i.build(m, &[r(rd), r(rn), r(rm)]);
    } else if w & 0xfbe08000 == 0xf0600000 {
        // Rn=PC is the MVN alias handled by the baseline decoder.
        if rn == 15 {
            return false;
        }
        if rd == 15 {
            return true;
        }
        let n = (w >> 15 & 0x800) | (w >> 4 & 0x700) | (w & 255);
        let Some(imm) = modified(n) else {
            return true;
        };
        i.set_flags = w & 0x00100000 != 0;
        i.build(M::Orn, &[r(rd), r(rn), O::Immediate(imm)]);
    } else if w & 0xffe08000 == 0xea600000 {
        if rn == 15 {
            return false;
        }
        if rd == 15 || rm == 15 {
            return true;
        }
        i.set_flags = w & 0x00100000 != 0;
        let amount = (w >> 10 & 28) | (w >> 6 & 3);
        i.build(M::Orn, &[r(rd), r(rn), shifted(rm, w >> 4 & 3, amount)]);
    } else if w & 0xff000f00 == 0xf8000e00 || w & 0xff000f00 == 0xf9000e00 {
        let op = w >> 20 & 31;
        let m = match op {
            0 => M::Strbt,
            1 => M::Ldrbt,
            2 => M::Strht,
            3 => M::Ldrht,
            4 => M::Strt,
            5 => M::Ldrt,
            17 => M::Ldrsbt,
            19 => M::Ldrsht,
            _ => return false,
        };
        let rt = w >> 12 & 15;
        if rn == 15 || rt == 15 {
            return true;
        }
        i.build(
            m,
            &[
                r(rt),
                O::Memory(MemoryOperand {
                    base: reg(rn),
                    index: None,
                    displacement: (w & 255) as i32,
                    add: true,
                    shift: None,
                    mode: IndexMode::Offset,
                }),
            ],
        );
    } else {
        return false;
    }
    true
}

fn gp(op: O, permit_pc: bool) -> Result<u32, E> {
    match op {
        O::Register(r) if r.class() == RegisterClass::General && (r != R::Pc || permit_pc) => {
            Ok(r.number() as u32)
        }
        _ => Err(E::InvalidOperand),
    }
}
fn memory(i: &Instruction) -> Result<MemoryOperand, E> {
    if i.op_count() != 2 {
        return Err(E::InvalidOperand);
    }
    match i.op(1) {
        O::Memory(m) if m.base.class() == RegisterClass::General && m.base != R::Pc => Ok(m),
        _ => Err(E::InvalidOperand),
    }
}
fn crc_encode(i: &Instruction, index: u32) -> Result<u32, E> {
    if i.op_count() != 3 || i.set_flags {
        return Err(E::InvalidOperand);
    }
    let rd = gp(i.op(0), false)?;
    let rn = gp(i.op(1), false)?;
    let rm = gp(i.op(2), false)?;
    Ok(if i.isa == Isa::Arm {
        0x01000040 | ((index & 3) << 21) | ((index & 4) << 7) | (rd << 12) | (rn << 16) | rm
    } else {
        0xfac0f080 | ((index & 3) << 4) | ((index & 4) << 18) | (rd << 8) | (rn << 16) | rm
    })
}
fn orn_encode(i: &Instruction) -> Result<u32, E> {
    if i.isa != Isa::Thumb || i.op_count() != 3 {
        return Err(E::InvalidOperand);
    }
    let rd = gp(i.op(0), false)?;
    let rn = gp(i.op(1), false)?;
    let common = (rn << 16) | (rd << 8) | ((i.set_flags as u32) << 20);
    match i.op(2) {
        O::Immediate(value) => {
            let n = (0..4096)
                .find(|n| modified(*n) == Some(value))
                .ok_or(E::InvalidImmediate)?;
            Ok(0xf0600000 | common | ((n & 0x800) << 15) | ((n & 0x700) << 4) | (n & 255))
        }
        O::Register(_) => Ok(0xea600000 | common | gp(i.op(2), false)?),
        O::ShiftedRegister(reg, Shift::Immediate(kind, n)) => {
            let rm = gp(O::Register(reg), false)?;
            let (stype, amount) = match (kind, n) {
                (S::Lsl, 0..=31) => (0, n),
                (S::Lsr, 1..=31) => (1, n),
                (S::Lsr, 32) => (1, 0),
                (S::Asr, 1..=31) => (2, n),
                (S::Asr, 32) => (2, 0),
                (S::Ror, 1..=31) => (3, n),
                (S::Rrx, 0) => (3, 0),
                _ => return Err(E::InvalidImmediate),
            };
            Ok(0xea600000
                | common
                | rm
                | (stype << 4)
                | ((u32::from(amount) & 28) << 10)
                | ((u32::from(amount) & 3) << 6))
        }
        _ => Err(E::InvalidOperand),
    }
}

fn shift_alias(i: &Instruction) -> Result<u32, E> {
    let kind = match i.mnemonic {
        M::Lsl => 0,
        M::Lsr => 1,
        M::Asr => 2,
        M::Ror | M::Rrx => 3,
        _ => return Err(E::Unsupported),
    };
    let rrx = i.mnemonic == M::Rrx;
    if i.op_count() != if rrx { 2 } else { 3 } {
        return Err(E::InvalidOperand);
    }
    let rd = gp(i.op(0), i.isa == Isa::Arm)?;
    let rm = gp(i.op(1), i.isa == Isa::Arm)?;
    let flags = (i.set_flags as u32) << 20;
    let operand = if rrx { O::Immediate(0) } else { i.op(2) };
    if let O::Register(_) = operand {
        let rs = gp(operand, false)?;
        if rd == 15 || rm == 15 {
            return Err(E::InvalidOperand);
        }
        return Ok(if i.isa == Isa::Arm {
            ((i.condition as u32) << 28)
                | 0x01a00010
                | flags
                | (rd << 12)
                | (rs << 8)
                | (kind << 5)
                | rm
        } else {
            0xfa00f000 | flags | (kind << 21) | (rm << 16) | (rd << 8) | rs
        });
    }
    let n = match operand {
        O::Immediate(n) => n,
        _ => return Err(E::InvalidOperand),
    };
    let amount = match (kind, n, rrx) {
        (_, 0, true) => 0,
        (0, 0..=31, false) => n,
        (1 | 2, 1..=32, false) => n & 31,
        (3, 1..=31, false) => n,
        _ => return Err(E::InvalidImmediate),
    };
    Ok(if i.isa == Isa::Arm {
        ((i.condition as u32) << 28)
            | 0x01a00000
            | flags
            | (rd << 12)
            | (amount << 7)
            | (kind << 5)
            | rm
    } else {
        0xea4f0000
            | flags
            | (rd << 8)
            | ((amount & 28) << 10)
            | ((amount & 3) << 6)
            | (kind << 4)
            | rm
    })
}

fn adr_arm(i: &Instruction) -> Result<u32, E> {
    if i.op_count() != 2 || i.set_flags {
        return Err(E::InvalidOperand);
    }
    let rd = gp(i.op(0), false)?;
    let target = match i.op(1) {
        O::Label(n) => n,
        _ => return Err(E::InvalidOperand),
    };
    let delta = target.wrapping_sub(i.ip.wrapping_add(8)) as i32;
    let value = delta.unsigned_abs();
    let n = (0..16)
        .find_map(|rotate| {
            let byte = value.rotate_left(rotate * 2);
            if byte <= 255 {
                Some((rotate << 8) | byte)
            } else {
                None
            }
        })
        .ok_or(E::InvalidImmediate)?;
    Ok(((i.condition as u32) << 28)
        | if delta < 0 { 0x024f0000 } else { 0x028f0000 }
        | (rd << 12)
        | n)
}

pub(super) fn encode(i: &Instruction) -> Result<u32, E> {
    if i.len != 4 {
        return Err(E::Unsupported);
    }
    let m = i.mnemonic;
    let cond = if i.isa == Isa::Arm {
        if i.condition as u8 >= 15 {
            return Err(E::InvalidOperand);
        }
        (i.condition as u32) << 28
    } else {
        0
    };
    if matches!(m, M::Lsl | M::Lsr | M::Asr | M::Ror | M::Rrx) {
        return shift_alias(i);
    }
    if m == M::Adr && i.isa == Isa::Arm {
        return adr_arm(i);
    }
    if let Some(index) = crc_index(m) {
        return crc_encode(i, index).map(|w| w | cond);
    }
    if m == M::Orn {
        return orn_encode(i);
    }
    if m == M::Umaal {
        if i.op_count() != 4 || i.set_flags {
            return Err(E::InvalidOperand);
        }
        let lo = gp(i.op(0), false)?;
        let hi = gp(i.op(1), false)?;
        let rn = gp(i.op(2), false)?;
        let rm = gp(i.op(3), false)?;
        if lo == hi {
            return Err(E::InvalidOperand);
        }
        return Ok(cond
            | if i.isa == Isa::Arm {
                0x00400090 | (lo << 12) | (hi << 16) | rn | (rm << 8)
            } else {
                0xfbe00060 | (lo << 12) | (hi << 8) | (rn << 16) | rm
            });
    }
    if i.isa == Isa::Arm {
        if let Some((load, op)) = transferred(m) {
            let mem = memory(i)?;
            let rt = gp(i.op(0), false)?;
            if mem.mode != IndexMode::PostIndex
                || mem.base.number() as u32 == rt
                || mem.shift.is_some()
                || i.set_flags
            {
                return Err(E::InvalidOperand);
            }
            let (offset, immediate, up) = if let Some(index) = mem.index {
                if mem.displacement != 0 {
                    return Err(E::InvalidOperand);
                }
                (gp(O::Register(index), false)?, false, mem.add)
            } else {
                let value = mem.displacement.unsigned_abs();
                if value > 255 {
                    return Err(E::InvalidImmediate);
                }
                (
                    ((value & 240) << 4) | (value & 15),
                    true,
                    if mem.displacement == 0 {
                        mem.add
                    } else {
                        mem.displacement > 0
                    },
                )
            };
            return Ok(cond
                | 0x00200090
                | ((load as u32) << 20)
                | (op << 5)
                | ((immediate as u32) << 22)
                | ((up as u32) << 23)
                | ((mem.base.number() as u32) << 16)
                | (rt << 12)
                | offset);
        }
        if let (Some((load, pre, up)), O::UserRegisterList(list)) = (multi_index(m), i.op(1)) {
            if i.op_count() != 2 || list == 0 || i.set_flags {
                return Err(E::InvalidOperand);
            }
            let (base, wb) = match i.op(0) {
                O::WritebackRegister(r) => (gp(O::Register(r), false)?, true),
                op => (gp(op, false)?, false),
            };
            if wb && (!load || list & 0x8000 == 0) {
                return Err(E::InvalidOperand);
            }
            return Ok(cond
                | 0x08400000
                | ((load as u32) << 20)
                | ((pre as u32) << 24)
                | ((up as u32) << 23)
                | ((wb as u32) << 21)
                | (base << 16)
                | u32::from(list));
        }
    } else {
        let op = match m {
            M::Strbt => 0,
            M::Ldrbt => 1,
            M::Strht => 2,
            M::Ldrht => 3,
            M::Strt => 4,
            M::Ldrt => 5,
            M::Ldrsbt => 17,
            M::Ldrsht => 19,
            _ => return Err(E::Unsupported),
        };
        let mem = memory(i)?;
        let rt = gp(i.op(0), false)?;
        if mem.mode != IndexMode::Offset
            || mem.index.is_some()
            || mem.shift.is_some()
            || i.set_flags
        {
            return Err(E::InvalidOperand);
        }
        if !(0..=255).contains(&mem.displacement) {
            return Err(E::InvalidImmediate);
        }
        return Ok(0xf8000e00
            | (op << 20)
            | ((mem.base.number() as u32) << 16)
            | (rt << 12)
            | mem.displacement as u32);
    }
    Err(E::Unsupported)
}
