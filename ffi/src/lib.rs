//! C ABI. Opaque handles keep Rust enum layouts out of the public interface.
//! Input bytes are copied when creating a decoder; instructions are independent
//! of their decoder. Null pointers are checked. Other pointer validity,
//! ownership, and synchronization requirements are the caller's responsibility.
#![deny(unsafe_op_in_unsafe_fn)]

use fARM64::arm32;
use fARM64::format::{FmtFormatter, Formatter as _};
use std::fmt::{self, Write};
use std::ptr;

pub const OK: i32 = 0;
pub const UNMATCHED: i32 = -2;
pub const END: i32 = -5;
pub const BAD_ARGUMENT: i32 = -10;
pub const BUFFER_TOO_SMALL: i32 = -11;
pub const UNSUPPORTED: i32 = -12;
pub const BAD_OPERAND: i32 = -13;

#[derive(Debug)]
enum Decoded {
    A64(fARM64::Instruction),
    A32(arm32::Instruction),
}

/// Opaque C instruction handle, owned by the caller.
#[derive(Debug)]
pub struct Farm64Instruction {
    decoded: Decoded,
}

/// Opaque C decoder handle, owned by the caller. Mutation requires exclusive access.
#[derive(Debug)]
pub struct Farm64Decoder {
    bytes: Vec<u8>,
    ip: u64,
    pos: usize,
    mode: u32,
    options: arm32::DecoderOptions,
    arm_state: Option<arm32::DecoderState>,
}

/// Stable ABI metadata. Numeric enum values are specified in the C header.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct Farm64Metadata {
    pub ip: u64,
    pub next_ip: u64,
    pub branch_target: u64,
    pub word: u32,
    pub mode: u32,
    pub length: u32,
    pub operand_count: u32,
    pub flow_control: u32,
    pub condition: u32,
    pub sets_flags: u32,
    pub has_branch_target: u32,
    pub invalid: u32,
}

/// Common typed operand projection, with NUL-terminated register/decorator names.
/// Advanced A64 operands outside this projection have kind 9 (`OTHER`).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct Farm64Operand {
    pub value: u64,
    pub displacement: i64,
    pub kind: u32,
    pub flags: u32,
    pub register_name: [u8; 16],
    pub index_name: [u8; 16],
    pub shift_name: [u8; 8],
    pub extend_name: [u8; 8],
    pub shift_register_name: [u8; 16],
    pub arrangement: [u8; 8],
    pub shift_amount: u32,
    pub lane: u32,
    pub predicate: u32,
    pub register_mask: u32,
}

/// Additive v2 projection. The original 112-byte operand ABI remains intact.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct Farm64OperandV2 {
    pub common: Farm64Operand,
    pub struct_size: u32,
    pub version: u32,
    pub register_id: u32,
    pub register_class: u32,
    pub register_bits: u32,
    pub index_id: u32,
    pub index_class: u32,
    pub shift_register_id: u32,
    pub shift_register_class: u32,
    pub system_register_id: u32,
    pub field_mask: u32,
    pub element_type: u32,
    pub element_bits: u32,
    pub lanes: u32,
    pub count: u32,
    pub stride: u32,
    pub alignment: u32,
    pub memory_mode: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct Farm64MetadataV2 {
    pub common: Farm64Metadata,
    pub struct_size: u32,
    pub version: u32,
    pub profile: u32,
    pub flags: u32,
    pub immediate_carry: u32,
    pub mnemonic_id: u32,
    pub it_mask: u32,
    pub mnemonic: [u8; 32],
    pub vector_suffix: [u8; 16],
    pub required_features: u64,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct Farm64Predication {
    pub struct_size: u32,
    pub version: u32,
    pub last_in_it: u32,
    pub vector_predicate: u32,
    pub vpt_mask: u32,
}

/// Inspect instruction predication without changing existing metadata layouts.
/// # Safety
/// Live shared handle and writable, aligned, nonaliasing output storage.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_predication(
    instruction: *const Farm64Instruction,
    out: *mut Farm64Predication,
) -> i32 {
    if out.is_null() {
        return BAD_ARGUMENT;
    }
    let Some(handle) = (unsafe { instruction.as_ref() }) else {
        return BAD_ARGUMENT;
    };
    let Decoded::A32(i) = &handle.decoded else {
        return UNSUPPORTED;
    };
    let value = Farm64Predication {
        struct_size: std::mem::size_of::<Farm64Predication>() as u32,
        version: 2,
        last_in_it: i.last_in_it() as u32,
        vector_predicate: i.vector_predicate() as u32,
        vpt_mask: i.vpt_mask() as u32,
    };
    unsafe { out.write(value) };
    OK
}

/// Replace AArch32 terminal-IT and vector predication metadata.
/// # Safety
/// Live exclusive handle and readable, aligned, nonaliasing input storage.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_set_predication(
    instruction: *mut Farm64Instruction,
    value: *const Farm64Predication,
) -> i32 {
    let Some(value) = (unsafe { value.as_ref() }) else {
        return BAD_ARGUMENT;
    };
    if value.struct_size != std::mem::size_of::<Farm64Predication>() as u32
        || value.version != 2
        || value.last_in_it > 1
        || value.vector_predicate > 2
        || value.vpt_mask > 15
    {
        return BAD_ARGUMENT;
    }
    let Some(handle) = (unsafe { instruction.as_mut() }) else {
        return BAD_ARGUMENT;
    };
    let Decoded::A32(i) = &mut handle.decoded else {
        return UNSUPPORTED;
    };
    let predicate = match value.vector_predicate {
        0 => arm32::VectorPredicate::None,
        1 => arm32::VectorPredicate::Then,
        _ => arm32::VectorPredicate::Else,
    };
    i.set_last_in_it(value.last_in_it != 0);
    i.set_vector_predicate(predicate);
    i.set_vpt_mask(value.vpt_mask as u8);
    OK
}

fn arm_register(id: u32) -> Option<arm32::Register> {
    u8::try_from(id).ok().and_then(arm32::Register::from_id)
}
fn system_id(s: arm32::SystemRegister) -> u32 {
    use arm32::SystemRegister as S;
    match s {
        S::Cpsr => 0,
        S::Spsr => 1,
        S::Apsr => 2,
        S::Iapsr => 3,
        S::Eapsr => 4,
        S::Xpsr => 5,
        S::Ipsr => 6,
        S::Epsr => 7,
        S::Iepsr => 8,
        S::Msp => 9,
        S::Psp => 10,
        S::Primask => 11,
        S::Basepri => 12,
        S::BasepriMax => 13,
        S::Faultmask => 14,
        S::Control => 15,
        S::Fpscr => 16,
        S::Fpsid => 17,
        S::Fpexc => 18,
        S::Mvfr0 => 19,
        S::Mvfr1 => 20,
        S::Mvfr2 => 21,
        S::ApsrNzcv => 22,
        S::Fpinst => 23,
        S::Fpinst2 => 24,
        S::Vpr => 25,
        S::P0 => 26,
        S::Msplim => 27,
        S::Psplim => 28,
        S::MspNs => 29,
        S::PspNs => 30,
        S::MsplimNs => 31,
        S::PsplimNs => 32,
        S::PrimaskNs => 33,
        S::BasepriNs => 34,
        S::FaultmaskNs => 35,
        S::ControlNs => 36,
        S::SpNs => 37,
        S::ApsrNzcvq => 38,
        S::ApsrG => 39,
        S::ApsrNzcvqg => 40,
        S::IapsrNzcvq => 41,
        S::IapsrG => 42,
        S::IapsrNzcvqg => 43,
        S::EapsrNzcvq => 44,
        S::EapsrG => 45,
        S::EapsrNzcvqg => 46,
        S::XpsrNzcvq => 47,
        S::XpsrG => 48,
        S::XpsrNzcvqg => 49,
        S::FpscrNzcvqc => 50,
        S::FpcxtS => 51,
        S::FpcxtNs => 52,
        S::FpdscrNs => 53,
        S::LoBranchInfo => 54,
        S::Ccr => 55,
        S::Fpccr => 56,
        S::FpccrNs => 57,
        S::Fpcar => 58,
        S::FpcarNs => 59,
        S::PacKey {
            unprivileged,
            non_secure,
            index,
        } => 0x20000 | ((unprivileged as u32) << 3) | ((non_secure as u32) << 2) | index as u32,
        S::Banked { spsr, encoding } => 0x10000 | ((spsr as u32) << 8) | encoding as u32,
    }
}
fn arm_register_fields(o: &mut Farm64OperandV2, r: arm32::Register) {
    o.register_id = r as u32;
    o.register_bits = r.width_bits() as u32;
    o.register_class = match r.class() {
        arm32::RegisterClass::General => 0,
        arm32::RegisterClass::ScalarFloat => 1,
        arm32::RegisterClass::Vector => 2,
        arm32::RegisterClass::State => 3,
        arm32::RegisterClass::Zero => 5,
    };
    name(&mut o.common.register_name, r.name());
}
fn vector_fields(o: &mut Farm64OperandV2, e: arm32::VectorElement, lanes: u8, lane: Option<u8>) {
    o.element_type = e as u32;
    o.element_bits = e.bits() as u32;
    o.lanes = lanes as u32;
    o.common.lane = lane.map_or(u32::MAX, u32::from);
    name(&mut o.common.arrangement, e.name());
}

