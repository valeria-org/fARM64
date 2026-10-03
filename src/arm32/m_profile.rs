//! Armv8-M system and non-vector Armv8.1-M encodings.
//!
//! Encoding and legality: DDI0553B.s, C2.4.27/29/36/103/125/126/180/254/492.
//! The pinned manual and its provenance are recorded in refs/profile_v8m.pdf.
use super::{
    Instruction, Isa, Mnemonic as M, Operand as O, Profile, Register as R, SystemRegister as S,
};
use crate::{Condition, EncodeError};

fn r(number: u32) -> O {
    O::Register(R::from_u8(number as u8).unwrap_or(R::R0))
}
fn special(sys: u8) -> Option<S> {
    Some(match sys {
        0 => S::Apsr,
        1 => S::Iapsr,
        2 => S::Eapsr,
        3 => S::Xpsr,
        5 => S::Ipsr,
        6 => S::Epsr,
        7 => S::Iepsr,
        8 => S::Msp,
        9 => S::Psp,
        10 => S::Msplim,
        11 => S::Psplim,
        16 => S::Primask,
        17 => S::Basepri,
        18 => S::BasepriMax,
        19 => S::Faultmask,
        20 => S::Control,
        0x88 => S::MspNs,
        0x89 => S::PspNs,
        0x8a => S::MsplimNs,
        0x8b => S::PsplimNs,
        0x90 => S::PrimaskNs,
        0x91 => S::BasepriNs,
        0x93 => S::FaultmaskNs,
        0x94 => S::ControlNs,
        0x98 => S::SpNs,
        0x20..=0x27 | 0xa0..=0xa7 => S::PacKey {
            unprivileged: sys & 4 != 0,
            non_secure: sys & 0x80 != 0,
            index: sys & 3,
        },
        _ => return None,
    })
}
fn qualified(sys: u8, mask: u8) -> Option<S> {
    Some(match (sys, mask) {
        // Preserve the historical APSR alias for its ubiquitous NZCVQ mask.
        (0, 1) => S::ApsrG,
        (0, 2) => S::Apsr,
        (0, 3) => S::ApsrNzcvqg,
        (1, 1) => S::IapsrG,
        (1, 2) => S::IapsrNzcvq,
        (1, 3) => S::IapsrNzcvqg,
        (2, 1) => S::EapsrG,
        (2, 2) => S::EapsrNzcvq,
        (2, 3) => S::EapsrNzcvqg,
        (3, 1) => S::XpsrG,
        (3, 2) => S::XpsrNzcvq,
        (3, 3) => S::XpsrNzcvqg,
        (_, 2) => return special(sys),
        _ => return None,
    })
}
fn special_encoding(register: S, write: bool) -> Option<(u8, u8)> {
    let qualified = match register {
        S::ApsrNzcvq => Some((0, 2)),
        S::ApsrG => Some((0, 1)),
        S::ApsrNzcvqg => Some((0, 3)),
        S::IapsrNzcvq => Some((1, 2)),
        S::IapsrG => Some((1, 1)),
        S::IapsrNzcvqg => Some((1, 3)),
        S::EapsrNzcvq => Some((2, 2)),
        S::EapsrG => Some((2, 1)),
        S::EapsrNzcvqg => Some((2, 3)),
        S::XpsrNzcvq => Some((3, 2)),
        S::XpsrG => Some((3, 1)),
        S::XpsrNzcvqg => Some((3, 3)),
        _ => None,
    };
    if let Some(v) = qualified {
        return if write { Some(v) } else { None };
    }
    (0..=255).find_map(|sys| (special(sys) == Some(register)).then_some((sys, 2)))
}

pub(super) fn thumb16(i: &mut Instruction) -> bool {
    if i.profile != Profile::Microcontroller {
        return false;
    }
    let w = i.word;
    if w & 0xff07 != 0x4704 {
        return false;
    }
    let rm = (w >> 3) & 15;
    if !matches!(rm, 13 | 15) && (!i.in_it || i.last_in_it) {
        i.build(if w & 0x80 != 0 { M::Blxns } else { M::Bxns }, &[r(rm)]);
    }
    true
}

