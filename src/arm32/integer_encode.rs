//! Integer instruction encoders, rebuilt from semantic operands.
use super::{
    IndexMode, Instruction, Isa, MemoryOperand, Mnemonic as M, Operand as O, RegisterClass, Shift,
    ShiftKind as S,
};
use crate::{Condition, EncodeError as E};

fn reg(i: &Instruction, n: usize) -> Result<u32, E> {
    match i.op(n) {
        O::Register(r) if r.class() == RegisterClass::General => Ok(r.number() as u32),
        _ => Err(E::InvalidOperand),
    }
}
fn immediate(i: &Instruction, n: usize, max: u32) -> Result<u32, E> {
    match i.op(n) {
        O::Immediate(v) if v <= max => Ok(v),
        O::Immediate(_) => Err(E::InvalidImmediate),
        _ => Err(E::InvalidOperand),
    }
}
fn memory(i: &Instruction, n: usize) -> Result<MemoryOperand, E> {
    match i.op(n) {
        O::Memory(m) if m.base.class() == RegisterClass::General => Ok(m),
        _ => Err(E::InvalidOperand),
    }
}
fn list(i: &Instruction, n: usize) -> Result<u32, E> {
    match i.op(n) {
        O::RegisterList(mask) if mask != 0 => Ok(mask as u32),
        _ => Err(E::InvalidOperand),
    }
}
fn branch(i: &Instruction, n: usize, bias: u32, bits: u32, alignment: u32) -> Result<u32, E> {
    let target = match i.op(n) {
        O::Label(v) => v,
        _ => return Err(E::InvalidOperand),
    };
    let offset = target.wrapping_sub(i.ip.wrapping_add(bias)) as i32;
    let bound = 1i64 << (bits - 1);
    if offset as i64 >= bound || (offset as i64) < -bound || offset as u32 & (alignment - 1) != 0 {
        return Err(E::InvalidImmediate);
    }
    Ok(offset as u32 & ((1u32 << bits) - 1))
}
fn arm_immediate(value: u32) -> Result<u32, E> {
    for rotate in 0..16 {
        let byte = value.rotate_left(rotate * 2);
        if byte <= 255 {
            return Ok((rotate << 8) | byte);
        }
    }
    Err(E::InvalidImmediate)
}
fn carry_matches(i: &Instruction, preserve: bool, value: u32) -> bool {
    use super::ImmediateCarry as C;
    match i.immediate_carry {
        C::Unspecified => true,
        C::Preserve => preserve,
        C::Clear => !preserve && value >> 31 == 0,
        C::Set => !preserve && value >> 31 != 0,
    }
}
fn shift_bits(shift: Shift, register_shift: bool) -> Result<u32, E> {
    match shift {
        Shift::Register(kind, r)
            if register_shift && r.class() == RegisterClass::General && r.number() < 15 =>
        {
            let kind = match kind {
                S::Lsl => 0,
                S::Lsr => 1,
                S::Asr => 2,
                S::Ror => 3,
                _ => return Err(E::InvalidOperand),
            };
            Ok(((r.number() as u32) << 8) | (kind << 5) | 16)
        }
        Shift::Immediate(kind, amount) => {
            let (kind, amount) = match (kind, amount) {
                (S::Lsl, n) if n < 32 => (0, n),
                (S::Lsr, 32) => (1, 0),
                (S::Asr, 32) => (2, 0),
                (S::Lsr, n) if n > 0 && n < 32 => (1, n),
                (S::Asr, n) if n > 0 && n < 32 => (2, n),
                (S::Ror, n) if n > 0 && n < 32 => (3, n),
                (S::Rrx, 0) => (3, 0),
                _ => return Err(E::InvalidImmediate),
            };
            Ok(((amount as u32) << 7) | (kind << 5))
        }
        _ => Err(E::InvalidOperand),
    }
}
fn operand2(op: O) -> Result<(u32, bool), E> {
    match op {
        O::Immediate(v) => Ok((arm_immediate(v)?, true)),
        O::Register(r) if r.class() == RegisterClass::General => Ok((r.number() as u32, false)),
        O::ShiftedRegister(r, s) if r.class() == RegisterClass::General => {
            Ok((r.number() as u32 | shift_bits(s, true)?, false))
        }
        _ => Err(E::InvalidOperand),
    }
}
fn dp_opcode(m: M) -> Option<u32> {
    Some(match m {
        M::And => 0,
        M::Eor => 1,
        M::Sub => 2,
        M::Rsb => 3,
        M::Add => 4,
        M::Adc => 5,
        M::Sbc => 6,
        M::Rsc => 7,
        M::Tst => 8,
        M::Teq => 9,
        M::Cmp => 10,
        M::Cmn => 11,
        M::Orr => 12,
        M::Mov => 13,
        M::Bic => 14,
        M::Mvn => 15,
        _ => return None,
    })
}
fn multiple(m: M) -> Option<(bool, bool, bool)> {
    Some(match m {
        M::Ldmia => (true, false, true),
        M::Stmia => (false, false, true),
        M::Ldmib => (true, true, true),
        M::Stmib => (false, true, true),
        M::Ldmda => (true, false, false),
        M::Stmda => (false, false, false),
        M::Ldmdb => (true, true, false),
        M::Stmdb => (false, true, false),
        M::Push => (false, true, false),
        M::Pop => (true, false, true),
        _ => return None,
    })
}
fn multiple_parts(i: &Instruction) -> Result<(u32, bool, u32), E> {
    if matches!(i.mnemonic, M::Push | M::Pop) {
        return Ok((13, true, list(i, 0)?));
    }
    let (base, wb) = match i.op(0) {
        O::Register(r) => (r, false),
        O::WritebackRegister(r) => (r, true),
        _ => return Err(E::InvalidOperand),
    };
    if base.class() != RegisterClass::General || base.number() == 15 {
        return Err(E::InvalidOperand);
    }
    Ok((base.number() as u32, wb, list(i, 1)?))
}
fn hint(m: M) -> Option<u32> {
    Some(match m {
        M::Nop => 0,
        M::Yield => 1,
        M::Wfe => 2,
        M::Wfi => 3,
        M::Sev => 4,
        M::Sevl => 5,
        _ => return None,
    })
}