/// Project every AArch32 operand variant; v1 storage is never reinterpreted.
/// # Safety
/// Live shared handle and writable, aligned, nonaliasing v2 output storage.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_operand_v2(
    instruction: *const Farm64Instruction,
    index: usize,
    out: *mut Farm64OperandV2,
) -> i32 {
    if out.is_null() {
        return BAD_ARGUMENT;
    }
    let Some(handle) = (unsafe { instruction.as_ref() }) else {
        return BAD_ARGUMENT;
    };
    let mut o = Farm64OperandV2 {
        struct_size: std::mem::size_of::<Farm64OperandV2>() as u32,
        version: 2,
        register_id: u32::MAX,
        index_id: u32::MAX,
        shift_register_id: u32::MAX,
        system_register_id: u32::MAX,
        ..Farm64OperandV2::default()
    };
    let status = unsafe { farm64_instruction_operand(instruction, index, &mut o.common) };
    if status != OK {
        return status;
    }
    if let Decoded::A32(i) = &handle.decoded {
        use arm32::Operand as O;
        match i.op(index) {
            O::None => {}
            O::Register(r) | O::WritebackRegister(r) => arm_register_fields(&mut o, r),
            O::ShiftedRegister(r, s) => {
                arm_register_fields(&mut o, r);
                if let arm32::Shift::Register(_, sr) = s {
                    o.shift_register_id = sr as u32;
                    o.shift_register_class = 0;
                }
            }
            O::Immediate(_) | O::Label(_) | O::Condition(_) | O::RegisterList(_) => {}
            O::Immediate64(v) => {
                o.common.kind = 2;
                o.common.value = v;
                o.common.flags |= 32;
                o.register_bits = 64;
            }
            O::UserRegisterList(mask) => {
                o.common.kind = 21;
                o.common.register_mask = mask as u32;
                o.common.flags |= 16;
            }
            O::Memory(m) => {
                arm_register_fields(&mut o, m.base);
                o.memory_mode = match m.mode {
                    arm32::IndexMode::Offset => 0,
                    arm32::IndexMode::PreIndex => 1,
                    arm32::IndexMode::PostIndex => 2,
                };
                if !m.add {
                    o.common.flags |= 4;
                }
                if let Some(r) = m.index {
                    o.index_id = r as u32;
                    o.index_class = 0;
                }
                if let Some(arm32::Shift::Register(_, r)) = m.shift {
                    o.shift_register_id = r as u32;
                    o.shift_register_class = 0;
                }
            }
            O::Coprocessor(v) => {
                o.common.kind = 10;
                o.common.value = v as u64;
            }
            O::CoprocessorRegister(v) => {
                o.common.kind = 11;
                o.common.value = v as u64;
            }
            O::CoprocessorOption(v) => {
                o.common.kind = 12;
                o.common.value = v as u64;
            }
            O::SystemRegister(s) => {
                o.common.kind = 13;
                o.system_register_id = system_id(s);
                name(&mut o.common.register_name, s.name());
            }
            O::StatusRegister { spsr, mask } => {
                o.common.kind = 14;
                o.system_register_id = if spsr { 1 } else { 0 };
                o.field_mask = mask as u32;
                if spsr {
                    o.common.flags |= 64;
                }
                name(
                    &mut o.common.register_name,
                    if spsr { "spsr" } else { "cpsr" },
                );
            }
            O::BarrierOption(v) => {
                o.common.kind = 15;
                o.common.value = v as u64;
            }
            O::InterruptMask(v) => {
                o.common.kind = 16;
                o.common.value = v as u64;
            }
            O::Endianness(v) => {
                o.common.kind = 17;
                o.common.value = v as u64;
            }
            O::VectorRegister {
                reg,
                element,
                lanes,
                lane,
            } => {
                o.common.kind = 18;
                arm_register_fields(&mut o, reg);
                vector_fields(&mut o, element, lanes, lane);
            }
            O::VectorList {
                first,
                count,
                element,
                lanes,
                lane,
                stride,
                all_lanes,
            } => {
                o.common.kind = 19;
                arm_register_fields(&mut o, first);
                vector_fields(&mut o, element, lanes, lane);
                o.count = count as u32;
                o.stride = stride as u32;
                if all_lanes {
                    o.common.flags |= 8;
                }
            }
            O::VectorMemory {
                base,
                index,
                writeback,
                alignment,
            } => {
                o.common.kind = 20;
                arm_register_fields(&mut o, base);
                o.alignment = alignment as u32;
                o.common.flags = if writeback { 1 } else { 0 };
                if let Some(r) = index {
                    o.index_id = r as u32;
                    o.index_class = 0;
                    name(&mut o.common.index_name, r.name());
                }
            }
            O::FloatImmediate(v) => {
                o.common.kind = 4;
                o.common.value = v as u64;
            }
            O::MveMemory(m) => {
                o.common.kind = 22;
                arm_register_fields(&mut o, m.base);
                o.common.displacement = m.displacement as i64;
                o.common.shift_amount = m.shift as u32;
                name(&mut o.common.shift_name, "uxtw");
                o.memory_mode = m.pre_index as u32;
                o.common.flags = if m.writeback {
                    if m.pre_index {
                        1
                    } else {
                        3
                    }
                } else {
                    0
                };
                if let Some(r) = m.index {
                    o.index_id = r as u32;
                    o.index_class = match r.class() {
                        arm32::RegisterClass::General => 0,
                        arm32::RegisterClass::ScalarFloat => 1,
                        arm32::RegisterClass::Vector => 2,
                        arm32::RegisterClass::State => 3,
                        arm32::RegisterClass::Zero => 5,
                    };
                    name(&mut o.common.index_name, r.name());
                }
            }
        }
    }
    unsafe {
        out.write(o);
    }
    OK
}

/// Additive metadata including AArch32 profile, mnemonic and vector suffix.
/// # Safety
/// Live shared handle and writable, aligned, nonaliasing v2 output storage.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_metadata_v2(
    instruction: *const Farm64Instruction,
    out: *mut Farm64MetadataV2,
) -> i32 {
    if out.is_null() {
        return BAD_ARGUMENT;
    }
    let Some(i) = (unsafe { instruction.as_ref() }) else {
        return BAD_ARGUMENT;
    };
    let mut m = Farm64MetadataV2 {
        struct_size: std::mem::size_of::<Farm64MetadataV2>() as u32,
        version: 2,
        ..Farm64MetadataV2::default()
    };
    let status = unsafe { farm64_instruction_metadata(instruction, &mut m.common) };
    if status != OK {
        return status;
    }
    match &i.decoded {
        Decoded::A32(i) => {
            m.mnemonic_id = i.mnemonic() as u32;
            m.it_mask = i.it_mask() as u32;
            m.immediate_carry = i.immediate_carry() as u32;
            m.required_features = i.required_features().bits();
            m.profile = i.profile() as u32;
            m.flags = (i.in_it_block() as u32) | ((i.is_modified() as u32) << 1);
            name(&mut m.mnemonic, i.mnemonic().name());
            name(&mut m.vector_suffix, i.vector_suffix());
        }
        Decoded::A64(i) => {
            m.mnemonic_id = u32::MAX;
            m.flags = (i.is_modified() as u32) << 1;
            name(&mut m.mnemonic, i.mnemonic().name());
        }
    }
    unsafe {
        out.write(m);
    }
    OK
}

/// Additive API capability version; binary ABI version remains one.
#[no_mangle]
pub extern "C" fn farm64_api_version() -> u32 {
    2
}