fn loop_offset(second: u32) -> u32 {
    ((second & 0x7fe) << 1) | ((second & 0x800) >> 10)
}
pub(super) fn thumb32(i: &mut Instruction) -> bool {
    if i.profile != Profile::Microcontroller {
        return false;
    }
    let w = i.word;
    let a = w >> 16;
    let b = w & 0xffff;
    if w == 0xe97f_e97f {
        i.build(M::Sg, &[]);
        i.condition = Condition::Al;
        return true;
    }
    if a == 0xf3ef && b & 0xf000 == 0x8000 {
        let rd = (b >> 8) & 15;
        if !matches!(rd, 13 | 15) {
            if let Some(sys) = special(b as u8) {
                i.build(M::Mrs, &[r(rd), O::SystemRegister(sys)]);
            }
        }
        return true;
    }
    if a & 0xfff0 == 0xf380 && b & 0xf300 == 0x8000 {
        let rn = a & 15;
        let mask = ((b >> 10) & 3) as u8;
        if !matches!(rn, 13 | 15) {
            if let Some(sys) = qualified(b as u8, mask) {
                i.build(M::Msr, &[O::SystemRegister(sys), r(rn)]);
            }
        }
        return true;
    }
    if a & 0xfff0 == 0xe840 && b & 0xf03f == 0xf000 {
        let rd = (b >> 8) & 15;
        let rn = a & 15;
        if !matches!(rd, 13 | 15) && rn != 15 {
            let m = match (b >> 6) & 3 {
                0 => M::Tt,
                1 => M::Ttt,
                2 => M::Tta,
                _ => M::Ttat,
            };
            i.build(m, &[r(rd), r(rn)]);
        }
        return true;
    }
    if a == 0xe89f {
        if b & 0x2000 == 0 && b != 0 {
            i.build(M::Clrm, &[O::RegisterList(b as u16)]);
        }
        return true;
    }
    if a & 0xfff0 == 0xf040 && (b & 0xf001 == 0xc001 || b == 0xe001) {
        let rn = a & 15;
        if !i.in_it && !matches!(rn, 13 | 15) {
            if b == 0xe001 {
                i.build(M::Dls, &[O::Register(R::Lr), r(rn)]);
            } else {
                i.build(
                    M::Wls,
                    &[
                        O::Register(R::Lr),
                        r(rn),
                        O::Label(i.ip.wrapping_add(4).wrapping_add(loop_offset(b))),
                    ],
                );
            }
        }
        return true;
    }
    if matches!(a, 0xf00f | 0xf02f) && b & 0xf001 == 0xc001 {
        if !i.in_it {
            let label = O::Label(i.ip.wrapping_add(4).wrapping_sub(loop_offset(b)));
            if a == 0xf00f {
                i.build(M::Le, &[O::Register(R::Lr), label]);
            } else {
                i.build(M::Le, &[label]);
            }
        }
        return true;
    }
    false
}