pub(super) fn encode(i: &Instruction) -> Result<u32, E> {
    let word = match (i.isa, i.len) {
        (Isa::Arm, 4) => arm(i)?,
        (Isa::Thumb, 2) => thumb16(i)?,
        (Isa::Thumb, 4) => thumb32(i)?,
        _ => return Err(E::InvalidOperand),
    };
    validate(i, word)?;
    Ok(word)
}

fn arm(i: &Instruction) -> Result<u32, E> {
    if i.condition == Condition::Nv {
        return Err(E::InvalidOperand);
    }
    let cond = (i.condition as u32) << 28;
    let flags = (i.set_flags as u32) << 20;
    if let Some(op) = dp_opcode(i.mnemonic) {
        let test = (8..=11).contains(&op);
        let mov = op == 13 || op == 15;
        let (rd, rn, source) = if test {
            (0, reg(i, 0)?, i.op(1))
        } else if mov {
            (reg(i, 0)?, 0, i.op(1))
        } else {
            (reg(i, 0)?, reg(i, 1)?, i.op(2))
        };
        let (src, imm) = operand2(source)?;
        let src = if imm
            && i.set_flags
            && matches!(
                i.mnemonic,
                M::And | M::Eor | M::Orr | M::Bic | M::Mov | M::Mvn | M::Tst | M::Teq
            ) {
            let value = match source {
                O::Immediate(v) => v,
                _ => return Err(E::InvalidOperand),
            };
            let mut selected = None;
            for rotate in 0..16 {
                let byte = value.rotate_left(rotate * 2);
                if byte <= 255 && carry_matches(i, rotate == 0, value) {
                    selected = Some((rotate << 8) | byte);
                    break;
                }
            }
            selected.ok_or(E::InvalidImmediate)?
        } else {
            src
        };
        return Ok(cond
            | ((imm as u32) << 25)
            | (op << 21)
            | flags
            | (rn << 16)
            | (rd << 12)
            | src);
    }
    if let Some(n) = hint(i.mnemonic) {
        return Ok(cond | 0x0320_f000 | n);
    }
    match i.mnemonic {
        M::B | M::Bl => Ok(cond
            | 0x0a00_0000
            | ((i.mnemonic == M::Bl) as u32) << 24
            | branch(i, 0, 8, 26, 4)? >> 2),
        M::Bx | M::Blx if matches!(i.op(0), O::Register(_)) => Ok(cond
            | if i.mnemonic == M::Bx {
                0x012f_ff10
            } else {
                0x012f_ff30
            }
            | reg(i, 0)?),
        M::Blx => {
            if i.condition != Condition::Al {
                return Err(E::InvalidOperand);
            }
            let off = branch(i, 0, 8, 26, 2)?;
            Ok(0xfa00_0000 | ((off & 2) << 23) | (off >> 2))
        }
        M::Movw | M::Movt => {
            let value = immediate(i, 1, 0xffff)?;
            Ok(cond
                | if i.mnemonic == M::Movw {
                    0x0300_0000
                } else {
                    0x0340_0000
                }
                | ((value & 0xf000) << 4)
                | (reg(i, 0)? << 12)
                | (value & 0xfff))
        }
        M::Mul | M::Mla => {
            let acc = if i.mnemonic == M::Mla { reg(i, 3)? } else { 0 };
            Ok(cond
                | 0x90
                | ((i.mnemonic == M::Mla) as u32) << 21
                | flags
                | (reg(i, 0)? << 16)
                | (acc << 12)
                | (reg(i, 2)? << 8)
                | reg(i, 1)?)
        }
        M::Mls => Ok(cond
            | 0x0060_0090
            | (reg(i, 0)? << 16)
            | (reg(i, 3)? << 12)
            | (reg(i, 2)? << 8)
            | reg(i, 1)?),
        M::Umull | M::Umlal | M::Smull | M::Smlal => {
            let kind = match i.mnemonic {
                M::Umull => 0,
                M::Umlal => 1,
                M::Smull => 2,
                _ => 3,
            };
            Ok(cond
                | 0x0080_0090
                | (kind << 21)
                | flags
                | (reg(i, 1)? << 16)
                | (reg(i, 0)? << 12)
                | (reg(i, 3)? << 8)
                | reg(i, 2)?)
        }
        M::Clz => Ok(cond | 0x016f_0f10 | (reg(i, 0)? << 12) | reg(i, 1)?),
        M::Rev | M::Rev16 | M::Rbit | M::Revsh => Ok(cond
            | match i.mnemonic {
                M::Rev => 0x06bf_0f30,
                M::Rev16 => 0x06bf_0fb0,
                M::Rbit => 0x06ff_0f30,
                _ => 0x06ff_0fb0,
            }
            | (reg(i, 0)? << 12)
            | reg(i, 1)?),
        M::Sdiv | M::Udiv => Ok(cond
            | if i.mnemonic == M::Sdiv {
                0x0710_f010
            } else {
                0x0730_f010
            }
            | (reg(i, 0)? << 16)
            | (reg(i, 2)? << 8)
            | reg(i, 1)?),
        M::Bfi | M::Bfc | M::Sbfx | M::Ubfx => bitfield_arm(i, cond),
        M::Svc => Ok(cond | 0x0f00_0000 | immediate(i, 0, 0xffffff)?),
        M::Bkpt | M::Udf => {
            let value = immediate(i, 0, 0xffff)?;
            Ok(cond
                | if i.mnemonic == M::Bkpt {
                    0x0120_0070
                } else {
                    0x07f0_00f0
                }
                | ((value & 0xfff0) << 4)
                | (value & 15))
        }
        m if multiple(m).is_some() => {
            let (load, pre, up) = multiple(m).ok_or(E::Unsupported)?;
            let (base, wb, list) = multiple_parts(i)?;
            Ok(cond
                | 0x0800_0000
                | ((pre as u32) << 24)
                | ((up as u32) << 23)
                | ((wb as u32) << 21)
                | ((load as u32) << 20)
                | (base << 16)
                | list)
        }
        M::Ldr | M::Str | M::Ldrb | M::Strb | M::Ldrt | M::Strt | M::Ldrbt | M::Strbt => {
            load_store_arm(i, cond)
        }
        M::Ldrh | M::Strh | M::Ldrsb | M::Ldrsh | M::Ldrd | M::Strd => extra_arm(i, cond),
        _ => Err(E::Unsupported),
    }
}