fn element_from_id(id: u32) -> Option<arm32::VectorElement> {
    use arm32::VectorElement as E;
    Some(match id {
        0 => E::None,
        1 => E::I8,
        2 => E::I16,
        3 => E::I32,
        4 => E::I64,
        5 => E::S8,
        6 => E::S16,
        7 => E::S32,
        8 => E::S64,
        9 => E::U8,
        10 => E::U16,
        11 => E::U32,
        12 => E::U64,
        13 => E::F16,
        14 => E::F32,
        15 => E::F64,
        16 => E::P8,
        17 => E::P16,
        18 => E::P64,
        19 => E::BF16,
        _ => return None,
    })
}
fn system_from_id(id: u32) -> Option<arm32::SystemRegister> {
    use arm32::SystemRegister as S;
    Some(match id {
        0 => S::Cpsr,
        1 => S::Spsr,
        2 => S::Apsr,
        3 => S::Iapsr,
        4 => S::Eapsr,
        5 => S::Xpsr,
        6 => S::Ipsr,
        7 => S::Epsr,
        8 => S::Iepsr,
        9 => S::Msp,
        10 => S::Psp,
        11 => S::Primask,
        12 => S::Basepri,
        13 => S::BasepriMax,
        14 => S::Faultmask,
        15 => S::Control,
        16 => S::Fpscr,
        17 => S::Fpsid,
        18 => S::Fpexc,
        19 => S::Mvfr0,
        20 => S::Mvfr1,
        21 => S::Mvfr2,
        22 => S::ApsrNzcv,
        23 => S::Fpinst,
        24 => S::Fpinst2,
        25 => S::Vpr,
        26 => S::P0,
        27 => S::Msplim,
        28 => S::Psplim,
        29 => S::MspNs,
        30 => S::PspNs,
        31 => S::MsplimNs,
        32 => S::PsplimNs,
        33 => S::PrimaskNs,
        34 => S::BasepriNs,
        35 => S::FaultmaskNs,
        36 => S::ControlNs,
        37 => S::SpNs,
        38 => S::ApsrNzcvq,
        39 => S::ApsrG,
        40 => S::ApsrNzcvqg,
        41 => S::IapsrNzcvq,
        42 => S::IapsrG,
        43 => S::IapsrNzcvqg,
        44 => S::EapsrNzcvq,
        45 => S::EapsrG,
        46 => S::EapsrNzcvqg,
        47 => S::XpsrNzcvq,
        48 => S::XpsrG,
        49 => S::XpsrNzcvqg,
        50 => S::FpscrNzcvqc,
        51 => S::FpcxtS,
        52 => S::FpcxtNs,
        53 => S::FpdscrNs,
        54 => S::LoBranchInfo,
        55 => S::Ccr,
        56 => S::Fpccr,
        57 => S::FpccrNs,
        58 => S::Fpcar,
        59 => S::FpcarNs,
        v if v & !0xf == 0x20000 => S::PacKey {
            unprivileged: v & 8 != 0,
            non_secure: v & 4 != 0,
            index: (v & 3) as u8,
        },
        v if v & !0x11f == 0x10000 => S::Banked {
            spsr: v & 0x100 != 0,
            encoding: (v & 31) as u8,
        },
        _ => return None,
    })
}
fn field_name(bytes: &[u8]) -> Option<&str> {
    let n = bytes.iter().position(|&c| c == 0)?;
    std::str::from_utf8(&bytes[..n]).ok()
}
fn arm_shift_v2(o: &Farm64OperandV2) -> Result<Option<arm32::Shift>, i32> {
    use arm32::ShiftKind as S;
    let text = field_name(&o.common.shift_name).ok_or(BAD_OPERAND)?;
    if text.is_empty() {
        return Ok(None);
    }
    let kind = match text {
        "lsl" => S::Lsl,
        "lsr" => S::Lsr,
        "asr" => S::Asr,
        "ror" => S::Ror,
        "rrx" => S::Rrx,
        _ => return Err(BAD_OPERAND),
    };
    if o.shift_register_id != u32::MAX {
        let r = arm_register(o.shift_register_id).ok_or(BAD_OPERAND)?;
        if o.shift_register_id > 15 {
            return Err(BAD_OPERAND);
        }
        Ok(Some(arm32::Shift::Register(kind, r)))
    } else {
        if o.common.shift_amount > 32 {
            return Err(BAD_OPERAND);
        }
        Ok(Some(arm32::Shift::Immediate(
            kind,
            o.common.shift_amount as u8,
        )))
    }
}
fn arm_operand_v2(o: &Farm64OperandV2) -> Result<arm32::Operand, i32> {
    use arm32::Operand as O;
    let v = o.common.value;
    let gp = |id| {
        if id > 15 {
            return Err(BAD_OPERAND);
        }
        arm_register(id).ok_or(BAD_OPERAND)
    };
    let lane = if o.common.lane == u32::MAX {
        None
    } else {
        if o.common.lane > 255 {
            return Err(BAD_OPERAND);
        }
        Some(o.common.lane as u8)
    };
    Ok(match o.common.kind {
        0 => O::None,
        1 => {
            let r = arm_register(o.register_id).ok_or(BAD_OPERAND)?;
            if let Some(s) = arm_shift_v2(o)? {
                O::ShiftedRegister(r, s)
            } else if o.common.flags & 1 != 0 {
                O::WritebackRegister(r)
            } else {
                O::Register(r)
            }
        }
        2 => {
            if o.common.flags & 32 != 0 {
                O::Immediate64(v)
            } else {
                if v > u32::MAX as u64 {
                    return Err(BAD_OPERAND);
                }
                O::Immediate(v as u32)
            }
        }
        4 => {
            if v > u32::MAX as u64 {
                return Err(BAD_OPERAND);
            }
            O::FloatImmediate(v as u32)
        }
        5 => {
            if v > u32::MAX as u64 {
                return Err(BAD_OPERAND);
            }
            O::Label(v as u32)
        }
        6 => {
            let displacement = i32::try_from(o.common.displacement).map_err(|_| BAD_OPERAND)?;
            let mode = match o.memory_mode {
                0 => arm32::IndexMode::Offset,
                1 => arm32::IndexMode::PreIndex,
                2 => arm32::IndexMode::PostIndex,
                _ => return Err(BAD_OPERAND),
            };
            O::Memory(arm32::MemoryOperand {
                base: gp(o.register_id)?,
                index: if o.index_id == u32::MAX {
                    None
                } else {
                    Some(gp(o.index_id)?)
                },
                displacement,
                add: o.common.flags & 4 == 0,
                shift: arm_shift_v2(o)?,
                mode,
            })
        }
        7 | 21 => {
            if o.common.register_mask > 65535 {
                return Err(BAD_OPERAND);
            }
            if o.common.kind == 21 {
                O::UserRegisterList(o.common.register_mask as u16)
            } else {
                O::RegisterList(o.common.register_mask as u16)
            }
        }
        8 => {
            if v > 15 {
                return Err(BAD_OPERAND);
            }
            O::Condition(fARM64::Condition::from_bits(v as u8))
        }
        10 | 11 => {
            if v > 15 {
                return Err(BAD_OPERAND);
            }
            if o.common.kind == 10 {
                O::Coprocessor(v as u8)
            } else {
                O::CoprocessorRegister(v as u8)
            }
        }
        12 => {
            if v > 255 {
                return Err(BAD_OPERAND);
            }
            O::CoprocessorOption(v as u8)
        }
        13 => O::SystemRegister(system_from_id(o.system_register_id).ok_or(BAD_OPERAND)?),
        14 => {
            if o.system_register_id > 1 || o.field_mask > 15 {
                return Err(BAD_OPERAND);
            }
            O::StatusRegister {
                spsr: o.system_register_id == 1,
                mask: o.field_mask as u8,
            }
        }
        15 => {
            if v > 16 {
                return Err(BAD_OPERAND);
            }
            O::BarrierOption(v as u8)
        }
        16 => {
            if v > 7 {
                return Err(BAD_OPERAND);
            }
            O::InterruptMask(v as u8)
        }
        17 => {
            if v > 1 {
                return Err(BAD_OPERAND);
            }
            O::Endianness(if v == 0 {
                arm32::Endianness::Little
            } else {
                arm32::Endianness::Big
            })
        }
        18 | 19 => {
            let r = arm_register(o.register_id).ok_or(BAD_OPERAND)?;
            let element = element_from_id(o.element_type).ok_or(BAD_OPERAND)?;
            if o.lanes > 255 || o.count > 255 || o.stride > 255 {
                return Err(BAD_OPERAND);
            }
            if o.common.kind == 18 {
                O::VectorRegister {
                    reg: r,
                    element,
                    lanes: o.lanes as u8,
                    lane,
                }
            } else {
                O::VectorList {
                    first: r,
                    count: o.count as u8,
                    element,
                    lanes: o.lanes as u8,
                    lane,
                    stride: o.stride as u8,
                    all_lanes: o.common.flags & 8 != 0,
                }
            }
        }
        20 => {
            if o.alignment > 65535 {
                return Err(BAD_OPERAND);
            }
            O::VectorMemory {
                base: gp(o.register_id)?,
                index: if o.index_id == u32::MAX {
                    None
                } else {
                    Some(gp(o.index_id)?)
                },
                writeback: o.common.flags & 1 != 0,
                alignment: o.alignment as u16,
            }
        }
        22 => {
            if o.memory_mode > 1 || o.common.shift_amount > 255 {
                return Err(BAD_OPERAND);
            }
            O::MveMemory(arm32::MveMemory {
                base: arm_register(o.register_id).ok_or(BAD_OPERAND)?,
                index: if o.index_id == u32::MAX {
                    None
                } else {
                    Some(arm_register(o.index_id).ok_or(BAD_OPERAND)?)
                },
                displacement: i32::try_from(o.common.displacement).map_err(|_| BAD_OPERAND)?,
                shift: o.common.shift_amount as u8,
                pre_index: o.memory_mode != 0,
                writeback: o.common.flags & 1 != 0,
            })
        }
        _ => return Err(BAD_OPERAND),
    })
}

/// Replace one AArch32 operand with a complete v2 semantic projection.
/// # Safety
/// Live exclusive handle and readable aligned nonaliasing v2 operand storage.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_set_operand_v2(
    instruction: *mut Farm64Instruction,
    index: usize,
    operand: *const Farm64OperandV2,
) -> i32 {
    let Some(o) = (unsafe { operand.as_ref() }) else {
        return BAD_ARGUMENT;
    };
    if o.version != 2 || o.struct_size != std::mem::size_of::<Farm64OperandV2>() as u32 {
        return BAD_ARGUMENT;
    }
    let Some(i) = (unsafe { instruction.as_mut() }) else {
        return BAD_ARGUMENT;
    };
    match &mut i.decoded {
        Decoded::A32(i) => match arm_operand_v2(o) {
            Ok(op) => {
                if i.set_op(index, op) {
                    OK
                } else {
                    BAD_OPERAND
                }
            }
            Err(status) => status,
        },
        Decoded::A64(_) => UNSUPPORTED,
    }
}

fn name<const N: usize>(out: &mut [u8; N], text: &str) {
    let len = text.len().min(N - 1);
    out[..len].copy_from_slice(&text.as_bytes()[..len]);
}

fn arm_shift(out: &mut Farm64Operand, shift: arm32::Shift) {
    match shift {
        arm32::Shift::Immediate(kind, amount) => {
            name(&mut out.shift_name, kind.name());
            out.shift_amount = amount as u32;
        }
        arm32::Shift::Register(kind, register) => {
            name(&mut out.shift_name, kind.name());
            name(&mut out.shift_register_name, register.name());
        }
    }
}

