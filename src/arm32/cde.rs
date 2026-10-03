//! Armv8.1-M custom datapath extension. DDI0553B.s C2.4.51-56/338-343.
//! Custom operations are opaque; operands describe only architectural transfers.
use super::{
    Feature, FeatureSet, Instruction, Isa, Mnemonic as M, Operand as O, Profile, Register as R,
    RegisterClass, SystemRegister as SR, VectorElement, VectorPredicate,
};
use crate::{Condition, EncodeError as E, OpAccess};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Bank {
    Single,
    Double,
    Quad,
}

fn shape(m: M) -> Option<(u32, bool, bool, bool)> {
    Some(match m {
        M::Cx1 => (1, false, false, false),
        M::Cx1a => (1, false, false, true),
        M::Cx1d => (1, true, false, false),
        M::Cx1da => (1, true, false, true),
        M::Cx2 => (2, false, false, false),
        M::Cx2a => (2, false, false, true),
        M::Cx2d => (2, true, false, false),
        M::Cx2da => (2, true, false, true),
        M::Cx3 => (3, false, false, false),
        M::Cx3a => (3, false, false, true),
        M::Cx3d => (3, true, false, false),
        M::Cx3da => (3, true, false, true),
        M::Vcx1 => (1, false, true, false),
        M::Vcx1a => (1, false, true, true),
        M::Vcx2 => (2, false, true, false),
        M::Vcx2a => (2, false, true, true),
        M::Vcx3 => (3, false, true, false),
        M::Vcx3a => (3, false, true, true),
        _ => return None,
    })
}
fn mnemonic(kind: u32, pair: bool, vector: bool, acc: bool) -> M {
    match (kind, pair, vector, acc) {
        (1, false, false, false) => M::Cx1,
        (1, false, false, true) => M::Cx1a,
        (1, true, false, false) => M::Cx1d,
        (1, true, false, true) => M::Cx1da,
        (2, false, false, false) => M::Cx2,
        (2, false, false, true) => M::Cx2a,
        (2, true, false, false) => M::Cx2d,
        (2, true, false, true) => M::Cx2da,
        (3, false, false, false) => M::Cx3,
        (3, false, false, true) => M::Cx3a,
        (3, true, false, false) => M::Cx3d,
        (3, true, false, true) => M::Cx3da,
        (1, _, true, false) => M::Vcx1,
        (1, _, true, true) => M::Vcx1a,
        (2, _, true, false) => M::Vcx2,
        (2, _, true, true) => M::Vcx2a,
        (3, _, true, false) => M::Vcx3,
        _ => M::Vcx3a,
    }
}
fn rf(n: u32) -> Option<O> {
    if n == 13 {
        None
    } else if n == 15 {
        Some(O::SystemRegister(SR::ApsrNzcv))
    } else {
        Some(O::Register(R::from_u8(n as u8)?))
    }
}
fn vector_reg(v: u32, extension: u32, class: Bank) -> Option<O> {
    let number = match class {
        Bank::Single => v * 2 + extension,
        Bank::Double => v + extension * 16,
        Bank::Quad if extension == 0 && v & 1 == 0 => v / 2,
        _ => return None,
    };
    let base = match class {
        Bank::Single => R::S0,
        Bank::Double => R::D0,
        Bank::Quad => R::Q0,
    };
    let reg = R::from_id(base as u8 + number as u8)?;
    Some(if class == Bank::Quad {
        O::VectorRegister {
            reg,
            element: VectorElement::None,
            lanes: 1,
            lane: None,
        }
    } else {
        O::Register(reg)
    })
}
pub(super) fn thumb32(i: &mut Instruction) -> bool {
    if i.profile != Profile::Microcontroller {
        return false;
    }
    let w = i.word;
    let (kind, vector) = if w & 0xefc0_0840 == 0xee00_0000 || w & 0xefc0_0840 == 0xee00_0040 {
        (1, false)
    } else if w & 0xefc0_0840 == 0xee40_0000 || w & 0xefc0_0840 == 0xee40_0040 {
        (2, false)
    } else if w & 0xef80_0840 == 0xee80_0000 || w & 0xef80_0840 == 0xee80_0040 {
        (3, false)
    } else if w & 0xeeb0_0840 == 0xec20_0000 || w & 0xeeb0_0840 == 0xec20_0040 {
        (1, true)
    } else if w & 0xeeb0_0840 == 0xec30_0000 || w & 0xeeb0_0840 == 0xec30_0040 {
        (2, true)
    } else if w & 0xee80_0840 == 0xec80_0000 || w & 0xee80_0840 == 0xec80_0040 {
        (3, true)
    } else {
        return false;
    };
    let acc = w & 0x1000_0000 != 0;
    let bit6 = w & 64 != 0;
    let pair = bit6 && !vector;
    if i.in_it && (vector || !acc)
        || i.vector_predicate != VectorPredicate::None && !(vector && bit6)
    {
        return true;
    }
    let d = if !vector && kind == 3 {
        w & 15
    } else {
        (w >> 12) & 15
    };
    let n = (w >> 16) & 15;
    let m = if !vector && kind == 3 {
        (w >> 12) & 15
    } else {
        w & 15
    };
    let mut ops = [O::None; 6];
    ops[0] = O::Coprocessor(((w >> 8) & 7) as u8);
    let mut count = 1;
    if vector {
        let class = if bit6 {
            Bank::Quad
        } else if w & (1 << 24) != 0 {
            Bank::Double
        } else {
            Bank::Single
        };
        let regs = [(d, (w >> 22) & 1), (n, (w >> 7) & 1), (m, (w >> 5) & 1)];
        for (v, x) in [regs[0], regs[if kind == 3 { 1 } else { 2 }], regs[2]]
            .into_iter()
            .take(kind as usize)
        {
            let Some(op) = vector_reg(v, x, class) else {
                return true;
            };
            ops[count] = op;
            count += 1;
        }
    } else {
        if pair {
            if d & 1 != 0 || d > 10 {
                return true;
            }
            ops[count] = rf(d).unwrap();
            ops[count + 1] = rf(d + 1).unwrap();
            count += 2;
        } else {
            let Some(op) = rf(d) else {
                return true;
            };
            ops[count] = op;
            count += 1;
        }
        for r in [n, m].into_iter().take((kind - 1) as usize) {
            let Some(op) = rf(r) else {
                return true;
            };
            ops[count] = op;
            count += 1;
        }
    }
    let imm = if !vector {
        match kind {
            1 => ((w >> 16) & 63) << 7 | ((w >> 7) & 1) << 6 | w & 63,
            2 => ((w >> 20) & 3) << 7 | ((w >> 7) & 1) << 6 | w & 63,
            _ => ((w >> 20) & 7) << 3 | ((w >> 7) & 1) << 2 | ((w >> 4) & 3),
        }
    } else {
        match kind {
            1 => {
                (if bit6 { ((w >> 24) & 1) << 11 } else { 0 })
                    | ((w >> 16) & 15) << 7
                    | ((w >> 7) & 1) << 6
                    | w & 63
            }
            2 => {
                (if bit6 { ((w >> 24) & 1) << 6 } else { 0 })
                    | ((w >> 16) & 15) << 2
                    | ((w >> 7) & 1) << 1
                    | ((w >> 4) & 1)
            }
            _ => {
                (if bit6 { ((w >> 24) & 1) << 3 } else { 0 })
                    | ((w >> 20) & 3) << 1
                    | ((w >> 4) & 1)
            }
        }
    };
    ops[count] = O::Immediate(imm);
    count += 1;
    i.build(mnemonic(kind, pair, vector, acc), &ops[..count]);
    true
}
fn rf_number(op: O) -> Result<u32, E> {
    match op {
        O::Register(r) if r.class() == RegisterClass::General && r != R::Sp && r != R::Pc => {
            Ok(r.number() as u32)
        }
        O::SystemRegister(SR::ApsrNzcv) => Ok(15),
        _ => Err(E::InvalidOperand),
    }
}
fn vector_number(op: O) -> Result<(u32, u32, Bank), E> {
    let r = match op {
        O::Register(r) => r,
        O::VectorRegister {
            reg,
            element: VectorElement::None,
            lanes: 1,
            lane: None,
        } => reg,
        _ => return Err(E::InvalidOperand),
    };
    let n = r.number() as u32;
    match r.width_bits() {
        32 if r.class() == RegisterClass::ScalarFloat => Ok((n >> 1, n & 1, Bank::Single)),
        64 => Ok((n & 15, n >> 4, Bank::Double)),
        128 if n < 8 => Ok((n * 2, 0, Bank::Quad)),
        _ => Err(E::InvalidOperand),
    }
}
pub(super) fn encode(i: &Instruction) -> Result<u32, E> {
    let (kind, pair, vector, acc) = shape(i.mnemonic).ok_or(E::Unsupported)?;
    if i.profile != Profile::Microcontroller
        || i.isa != Isa::Thumb
        || i.len != 4
        || i.set_flags
        || !i.vector_suffix.is_empty()
        || i.vpt_mask != 0
        || !i.in_it && i.condition != Condition::Al
        || i.in_it && (vector || !acc)
    {
        return Err(E::InvalidOperand);
    }
    let count = kind as usize + 2 + usize::from(pair);
    if i.op_count() != count {
        return Err(E::InvalidOperand);
    }
    let cp = match i.op(0) {
        O::Coprocessor(n) if n < 8 => n as u32,
        _ => return Err(E::InvalidOperand),
    };
    let imm = match i.op(count - 1) {
        O::Immediate(n) => n,
        _ => return Err(E::InvalidOperand),
    };
    let mut w = if vector {
        match kind {
            1 => 0xec20_0000,
            2 => 0xec30_0000,
            _ => 0xec80_0000,
        }
    } else {
        match kind {
            1 => 0xee00_0000,
            2 => 0xee40_0000,
            _ => 0xee80_0000,
        }
    };
    w |= cp << 8 | u32::from(acc) << 28;
    if vector {
        let (d, x, class) = vector_number(i.op(1))?;
        let q = class == Bank::Quad;
        if i.vector_predicate != VectorPredicate::None && !q {
            return Err(E::InvalidOperand);
        }
        w |= d << 12 | x << 22 | u32::from(q) << 6 | u32::from(class == Bank::Double) << 24;
        for index in 0..(kind - 1) as usize {
            let (v, x, c) = vector_number(i.op(index + 2))?;
            if c != class {
                return Err(E::InvalidOperand);
            }
            w |= if kind == 3 && index == 0 {
                v << 16 | x << 7
            } else {
                v | x << 5
            };
        }
        let bits = match kind {
            1 => 11,
            2 => 6,
            _ => 3,
        } + u32::from(q);
        if imm >= 1 << bits {
            return Err(E::InvalidImmediate);
        }
        w |= match kind {
            1 => {
                ((imm >> 7) & 15) << 16
                    | ((imm >> 6) & 1) << 7
                    | imm & 63
                    | if q { ((imm >> 11) & 1) << 24 } else { 0 }
            }
            2 => {
                ((imm >> 2) & 15) << 16
                    | ((imm >> 1) & 1) << 7
                    | (imm & 1) << 4
                    | if q { ((imm >> 6) & 1) << 24 } else { 0 }
            }
            _ => {
                ((imm >> 1) & 3) << 20 | (imm & 1) << 4 | if q { ((imm >> 3) & 1) << 24 } else { 0 }
            }
        };
    } else {
        if i.vector_predicate != VectorPredicate::None {
            return Err(E::InvalidOperand);
        }
        let d = rf_number(i.op(1))?;
        if pair && (d > 10 || d & 1 != 0 || rf_number(i.op(2))? != d + 1) {
            return Err(E::InvalidOperand);
        }
        w |= if kind == 3 { d } else { d << 12 };
        w |= u32::from(pair) << 6;
        for index in 0..(kind - 1) as usize {
            let r = rf_number(i.op(index + 2 + usize::from(pair)))?;
            w |= if index == 0 { r << 16 } else { r << 12 };
        }
        if imm
            >= 1 << match kind {
                1 => 13,
                2 => 9,
                _ => 6,
            }
        {
            return Err(E::InvalidImmediate);
        }
        w |= match kind {
            1 => ((imm >> 7) & 63) << 16 | ((imm >> 6) & 1) << 7 | imm & 63,
            2 => ((imm >> 7) & 3) << 20 | ((imm >> 6) & 1) << 7 | imm & 63,
            _ => ((imm >> 3) & 7) << 20 | ((imm >> 2) & 1) << 7 | (imm & 3) << 4,
        };
    }
    Ok(w)
}
pub(super) fn is_vpt_compatible(i: &Instruction) -> bool {
    matches!(shape(i.mnemonic), Some((_, _, true, _)))
        && matches!(vector_number(i.op(1)), Ok((_, _, Bank::Quad)))
}
pub(super) fn required_features(i: &Instruction) -> FeatureSet {
    if shape(i.mnemonic).is_none() {
        return FeatureSet::BASE;
    }
    let f = FeatureSet::BASE.with(Feature::Cde).with(Feature::MMain);
    if is_vpt_compatible(i) {
        f.with(Feature::Mve)
    } else {
        f
    }
}
pub(super) fn op_access(i: &Instruction, n: usize) -> Option<OpAccess> {
    let (_, pair, _, acc) = shape(i.mnemonic)?;
    Some(if n == 0 || n + 1 >= i.op_count() {
        OpAccess::None
    } else if n == 1 || pair && n == 2 {
        if acc || i.vector_predicate != VectorPredicate::None {
            OpAccess::ReadWrite
        } else {
            OpAccess::Write
        }
    } else {
        OpAccess::Read
    })
}
