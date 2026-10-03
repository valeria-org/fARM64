//! M-profile data transfers admitted by either MVE or scalar floating point.
//! Factual masks: DDI0553B.s, SHA-256
//! 8252cbe135e65d9dafe715e590223221e6e2c894250225786f6c3b5436440313.
//! Regenerate: python tools/generate_aarch32_shared_fp.py --check
use super::{
    Feature, FeatureSet, Instruction, Isa, Mnemonic as M, Operand as O, Profile, Register as R,
    RegisterClass, SystemRegister as S, VectorPredicate,
};
use crate::{Condition, EncodeError};

#[derive(Clone, Copy)]
enum Rule {
    Transfer,
    LaneToVector,
    LaneToCore,
    ScalarMove,
    System,
}
// BEGIN GENERATED SHARED FP TABLES
#[rustfmt::skip]
const ROWS: &[(u32,u32,Rule)] = &[
// C2.4.406.?.p1256.y365
(0xfff00fff,0xeef00a10,Rule::System),
// C2.4.407.?.p1259.y365
(0xfff00fff,0xeee00a10,Rule::System),
// C2.4.390.T1.p1229.y233
(0xffe00f7f,0xee000a10,Rule::Transfer),
// C2.4.397.T2.p1241.y221
(0xffbf0ed0,0xeeb00a40,Rule::ScalarMove),
// C2.4.393.T1.p1234.y257
(0xff900f1f,0xee000b10,Rule::LaneToVector),
// C2.4.391.T1.p1230.y233
(0xffe00fd0,0xec400b10,Rule::Transfer),
// C2.4.392.T1.p1232.y257
(0xffe00fd0,0xec400a10,Rule::Transfer),
// C2.4.402.T1.p1249.y245
(0xff100f1f,0xee100b10,Rule::LaneToCore),
// C2.4.363.T1.p1164.y221
(0xff300f00,0xed100b00,Rule::Transfer),
// C2.4.363.T2.p1164.y513
(0xff300f00,0xed100a00,Rule::Transfer),
// C2.4.363.?.p1165.y140
(0xff300f00,0xed100900,Rule::Transfer),
// C2.4.364.T1.p1167.y317
(0xfe101f80,0xec100f80,Rule::System),
// C2.4.483.T1.p1418.y220
(0xff300f00,0xed000b00,Rule::Transfer),
// C2.4.483.T2.p1418.y426
(0xff300f00,0xed000a00,Rule::Transfer),
// C2.4.483.T3.p1418.y622
(0xff300f00,0xed000900,Rule::Transfer),
// C2.4.484.T1.p1420.y329
(0xfe101f80,0xec000f80,Rule::System),
// C2.4.63.T1.p647.y251
(0xfe100f00,0xec100b00,Rule::Transfer),
// C2.4.64.T1.p649.y251
(0xfe100f00,0xec000b00,Rule::Transfer),
// C2.4.362.T1.p1160.y257
(0xfe100f00,0xec100b00,Rule::Transfer),
// C2.4.362.T2.p1161.y196
(0xfe100f00,0xec100a00,Rule::Transfer),
// C2.4.482.T1.p1414.y257
(0xfe100f00,0xec000b00,Rule::Transfer),
// C2.4.482.T2.p1415.y208
(0xfe100f00,0xec000a00,Rule::Transfer),
];
// END GENERATED SHARED FP TABLES