/// Inspect one operand. Flags: 1=writeback, 2=post-index, 4=subtract index.
/// Kinds: 0=none, 1=register, 2=unsigned immediate, 3=signed immediate,
/// 4=FP immediate (value holds f32 bits), 5=label, 6=memory, 7=register list,
/// 8=condition, 9=other. `lane == UINT32_MAX` means absent.
/// # Safety
/// `instruction` must be a live handle with shared access. `out` must be
/// writable/aligned operand storage not aliasing the instruction.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_operand(
    instruction: *const Farm64Instruction,
    index: usize,
    out: *mut Farm64Operand,
) -> i32 {
    if out.is_null() {
        return BAD_ARGUMENT;
    }
    let Some(i) = (unsafe { instruction.as_ref() }) else {
        return BAD_ARGUMENT;
    };
    let mut operand = Farm64Operand {
        lane: u32::MAX,
        ..Farm64Operand::default()
    };
    match &i.decoded {
        Decoded::A32(i) => {
            if index >= i.op_count() {
                return BAD_OPERAND;
            }
            use arm32::Operand as O;
            match i.op(index) {
                O::None => {}
                O::Register(r) => {
                    operand.kind = 1;
                    name(&mut operand.register_name, r.name());
                }
                O::WritebackRegister(r) => {
                    operand.kind = 1;
                    operand.flags = 1;
                    name(&mut operand.register_name, r.name());
                }
                O::ShiftedRegister(r, s) => {
                    operand.kind = 1;
                    name(&mut operand.register_name, r.name());
                    arm_shift(&mut operand, s);
                }
                O::Immediate(v) => {
                    operand.kind = 2;
                    operand.value = v as u64;
                }
                O::Label(v) => {
                    operand.kind = 5;
                    operand.value = v as u64;
                }
                O::Condition(c) => {
                    operand.kind = 8;
                    operand.value = c as u64;
                }
                O::RegisterList(mask) => {
                    operand.kind = 7;
                    operand.register_mask = mask as u32;
                }
                O::Memory(m) => {
                    operand.kind = 6;
                    operand.displacement = m.displacement as i64;
                    name(&mut operand.register_name, m.base.name());
                    if let Some(r) = m.index {
                        name(&mut operand.index_name, r.name());
                    }
                    if let Some(s) = m.shift {
                        arm_shift(&mut operand, s);
                    }
                    operand.flags = match m.mode {
                        arm32::IndexMode::Offset => 0,
                        arm32::IndexMode::PreIndex => 1,
                        arm32::IndexMode::PostIndex => 3,
                    };
                    if !m.add && m.index.is_some() {
                        operand.flags |= 4;
                    }
                }
                _ => {
                    operand.kind = 9;
                }
            }
        }
        Decoded::A64(i) => {
            if index >= i.op_count() {
                return BAD_OPERAND;
            }
            use fARM64::Operand as O;
            match i.op(index) {
                O::None => {}
                O::Reg {
                    reg,
                    arr,
                    lane,
                    shift,
                    extend,
                    pred,
                } => {
                    operand.kind = 1;
                    name(&mut operand.register_name, reg.name());
                    if let Some(a) = arr {
                        name(&mut operand.arrangement, a.suffix(true));
                    }
                    operand.lane = lane.map_or(u32::MAX, |n| n as u32);
                    if let Some((kind, amount)) = shift {
                        name(&mut operand.shift_name, kind.name());
                        operand.shift_amount = amount as u32;
                    }
                    if let Some(e) = extend {
                        name(&mut operand.extend_name, e.name());
                    }
                    operand.predicate = pred.map_or(0, |p| p as u32);
                }
                O::RegBang(r) => {
                    operand.kind = 1;
                    operand.flags = 1;
                    name(&mut operand.register_name, r.name());
                }
                O::ImmUnsigned(v) | O::ImmLogical(v) => {
                    operand.kind = 2;
                    operand.value = v;
                }
                O::ImmSigned(v) | O::ImmSignedDec(v) => {
                    operand.kind = 3;
                    operand.value = v as u64;
                }
                O::ImmShiftedMove { imm, lsl } => {
                    operand.kind = 2;
                    operand.value = imm as u64;
                    operand.shift_amount = lsl as u32;
                    name(&mut operand.shift_name, "lsl");
                }
                O::ImmShiftedMsl { imm, msl } => {
                    operand.kind = 2;
                    operand.value = imm as u64;
                    operand.shift_amount = msl as u32;
                    name(&mut operand.shift_name, "msl");
                }
                O::FpImm(v) => {
                    operand.kind = 4;
                    operand.value = v.to_bits() as u64;
                }
                O::ShiftAmount(v) => {
                    operand.kind = 2;
                    operand.value = v as u64;
                }
                O::Label(v) => {
                    operand.kind = 5;
                    operand.value = v;
                }
                O::Cond(v) => {
                    operand.kind = 8;
                    operand.value = v as u64;
                }
                O::MemImm { base, imm, mode } => {
                    operand.kind = 6;
                    operand.displacement = imm;
                    name(&mut operand.register_name, base.name());
                    operand.flags = match mode {
                        fARM64::MemIndexMode::Offset => 0,
                        fARM64::MemIndexMode::PreIndex | fARM64::MemIndexMode::PreNoOffset => 1,
                        fARM64::MemIndexMode::PostImm | fARM64::MemIndexMode::PostReg => 3,
                    };
                }
                O::MemExt {
                    base,
                    index,
                    extend,
                    shift,
                } => {
                    operand.kind = 6;
                    name(&mut operand.register_name, base.name());
                    name(&mut operand.index_name, index.name());
                    name(&mut operand.extend_name, extend.name());
                    name(&mut operand.shift_name, "lsl");
                    operand.shift_amount = shift as u32;
                }
                _ => {
                    operand.kind = 9;
                }
            }
        }
    }
    unsafe {
        out.write(operand);
    }
    OK
}

/// ABI version, incremented only when this header's binary contract changes.
#[no_mangle]
pub extern "C" fn farm64_abi_version() -> u32 {
    1
}

/// Create a decoder, copying `length` input bytes. Modes: 0=A64, 1=A32, 2=Thumb.
/// Byte order: 0=little, 1=big (A64 only accepts little).
///
/// # Safety
/// `out` must be writable, aligned storage for a pointer, and not overlap input.
/// `data` must be readable for `length` bytes (null is allowed only for zero
/// length). `length` must not exceed `isize::MAX`. Free the result exactly once.
#[no_mangle]
pub unsafe extern "C" fn farm64_decoder_create(
    data: *const u8,
    length: usize,
    ip: u64,
    mode: u32,
    byte_order: u32,
    out: *mut *mut Farm64Decoder,
) -> i32 {
    if out.is_null() {
        return BAD_ARGUMENT;
    }
    unsafe {
        out.write(ptr::null_mut());
    }
    if mode > 2
        || byte_order > 1
        || (mode == 0 && byte_order != 0)
        || (mode != 0 && ip > u32::MAX as u64)
        || length > isize::MAX as usize
        || (data.is_null() && length != 0)
    {
        return BAD_ARGUMENT;
    }
    let bytes = if length == 0 {
        Vec::new()
    } else {
        unsafe { std::slice::from_raw_parts(data, length) }.to_vec()
    };
    let decoder = Farm64Decoder {
        bytes,
        ip,
        pos: 0,
        mode,
        options: arm32::DecoderOptions {
            isa: if mode == 1 {
                arm32::Isa::Arm
            } else {
                arm32::Isa::Thumb
            },
            endianness: if byte_order == 0 {
                arm32::Endianness::Little
            } else {
                arm32::Endianness::Big
            },
            ..arm32::DecoderOptions::default()
        },
        arm_state: None,
    };
    unsafe {
        out.write(Box::into_raw(Box::new(decoder)));
    }
    OK
}

/// Free a decoder. Null is a no-op.
/// # Safety
/// A non-null handle must be live, returned by this library, and freed only once.
#[no_mangle]
pub unsafe extern "C" fn farm64_decoder_free(decoder: *mut Farm64Decoder) {
    if !decoder.is_null() {
        drop(unsafe { Box::from_raw(decoder) });
    }
}

/// Decode the next instruction. An unmatched encoding returns -2 and a live
/// invalid instruction handle; end/short input returns -5 and a null handle.
/// # Safety
/// `decoder` must be a live handle with exclusive access. `out` must be writable
/// pointer storage and must not alias the decoder. Free each returned handle.
#[no_mangle]
pub unsafe extern "C" fn farm64_decoder_next(
    decoder: *mut Farm64Decoder,
    out: *mut *mut Farm64Instruction,
) -> i32 {
    if out.is_null() {
        return BAD_ARGUMENT;
    }
    unsafe {
        out.write(ptr::null_mut());
    }
    let Some(d) = (unsafe { decoder.as_mut() }) else {
        return BAD_ARGUMENT;
    };
    let (decoded, status) = if d.mode == 0 {
        let mut decoder =
            fARM64::Decoder::new(&d.bytes[d.pos..], d.ip, fARM64::DecoderOptions::NONE);
        if !decoder.can_decode() {
            return END;
        }
        let i = decoder.decode();
        d.pos += decoder.position();
        d.ip = decoder.ip();
        (Decoded::A64(i), decoder.last_error().status())
    } else {
        let mut decoder = arm32::Decoder::new(&d.bytes, d.ip as u32, d.options);
        if let Some(state) = d.arm_state {
            decoder.restore_state(state);
        }
        if !decoder.can_decode() {
            return END;
        }
        let i = decoder.decode();
        d.pos = decoder.position();
        d.ip = decoder.ip() as u64;
        d.arm_state = Some(decoder.state());
        (Decoded::A32(i), decoder.last_error().status())
    };
    unsafe {
        out.write(Box::into_raw(Box::new(Farm64Instruction { decoded })));
    }
    status
}

/// Free an instruction. Null is a no-op.
/// # Safety
/// A non-null handle must be live, returned by this library, and freed only once.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_free(instruction: *mut Farm64Instruction) {
    if !instruction.is_null() {
        drop(unsafe { Box::from_raw(instruction) });
    }
}