fn bitfield_arm(i: &Instruction, cond: u32) -> Result<u32, E> {
    let clear = i.mnemonic == M::Bfc;
    let lsb = immediate(i, if clear { 1 } else { 2 }, 31)?;
    let width = immediate(i, if clear { 2 } else { 3 }, 32)?;
    if width == 0 || lsb + width > 32 {
        return Err(E::InvalidImmediate);
    }
    let insert = matches!(i.mnemonic, M::Bfi | M::Bfc);
    let code = match i.mnemonic {
        M::Bfi | M::Bfc => 0x07c0_0010,
        M::Sbfx => 0x07a0_0050,
        _ => 0x07e0_0050,
    };
    Ok(cond
        | code
        | ((if insert { lsb + width - 1 } else { width - 1 }) << 16)
        | (reg(i, 0)? << 12)
        | (lsb << 7)
        | if clear { 15 } else { reg(i, 1)? })
}
fn load_store_arm(i: &Instruction, cond: u32) -> Result<u32, E> {
    let m = memory(i, 1)?;
    let load = matches!(i.mnemonic, M::Ldr | M::Ldrb | M::Ldrt | M::Ldrbt);
    let byte = matches!(i.mnemonic, M::Ldrb | M::Strb | M::Ldrbt | M::Strbt);
    let unpriv = matches!(i.mnemonic, M::Ldrt | M::Strt | M::Ldrbt | M::Strbt);
    if unpriv && m.mode != IndexMode::PostIndex {
        return Err(E::InvalidOperand);
    }
    let (offset, register, up) = if let Some(index) = m.index {
        if index.class() != RegisterClass::General {
            return Err(E::InvalidOperand);
        }
        (
            index.number() as u32
                | if let Some(s) = m.shift {
                    shift_bits(s, false)?
                } else {
                    0
                },
            true,
            m.add,
        )
    } else {
        if m.shift.is_some() {
            return Err(E::InvalidOperand);
        }
        let off = m.displacement.unsigned_abs();
        if off > 4095 {
            return Err(E::InvalidImmediate);
        }
        (off, false, m.displacement >= 0)
    };
    Ok(cond
        | 0x0400_0000
        | ((register as u32) << 25)
        | ((m.mode != IndexMode::PostIndex) as u32) << 24
        | ((up as u32) << 23)
        | ((byte as u32) << 22)
        | ((m.mode == IndexMode::PreIndex || unpriv) as u32) << 21
        | ((load as u32) << 20)
        | ((m.base.number() as u32) << 16)
        | (reg(i, 0)? << 12)
        | offset)
}
fn extra_arm(i: &Instruction, cond: u32) -> Result<u32, E> {
    let dual = matches!(i.mnemonic, M::Ldrd | M::Strd);
    let m = memory(i, if dual { 2 } else { 1 })?;
    let dest = reg(i, 0)?;
    if dual && reg(i, 1)? != dest + 1 {
        return Err(E::InvalidOperand);
    }
    let (load, op) = match i.mnemonic {
        M::Ldrh => (true, 1),
        M::Strh => (false, 1),
        M::Ldrsb => (true, 2),
        M::Ldrsh => (true, 3),
        M::Ldrd => (false, 2),
        _ => (false, 3),
    };
    let (offset, immediate, up) = if let Some(index) = m.index {
        if index.class() != RegisterClass::General || m.shift.is_some() {
            return Err(E::InvalidOperand);
        }
        (index.number() as u32, false, m.add)
    } else {
        let off = m.displacement.unsigned_abs();
        if off > 255 {
            return Err(E::InvalidImmediate);
        }
        (((off & 0xf0) << 4) | (off & 15), true, m.displacement >= 0)
    };
    Ok(cond
        | 0x90
        | ((m.mode != IndexMode::PostIndex) as u32) << 24
        | ((up as u32) << 23)
        | ((immediate as u32) << 22)
        | ((m.mode == IndexMode::PreIndex) as u32) << 21
        | ((load as u32) << 20)
        | ((m.base.number() as u32) << 16)
        | (dest << 12)
        | (op << 5)
        | offset)
}

