//! Semantic A32/T16/T32 encoding. The original word is never used as input.
use super::{Endianness, Instruction, Isa};
use crate::EncodeError;

/// Encoded instruction storage, including architectural width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncodedInstruction {
    bytes: [u8; 4],
    length: usize,
}
impl EncodedInstruction {
    pub fn as_slice(&self) -> &[u8] {
        &self.bytes[..self.length]
    }
    pub const fn len(&self) -> usize {
        self.length
    }
    pub const fn is_empty(&self) -> bool {
        self.length == 0
    }
}
pub fn encode(i: &Instruction) -> Result<u32, EncodeError> {
    let word = encode_inner(i)?;
    if i.profile() == super::Profile::RealTime
        && (matches!(i.mnemonic(), super::Mnemonic::Smc | super::Mnemonic::Dcps3)
            || i.operands().iter().any(|o| {
                matches!(
                    o,
                    super::Operand::SystemRegister(super::SystemRegister::Banked {
                        encoding: 28 | 29,
                        ..
                    })
                )
            }))
    {
        return Err(EncodeError::InvalidOperand);
    }
    if i.profile() == super::Profile::Microcontroller
        && (!super::profile_guard::allows(
            word,
            i.len(),
            i.in_it_block(),
            i.last_in_it(),
            i.vector_predicate() != super::VectorPredicate::None,
        ) || super::mve::required_features(i).is_none()
            && super::vector::is_advanced_simd(i)
            && !super::shared_fp::requires_mve_or_vfp(i))
    {
        return Err(EncodeError::InvalidOperand);
    }
    if i.immediate_carry() != super::ImmediateCarry::Unspecified {
        let mut check = *i;
        check.word = word;
        check.immediate_carry = super::ImmediateCarry::Unspecified;
        check.decode_immediate_carry();
        if check.immediate_carry() != i.immediate_carry() {
            return Err(EncodeError::InvalidOperand);
        }
    }
    Ok(word)
}
fn encode_inner(i: &Instruction) -> Result<u32, EncodeError> {
    if i.is_invalid() {
        return Err(EncodeError::Invalid);
    }
    if i.profile() == super::Profile::Microcontroller && i.isa() == Isa::Arm {
        return Err(EncodeError::InvalidOperand);
    }
    match super::cde::encode(i) {
        Err(EncodeError::Unsupported) => {}
        result => return result,
    }
    match super::m_profile_branch::encode(i) {
        Err(EncodeError::Unsupported) => {}
        result => return result,
    }
    match super::m_profile::encode(i) {
        Err(EncodeError::Unsupported) => {}
        result => return result,
    }
    match super::m_profile_fp::encode(i) {
        Err(EncodeError::Unsupported) => {}
        result => return result,
    }
    match super::shared_fp::encode(i) {
        Err(EncodeError::Unsupported) => {}
        result => return result,
    }
    if let Some(word) = super::mve::encode(i) {
        return Ok(word);
    }
    if let Some(word) = super::vector::encode(i) {
        if i.len() != 4
            || (i.isa() == Isa::Thumb && i.condition() != crate::Condition::Al && !i.in_it_block())
        {
            return Err(EncodeError::InvalidOperand);
        }
        return Ok(word);
    }
    match super::base_extra::encode(i) {
        Err(EncodeError::Unsupported) => {}
        result => return result,
    }
    match super::system::encode(i) {
        Err(EncodeError::Unsupported) => match super::dsp::encode(i) {
            Err(EncodeError::Unsupported) => super::integer_encode::encode(i),
            result => result,
        },
        result => result,
    }
}
pub fn encode_bytes(i: &Instruction, order: Endianness) -> Result<EncodedInstruction, EncodeError> {
    let word = encode(i)?;
    let mut bytes = [0; 4];
    if i.isa() == Isa::Arm {
        bytes = match order {
            Endianness::Little => word.to_le_bytes(),
            Endianness::Big => word.to_be_bytes(),
        };
    } else {
        let first = if i.len() == 4 {
            (word >> 16) as u16
        } else {
            word as u16
        };
        let first = match order {
            Endianness::Little => first.to_le_bytes(),
            Endianness::Big => first.to_be_bytes(),
        };
        bytes[..2].copy_from_slice(&first);
        if i.len() == 4 {
            let second = match order {
                Endianness::Little => (word as u16).to_le_bytes(),
                Endianness::Big => (word as u16).to_be_bytes(),
            };
            bytes[2..].copy_from_slice(&second);
        }
    }
    Ok(EncodedInstruction {
        bytes,
        length: i.len(),
    })
}
