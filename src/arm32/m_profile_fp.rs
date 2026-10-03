//! M-profile FP system transfers, secure context clearing, and PAC/BTI.
//! DDI0553B.s C2.4.17/18/28/30/135/136/137/364/367/368/470/484.
use super::{
    IndexMode, Instruction, Isa, MemoryOperand, Mnemonic as M, Operand as O, Profile,
    Register as R, SystemRegister as S, VectorElement as E,
};
use crate::{Condition, EncodeError};
fn r(n: u32) -> O {
    O::Register(R::from_u8(n as u8).unwrap_or(R::R0))
}
fn fixed_operands() -> [O; 3] {
    [O::Register(R::R12), O::Register(R::Lr), O::Register(R::Sp)]
}
fn system_register(n: u32) -> Option<S> {
    Some(match n {
        1 => S::Fpscr,
        2 => S::FpscrNzcvqc,
        12 => S::Vpr,
        13 => S::P0,
        14 => S::FpcxtNs,
        15 => S::FpcxtS,
        _ => return None,
    })
}
fn system_number(s: S) -> Option<u32> {
    (0..16).find(|n| system_register(*n) == Some(s))
}

pub(super) fn thumb32(i: &mut Instruction) -> bool {
    if i.profile != Profile::Microcontroller {
        return false;
    }
    let w = i.word;
    if matches!(w & 0xfff0ff7f, 0xec300a00 | 0xec200a00) {
        let n = (w >> 16) & 15;
        if n != 15 {
            i.build(
                if w & 0x100000 != 0 {
                    M::Vlldm
                } else {
                    M::Vlstm
                },
                &[
                    r(n),
                    O::VectorList {
                        first: R::D0,
                        count: if w & 128 != 0 { 32 } else { 16 },
                        element: E::None,
                        lanes: 0,
                        lane: None,
                        stride: 1,
                        all_lanes: false,
                    },
                ],
            );
        }
        return true;
    }
    let hint = match w {
        0xf3af801d => Some(M::Pac),
        0xf3af800d => Some(M::Pacbti),
        0xf3af802d => Some(M::Aut),
        0xf3af800f => Some(M::Bti),
        _ => None,
    };
    if let Some(m) = hint {
        if !i.in_it {
            if m == M::Bti {
                i.build(m, &[])
            } else {
                i.build(m, &fixed_operands())
            }
        }
        return true;
    }
    if w & 0xfff00fe0 == 0xfb500f00 {
        let a = (w >> 12) & 15;
        let n = (w >> 16) & 15;
        let m = w & 15;
        if a == 15 {
            return false;
        } // SMMUL/SMMULR occupies this related allocation.
        let branch = w & 16 != 0;
        if a != 13 && n != 15 && m != 15 && (!branch || n != 13 && (!i.in_it || i.last_in_it)) {
            i.build(if branch { M::Bxaut } else { M::Autg }, &[r(a), r(n), r(m)]);
        }
        return true;
    }
    if w & 0xfff0f0f0 == 0xfb60f000 {
        let d = (w >> 8) & 15;
        let n = (w >> 16) & 15;
        let m = w & 15;
        if !matches!(d, 13 | 15) && n != 15 && m != 15 {
            i.build(M::Pacg, &[r(d), r(n), r(m)]);
        }
        return true;
    }
    if w & 0xfe001f80 == 0xec000f80 {
        let pre = w & 0x1000000 != 0;
        let wb = w & 0x200000 != 0;
        if !pre && !wb {
            return false;
        }
        let rn = (w >> 16) & 15;
        let sys = ((w >> 19) & 8) | ((w >> 13) & 7);
        if rn != 15 {
            if let Some(s) = system_register(sys) {
                let add = w & 0x800000 != 0;
                let magnitude = ((w & 127) * 4) as i32;
                let address = O::Memory(MemoryOperand {
                    base: R::from_u8(rn as u8).unwrap_or(R::R0),
                    index: None,
                    displacement: if add { magnitude } else { -magnitude },
                    add: true,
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
                    if w & 0x100000 != 0 { M::Vldr } else { M::Vstr },
                    &[O::SystemRegister(s), address],
                );
            }
        }
        return true;
    }
    if w & 0xffbf0f00 == 0xec9f0a00 || w & 0xffbf0f01 == 0xec9f0b00 {
        let double = w & 0x100 != 0;
        let first = if double {
            ((w >> 18) & 16) | ((w >> 12) & 15)
        } else {
            ((w >> 11) & 30) | ((w >> 22) & 1)
        };
        let count = if double { (w & 255) >> 1 } else { w & 255 };
        let top = first as i32 + count as i32 - 1;
        let valid = if double {
            top <= 31
        } else {
            top <= 63 && (top <= 31 || top & 1 != 0)
        };
        if valid {
            let first = if double {
                R::d(first as u8)
            } else {
                R::s(first as u8)
            };
            if let Some(first) = first {
                i.build(
                    M::Vscclrm,
                    &[O::VectorList {
                        first,
                        count: count as u8,
                        element: E::None,
                        lanes: 0,
                        lane: None,
                        stride: 1,
                        all_lanes: false,
                    }],
                );
            }
        }
        return true;
    }
    false
}
fn reg(i: &Instruction, n: usize) -> Result<u32, EncodeError> {
    match i.op(n) {
        O::Register(r) if r.class() == super::RegisterClass::General && r != R::Zr => {
            Ok(r.number() as u32)
        }
        _ => Err(EncodeError::InvalidOperand),
    }
}

pub(super) fn encode(i: &Instruction) -> Result<u32, EncodeError> {
    let m = i.mnemonic;
    let system = matches!(m, M::Vldr | M::Vstr) && matches!(i.op(0), O::SystemRegister(_));
    if !system
        && !matches!(
            m,
            M::Pac
                | M::Pacbti
                | M::Aut
                | M::Bti
                | M::Pacg
                | M::Autg
                | M::Bxaut
                | M::Vscclrm
                | M::Vlldm
                | M::Vlstm
        )
    {
        return Err(EncodeError::Unsupported);
    }
    if i.profile != Profile::Microcontroller
        || i.isa != Isa::Thumb
        || i.len != 4
        || i.set_flags
        || !i.vector_suffix.is_empty()
        || (i.condition != Condition::Al && !i.in_it)
    {
        return Err(EncodeError::InvalidOperand);
    }
    let w = match m {
        M::Vlldm | M::Vlstm => {
            let count = match i.op(1) {
                O::VectorList {
                    first: R::D0,
                    count: count @ (16 | 32),
                    element: E::None,
                    lanes: 0,
                    lane: None,
                    stride: 1,
                    all_lanes: false,
                } => count,
                _ => return Err(EncodeError::InvalidOperand),
            };
            0xec200a00
                | ((m == M::Vlldm) as u32) << 20
                | reg(i, 0)? << 16
                | ((count == 32) as u32) << 7
        }
        M::Pac | M::Pacbti | M::Aut => {
            if i.operands() != fixed_operands() {
                return Err(EncodeError::InvalidOperand);
            }
            match m {
                M::Pac => 0xf3af801d,
                M::Pacbti => 0xf3af800d,
                _ => 0xf3af802d,
            }
        }
        M::Bti => 0xf3af800f,
        M::Pacg => 0xfb60f000 | reg(i, 1)? << 16 | reg(i, 0)? << 8 | reg(i, 2)?,
        M::Autg | M::Bxaut => {
            0xfb500f00
                | ((m == M::Bxaut) as u32) << 4
                | reg(i, 1)? << 16
                | reg(i, 0)? << 12
                | reg(i, 2)?
        }
        M::Vldr | M::Vstr => {
            let s = match i.op(0) {
                O::SystemRegister(s) => system_number(s).ok_or(EncodeError::InvalidOperand)?,
                _ => return Err(EncodeError::InvalidOperand),
            };
            let a = match i.op(1) {
                O::Memory(a) => a,
                _ => return Err(EncodeError::InvalidOperand),
            };
            if a.index.is_some()
                || a.shift.is_some()
                || !a.add
                || a.base.number() == 15
                || a.base.class() != super::RegisterClass::General
            {
                return Err(EncodeError::InvalidOperand);
            }
            let magnitude = a.displacement.unsigned_abs();
            if magnitude > 508 || magnitude & 3 != 0 {
                return Err(EncodeError::InvalidImmediate);
            }
            0xec000f80
                | ((m == M::Vldr) as u32) << 20
                | ((a.mode != IndexMode::PostIndex) as u32) << 24
                | ((a.displacement >= 0) as u32) << 23
                | ((a.mode != IndexMode::Offset) as u32) << 21
                | (a.base.number() as u32) << 16
                | (s & 8) << 19
                | (s & 7) << 13
                | (magnitude / 4)
        }
        M::Vscclrm => {
            let (first, count) = match i.op(0) {
                O::VectorList {
                    first,
                    count,
                    element: E::None,
                    lanes: 0,
                    lane: None,
                    stride: 1,
                    all_lanes: false,
                } => (first, count as u32),
                _ => return Err(EncodeError::InvalidOperand),
            };
            let n = first.number() as u32;
            if first.width_bits() == 64 && first.class() == super::RegisterClass::ScalarFloat {
                0xec9f0b00 | (n & 16) << 18 | (n & 15) << 12 | count << 1
            } else if first.width_bits() == 32 && first.class() == super::RegisterClass::ScalarFloat
            {
                0xec9f0a00 | (n & 1) << 22 | (n >> 1) << 12 | count
            } else {
                return Err(EncodeError::InvalidOperand);
            }
        }
        _ => return Err(EncodeError::Unsupported),
    };
    let mut check = Instruction {
        word: w,
        profile: i.profile,
        isa: Isa::Thumb,
        len: 4,
        ip: i.ip,
        condition: i.condition,
        in_it: i.in_it,
        last_in_it: i.last_in_it,
        ..Instruction::default()
    };
    thumb32(&mut check);
    if check.mnemonic != m || check.operands() != i.operands() || check.condition != i.condition {
        return Err(EncodeError::InvalidOperand);
    }
    Ok(w)
}

pub(super) fn op_access(i: &Instruction, index: usize) -> Option<crate::OpAccess> {
    use crate::OpAccess::{CondWrite, Read, Write};
    Some(match i.mnemonic {
        M::Aut | M::Autg | M::Bxaut => Read,
        M::Pac | M::Pacbti | M::Pacg => {
            if index == 0 {
                Write
            } else {
                Read
            }
        }
        M::Vscclrm => Write,
        M::Vlldm | M::Vlstm => {
            if index == 0 {
                Read
            } else if i.mnemonic == M::Vlldm {
                CondWrite
            } else {
                crate::OpAccess::ReadWrite // The lazy store can also clear FP registers.
            }
        }
        _ => return None,
    })
}

/// Potential lazy FP context transfers, grouped into contiguous regions.
/// Each region is conditional on CONTROL/FPCCR state. The high T2 region
/// transfers UNKNOWN memory slots and never names architectural D16-D31.
pub(super) fn memory_regions(i: &Instruction) -> &'static [(i32, u32)] {
    if i.profile != Profile::Microcontroller || !matches!(i.mnemonic, M::Vlldm | M::Vlstm) {
        return &[];
    }
    if matches!(i.op(1), O::VectorList { count: 32, .. }) {
        &[(0, 64), (0x40, 4), (0x44, 4), (0x48, 64), (0x88, 128)]
    } else {
        &[(0, 64), (0x40, 4), (0x44, 4), (0x48, 64)]
    }
}
pub(super) fn required_features(i: &Instruction) -> super::FeatureSet {
    use super::{Feature as F, FeatureSet};
    if i.profile != Profile::Microcontroller {
        return FeatureSet::BASE;
    }
    match i.mnemonic {
        M::Autg | M::Pacg | M::Bxaut => FeatureSet::BASE.with(F::PacBti),
        // PAC/PACBTI/AUT/BTI are architecturally NOP-compatible without PACBTI.
        M::Aut | M::Pac | M::Pacbti | M::Bti => FeatureSet::BASE.with(F::MMain),
        M::Vscclrm => FeatureSet::BASE.with(F::MMain).with(F::Security),
        M::Vlldm | M::Vlstm => FeatureSet::BASE.with(F::MMain).with(F::Security),
        M::Vldr | M::Vstr => match i.op(0) {
            O::SystemRegister(S::Vpr | S::P0) => FeatureSet::BASE.with(F::Mve),
            O::SystemRegister(S::FpcxtS | S::FpcxtNs) => FeatureSet::BASE.with(F::Security),
            _ => FeatureSet::BASE,
        },
        _ => FeatureSet::BASE,
    }
}