/// Inspect an instruction without exposing Rust layouts.
/// # Safety
/// `instruction` must be a live handle with shared access, and `out` must be
/// writable/aligned metadata storage not aliasing the instruction.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_metadata(
    instruction: *const Farm64Instruction,
    out: *mut Farm64Metadata,
) -> i32 {
    if out.is_null() {
        return BAD_ARGUMENT;
    }
    let Some(i) = (unsafe { instruction.as_ref() }) else {
        return BAD_ARGUMENT;
    };
    let metadata = match &i.decoded {
        Decoded::A64(i) => {
            let branch = (0..i.op_count()).find_map(|n| {
                if let fARM64::Operand::Label(v) = i.op(n) {
                    Some(v)
                } else {
                    None
                }
            });
            Farm64Metadata {
                ip: i.ip(),
                next_ip: i.next_ip(),
                branch_target: branch.unwrap_or(0),
                word: i.word(),
                mode: 0,
                length: i.len() as u32,
                operand_count: i.op_count() as u32,
                flow_control: i.flow_control() as u32,
                condition: i.condition().map_or(14, |c| c as u32),
                sets_flags: i.set_flags().writes_flags() as u32,
                has_branch_target: branch.is_some() as u32,
                invalid: i.is_invalid() as u32,
            }
        }
        Decoded::A32(i) => {
            let branch = i.near_branch_target();
            Farm64Metadata {
                ip: i.ip() as u64,
                next_ip: i.next_ip() as u64,
                branch_target: branch.unwrap_or(0) as u64,
                word: i.word(),
                mode: if i.isa() == arm32::Isa::Arm { 1 } else { 2 },
                length: i.len() as u32,
                operand_count: i.op_count() as u32,
                flow_control: i.flow_control() as u32,
                condition: i.condition() as u32,
                sets_flags: i.sets_flags() as u32,
                has_branch_target: branch.is_some() as u32,
                invalid: i.is_invalid() as u32,
            }
        }
    };
    unsafe {
        out.write(metadata);
    }
    OK
}

/// A writer that counts the complete output even when the buffer is too small.
struct TextWriter<'a> {
    buffer: &'a mut [u8],
    length: usize,
}
impl Write for TextWriter<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let start = self.length;
        self.length += s.len();
        if let Some(dest) = self.buffer.get_mut(start..self.length) {
            dest.copy_from_slice(s.as_bytes());
        }
        Ok(())
    }
}

/// Format to a NUL-terminated buffer. `required` includes the NUL byte. A null
/// buffer with capacity zero queries the required size (returns -11). An
/// undersized buffer is cleared to an empty string and returns -11.
/// # Safety
/// `instruction` must be a live handle with shared access. `buffer` must be
/// writable for `capacity` bytes, `required` writable/aligned `size_t` storage.
/// Output ranges must not overlap one another or the instruction.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_format(
    instruction: *const Farm64Instruction,
    buffer: *mut u8,
    capacity: usize,
    required: *mut usize,
) -> i32 {
    if required.is_null() {
        return BAD_ARGUMENT;
    }
    unsafe {
        required.write(0);
    }
    if (buffer.is_null() && capacity != 0) || capacity > isize::MAX as usize {
        return BAD_ARGUMENT;
    }
    let Some(i) = (unsafe { instruction.as_ref() }) else {
        return BAD_ARGUMENT;
    };
    let bytes = if capacity == 0 {
        &mut []
    } else {
        unsafe { std::slice::from_raw_parts_mut(buffer, capacity) }
    };
    let mut writer = TextWriter {
        buffer: bytes,
        length: 0,
    };
    match &i.decoded {
        Decoded::A64(i) => FmtFormatter::new().format(i, &mut writer),
        Decoded::A32(i) => {
            let _ = arm32::Formatter::new().format(i, &mut writer);
        }
    }
    let needed = writer.length + 1;
    unsafe {
        required.write(needed);
    }
    if needed > capacity {
        if let Some(first) = writer.buffer.first_mut() {
            *first = 0;
        }
        BUFFER_TOO_SMALL
    } else {
        writer.buffer[writer.length] = 0;
        OK
    }
}

/// Semantic encoding in each mode's canonical instruction-word representation.
/// # Safety
/// `instruction` must be a live handle with shared access. `word` must be
/// writable/aligned `uint32_t` storage not aliasing the instruction.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_encode(
    instruction: *const Farm64Instruction,
    word: *mut u32,
) -> i32 {
    if word.is_null() {
        return BAD_ARGUMENT;
    }
    let Some(i) = (unsafe { instruction.as_ref() }) else {
        return BAD_ARGUMENT;
    };
    match match &i.decoded {
        Decoded::A64(i) => i.encode(),
        Decoded::A32(i) => i.encode(),
    } {
        Ok(encoded) => {
            unsafe {
                word.write(encoded);
            }
            OK
        }
        Err(fARM64::EncodeError::Unsupported) => UNSUPPORTED,
        Err(_) => BAD_OPERAND,
    }
}

/// Edit an A64 general-purpose register operand. `bits` is 32 or 64,
/// `number` is 0..31; `use_sp` selects SP rather than ZR for register 31.
/// # Safety
/// `instruction` must be a live handle with exclusive access.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_set_gp_register(
    instruction: *mut Farm64Instruction,
    operand: usize,
    number: u32,
    bits: u32,
    use_sp: u32,
) -> i32 {
    if number > 31 || use_sp > 1 {
        return BAD_ARGUMENT;
    }
    let width = match bits {
        32 => fARM64::RegWidth::W32,
        64 => fARM64::RegWidth::X64,
        _ => return BAD_ARGUMENT,
    };
    let Some(i) = (unsafe { instruction.as_mut() }) else {
        return BAD_ARGUMENT;
    };
    match &mut i.decoded {
        Decoded::A64(i) => {
            if i.set_op_register(
                operand,
                fARM64::gp_register(use_sp != 0, width, number as u8),
            ) {
                OK
            } else {
                BAD_OPERAND
            }
        }
        Decoded::A32(i) => {
            if bits != 32 || number > 15 || use_sp != 0 {
                return BAD_ARGUMENT;
            }
            let Some(register) = arm32::Register::from_u8(number as u8) else {
                return BAD_ARGUMENT;
            };
            if i.set_op_register(operand, register) {
                OK
            } else {
                BAD_OPERAND
            }
        }
    }
}

/// Edit an A64 immediate operand.
/// # Safety
/// `instruction` must be a live handle with exclusive access.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_set_immediate(
    instruction: *mut Farm64Instruction,
    operand: usize,
    value: u64,
) -> i32 {
    let Some(i) = (unsafe { instruction.as_mut() }) else {
        return BAD_ARGUMENT;
    };
    match &mut i.decoded {
        Decoded::A64(i) => {
            if i.set_op_immediate(operand, value) {
                OK
            } else {
                BAD_OPERAND
            }
        }
        Decoded::A32(i) => {
            if i.set_op_immediate(operand, value) {
                OK
            } else {
                BAD_OPERAND
            }
        }
    }
}

/// Create a decoder with an explicit AArch32 A/R/M profile (0/1/2).
/// # Safety
/// Same input/output contract as `farm64_decoder_create`.
#[no_mangle]
pub unsafe extern "C" fn farm64_decoder_create_v2(
    data: *const u8,
    length: usize,
    ip: u64,
    mode: u32,
    byte_order: u32,
    profile: u32,
    features: u64,
    out: *mut *mut Farm64Decoder,
) -> i32 {
    if out.is_null() {
        return BAD_ARGUMENT;
    }
    unsafe {
        out.write(ptr::null_mut());
    }
    if profile > 2
        || mode == 0 && profile != 0
        || mode != 0 && features & !arm32::FeatureSet::ALL.bits() != 0
    {
        return BAD_ARGUMENT;
    }
    let status = unsafe { farm64_decoder_create(data, length, ip, mode, byte_order, out) };
    if status == OK {
        let decoder = unsafe { &mut **out };
        decoder.options.profile = match profile {
            0 => arm32::Profile::Application,
            1 => arm32::Profile::RealTime,
            _ => arm32::Profile::Microcontroller,
        };
        decoder.options.features = arm32::FeatureSet::from_bits(features);
    }
    status
}

/// Encode byte storage, including Thumb halfword order and 16-bit lengths.
/// # Safety
/// Shared live handle, writable nonoverlapping buffer and length storage.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_encode_bytes(
    instruction: *const Farm64Instruction,
    byte_order: u32,
    buffer: *mut u8,
    capacity: usize,
    required: *mut usize,
) -> i32 {
    if required.is_null()
        || buffer.is_null() && capacity != 0
        || capacity > isize::MAX as usize
        || byte_order > 1
    {
        return BAD_ARGUMENT;
    }
    let Some(i) = (unsafe { instruction.as_ref() }) else {
        return BAD_ARGUMENT;
    };
    let mut bytes = [0u8; 4];
    let length;
    match &i.decoded {
        Decoded::A64(i) => {
            if byte_order != 0 {
                return BAD_ARGUMENT;
            }
            match i.encode() {
                Ok(w) => {
                    bytes = w.to_le_bytes();
                    length = 4;
                }
                Err(fARM64::EncodeError::Unsupported) => return UNSUPPORTED,
                Err(_) => return BAD_OPERAND,
            }
        }
        Decoded::A32(i) => {
            match i.encode_bytes(if byte_order == 0 {
                arm32::Endianness::Little
            } else {
                arm32::Endianness::Big
            }) {
                Ok(encoded) => {
                    length = encoded.len();
                    bytes[..length].copy_from_slice(encoded.as_slice());
                }
                Err(fARM64::EncodeError::Unsupported) => return UNSUPPORTED,
                Err(_) => return BAD_OPERAND,
            }
        }
    }
    unsafe {
        required.write(length);
    }
    if capacity < length {
        return BUFFER_TOO_SMALL;
    }
    unsafe {
        ptr::copy_nonoverlapping(bytes.as_ptr(), buffer, length);
    }
    OK
}

/// Edit an AArch32 GP/S/D/Q/state register operand using its stable ID.
/// # Safety
/// Live handle with exclusive access.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_set_register(
    instruction: *mut Farm64Instruction,
    operand: usize,
    register_id: u32,
) -> i32 {
    let Some(r) = arm_register(register_id) else {
        return BAD_ARGUMENT;
    };
    let Some(i) = (unsafe { instruction.as_mut() }) else {
        return BAD_ARGUMENT;
    };
    match &mut i.decoded {
        Decoded::A32(i) => {
            if i.set_op_register(operand, r) {
                OK
            } else {
                BAD_OPERAND
            }
        }
        Decoded::A64(_) => UNSUPPORTED,
    }
}

