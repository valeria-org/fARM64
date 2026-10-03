//! Armv8.1-M conditional selects and future branches (DDI0553B.s C2.4.20,
//! C2.4.45/48/49/50). Encoders consume semantic operands only.
use super::{
    Feature, FeatureSet, Instruction, Isa, Mnemonic as M, Operand as O, Profile, Register as R,
    VectorPredicate,
};
use crate::{Condition, EncodeError as E, OpAccess};

fn ops(i: &mut Instruction, values: &[O]) {
    i.operands = [O::None; super::MAX_OPERANDS];
    i.operands[..values.len()].copy_from_slice(values);
    i.op_count = values.len() as u8;
}

fn select(m: M) -> Option<u32> {
    Some(match m {
        M::Csel => 0,
        M::Csinc | M::Cinc | M::Cset => 1,
        M::Csinv | M::Cinv | M::Csetm => 2,
        M::Csneg | M::Cneg => 3,
        _ => return None,
    })
}
fn future(m: M) -> bool {
    matches!(m, M::Bf | M::Bfx | M::Bfl | M::Bflx | M::Bfcsel)
}
fn source(n: u32) -> O {
    O::Register(if n == 15 {
        R::Zr
    } else {
        R::from_u8(n as u8).unwrap_or(R::R0)
    })
}
fn sign(v: u32, bits: u32) -> i32 {
    ((v << (32 - bits)) as i32) >> (32 - bits)
}
pub(super) fn thumb32(i: &mut Instruction) -> bool {
    if i.profile != Profile::Microcontroller {
        return false;
    }
    let w = i.word;
    if w & 0xfff0_c000 == 0xea50_8000 {
        let d = (w >> 8) & 15;
        let n = (w >> 16) & 15;
        let m = w & 15;
        let op = (w >> 12) & 3;
        let cond = (w >> 4) & 15;
        if i.in_it || d == 13 || d == 15 || n == 13 || m == 13 || cond >= 14 {
            return true;
        }
        i.mnemonic = [M::Csel, M::Csinc, M::Csinv, M::Csneg][op as usize];
        let dst = O::Register(R::from_u8(d as u8).unwrap_or(R::R0));
        if op != 0 && n == m {
            let c = O::Condition(Condition::from_bits(cond as u8 ^ 1));
            if n == 15 && op != 3 {
                i.mnemonic = if op == 1 { M::Cset } else { M::Csetm };
                ops(i, &[dst, c]);
            } else {
                i.mnemonic = [M::Cinc, M::Cinv, M::Cneg][(op - 1) as usize];
                ops(i, &[dst, source(n), c]);
            }
        } else {
            ops(
                i,
                &[
                    dst,
                    source(n),
                    source(m),
                    O::Condition(Condition::from_bits(cond as u8)),
                ],
            );
        }
        return true;
    }
    let (m, bits, a) = if w & 0xf870_ffff == 0xf060_e001 {
        (M::Bfx, 0, 0)
    } else if w & 0xf870_ffff == 0xf070_e001 {
        (M::Bflx, 0, 0)
    } else if w & 0xf860_f001 == 0xf040_e001 {
        (M::Bf, 16, (w >> 16) & 31)
    } else if w & 0xf840_f001 == 0xf000_e001 {
        (M::Bfcsel, 12, (w >> 16) & 1)
    } else if w & 0xf800_f001 == 0xf000_c001 {
        (M::Bfl, 18, (w >> 16) & 127)
    } else {
        return false;
    };
    let boff = ((w >> 23) & 15) * 2;
    if boff == 0 {
        return false;
    } // Related encodings include ordinary B/BL.
    let fallback = i.ip.wrapping_add(4).wrapping_add(boff);
    if matches!(m, M::Bfx | M::Bflx) {
        let n = (w >> 16) & 15;
        if n == 13 || n == 15 {
            return true;
        }
        ops(i, &[O::Label(fallback), source(n)]);
    } else {
        let packed = (a << 11) | (((w >> 1) & 1023) << 1) | ((w >> 11) & 1);
        let offset = sign(packed, bits).wrapping_mul(2);
        let target = i.ip.wrapping_add(4).wrapping_add(offset as u32);
        if m == M::Bfcsel {
            let cond = (w >> 18) & 15;
            if i.in_it || cond >= 14 {
                return true;
            }
            ops(
                i,
                &[
                    O::Label(fallback),
                    O::Label(target),
                    O::Label(fallback.wrapping_add(if w & (1 << 17) != 0 { 4 } else { 2 })),
                    O::Condition(Condition::from_bits(cond as u8)),
                ],
            );
        } else {
            ops(i, &[O::Label(fallback), O::Label(target)]);
        }
    }
    i.mnemonic = m;
    true
}
fn reg(op: O, zero: bool) -> Result<u32, E> {
    match op {
        O::Register(R::Zr) if zero => Ok(15),
        O::Register(r) if (r as u8) < 15 && r != R::Sp => Ok(r.number() as u32),
        _ => Err(E::InvalidOperand),
    }
}
fn cond(op: O) -> Result<u32, E> {
    match op {
        O::Condition(c) if (c as u8) < 14 => Ok(c as u32),
        _ => Err(E::InvalidOperand),
    }
}
fn label(op: O) -> Result<u32, E> {
    match op {
        O::Label(n) => Ok(n),
        _ => Err(E::InvalidOperand),
    }
}
pub(super) fn encode(i: &Instruction) -> Result<u32, E> {
    let s = select(i.mnemonic);
    if s.is_none() && !future(i.mnemonic) {
        return Err(E::Unsupported);
    }
    if i.profile != Profile::Microcontroller
        || i.isa != Isa::Thumb
        || i.len != 4
        || i.set_flags
        || i.vector_predicate != VectorPredicate::None
        || i.vpt_mask != 0
        || !i.vector_suffix.is_empty()
        || (!i.in_it && i.condition != Condition::Al)
    {
        return Err(E::InvalidOperand);
    }
    if let Some(op) = s {
        if i.in_it {
            return Err(E::InvalidOperand);
        }
        let d = reg(i.op(0), false)?;
        let (n, m, c, count) = match i.mnemonic {
            M::Cset | M::Csetm => (15, 15, cond(i.op(1))? ^ 1, 2),
            M::Cinc | M::Cinv | M::Cneg => {
                let n = reg(i.op(1), true)?;
                (n, n, cond(i.op(2))? ^ 1, 3)
            }
            _ => (reg(i.op(1), true)?, reg(i.op(2), true)?, cond(i.op(3))?, 4),
        };
        if i.op_count() != count {
            return Err(E::InvalidOperand);
        }
        return Ok(0xea50_8000 | op << 12 | d << 8 | n << 16 | m | c << 4);
    }
    let fallback = label(i.op(0))?;
    let boff = fallback.wrapping_sub(i.ip.wrapping_add(4));
    if boff == 0 || boff > 30 || boff & 1 != 0 {
        return Err(E::InvalidImmediate);
    }
    let boff = (boff / 2) << 23;
    if matches!(i.mnemonic, M::Bfx | M::Bflx) {
        if i.op_count() != 2 {
            return Err(E::InvalidOperand);
        }
        return Ok(if i.mnemonic == M::Bfx {
            0xf060_e001
        } else {
            0xf070_e001
        } | boff
            | reg(i.op(1), false)? << 16);
    }
    let (base, bits) = match i.mnemonic {
        M::Bf => (0xf040_e001, 16),
        M::Bfl => (0xf000_c001, 18),
        _ => (0xf000_e001, 12),
    };
    let delta = label(i.op(1))?.wrapping_sub(i.ip.wrapping_add(4)) as i32;
    if delta & 1 != 0 || delta < -(1i32 << bits) || delta >= 1i32 << bits {
        return Err(E::InvalidImmediate);
    }
    let offset = (delta / 2) as u32 & ((1 << bits) - 1);
    let mut w =
        base | boff | (offset >> 11) << 16 | ((offset >> 1) & 1023) << 1 | (offset & 1) << 11;
    if i.mnemonic == M::Bfcsel {
        if i.in_it || i.op_count() != 4 {
            return Err(E::InvalidOperand);
        }
        let extra = label(i.op(2))?.wrapping_sub(fallback);
        if extra != 2 && extra != 4 {
            return Err(E::InvalidImmediate);
        }
        w |= cond(i.op(3))? << 18 | u32::from(extra == 4) << 17;
    } else if i.op_count() != 2 {
        return Err(E::InvalidOperand);
    }
    Ok(w)
}
pub(super) fn required_features(i: &Instruction) -> FeatureSet {
    if select(i.mnemonic).is_some() {
        FeatureSet::BASE.with(Feature::MMain)
    } else if future(i.mnemonic) {
        FeatureSet::BASE
            .with(Feature::MMain)
            .with(Feature::LowOverheadBranch)
    } else {
        FeatureSet::BASE
    }
}
pub(super) fn op_access(i: &Instruction, n: usize) -> Option<OpAccess> {
    if select(i.mnemonic).is_some() {
        Some(if n == 0 {
            OpAccess::Write
        } else if matches!(i.op(n),O::Register(r) if r!=R::Zr) {
            OpAccess::Read
        } else {
            OpAccess::None
        })
    } else if future(i.mnemonic) {
        Some(if matches!(i.op(n), O::Register(_)) {
            OpAccess::Read
        } else {
            OpAccess::None
        })
    } else {
        None
    }
}