fn low(n: u32) -> Result<u32, E> {
    if n < 8 {
        Ok(n)
    } else {
        Err(E::InvalidOperand)
    }
}
fn thumb16(i: &Instruction) -> Result<u32, E> {
    if let Some(h) = hint(i.mnemonic) {
        return Ok(0xbf00 | (h << 4));
    }
    if i.mnemonic == M::It {
        let cond = match i.op(0) {
            O::Condition(c) => c as u32,
            _ => return Err(E::InvalidOperand),
        };
        if i.it_mask == 0 {
            return Err(E::InvalidImmediate);
        }
        return Ok(0xbf00 | (cond << 4) | i.it_mask as u32);
    }
    match i.mnemonic {
        M::B => {
            if i.condition == Condition::Al || i.in_it {
                Ok(0xe000 | branch(i, 0, 4, 12, 2)? >> 1)
            } else if (i.condition as u8) < 14 {
                Ok(0xd000 | ((i.condition as u32) << 8) | branch(i, 0, 4, 9, 2)? >> 1)
            } else {
                Err(E::InvalidOperand)
            }
        }
        M::Bx | M::Blx => Ok(0x4700 | ((i.mnemonic == M::Blx) as u32) << 7 | reg(i, 0)? << 3),
        M::Cbz | M::Cbnz => {
            let dest = match i.op(1) {
                O::Label(t) => t,
                _ => return Err(E::InvalidOperand),
            };
            let off = dest.wrapping_sub(i.ip.wrapping_add(4));
            if off > 126 || off & 1 != 0 {
                return Err(E::InvalidImmediate);
            }
            Ok(0xb100
                | ((i.mnemonic == M::Cbnz) as u32) << 11
                | ((off & 64) << 3)
                | ((off & 62) << 2)
                | low(reg(i, 0)?)?)
        }
        M::Svc | M::Bkpt | M::Udf => Ok(match i.mnemonic {
            M::Svc => 0xdf00,
            M::Bkpt => 0xbe00,
            _ => 0xde00,
        } | immediate(i, 0, 255)?),
        M::Adr => {
            let target = match i.op(1) {
                O::Label(t) => t,
                _ => return Err(E::InvalidOperand),
            };
            let off = target.wrapping_sub(i.ip.wrapping_add(4) & !3);
            if off > 1020 || off & 3 != 0 {
                return Err(E::InvalidImmediate);
            }
            Ok(0xa000 | (low(reg(i, 0)?)? << 8) | (off >> 2))
        }
        M::Push | M::Pop => {
            let mask = list(i, 0)?;
            let extra = if i.mnemonic == M::Push {
                0x4000
            } else {
                0x8000
            };
            if mask & !(255 | extra) != 0 {
                return Err(E::InvalidOperand);
            }
            Ok(if i.mnemonic == M::Push {
                0xb400
            } else {
                0xbc00
            } | ((mask & extra != 0) as u32) << 8
                | (mask & 255))
        }
        M::Ldmia | M::Stmia => {
            let (base, _, mask) = multiple_parts(i)?;
            if mask > 255 {
                return Err(E::InvalidOperand);
            }
            Ok(0xc000 | ((i.mnemonic == M::Ldmia) as u32) << 11 | (low(base)? << 8) | mask)
        }
        M::Ldr | M::Str | M::Ldrb | M::Strb | M::Ldrh | M::Strh | M::Ldrsb | M::Ldrsh => {
            thumb16_memory(i)
        }
        M::Rev | M::Rev16 | M::Revsh | M::Sxth | M::Sxtb | M::Uxth | M::Uxtb => {
            let (prefix, op) = match i.mnemonic {
                M::Rev => (0xba00, 0),
                M::Rev16 => (0xba00, 1),
                M::Revsh => (0xba00, 3),
                M::Sxth => (0xb200, 0),
                M::Sxtb => (0xb200, 1),
                M::Uxth => (0xb200, 2),
                _ => (0xb200, 3),
            };
            Ok(prefix | (op << 6) | (low(reg(i, 1)?)? << 3) | low(reg(i, 0)?)?)
        }
        _ => thumb16_alu(i),
    }
}
fn thumb16_alu(i: &Instruction) -> Result<u32, E> {
    if matches!(i.mnemonic, M::Mov | M::Cmp | M::Add | M::Sub)
        && i.op_count() == 2
        && matches!(i.op(1), O::Immediate(_))
    {
        let rd = reg(i, 0)?;
        let value = immediate(i, 1, 1020)?;
        if rd == 13 && matches!(i.mnemonic, M::Add | M::Sub) {
            if value > 508 || value & 3 != 0 {
                return Err(E::InvalidImmediate);
            }
            return Ok(0xb000 | ((i.mnemonic == M::Sub) as u32) << 7 | value >> 2);
        }
        if value > 255 {
            return Err(E::InvalidImmediate);
        }
        let op = match i.mnemonic {
            M::Mov => 0,
            M::Cmp => 1,
            M::Add => 2,
            _ => 3,
        };
        return Ok(0x2000 | (op << 11) | (low(rd)? << 8) | value);
    }
    if matches!(i.mnemonic, M::Add | M::Sub) && i.op_count() == 3 {
        let rd = reg(i, 0)?;
        let rn = reg(i, 1)?;
        if i.mnemonic == M::Add && rn == 13 && matches!(i.op(2), O::Immediate(_)) {
            let value = immediate(i, 2, 1020)?;
            if value & 3 != 0 {
                return Err(E::InvalidImmediate);
            }
            return Ok(0xa800 | (low(rd)? << 8) | value >> 2);
        }
        let (value, imm) = match i.op(2) {
            O::Register(_) => (low(reg(i, 2)?)?, false),
            O::Immediate(_) => (immediate(i, 2, 7)?, true),
            _ => return Err(E::InvalidOperand),
        };
        return Ok(0x1800
            | ((imm as u32) << 10)
            | ((i.mnemonic == M::Sub) as u32) << 9
            | (value << 6)
            | (low(rn)? << 3)
            | low(rd)?);
    }
    if matches!(i.mnemonic, M::Lsl | M::Lsr | M::Asr) && i.op_count() == 3 {
        let amount = immediate(i, 2, 32)?;
        let op = match i.mnemonic {
            M::Lsl => 0,
            M::Lsr => 1,
            _ => 2,
        };
        if (op == 0 && amount >= 32) || (op != 0 && amount == 0) {
            return Err(E::InvalidImmediate);
        }
        return Ok((op << 11) | ((amount & 31) << 6) | (low(reg(i, 1)?)? << 3) | low(reg(i, 0)?)?);
    }
    if i.mnemonic == M::Mov && i.op_count() == 2 {
        let rd = reg(i, 0)?;
        let rm = reg(i, 1)?;
        if i.set_flags {
            return Ok((low(rm)? << 3) | low(rd)?);
        }
        return Ok(0x4600 | ((rd & 8) << 4) | (rm << 3) | (rd & 7));
    }
    if matches!(i.mnemonic, M::Add | M::Cmp) && i.op_count() == 2 {
        let rd = reg(i, 0)?;
        let rm = reg(i, 1)?;
        if !i.set_flags || i.mnemonic == M::Cmp && (rd >= 8 || rm >= 8) {
            return Ok(0x4400
                | ((i.mnemonic == M::Cmp) as u32) << 8
                | ((rd & 8) << 4)
                | (rm << 3)
                | (rd & 7));
        }
    }
    let op = match i.mnemonic {
        M::And => 0,
        M::Eor => 1,
        M::Lsl => 2,
        M::Lsr => 3,
        M::Asr => 4,
        M::Adc => 5,
        M::Sbc => 6,
        M::Ror => 7,
        M::Tst => 8,
        M::Rsb => 9,
        M::Cmp => 10,
        M::Cmn => 11,
        M::Orr => 12,
        M::Mul => 13,
        M::Bic => 14,
        M::Mvn => 15,
        _ => return Err(E::Unsupported),
    };
    if op == 9 && immediate(i, 2, 0)? != 0 {
        return Err(E::InvalidImmediate);
    }
    Ok(0x4000 | (op << 6) | (low(reg(i, 1)?)? << 3) | low(reg(i, 0)?)?)
}
fn thumb16_memory(i: &Instruction) -> Result<u32, E> {
    let m = memory(i, 1)?;
    let rd = low(reg(i, 0)?)?;
    if m.mode != IndexMode::Offset || !m.add || m.displacement < 0 {
        return Err(E::InvalidOperand);
    }
    let base = m.base.number() as u32;
    if let Some(index) = m.index {
        if m.shift.is_some() || index.class() != RegisterClass::General {
            return Err(E::InvalidOperand);
        }
        let op = match i.mnemonic {
            M::Str => 0,
            M::Strh => 1,
            M::Strb => 2,
            M::Ldrsb => 3,
            M::Ldr => 4,
            M::Ldrh => 5,
            M::Ldrb => 6,
            M::Ldrsh => 7,
            _ => return Err(E::Unsupported),
        };
        return Ok(0x5000
            | (op << 9)
            | (low(index.number() as u32)? << 6)
            | (low(base)? << 3)
            | rd);
    }
    let offset = m.displacement as u32;
    if (base == 15 && i.mnemonic == M::Ldr) || (base == 13 && matches!(i.mnemonic, M::Ldr | M::Str))
    {
        if offset > 1020 || offset & 3 != 0 {
            return Err(E::InvalidImmediate);
        }
        let prefix = if base == 15 {
            0x4800
        } else if i.mnemonic == M::Ldr {
            0x9800
        } else {
            0x9000
        };
        return Ok(prefix | (rd << 8) | offset >> 2);
    }
    let (prefix, scale) = match i.mnemonic {
        M::Str => (0x6000, 4),
        M::Ldr => (0x6800, 4),
        M::Strb => (0x7000, 1),
        M::Ldrb => (0x7800, 1),
        M::Strh => (0x8000, 2),
        M::Ldrh => (0x8800, 2),
        _ => return Err(E::InvalidOperand),
    };
    if offset > 31 * scale || offset % scale != 0 {
        return Err(E::InvalidImmediate);
    }
    Ok(prefix | ((offset / scale) << 6) | (low(base)? << 3) | rd)
}