pub(super) fn implicit_systems(i: &Instruction) -> &'static [(S, crate::OpAccess)] {
    use crate::OpAccess::{CondWrite, Read, ReadWrite, Write};
    if i.profile != Profile::Microcontroller {
        return &[];
    }
    match i.mnemonic {
        M::Vscclrm => &[(S::Vpr, Write)],
        M::Vlldm => &[
            (S::Control, ReadWrite),
            (S::Fpccr, ReadWrite),
            (S::Fpscr, CondWrite),
            (S::Vpr, CondWrite),
        ],
        M::Vlstm => &[
            (S::Control, ReadWrite),
            (S::Fpccr, ReadWrite),
            (S::FpccrNs, Read),
            (S::Fpcar, CondWrite),
            (S::Fpscr, ReadWrite),
            (S::Vpr, ReadWrite),
        ],
        M::Vldr if matches!(i.op(0), O::SystemRegister(S::FpcxtS | S::FpcxtNs)) => {
            &[(S::Fpscr, Write), (S::Control, ReadWrite)]
        }
        M::Vstr if i.op(0) == O::SystemRegister(S::FpcxtS) => &[
            (S::Fpscr, ReadWrite),
            (S::Control, ReadWrite),
            (S::FpdscrNs, Read),
        ],
        M::Vstr if i.op(0) == O::SystemRegister(S::FpcxtNs) => &[
            (S::Fpscr, ReadWrite),
            (S::Control, Read),
            (S::FpdscrNs, Read),
        ],
        _ => &[],
    }
}