fn register(i: &Instruction, index: usize) -> Result<u32, EncodeError> {
    match i.op(index) {
        O::Register(r) if r.class() == super::RegisterClass::General => Ok(r.number() as u32),
        _ => Err(EncodeError::InvalidOperand),
    }
}
fn branch_bits(i: &Instruction, index: usize, backwards: bool) -> Result<u32, EncodeError> {
    let target = match i.op(index) {
        O::Label(v) => v,
        _ => return Err(EncodeError::InvalidOperand),
    };
    let pc = i.ip.wrapping_add(4);
    let delta = if backwards {
        pc.wrapping_sub(target)
    } else {
        target.wrapping_sub(pc)
    };
    if delta > 4094 || delta & 1 != 0 {
        return Err(EncodeError::InvalidImmediate);
    }
    Ok(((delta & 2) << 10) | ((delta >> 1) & 0x7fe))
}
pub(super) fn encode(i: &Instruction) -> Result<u32, EncodeError> {
    let m = i.mnemonic;
    if !matches!(
        m,
        M::Mrs
            | M::Msr
            | M::Sg
            | M::Bxns
            | M::Blxns
            | M::Tt
            | M::Ttt
            | M::Tta
            | M::Ttat
            | M::Clrm
            | M::Dls
            | M::Wls
            | M::Le
    ) {
        return Err(EncodeError::Unsupported);
    }
    if i.profile != Profile::Microcontroller {
        return if matches!(m, M::Mrs | M::Msr) {
            Err(EncodeError::Unsupported)
        } else {
            Err(EncodeError::InvalidOperand)
        };
    }
    if i.isa != Isa::Thumb
        || i.set_flags
        || !i.vector_suffix.is_empty()
        || (i.condition != Condition::Al && !i.in_it)
    {
        return Err(EncodeError::InvalidOperand);
    }
    let w = match m {
        M::Mrs | M::Msr => {
            let write = m == M::Msr;
            let sys = match i.op(if write { 0 } else { 1 }) {
                O::SystemRegister(s) => s,
                _ => return Err(EncodeError::InvalidOperand),
            };
            let (sys, mask) = special_encoding(sys, write).ok_or(EncodeError::InvalidOperand)?;
            let rn = register(i, if write { 1 } else { 0 })?;
            if write {
                0xf380_8000 | rn << 16 | (mask as u32) << 10 | sys as u32
            } else {
                0xf3ef_8000 | rn << 8 | sys as u32
            }
        }
        M::Sg => 0xe97f_e97f,
        M::Bxns | M::Blxns => 0x4704 | ((m == M::Blxns) as u32) << 7 | register(i, 0)? << 3,
        M::Tt | M::Ttt | M::Tta | M::Ttat => {
            let kind = match m {
                M::Tt => 0,
                M::Ttt => 1,
                M::Tta => 2,
                _ => 3,
            };
            0xe840_f000 | register(i, 1)? << 16 | register(i, 0)? << 8 | kind << 6
        }
        M::Clrm => match i.op(0) {
            O::RegisterList(mask) => 0xe89f_0000 | mask as u32,
            _ => return Err(EncodeError::InvalidOperand),
        },
        M::Dls | M::Wls => {
            if i.op(0) != O::Register(R::Lr) {
                return Err(EncodeError::InvalidOperand);
            }
            let rn = register(i, 1)?;
            if m == M::Dls {
                0xf040_e001 | rn << 16
            } else {
                0xf040_c001 | rn << 16 | branch_bits(i, 2, false)?
            }
        }
        M::Le => {
            if i.op_count == 1 {
                0xf02f_c001 | branch_bits(i, 0, true)?
            } else {
                if i.op(0) != O::Register(R::Lr) {
                    return Err(EncodeError::InvalidOperand);
                }
                0xf00f_c001 | branch_bits(i, 1, true)?
            }
        }
        _ => return Err(EncodeError::Unsupported),
    };
    let length = if matches!(m, M::Bxns | M::Blxns) {
        2
    } else {
        4
    };
    if i.len != length {
        return Err(EncodeError::InvalidOperand);
    }
    let mut check = Instruction {
        word: w,
        isa: Isa::Thumb,
        len: length,
        ip: i.ip,
        profile: i.profile,
        condition: i.condition,
        in_it: i.in_it,
        last_in_it: i.last_in_it,
        ..Instruction::default()
    };
    if length == 2 {
        thumb16(&mut check);
    } else {
        thumb32(&mut check);
    }
    let aliases = m == M::Msr
        && i.op(0) == O::SystemRegister(S::ApsrNzcvq)
        && check.op(0) == O::SystemRegister(S::Apsr);
    let same_ops = check.op_count == i.op_count
        && check
            .operands()
            .iter()
            .enumerate()
            .all(|(n, o)| *o == i.op(n) || aliases && n == 0);
    if check.mnemonic != m || !same_ops || check.condition != i.condition {
        return Err(EncodeError::InvalidOperand);
    }
    Ok(w)
}