fn thumb_modified(i: &Instruction, value: u32) -> Result<u32, E> {
    for n in 0..4096u32 {
        let expanded = if n >> 10 == 0 {
            let v = n & 255;
            if n >> 8 != 0 && v == 0 {
                continue;
            }
            match (n >> 8) & 3 {
                0 => v,
                1 => (v << 16) | v,
                2 => (v << 24) | (v << 8),
                _ => v * 0x01010101,
            }
        } else {
            (0x80 | (n & 127)).rotate_right((n >> 7) & 31)
        };
        if expanded == value && carry_matches(i, n >> 10 == 0, value) {
            return Ok(n);
        }
    }
    Err(E::InvalidImmediate)
}
fn split_imm12(value: u32) -> u32 {
    ((value & 0x800) << 15) | ((value & 0x700) << 4) | (value & 255)
}
fn thumb32(i: &Instruction) -> Result<u32, E> {
    let flags = (i.set_flags as u32) << 20;
    if let Some(h) = hint(i.mnemonic) {
        return Ok(0xf3af_8000 | h);
    }
    match i.mnemonic {
        M::B | M::Bl | M::Blx => {
            if i.mnemonic == M::B && i.condition != Condition::Al && !i.in_it {
                let off = branch(i, 0, 4, 21, 2)?;
                return Ok(0xf000_8000
                    | ((off & 0x100000) << 6)
                    | ((i.condition as u32) << 22)
                    | ((off & 0x3f000) << 4)
                    | ((off & 0x80000) >> 8)
                    | ((off & 0x40000) >> 5)
                    | ((off & 0xffe) >> 1));
            }
            let bias = if i.mnemonic == M::Blx {
                4 - (i.ip & 3)
            } else {
                4
            };
            let off = branch(i, 0, bias, 25, if i.mnemonic == M::Blx { 4 } else { 2 })?;
            let s = (off >> 24) & 1;
            let j1 = (!(off >> 23) ^ s) & 1;
            let j2 = (!(off >> 22) ^ s) & 1;
            let prefix = match i.mnemonic {
                M::Bl => 0xf000_d000,
                M::Blx => 0xf000_c000,
                _ => 0xf000_9000,
            };
            Ok(prefix
                | (s << 26)
                | ((off & 0x3ff000) << 4)
                | (j1 << 13)
                | (j2 << 11)
                | ((off & 0xffe) >> 1))
        }
        M::Movw | M::Movt => {
            let v = immediate(i, 1, 0xffff)?;
            Ok(if i.mnemonic == M::Movw {
                0xf240_0000
            } else {
                0xf2c0_0000
            } | ((v & 0xf000) << 4)
                | split_imm12(v & 0xfff)
                | (reg(i, 0)? << 8))
        }
        M::Adr => {
            let target = match i.op(1) {
                O::Label(t) => t,
                _ => return Err(E::InvalidOperand),
            };
            let delta = target.wrapping_sub(i.ip.wrapping_add(4) & !3) as i32;
            if delta.unsigned_abs() > 4095 {
                return Err(E::InvalidImmediate);
            }
            Ok(if delta < 0 { 0xf2af_0000 } else { 0xf20f_0000 }
                | split_imm12(delta.unsigned_abs())
                | (reg(i, 0)? << 8))
        }
        M::Bfi | M::Bfc | M::Sbfx | M::Ubfx => {
            let clear = i.mnemonic == M::Bfc;
            let insert = matches!(i.mnemonic, M::Bfi | M::Bfc);
            let lsb = immediate(i, if clear { 1 } else { 2 }, 31)?;
            let width = immediate(i, if clear { 2 } else { 3 }, 32)?;
            if width == 0 || lsb + width > 32 {
                return Err(E::InvalidImmediate);
            }
            let code = match i.mnemonic {
                M::Bfi | M::Bfc => 0xf360_0000,
                M::Sbfx => 0xf340_0000,
                _ => 0xf3c0_0000,
            };
            Ok(code
                | ((if clear { 15 } else { reg(i, 1)? }) << 16)
                | (reg(i, 0)? << 8)
                | ((lsb & 28) << 10)
                | ((lsb & 3) << 6)
                | if insert { lsb + width - 1 } else { width - 1 })
        }
        M::Lsl | M::Lsr | M::Asr | M::Ror if matches!(i.op(2), O::Register(_)) => {
            let op = match i.mnemonic {
                M::Lsl => 0,
                M::Lsr => 1,
                M::Asr => 2,
                _ => 3,
            };
            Ok(0xfa00_f000
                | (op << 21)
                | flags
                | (reg(i, 1)? << 16)
                | (reg(i, 0)? << 8)
                | reg(i, 2)?)
        }
        M::Smull | M::Umull | M::Smlal | M::Umlal => {
            let op = match i.mnemonic {
                M::Smull => 0,
                M::Umull => 1,
                M::Smlal => 2,
                _ => 3,
            };
            Ok(0xfb80_0000
                | (op << 21)
                | (reg(i, 2)? << 16)
                | (reg(i, 0)? << 12)
                | (reg(i, 1)? << 8)
                | reg(i, 3)?)
        }
        M::Mul | M::Mla | M::Mls => Ok(0xfb00_0000
            | (reg(i, 1)? << 16)
            | ((if i.mnemonic == M::Mul { 15 } else { reg(i, 3)? }) << 12)
            | (reg(i, 0)? << 8)
            | ((i.mnemonic == M::Mls) as u32) << 4
            | reg(i, 2)?),
        M::Sdiv | M::Udiv => Ok(if i.mnemonic == M::Sdiv {
            0xfb90_f0f0
        } else {
            0xfbb0_f0f0
        } | (reg(i, 1)? << 16)
            | (reg(i, 0)? << 8)
            | reg(i, 2)?),
        M::Rev | M::Rev16 | M::Rbit | M::Revsh | M::Clz => {
            let (prefix, op) = match i.mnemonic {
                M::Clz => (0xfab0_f080, 0),
                M::Rev => (0xfa90_f080, 0),
                M::Rev16 => (0xfa90_f080, 1),
                M::Rbit => (0xfa90_f080, 2),
                _ => (0xfa90_f080, 3),
            };
            Ok(prefix | (reg(i, 1)? << 16) | (reg(i, 0)? << 8) | (op << 4) | reg(i, 1)?)
        }
        M::Udf => {
            let v = immediate(i, 0, 0xffff)?;
            Ok(0xf7f0_a000 | ((v & 0xf000) << 4) | (v & 0xfff))
        }
        M::Ldrd | M::Strd => {
            let m = memory(i, 2)?;
            let off = m.displacement.unsigned_abs();
            if m.index.is_some() || m.shift.is_some() || off > 1020 || off & 3 != 0 {
                return Err(E::InvalidOperand);
            }
            Ok(0xe840_0000
                | ((m.mode != IndexMode::PostIndex) as u32) << 24
                | ((m.displacement >= 0) as u32) << 23
                | ((m.mode != IndexMode::Offset) as u32) << 21
                | ((i.mnemonic == M::Ldrd) as u32) << 20
                | ((m.base.number() as u32) << 16)
                | (reg(i, 0)? << 12)
                | (reg(i, 1)? << 8)
                | (off >> 2))
        }
        M::Ldr | M::Str | M::Ldrb | M::Strb | M::Ldrh | M::Strh | M::Ldrsb | M::Ldrsh => {
            thumb32_memory(i)
        }
        m if multiple(m).is_some() => {
            let (load, pre, up) = multiple(m).ok_or(E::Unsupported)?;
            if pre == up {
                return Err(E::InvalidOperand);
            }
            let (base, wb, list) = multiple_parts(i)?;
            Ok(0xe800_0000
                | ((up as u32) << 23)
                | ((pre as u32) << 24)
                | ((wb as u32) << 21)
                | ((load as u32) << 20)
                | (base << 16)
                | list)
        }
        _ => thumb32_alu(i),
    }
}
fn thumb32_alu(i: &Instruction) -> Result<u32, E> {
    if matches!(i.mnemonic, M::Addw | M::Subw) {
        if i.set_flags || i.op_count() != 3 {
            return Err(E::InvalidOperand);
        }
        return Ok(if i.mnemonic == M::Addw {
            0xf200_0000
        } else {
            0xf2a0_0000
        } | (reg(i, 1)? << 16)
            | (reg(i, 0)? << 8)
            | split_imm12(immediate(i, 2, 4095)?));
    }
    let (op, test, mov) = match i.mnemonic {
        M::And => (0, false, false),
        M::Bic => (1, false, false),
        M::Orr => (2, false, false),
        M::Mov => (2, false, true),
        M::Mvn => (3, false, true),
        M::Eor => (4, false, false),
        M::Add => (8, false, false),
        M::Adc => (10, false, false),
        M::Sbc => (11, false, false),
        M::Sub => (13, false, false),
        M::Rsb => (14, false, false),
        M::Tst => (0, true, false),
        M::Teq => (4, true, false),
        M::Cmn => (8, true, false),
        M::Cmp => (13, true, false),
        _ => return Err(E::Unsupported),
    };
    let rd = if test { 15 } else { reg(i, 0)? };
    let rn = if mov {
        15
    } else {
        reg(i, if test { 0 } else { 1 })?
    };
    let src = i.op(if test || mov { 1 } else { 2 });
    let flags = (i.set_flags as u32) << 20;
    match src {
        O::Immediate(value) => {
            if !i.set_flags
                && !test
                && !mov
                && matches!(i.mnemonic, M::Add | M::Sub)
                && value <= 4095
                && thumb_modified(i, value).is_err()
            {
                return Ok(if i.mnemonic == M::Add {
                    0xf200_0000
                } else {
                    0xf2a0_0000
                } | (rn << 16)
                    | (rd << 8)
                    | split_imm12(value));
            }
            Ok(0xf000_0000
                | (op << 21)
                | flags
                | (rn << 16)
                | (rd << 8)
                | split_imm12(thumb_modified(i, value)?))
        }
        O::Register(r) if r.class() == RegisterClass::General => {
            Ok(0xea00_0000 | (op << 21) | flags | (rn << 16) | (rd << 8) | r.number() as u32)
        }
        O::ShiftedRegister(r, s) if r.class() == RegisterClass::General => {
            let bits = shift_bits(s, false)?;
            let amount = (bits >> 7) & 31;
            Ok(0xea00_0000
                | (op << 21)
                | flags
                | (rn << 16)
                | (rd << 8)
                | ((amount & 28) << 10)
                | ((amount & 3) << 6)
                | ((bits & 96) >> 1)
                | r.number() as u32)
        }
        _ => Err(E::InvalidOperand),
    }
}
fn thumb32_memory(i: &Instruction) -> Result<u32, E> {
    let m = memory(i, 1)?;
    let rn = m.base.number() as u32;
    let rt = reg(i, 0)?;
    let op = match i.mnemonic {
        M::Strb => 0,
        M::Ldrb => 1,
        M::Strh => 2,
        M::Ldrh => 3,
        M::Str => 4,
        M::Ldr => 5,
        M::Ldrsb => 17,
        _ => 19,
    };
    let prefix = 0xf800_0000 | (op << 20) | (rn << 16) | (rt << 12);
    if let Some(index) = m.index {
        if m.mode != IndexMode::Offset
            || !m.add
            || m.displacement != 0
            || index.class() != RegisterClass::General
        {
            return Err(E::InvalidOperand);
        }
        let shift = match m.shift {
            None => 0,
            Some(Shift::Immediate(S::Lsl, n)) if n <= 3 => n as u32,
            _ => return Err(E::InvalidOperand),
        };
        return Ok(prefix | (shift << 4) | index.number() as u32);
    }
    if m.shift.is_some() {
        return Err(E::InvalidOperand);
    }
    let off = m.displacement.unsigned_abs();
    if m.mode == IndexMode::Offset && (m.displacement >= 0 || rn == 15) {
        if off > 4095 {
            return Err(E::InvalidImmediate);
        }
        return Ok(prefix | ((m.displacement >= 0) as u32) << 23 | off);
    }
    if off > 255 {
        return Err(E::InvalidImmediate);
    }
    Ok(prefix
        | 0x800
        | ((m.mode != IndexMode::PostIndex) as u32) << 10
        | ((m.displacement >= 0) as u32) << 9
        | ((m.mode != IndexMode::Offset) as u32) << 8
        | off)
}