/// Edit a branch destination. AArch32 destinations must fit uint32_t.
/// # Safety
/// Live handle with exclusive access.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_set_branch_target(
    instruction: *mut Farm64Instruction,
    target: u64,
) -> i32 {
    let Some(i) = (unsafe { instruction.as_mut() }) else {
        return BAD_ARGUMENT;
    };
    let changed = match &mut i.decoded {
        Decoded::A64(i) => i.set_near_branch_target(target),
        Decoded::A32(i) => {
            if target > u32::MAX as u64 {
                return BAD_ARGUMENT;
            }
            i.set_near_branch_target(target as u32)
        }
    };
    if changed {
        OK
    } else {
        BAD_OPERAND
    }
}

/// Edit the architectural condition field.
/// # Safety
/// Live handle with exclusive access.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_set_condition(
    instruction: *mut Farm64Instruction,
    condition: u32,
) -> i32 {
    if condition > 15 {
        return BAD_ARGUMENT;
    }
    let Some(i) = (unsafe { instruction.as_mut() }) else {
        return BAD_ARGUMENT;
    };
    let condition = fARM64::Condition::from_bits(condition as u8);
    let changed = match &mut i.decoded {
        Decoded::A64(i) => i.set_condition(condition),
        Decoded::A32(i) => i.set_condition(condition),
    };
    if changed {
        OK
    } else {
        BAD_OPERAND
    }
}

/// Edit a memory displacement (range checked by the core in each mode).
/// # Safety
/// Live handle with exclusive access.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_set_memory_displacement(
    instruction: *mut Farm64Instruction,
    displacement: i64,
) -> i32 {
    let Some(i) = (unsafe { instruction.as_mut() }) else {
        return BAD_ARGUMENT;
    };
    let changed = match &mut i.decoded {
        Decoded::A64(i) => i.set_memory_displacement64(displacement),
        Decoded::A32(i) => i.set_memory_displacement64(displacement),
    };
    if changed {
        OK
    } else {
        BAD_OPERAND
    }
}

/// Edit an AArch32 memory base using a GP or MVE vector register ID.
/// # Safety
/// Live handle with exclusive access.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_set_memory_base(
    instruction: *mut Farm64Instruction,
    register_id: u32,
) -> i32 {
    let Some(r) = arm_register(register_id) else {
        return BAD_ARGUMENT;
    };
    if !matches!(
        r.class(),
        arm32::RegisterClass::General | arm32::RegisterClass::Vector
    ) {
        return BAD_ARGUMENT;
    }
    let Some(i) = (unsafe { instruction.as_mut() }) else {
        return BAD_ARGUMENT;
    };
    match &mut i.decoded {
        Decoded::A32(i) => {
            if i.set_memory_base(r) {
                OK
            } else {
                BAD_OPERAND
            }
        }
        Decoded::A64(_) => UNSUPPORTED,
    }
}

/// Edit an existing AArch32 memory index using a GP or MVE vector register ID.
/// # Safety
/// Live handle with exclusive access.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_set_memory_index(
    instruction: *mut Farm64Instruction,
    register_id: u32,
) -> i32 {
    let Some(r) = arm_register(register_id) else {
        return BAD_ARGUMENT;
    };
    if !matches!(
        r.class(),
        arm32::RegisterClass::General | arm32::RegisterClass::Vector
    ) {
        return BAD_ARGUMENT;
    }
    let Some(i) = (unsafe { instruction.as_mut() }) else {
        return BAD_ARGUMENT;
    };
    match &mut i.decoded {
        Decoded::A32(i) => {
            if i.set_memory_index(r) {
                OK
            } else {
                BAD_OPERAND
            }
        }
        Decoded::A64(_) => UNSUPPORTED,
    }
}

/// Set or relocate an instruction address; relocation also moves branch targets.
/// # Safety
/// Live handle with exclusive access.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_set_ip(
    instruction: *mut Farm64Instruction,
    ip: u64,
    relocate: u32,
) -> i32 {
    if relocate > 1 {
        return BAD_ARGUMENT;
    }
    let Some(i) = (unsafe { instruction.as_mut() }) else {
        return BAD_ARGUMENT;
    };
    match &mut i.decoded {
        Decoded::A64(i) => {
            if relocate == 0 {
                i.set_ip(ip)
            } else {
                i.relocate(ip)
            }
        }
        Decoded::A32(i) => {
            if ip > u32::MAX as u64 {
                return BAD_ARGUMENT;
            }
            if relocate == 0 {
                i.set_ip(ip as u32)
            } else {
                i.relocate(ip as u32)
            }
        }
    }
    OK
}

/// Select the shifter carry behavior of an AArch32 logical immediate.
/// # Safety
/// Live handle with exclusive access.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_set_immediate_carry(
    instruction: *mut Farm64Instruction,
    carry: u32,
) -> i32 {
    let carry = match carry {
        0 => arm32::ImmediateCarry::Unspecified,
        1 => arm32::ImmediateCarry::Preserve,
        2 => arm32::ImmediateCarry::Clear,
        3 => arm32::ImmediateCarry::Set,
        _ => return BAD_ARGUMENT,
    };
    let Some(i) = (unsafe { instruction.as_mut() }) else {
        return BAD_ARGUMENT;
    };
    match &mut i.decoded {
        Decoded::A32(i) => {
            i.set_immediate_carry(carry);
            OK
        }
        Decoded::A64(_) => UNSUPPORTED,
    }
}

/// Edit the AArch32 S bit.
/// # Safety
/// Live handle with exclusive access.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_set_flags(
    instruction: *mut Farm64Instruction,
    flags: u32,
) -> i32 {
    if flags > 1 {
        return BAD_ARGUMENT;
    }
    let Some(i) = (unsafe { instruction.as_mut() }) else {
        return BAD_ARGUMENT;
    };
    match &mut i.decoded {
        Decoded::A32(i) => {
            i.set_flags(flags != 0);
            OK
        }
        Decoded::A64(_) => UNSUPPORTED,
    }
}

/// Select AArch32 encoded length (A32=4, Thumb=2 or 4).
/// # Safety
/// Live handle with exclusive access.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_set_length(
    instruction: *mut Farm64Instruction,
    length: u32,
) -> i32 {
    let Some(i) = (unsafe { instruction.as_mut() }) else {
        return BAD_ARGUMENT;
    };
    match &mut i.decoded {
        Decoded::A32(i) => {
            if i.set_len(length as usize) {
                OK
            } else {
                BAD_ARGUMENT
            }
        }
        Decoded::A64(_) => UNSUPPORTED,
    }
}

/// Select a known architectural vector suffix, including its leading dot.
/// # Safety
/// Live exclusive handle and readable suffix bytes for length; no NUL required.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_set_vector_suffix(
    instruction: *mut Farm64Instruction,
    data: *const u8,
    length: usize,
) -> i32 {
    if data.is_null() && length != 0 || length > 15 {
        return BAD_ARGUMENT;
    }
    let bytes = if length == 0 {
        &[][..]
    } else {
        unsafe { std::slice::from_raw_parts(data, length) }
    };
    let Ok(text) = std::str::from_utf8(bytes) else {
        return BAD_ARGUMENT;
    };
    const SUFFIXES: &[&str] = &[
        "",
        ".8",
        ".16",
        ".32",
        ".64",
        ".i8",
        ".i16",
        ".i32",
        ".i64",
        ".s8",
        ".s16",
        ".s32",
        ".s64",
        ".u8",
        ".u16",
        ".u32",
        ".u64",
        ".f16",
        ".f32",
        ".f64",
        ".p8",
        ".p64",
        ".bf16",
        ".bf16.f32",
        ".f16.f32",
        ".f16.f64",
        ".f16.s16",
        ".f16.s32",
        ".f16.u16",
        ".f16.u32",
        ".f32.f16",
        ".f32.f64",
        ".f32.s16",
        ".f32.s32",
        ".f32.u16",
        ".f32.u32",
        ".f64.f16",
        ".f64.f32",
        ".f64.s16",
        ".f64.s32",
        ".f64.u16",
        ".f64.u32",
        ".s16.f16",
        ".s16.f32",
        ".s16.f64",
        ".s32.f16",
        ".s32.f32",
        ".s32.f64",
        ".u16.f16",
        ".u16.f32",
        ".u16.f64",
        ".u32.f16",
        ".u32.f32",
        ".u32.f64",
    ];
    let Some(suffix) = SUFFIXES.iter().copied().find(|s| *s == text) else {
        return BAD_ARGUMENT;
    };
    let Some(i) = (unsafe { instruction.as_mut() }) else {
        return BAD_ARGUMENT;
    };
    match &mut i.decoded {
        Decoded::A32(i) => {
            i.set_vector_suffix(suffix);
            OK
        }
        Decoded::A64(_) => UNSUPPORTED,
    }
}

/// Look up an AArch32 mnemonic token for this library's API version.
/// # Safety
/// Readable name bytes and writable aligned nonoverlapping token storage.
#[no_mangle]
pub unsafe extern "C" fn farm64_a32_mnemonic_id(
    data: *const u8,
    length: usize,
    out: *mut u32,
) -> i32 {
    if out.is_null() || data.is_null() && length != 0 || length > 32 {
        return BAD_ARGUMENT;
    }
    let bytes = if length == 0 {
        &[][..]
    } else {
        unsafe { std::slice::from_raw_parts(data, length) }
    };
    let Ok(text) = std::str::from_utf8(bytes) else {
        return BAD_ARGUMENT;
    };
    let Some(m) = arm32::Mnemonic::values().iter().find(|m| m.name() == text) else {
        return BAD_ARGUMENT;
    };
    unsafe {
        out.write(*m as u32);
    }
    OK
}