pub(super) fn required_features(i: &Instruction) -> super::FeatureSet {
    use super::{Feature as F, FeatureSet};
    if i.profile != Profile::Microcontroller {
        return FeatureSet::BASE;
    }
    let mut f = FeatureSet::BASE;
    match i.mnemonic {
        M::Dls | M::Wls | M::Le => f = f.with(F::LowOverheadBranch),
        M::Clrm => f = f.with(F::MMain),
        M::Bxns | M::Blxns | M::Tta | M::Ttat => f = f.with(F::Security),
        // SG behaves as NOP without the Security Extension, so it requires
        // the v8-M encoding space, but not the optional security capability.
        _ => {}
    }
    for operand in i.operands() {
        if let O::SystemRegister(s) = operand {
            match s {
                S::MspNs
                | S::PspNs
                | S::MsplimNs
                | S::PsplimNs
                | S::PrimaskNs
                | S::BasepriNs
                | S::FaultmaskNs
                | S::ControlNs
                | S::SpNs => f = f.with(F::Security),
                S::PacKey { non_secure, .. } => {
                    f = f.with(F::PacBti);
                    if *non_secure {
                        f = f.with(F::Security);
                    }
                }
                _ => {}
            }
            if matches!(
                s,
                S::Basepri | S::BasepriMax | S::Faultmask | S::BasepriNs | S::FaultmaskNs
            ) {
                f = f.with(F::MMain);
            }
            if matches!(
                s,
                S::ApsrG
                    | S::ApsrNzcvqg
                    | S::IapsrG
                    | S::IapsrNzcvqg
                    | S::EapsrG
                    | S::EapsrNzcvqg
                    | S::XpsrG
                    | S::XpsrNzcvqg
            ) {
                f = f.with(F::Dsp);
            }
        }
    }
    f
}

pub(super) fn op_access(i: &Instruction, index: usize) -> Option<crate::OpAccess> {
    use crate::OpAccess::{Read, ReadWrite, Write};
    Some(match i.mnemonic {
        M::Dls | M::Wls => {
            if index == 0 {
                Write
            } else {
                Read
            }
        }
        M::Le if i.op_count == 2 && index == 0 => ReadWrite,
        M::Le | M::Bxns | M::Blxns => Read,
        M::Clrm => Write,
        _ => return None,
    })
}

/// Additional flag dependencies after the ordinary condition dependency.
pub(super) fn status_flags(i: &Instruction) -> super::FlagAccess {
    use super::FlagAccess as F;
    if i.profile != Profile::Microcontroller {
        return F::default();
    }
    let mut flags = F::default();
    if i.mnemonic == M::Clrm && matches!(i.op(0),O::RegisterList(m) if m & 0x8000 != 0) {
        flags.written = F::NZCV | F::Q | F::GE;
    }
    if matches!(i.mnemonic, M::Mrs | M::Msr) {
        if let O::SystemRegister(s) = i.op(if i.mnemonic == M::Mrs { 1 } else { 0 }) {
            let bits = match s {
                S::Apsr | S::Iapsr | S::Eapsr | S::Xpsr if i.mnemonic == M::Mrs => {
                    F::NZCV | F::Q | F::GE
                }
                S::Apsr | S::ApsrNzcvq | S::IapsrNzcvq | S::EapsrNzcvq | S::XpsrNzcvq => {
                    F::NZCV | F::Q
                }
                S::ApsrG | S::IapsrG | S::EapsrG | S::XpsrG => F::GE,
                S::ApsrNzcvqg | S::IapsrNzcvqg | S::EapsrNzcvqg | S::XpsrNzcvqg => {
                    F::NZCV | F::Q | F::GE
                }
                _ => 0,
            };
            if i.mnemonic == M::Mrs {
                flags.read = bits;
            } else {
                flags.written = bits;
            }
        }
    }
    flags
}