pub(super) fn validate(i: &Instruction, word: u32) -> Result<(), E> {
    let mut decoded = Instruction {
        isa: i.isa,
        len: i.len,
        word,
        ip: i.ip,
        condition: if i.in_it { i.condition } else { Condition::Al },
        in_it: i.in_it,
        last_in_it: i.last_in_it,
        profile: i.profile,
        ..Instruction::default()
    };
    if i.isa == Isa::Arm {
        if !super::vector::arm(&mut decoded)
            && !super::system::arm(&mut decoded)
            && !super::dsp::arm(&mut decoded)
            && !super::base_extra::arm(&mut decoded)
        {
            super::decode::arm(&mut decoded);
        }
    } else if i.len == 2 {
        if !super::m_profile::thumb16(&mut decoded)
            && !super::system::thumb16(&mut decoded)
            && !super::base_extra::thumb16(&mut decoded)
        {
            super::decode::thumb16(&mut decoded, i.in_it);
        }
        if decoded.mnemonic == M::It {
            decoded.condition = Condition::Al;
        }
    } else if !super::m_profile::thumb32(&mut decoded)
        && !super::vector::thumb32(&mut decoded)
        && !super::system::thumb32(&mut decoded)
        && !super::dsp::thumb32(&mut decoded)
        && !super::base_extra::thumb32(&mut decoded)
    {
        super::decode::thumb32(&mut decoded);
    }
    let mut operands_equal = i.op_count == decoded.op_count
        && i.operands().iter().zip(decoded.operands()).all(|(a, b)| {
            if let (O::Memory(a), O::Memory(b)) = (*a, *b) {
                if a.index.is_none() && b.index.is_none() {
                    return MemoryOperand { add: true, ..a } == MemoryOperand { add: true, ..b };
                }
            }
            a == b
        });
    let mut mnemonic_equal = decoded.mnemonic == i.mnemonic
        || i.isa == Isa::Thumb
            && i.len == 4
            && !i.set_flags
            && matches!(
                (i.mnemonic, decoded.mnemonic),
                (M::Add, M::Addw) | (M::Sub, M::Subw)
            );
    // A plain ADDW/SUBW with PC as its source has ADR's aligned PC semantics.
    // Accept a fresh nonpreferred spelling after checking the target itself.
    if decoded.mnemonic == M::Adr
        && matches!(i.mnemonic, M::Addw | M::Subw)
        && i.op_count() == 3
        && i.op(0) == decoded.op(0)
        && i.op(1) == O::Register(super::Register::Pc)
    {
        if let O::Immediate(value) = i.op(2) {
            let base = i.ip.wrapping_add(4) & !3;
            let target = if i.mnemonic == M::Subw {
                base.wrapping_sub(value)
            } else {
                base.wrapping_add(value)
            };
            mnemonic_equal = true;
            operands_equal = decoded.op(1) == O::Label(target);
        }
    }
    decoded.decode_immediate_carry();
    if i.immediate_carry != super::ImmediateCarry::Unspecified
        && i.immediate_carry != decoded.immediate_carry
    {
        return Err(E::InvalidOperand);
    }
    if !mnemonic_equal
        || !operands_equal
        || decoded.condition != i.condition
        || decoded.set_flags != i.set_flags
        || decoded.vector_suffix != i.vector_suffix
    {
        return Err(E::InvalidOperand);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arm32::{Decoder, DecoderOptions};
    #[test]
    fn all_narrow_thumb_semantics_encode_without_original_word() {
        for h in 0..=u16::MAX {
            if h >> 11 >= 29 {
                continue;
            }
            let bytes = h.to_le_bytes();
            let mut i = Decoder::new(&bytes, 0x1000, DecoderOptions::THUMB).decode();
            if i.is_invalid() {
                continue;
            }
            i.word = 0;
            let encoded = i
                .encode()
                .unwrap_or_else(|e| panic!("{h:04x} {:?} {:?}: {e:?}", i.mnemonic(), i.operands()));
            validate(&i, encoded).unwrap();
        }
    }
    #[test]
    fn sampled_wide_semantics_encode_without_original_word() {
        let mut random = 0x5197_4523u32;
        for _ in 0..12000 {
            random ^= random << 13;
            random ^= random >> 17;
            random ^= random << 5;
            for thumb in [false, true] {
                let bytes = if thumb {
                    let h = ((random >> 16) as u16) | 0xe800;
                    let l = (random as u16).to_le_bytes();
                    let a = h.to_le_bytes();
                    [a[0], a[1], l[0], l[1]]
                } else {
                    random.to_le_bytes()
                };
                let mut i = Decoder::new(
                    &bytes,
                    0x1000,
                    if thumb {
                        DecoderOptions::THUMB
                    } else {
                        DecoderOptions::ARM
                    },
                )
                .decode();
                if i.is_invalid() {
                    continue;
                }
                let original = i.word;
                i.word = 0;
                let encoded = i.encode().unwrap_or_else(|e| {
                    panic!(
                        "{original:08x} {:?} {:?}: {e:?}",
                        i.mnemonic(),
                        i.operands()
                    )
                });
                validate(&i, encoded).unwrap_or_else(|e| {
                    panic!(
                        "{original:08x}->{encoded:08x} {:?} {:?}: {e:?}",
                        i.mnemonic(),
                        i.operands()
                    )
                });
            }
        }
    }
}