/// Construct an empty owned AArch32 instruction with explicit mnemonic and IP.
/// # Safety
/// Writable aligned pointer storage. Free the returned instruction once.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_create(
    mode: u32,
    mnemonic_id: u32,
    ip: u64,
    out: *mut *mut Farm64Instruction,
) -> i32 {
    if out.is_null() {
        return BAD_ARGUMENT;
    }
    unsafe {
        out.write(ptr::null_mut());
    }
    if mode > 2 || ip > u32::MAX as u64 || mnemonic_id > u16::MAX as u32 {
        return BAD_ARGUMENT;
    }
    if mode == 0 {
        return UNSUPPORTED;
    }
    let Some(m) = arm32::Mnemonic::from_u16(mnemonic_id as u16) else {
        return BAD_ARGUMENT;
    };
    let i = arm32::Instruction::new(
        if mode == 1 {
            arm32::Isa::Arm
        } else {
            arm32::Isa::Thumb
        },
        m,
        ip as u32,
    );
    unsafe {
        out.write(Box::into_raw(Box::new(Farm64Instruction {
            decoded: Decoded::A32(i),
        })));
    }
    OK
}

/// Set the AArch32 mnemonic using a token returned by lookup or v2 metadata.
/// # Safety
/// Live handle with exclusive access.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_set_mnemonic(
    instruction: *mut Farm64Instruction,
    mnemonic_id: u32,
) -> i32 {
    if mnemonic_id > u16::MAX as u32 {
        return BAD_ARGUMENT;
    }
    let Some(m) = arm32::Mnemonic::from_u16(mnemonic_id as u16) else {
        return BAD_ARGUMENT;
    };
    let Some(i) = (unsafe { instruction.as_mut() }) else {
        return BAD_ARGUMENT;
    };
    match &mut i.decoded {
        Decoded::A32(i) => {
            i.set_mnemonic(m);
            OK
        }
        Decoded::A64(_) => UNSUPPORTED,
    }
}

/// Resize the AArch32 operand list, initializing added operands to NONE.
/// # Safety
/// Live handle with exclusive access.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_set_operand_count(
    instruction: *mut Farm64Instruction,
    count: usize,
) -> i32 {
    if count > arm32::MAX_OPERANDS {
        return BAD_ARGUMENT;
    }
    let Some(i) = (unsafe { instruction.as_mut() }) else {
        return BAD_ARGUMENT;
    };
    match &mut i.decoded {
        Decoded::A32(i) => {
            if i.set_op_count(count) {
                OK
            } else {
                BAD_ARGUMENT
            }
        }
        Decoded::A64(_) => UNSUPPORTED,
    }
}

/// Set the AArch32 architecture profile.
/// # Safety
/// Live handle with exclusive access.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_set_profile(
    instruction: *mut Farm64Instruction,
    profile: u32,
) -> i32 {
    let profile = match profile {
        0 => arm32::Profile::Application,
        1 => arm32::Profile::RealTime,
        2 => arm32::Profile::Microcontroller,
        _ => return BAD_ARGUMENT,
    };
    let Some(i) = (unsafe { instruction.as_mut() }) else {
        return BAD_ARGUMENT;
    };
    match &mut i.decoded {
        Decoded::A32(i) => {
            i.set_profile(profile);
            OK
        }
        Decoded::A64(_) => UNSUPPORTED,
    }
}

/// Set Thumb IT context and the IT-instruction mask (separate semantic fields).
/// # Safety
/// Live handle with exclusive access.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_set_it_state(
    instruction: *mut Farm64Instruction,
    in_it: u32,
    mask: u32,
) -> i32 {
    if in_it > 1 || mask > 15 {
        return BAD_ARGUMENT;
    }
    let Some(i) = (unsafe { instruction.as_mut() }) else {
        return BAD_ARGUMENT;
    };
    match &mut i.decoded {
        Decoded::A32(i) => {
            if i.isa() == arm32::Isa::Arm && (in_it != 0 || mask != 0) {
                return BAD_ARGUMENT;
            }
            i.set_in_it_block(in_it != 0);
            if i.set_it_mask(mask as u8) {
                OK
            } else {
                BAD_ARGUMENT
            }
        }
        Decoded::A64(_) => UNSUPPORTED,
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct Farm64Analysis {
    pub struct_size: u32,
    pub version: u32,
    pub register_count: u32,
    pub system_register_count: u32,
    pub memory_count: u32,
    pub operand_count: u32,
    pub flags_read: u32,
    pub flags_written: u32,
    pub flow_control: u32,
    pub operand_access: [u32; 8],
}
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct Farm64RegisterUse {
    pub id: u32,
    pub class: u32,
    pub bits: u32,
    pub access: u32,
    pub name: [u8; 16],
}
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct Farm64MemoryUse {
    pub address: Farm64OperandV2,
    pub size_bytes: u32,
    pub access: u32,
}

/// Analyze AArch32 operand, register, system-register, memory and CPSR effects.
/// # Safety
/// Live shared handle and writable aligned nonaliasing analysis output.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_analyze(
    instruction: *const Farm64Instruction,
    out: *mut Farm64Analysis,
) -> i32 {
    if out.is_null() {
        return BAD_ARGUMENT;
    }
    let Some(i) = (unsafe { instruction.as_ref() }) else {
        return BAD_ARGUMENT;
    };
    let Decoded::A32(i) = &i.decoded else {
        return UNSUPPORTED;
    };
    let info = i.info();
    let mut o = Farm64Analysis {
        struct_size: std::mem::size_of::<Farm64Analysis>() as u32,
        version: 2,
        register_count: info.used_registers().len() as u32,
        system_register_count: info.used_system_registers().len() as u32,
        memory_count: info.used_memory().len() as u32,
        operand_count: i.op_count() as u32,
        flags_read: info.flag_access().read,
        flags_written: info.flag_access().written,
        flow_control: info.flow_control() as u32,
        ..Farm64Analysis::default()
    };
    for n in 0..i.op_count() {
        o.operand_access[n] = info.op_access(n) as u32;
    }
    unsafe {
        out.write(o);
    }
    OK
}

/// Read a GP/vector/state register effect by analysis index.
/// # Safety
/// Live shared handle and writable aligned nonaliasing effect output.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_used_register(
    instruction: *const Farm64Instruction,
    index: usize,
    out: *mut Farm64RegisterUse,
) -> i32 {
    if out.is_null() {
        return BAD_ARGUMENT;
    }
    let Some(i) = (unsafe { instruction.as_ref() }) else {
        return BAD_ARGUMENT;
    };
    let Decoded::A32(i) = &i.decoded else {
        return UNSUPPORTED;
    };
    let info = i.info();
    let Some(use_) = info.used_registers().get(index) else {
        return BAD_OPERAND;
    };
    let r = use_.register;
    let mut o = Farm64RegisterUse {
        id: r as u32,
        class: match r.class() {
            arm32::RegisterClass::General => 0,
            arm32::RegisterClass::ScalarFloat => 1,
            arm32::RegisterClass::Vector => 2,
            arm32::RegisterClass::State => 3,
            arm32::RegisterClass::Zero => 5,
        },
        bits: r.width_bits() as u32,
        access: use_.access as u32,
        ..Farm64RegisterUse::default()
    };
    name(&mut o.name, r.name());
    unsafe {
        out.write(o);
    }
    OK
}

/// Read a system-register effect by analysis index; class is four.
/// # Safety
/// Live shared handle and writable aligned nonaliasing effect output.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_used_system_register(
    instruction: *const Farm64Instruction,
    index: usize,
    out: *mut Farm64RegisterUse,
) -> i32 {
    if out.is_null() {
        return BAD_ARGUMENT;
    }
    let Some(i) = (unsafe { instruction.as_ref() }) else {
        return BAD_ARGUMENT;
    };
    let Decoded::A32(i) = &i.decoded else {
        return UNSUPPORTED;
    };
    let info = i.info();
    let Some(use_) = info.used_system_registers().get(index) else {
        return BAD_OPERAND;
    };
    let mut o = Farm64RegisterUse {
        id: system_id(use_.register),
        class: 4,
        bits: 32,
        access: use_.access as u32,
        ..Farm64RegisterUse::default()
    };
    name(&mut o.name, use_.register.name());
    unsafe {
        out.write(o);
    }
    OK
}