fn system(number: u32) -> Option<S> {
    Some(match number {
        1 => S::Fpscr,
        2 => S::FpscrNzcvqc,
        14 => S::FpcxtNs,
        15 => S::FpcxtS,
        _ => return None,
    })
}
pub(super) fn thumb32(i: &mut Instruction) -> bool {
    if i.profile != Profile::Microcontroller || i.word & 0xffe0_0fff != 0xeee0_0a10 {
        return false;
    }
    let code = (i.word >> 16) & 15;
    if matches!(code, 12 | 13) {
        return false;
    }
    let Some(sys) = system(code) else {
        // Other A/R-profile FP system registers are unpredictable in M-profile.
        return true;
    };
    let load = i.word & 0x0010_0000 != 0;
    let number = ((i.word >> 12) & 15) as u8;
    if i.vector_predicate != VectorPredicate::None
        || number == 13
        || number == 15 && (!load || sys != S::Fpscr)
    {
        return true;
    }
    let gp = if number == 15 {
        O::SystemRegister(S::ApsrNzcv)
    } else {
        O::Register(R::from_u8(number).unwrap())
    };
    i.build(
        if load { M::Vmrs } else { M::Vmsr },
        &if load {
            [gp, O::SystemRegister(sys)]
        } else {
            [O::SystemRegister(sys), gp]
        },
    );
    true
}
pub(super) fn encode(i: &Instruction) -> Result<u32, EncodeError> {
    if i.profile != Profile::Microcontroller || !matches!(i.mnemonic, M::Vmrs | M::Vmsr) {
        return Err(EncodeError::Unsupported);
    }
    let load = i.mnemonic == M::Vmrs;
    let (sys, gp) = if load {
        (i.op(1), i.op(0))
    } else {
        (i.op(0), i.op(1))
    };
    let number = match sys {
        O::SystemRegister(S::Fpscr) => 1,
        O::SystemRegister(S::FpscrNzcvqc) => 2,
        O::SystemRegister(S::FpcxtNs) => 14,
        O::SystemRegister(S::FpcxtS) => 15,
        O::SystemRegister(S::Vpr | S::P0) => return Err(EncodeError::Unsupported),
        _ => return Err(EncodeError::InvalidOperand),
    };
    if i.isa != Isa::Thumb
        || i.len != 4
        || i.set_flags
        || i.op_count() != 2
        || !i.vector_suffix.is_empty()
        || i.vpt_mask != 0
        || i.vector_predicate != VectorPredicate::None
        || i.condition != Condition::Al && !i.in_it
    {
        return Err(EncodeError::InvalidOperand);
    }
    let rt = match gp {
        O::Register(r) if r.class() == RegisterClass::General && !matches!(r, R::Sp | R::Pc) => {
            r.number() as u32
        }
        O::SystemRegister(S::ApsrNzcv) if load && number == 1 => 15,
        _ => return Err(EncodeError::InvalidOperand),
    };
    Ok(0xeee0_0a10 | u32::from(load) << 20 | number << 16 | rt << 12)
}
fn semantic_word(i: &Instruction) -> Option<u32> {
    encode(i)
        .ok()
        .or_else(|| super::mve::encode(i))
        .or_else(|| super::m_profile_fp::encode(i).ok())
        .or_else(|| super::vector::encode(i))
}
fn classification(i: &Instruction) -> Option<Rule> {
    if i.profile != Profile::Microcontroller
        || i.isa != Isa::Thumb
        || i.len != 4
        || i.is_invalid()
        || !matches!(
            i.mnemonic,
            M::Vldmia
                | M::Vldmdb
                | M::Vstmia
                | M::Vstmdb
                | M::Fldmiax
                | M::Fldmdbx
                | M::Fstmiax
                | M::Fstmdbx
                | M::Vldr
                | M::Vstr
                | M::Vpush
                | M::Vpop
                | M::Vmov
                | M::Vmrs
                | M::Vmsr
        )
    {
        return None;
    }
    let word = semantic_word(i)?;
    if !super::profile_guard::allows(
        word,
        4,
        i.in_it,
        i.last_in_it,
        i.vector_predicate != VectorPredicate::None,
    ) {
        return None;
    }
    let mut result = None;
    let mut specificity = 0;
    for &(mask, value, rule) in ROWS {
        if word & mask != value {
            continue;
        }
        let allowed = match rule {
            Rule::LaneToVector => word & 0x0040_0060 == 0,
            Rule::LaneToCore => word & 0x00c0_0060 == 0,
            Rule::System => {
                // P0/VPR accesses are MVE-only, unlike the floating-point state.
                let sys = if matches!(i.mnemonic, M::Vmrs) {
                    i.op(1)
                } else {
                    i.op(0)
                };
                matches!(
                    sys,
                    O::SystemRegister(S::Fpscr | S::FpscrNzcvqc | S::FpcxtS | S::FpcxtNs)
                )
            }
            Rule::Transfer | Rule::ScalarMove => true,
        };
        if allowed && (result.is_none() || mask.count_ones() > specificity) {
            specificity = mask.count_ones();
            result = Some(rule);
        }
    }
    result
}
pub(super) fn requires_mve_or_vfp(i: &Instruction) -> bool {
    classification(i).is_some()
}
/// Scalar VMOV.F64 accepts MVE, or scalar floating point with double precision.
pub(super) fn requires_vfp_double(i: &Instruction) -> bool {
    matches!(classification(i), Some(Rule::ScalarMove)) && i.vector_suffix == ".f64"
}
pub(super) fn additional_features(i: &Instruction) -> FeatureSet {
    if i.profile == Profile::Microcontroller
        && i.operands()
            .iter()
            .any(|o| matches!(o, O::SystemRegister(S::FpcxtS | S::FpcxtNs)))
    {
        FeatureSet::BASE.with(Feature::Security)
    } else {
        FeatureSet::BASE
    }
}
pub(super) fn implicit_systems(i: &Instruction) -> &'static [(S, crate::OpAccess)] {
    if i.profile != Profile::Microcontroller || !matches!(i.mnemonic, M::Vmrs | M::Vmsr) {
        return &[];
    }
    let mut alias = *i;
    let sys = if i.mnemonic == M::Vmrs {
        i.op(1)
    } else {
        i.op(0)
    };
    alias.build(
        if i.mnemonic == M::Vmrs {
            M::Vstr
        } else {
            M::Vldr
        },
        &[sys],
    );
    super::m_profile_fp::implicit_systems(&alias)
}