/// Read an explicit or implicit memory effect by analysis index.
/// # Safety
/// Live shared handle and writable aligned nonaliasing effect output.
#[no_mangle]
pub unsafe extern "C" fn farm64_instruction_used_memory(
    instruction: *const Farm64Instruction,
    index: usize,
    out: *mut Farm64MemoryUse,
) -> i32 {
    if out.is_null() {
        return BAD_ARGUMENT;
    }
    let Some(i) = (unsafe { instruction.as_ref() }) else {
        return BAD_ARGUMENT;
    };
    let Decoded::A32(i) = &i.decoded else {
        return UNSUPPORTED;
    };
    let info = i.info();
    let Some(m) = info.used_memory().get(index) else {
        return BAD_OPERAND;
    };
    let mut o = Farm64MemoryUse {
        size_bytes: m.size_bytes as u32,
        access: m.access as u32,
        ..Farm64MemoryUse::default()
    };
    let a = &mut o.address;
    a.version = 2;
    a.struct_size = std::mem::size_of::<Farm64OperandV2>() as u32;
    a.register_id = u32::MAX;
    a.index_id = u32::MAX;
    a.shift_register_id = u32::MAX;
    a.system_register_id = u32::MAX;
    a.common.lane = u32::MAX;
    a.common.kind = 6;
    arm_register_fields(a, m.base);
    if let Some(bank) = m.banked_base {
        a.system_register_id = system_id(bank);
        name(&mut a.common.register_name, bank.name());
    }
    a.common.displacement = m.displacement as i64;
    a.memory_mode = match m.mode {
        arm32::IndexMode::Offset => 0,
        arm32::IndexMode::PreIndex => 1,
        arm32::IndexMode::PostIndex => 2,
    };
    a.common.flags = match m.mode {
        arm32::IndexMode::Offset => 0,
        arm32::IndexMode::PreIndex => 1,
        arm32::IndexMode::PostIndex => 3,
    };
    if !m.add {
        a.common.flags |= 4;
    }
    if let Some(r) = m.index {
        a.index_id = r as u32;
        name(&mut a.common.index_name, r.name());
    }
    if let Some(s) = m.shift {
        arm_shift(&mut a.common, s);
        if let arm32::Shift::Register(_, r) = s {
            a.shift_register_id = r as u32;
        }
    }
    unsafe {
        out.write(o);
    }
    OK
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn additive_layouts_keep_the_original_abi() {
        assert_eq!(std::mem::size_of::<Farm64Metadata>(), 64);
        assert_eq!(std::mem::size_of::<Farm64Operand>(), 112);
        assert_eq!(std::mem::size_of::<Farm64MetadataV2>(), 152);
        assert_eq!(std::mem::size_of::<Farm64OperandV2>(), 184);
        assert_eq!(std::mem::size_of::<Farm64Analysis>(), 68);
        assert_eq!(std::mem::size_of::<Farm64MemoryUse>(), 192);
    }
    #[test]
    fn all_aarch32_operand_variants_survive_v2_projection_and_edit() {
        use arm32::{Operand as O, Register as R, Shift, ShiftKind as S, VectorElement as E};
        let operands = [
            O::None,
            O::Register(R::R3),
            O::WritebackRegister(R::R4),
            O::ShiftedRegister(R::R5, Shift::Immediate(S::Ror, 7)),
            O::ShiftedRegister(R::R6, Shift::Register(S::Asr, R::R7)),
            O::Immediate(123),
            O::Immediate64(0xff000000000000ff),
            O::Label(0x12345678),
            O::Memory(arm32::MemoryOperand {
                base: R::R1,
                index: Some(R::R2),
                displacement: 0,
                add: false,
                shift: Some(Shift::Immediate(S::Lsl, 2)),
                mode: arm32::IndexMode::PostIndex,
            }),
            O::RegisterList(0xffff),
            O::UserRegisterList(0x8003),
            O::Condition(fARM64::Condition::Ne),
            O::Coprocessor(15),
            O::CoprocessorRegister(7),
            O::CoprocessorOption(250),
            O::SystemRegister(arm32::SystemRegister::Banked {
                spsr: true,
                encoding: 30,
            }),
            O::StatusRegister {
                spsr: true,
                mask: 15,
            },
            O::BarrierOption(16),
            O::InterruptMask(7),
            O::Endianness(arm32::Endianness::Big),
            O::VectorRegister {
                reg: R::Q3,
                element: E::I8,
                lanes: 16,
                lane: Some(3),
            },
            O::VectorList {
                first: R::D16,
                count: 4,
                element: E::I16,
                lanes: 4,
                lane: None,
                stride: 2,
                all_lanes: true,
            },
            O::VectorMemory {
                base: R::R2,
                index: Some(R::R3),
                writeback: true,
                alignment: 128,
            },
            O::FloatImmediate(1.5f32.to_bits()),
            O::MveMemory(arm32::MveMemory {
                base: R::Q1,
                index: Some(R::R3),
                displacement: -16,
                shift: 2,
                pre_index: false,
                writeback: true,
            }),
        ];
        for operand in operands {
            let mut i = arm32::Instruction::new(arm32::Isa::Arm, arm32::Mnemonic::Mov, 0);
            assert!(i.push_op(operand));
            let mut handle = Farm64Instruction {
                decoded: Decoded::A32(i),
            };
            let mut projection = Farm64OperandV2::default();
            assert_eq!(
                unsafe { farm64_instruction_operand_v2(&handle, 0, &mut projection) },
                OK
            );
            assert_eq!(
                unsafe { farm64_instruction_set_operand_v2(&mut handle, 0, &projection) },
                OK
            );
            let Decoded::A32(i) = &handle.decoded else {
                unreachable!()
            };
            assert_eq!(i.op(0), operand);
        }
    }
    #[test]
    fn errors_preserve_outputs_and_instruction_semantics() {
        let mut i = arm32::Instruction::new(arm32::Isa::Arm, arm32::Mnemonic::Mov, 0);
        assert!(i.push_op(arm32::Operand::Register(arm32::Register::R0)));
        let mut handle = Farm64Instruction {
            decoded: Decoded::A32(i),
        };
        let mut word = 0x12345678;
        let mut required = 99;
        let mut bytes = [0xaau8; 4];
        assert_eq!(
            unsafe { farm64_instruction_encode(&handle, &mut word) },
            BAD_OPERAND
        );
        assert_eq!(word, 0x12345678);
        assert_eq!(
            unsafe {
                farm64_instruction_encode_bytes(
                    &handle,
                    0,
                    bytes.as_mut_ptr(),
                    bytes.len(),
                    &mut required,
                )
            },
            BAD_OPERAND
        );
        assert_eq!(bytes, [0xaa; 4]);
        assert_eq!(required, 99);
        let mut projection = Farm64OperandV2::default();
        assert_eq!(
            unsafe { farm64_instruction_operand_v2(&handle, 0, &mut projection) },
            OK
        );
        projection.register_id = 103;
        assert_eq!(
            unsafe { farm64_instruction_set_operand_v2(&mut handle, 0, &projection) },
            BAD_OPERAND
        );
        let Decoded::A32(i) = &handle.decoded else {
            unreachable!()
        };
        assert_eq!(i.op(0), arm32::Operand::Register(arm32::Register::R0));
        projection.common.value = 765;
        assert_eq!(
            unsafe { farm64_instruction_operand_v2(&handle, 1, &mut projection) },
            BAD_OPERAND
        );
        assert_eq!(projection.common.value, 765);
        assert_eq!(
            unsafe { farm64_instruction_metadata_v2(ptr::null(), ptr::null_mut()) },
            BAD_ARGUMENT
        );
        assert_eq!(
            unsafe { farm64_instruction_analyze(ptr::null(), ptr::null_mut()) },
            BAD_ARGUMENT
        );
    }
    #[test]
    fn mrs_and_coprocessor_operands_use_distinct_stable_ids() {
        for id in (0..60).chain([0x10005, 0x1011e, 0x20000, 0x2000f]) {
            let s = system_from_id(id).unwrap();
            assert_eq!(system_id(s), id);
        }
        assert!(system_from_id(0x30000).is_none());
        assert!(arm_register(103).is_none());
        for id in 0..103 {
            assert_eq!(arm_register(id).unwrap() as u32, id);
        }
    }
    #[test]
    fn m_profile_select_preserves_zero_register_and_condition_effects() {
        let options = arm32::DecoderOptions {
            isa: arm32::Isa::Thumb,
            profile: arm32::Profile::Microcontroller,
            ..arm32::DecoderOptions::default()
        };
        let mut decoder = arm32::Decoder::new(&[0x5f, 0xea, 0x02, 0x80], 0, options);
        let mut i = arm32::Instruction::default();
        decoder.decode_into(&mut i);
        let handle = Farm64Instruction {
            decoded: Decoded::A32(i),
        };
        let mut analysis = Farm64Analysis::default();
        assert_eq!(
            unsafe { farm64_instruction_analyze(&handle, &mut analysis) },
            OK
        );
        assert_eq!(analysis.register_count, 3); // Includes the condition's CPSR read.
        assert_ne!(analysis.flags_read, 0);
        assert_eq!(analysis.flags_written, 0);
        let mut zero = Farm64OperandV2::default();
        assert_eq!(
            unsafe { farm64_instruction_operand_v2(&handle, 1, &mut zero) },
            OK
        );
        assert_eq!(zero.register_id, 102);
        assert_eq!(zero.register_class, 5);
        for index in 0..analysis.register_count as usize {
            let mut used = Farm64RegisterUse::default();
            assert_eq!(
                unsafe { farm64_instruction_used_register(&handle, index, &mut used) },
                OK
            );
            assert_ne!(used.id, 102);
        }
    }
    #[test]
    fn predication_record_validates_before_editing() {
        assert_eq!(std::mem::size_of::<Farm64Predication>(), 20);
        let mut handle = Farm64Instruction {
            decoded: Decoded::A32(arm32::Instruction::new(
                arm32::Isa::Thumb,
                arm32::Mnemonic::Nop,
                0,
            )),
        };
        let mut value = Farm64Predication::default();
        assert_eq!(
            unsafe { farm64_instruction_predication(&handle, &mut value) },
            OK
        );
        assert_eq!(value.version, 2);
        value.vector_predicate = 2;
        value.vpt_mask = 4;
        value.last_in_it = 1;
        assert_eq!(
            unsafe { farm64_instruction_set_predication(&mut handle, &value) },
            OK
        );
        for invalid in [
            Farm64Predication {
                vpt_mask: 16,
                ..value
            },
            Farm64Predication {
                vector_predicate: 3,
                ..value
            },
            Farm64Predication {
                version: 1,
                ..value
            },
            Farm64Predication {
                struct_size: 0,
                ..value
            },
        ] {
            assert_eq!(
                unsafe { farm64_instruction_set_predication(&mut handle, &invalid) },
                BAD_ARGUMENT
            );
        }
        let mut result = Farm64Predication::default();
        assert_eq!(
            unsafe { farm64_instruction_predication(&handle, &mut result) },
            OK
        );
        assert_eq!(result.vector_predicate, 2);
        assert_eq!(result.vpt_mask, 4);
        assert_eq!(result.last_in_it, 1);
        result.version = 99;
        assert_eq!(
            unsafe { farm64_instruction_predication(ptr::null(), &mut result) },
            BAD_ARGUMENT
        );
        assert_eq!(result.version, 99);
    }
}
