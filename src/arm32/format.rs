use super::{IndexMode, Instruction, Mnemonic, Operand, Register, Shift, ShiftKind};
use crate::Condition;
use core::fmt::{self, Write};

/// Arm UAL formatter into any `core::fmt::Write` (including `BufSink`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Formatter;

impl Formatter {
    pub const fn new() -> Self {
        Self
    }
    pub fn format(&self, i: &Instruction, out: &mut impl Write) -> fmt::Result {
        if i.is_invalid() {
            return write!(
                out,
                ".inst{} 0x{:0width$x}",
                if i.len() == 2 { ".n" } else { "" },
                i.word(),
                width = i.len() * 2
            );
        }
        // Preferred assembly aliases are a view of the typed operation. Keep
        // the instruction and its semantic encoder independent of spelling.
        let mut preferred = *i;
        if i.op_count() == 2 {
            if let (Operand::Register(register), Operand::Memory(memory)) = (i.op(0), i.op(1)) {
                if memory.base == Register::Sp
                    && memory.index.is_none()
                    && register.class() == super::RegisterClass::General
                {
                    let push = i.mnemonic() == Mnemonic::Str
                        && memory.mode == IndexMode::PreIndex
                        && memory.displacement == -4;
                    let pop = i.mnemonic() == Mnemonic::Ldr
                        && memory.mode == IndexMode::PostIndex
                        && memory.displacement == 4;
                    if push || pop {
                        preferred.mnemonic = if push { Mnemonic::Push } else { Mnemonic::Pop };
                        preferred.operands[0] = Operand::RegisterList(1 << register.number());
                        preferred.set_op_count(1);
                    }
                }
            }
        }
        if i.mnemonic() == Mnemonic::Mov && i.op_count() == 2 {
            if let Operand::ShiftedRegister(register, shift) = i.op(1) {
                let kind = match shift {
                    Shift::Immediate(kind, _) | Shift::Register(kind, _) => kind,
                };
                preferred.mnemonic = match kind {
                    ShiftKind::Lsl => Mnemonic::Lsl,
                    ShiftKind::Lsr => Mnemonic::Lsr,
                    ShiftKind::Asr => Mnemonic::Asr,
                    ShiftKind::Ror => Mnemonic::Ror,
                    ShiftKind::Rrx => Mnemonic::Rrx,
                };
                preferred.operands[1] = Operand::Register(register);
                if kind != ShiftKind::Rrx {
                    preferred.push_op(match shift {
                        Shift::Immediate(_, amount) => Operand::Immediate(amount as u32),
                        Shift::Register(_, register) => Operand::Register(register),
                    });
                }
            }
        }
        if i.mnemonic() == Mnemonic::Vorr
            && i.op_count() == 3
            && i.op(1) == i.op(2)
            && super::vector::is_advanced_simd(i)
        {
            preferred.mnemonic = Mnemonic::Vmov;
            preferred.set_op_count(2);
        }
        let i = &preferred;
        out.write_str(i.mnemonic().name())?;
        if matches!(i.mnemonic(), Mnemonic::Vpt | Mnemonic::Vpst) {
            let mut mask = i.vpt_mask();
            let mut then = true;
            while mask & 7 != 0 {
                if mask & 8 != 0 {
                    then = !then;
                }
                mask = (mask << 1) & 15;
                out.write_char(if then { 't' } else { 'e' })?;
            }
        }
        if i.mnemonic() == Mnemonic::It {
            let cond = match i.op(0) {
                Operand::Condition(c) => c as u8,
                _ => return Err(fmt::Error),
            };
            let mut state = (cond << 4) | i.it_mask;
            while state & 7 != 0 {
                state = (state & 0xe0) | ((state << 1) & 0x1f);
                out.write_char(if state >> 4 == cond { 't' } else { 'e' })?;
            }
        } else {
            if i.sets_flags()
                && !matches!(
                    i.mnemonic(),
                    Mnemonic::Cmp | Mnemonic::Cmn | Mnemonic::Tst | Mnemonic::Teq
                )
            {
                out.write_char('s')?;
            }
            if i.condition() != Condition::Al {
                out.write_str(i.condition().name())?;
            }
            match i.vector_predicate() {
                super::VectorPredicate::Then => out.write_char('t')?,
                super::VectorPredicate::Else => out.write_char('e')?,
                super::VectorPredicate::None => {}
            }
            out.write_str(i.vector_suffix)?;
            // Width disambiguates Thumb-2 spellings when an equivalent T16
            // encoding exists. BL/BLX and MOVW/MOVT have no narrow equivalent.
            let narrow_mul_in_it = i.mnemonic() == Mnemonic::Mul
                && i.in_it_block()
                && matches!(
                    (i.op(0), i.op(1), i.op(2)),
                    (Operand::Register(rd), Operand::Register(rn), Operand::Register(rm))
                        if rd.number() < 8 && rn.number() < 8 && rd == rm
                );
            if i.isa() == super::Isa::Thumb
                && i.len() == 4
                && i.vector_suffix.is_empty()
                && !i.mnemonic().name().starts_with('v')
                && (narrow_mul_in_it
                    || matches!(
                        i.mnemonic(),
                        Mnemonic::And
                            | Mnemonic::Eor
                            | Mnemonic::Sub
                            | Mnemonic::Rsb
                            | Mnemonic::Add
                            | Mnemonic::Adc
                            | Mnemonic::Sbc
                            | Mnemonic::Tst
                            | Mnemonic::Teq
                            | Mnemonic::Cmp
                            | Mnemonic::Cmn
                            | Mnemonic::Orr
                            | Mnemonic::Mov
                            | Mnemonic::Bic
                            | Mnemonic::Mvn
                            | Mnemonic::Lsl
                            | Mnemonic::Lsr
                            | Mnemonic::Asr
                            | Mnemonic::Ror
                            | Mnemonic::B
                            | Mnemonic::Ldr
                            | Mnemonic::Str
                            | Mnemonic::Ldrb
                            | Mnemonic::Strb
                            | Mnemonic::Ldrh
                            | Mnemonic::Strh
                            | Mnemonic::Ldrsb
                            | Mnemonic::Ldrsh
                            | Mnemonic::Ldmia
                            | Mnemonic::Stmia
                            | Mnemonic::Ldmdb
                            | Mnemonic::Stmdb
                            | Mnemonic::Push
                            | Mnemonic::Pop
                            | Mnemonic::Adr
                            | Mnemonic::Rev
                            | Mnemonic::Rev16
                            | Mnemonic::Revsh
                            | Mnemonic::Sxth
                            | Mnemonic::Sxtb
                            | Mnemonic::Uxth
                            | Mnemonic::Uxtb
                            | Mnemonic::Nop
                            | Mnemonic::Yield
                            | Mnemonic::Wfe
                            | Mnemonic::Wfi
                            | Mnemonic::Sev
                            | Mnemonic::Sevl
                            | Mnemonic::Udf
                    ))
                && !matches!(
                    i.mnemonic(),
                    Mnemonic::Bl
                        | Mnemonic::Blx
                        | Mnemonic::Movw
                        | Mnemonic::Movt
                        | Mnemonic::Dmb
                        | Mnemonic::Dsb
                        | Mnemonic::Isb
                        | Mnemonic::Sdiv
                        | Mnemonic::Udiv
                        | Mnemonic::Mla
                        | Mnemonic::Mls
                        | Mnemonic::Rbit
                        | Mnemonic::Clz
                        | Mnemonic::Umull
                        | Mnemonic::Umlal
                        | Mnemonic::Smull
                        | Mnemonic::Smlal
                        | Mnemonic::Bfi
                        | Mnemonic::Bfc
                        | Mnemonic::Sbfx
                        | Mnemonic::Ubfx
                        | Mnemonic::Ldrd
                        | Mnemonic::Strd
                )
                && !(matches!(i.mnemonic(), Mnemonic::Adc | Mnemonic::Sbc)
                    && matches!(i.op(2), Operand::Immediate(_)))
            {
                out.write_str(".w")?;
            }
        }
        for (n, op) in i.operands().iter().enumerate() {
            out.write_str(if n == 0 { " " } else { ", " })?;
            match *op {
                Operand::MveMemory(m) => {
                    write!(out, "[{}", m.base.name())?;
                    if let Some(index) = m.index {
                        write!(out, ", {}", index.name())?;
                        if m.shift != 0 {
                            write!(out, ", uxtw #{}", m.shift)?;
                        }
                    }
                    if m.pre_index || !m.writeback {
                        if m.displacement != 0 {
                            write!(out, ", #{}", m.displacement)?;
                        }
                        out.write_char(']')?;
                        if m.writeback {
                            out.write_char('!')?;
                        }
                    } else {
                        write!(out, "], #{}", m.displacement)?;
                    }
                }
                Operand::None => {}
                Operand::Coprocessor(n) => write!(out, "p{n}")?,
                Operand::CoprocessorRegister(n) => write!(out, "c{n}")?,
                Operand::CoprocessorOption(n) => write!(out, "{{{n}}}")?,
                Operand::SystemRegister(r) => out.write_str(r.name())?,
                Operand::StatusRegister { spsr, mask } => {
                    out.write_str(if spsr { "spsr" } else { "cpsr" })?;
                    if mask != 0 {
                        out.write_char('_')?;
                        for (bit, ch) in [(8, 'f'), (4, 's'), (2, 'x'), (1, 'c')] {
                            if mask & bit != 0 {
                                out.write_char(ch)?;
                            }
                        }
                    }
                }
                Operand::BarrierOption(n) => match n {
                    16 => out.write_str("csync")?,
                    15 => out.write_str("sy")?,
                    14 => out.write_str("st")?,
                    13 => out.write_str("ld")?,
                    11 => out.write_str("ish")?,
                    10 => out.write_str("ishst")?,
                    9 => out.write_str("ishld")?,
                    7 => out.write_str("nsh")?,
                    6 => out.write_str("nshst")?,
                    5 => out.write_str("nshld")?,
                    3 => out.write_str("osh")?,
                    2 => out.write_str("oshst")?,
                    1 => out.write_str("oshld")?,
                    _ => write!(out, "#0x{n:x}")?,
                },
                Operand::InterruptMask(n) => {
                    for (bit, ch) in [(4, 'a'), (2, 'i'), (1, 'f')] {
                        if n & bit != 0 {
                            out.write_char(ch)?;
                        }
                    }
                }
                Operand::Endianness(order) => {
                    out.write_str(if order == super::Endianness::Little {
                        "le"
                    } else {
                        "be"
                    })?
                }
                Operand::VectorRegister { reg, lane, .. } => {
                    out.write_str(reg.name())?;
                    if let Some(n) = lane {
                        write!(out, "[{n}]")?;
                    }
                }
                Operand::VectorList {
                    first,
                    count,
                    lane,
                    stride,
                    all_lanes,
                    ..
                } => {
                    out.write_char('{')?;
                    for n in 0..count {
                        let number = first.number() as u16 + n as u16 * stride as u16;
                        let mixed = i.mnemonic() == Mnemonic::Vscclrm
                            && first.width_bits() == 32
                            && number >= 32;
                        if mixed && number & 1 != 0 {
                            continue;
                        }
                        if n != 0 {
                            out.write_str(", ")?;
                        }
                        let register = if mixed {
                            Register::d((number / 2) as u8)
                        } else if number > 31 {
                            None
                        } else if first.width_bits() == 32 {
                            Register::s(number as u8)
                        } else if first.width_bits() == 128 {
                            Register::q(number as u8)
                        } else {
                            Register::d(number as u8)
                        };
                        let register = register.ok_or(fmt::Error)?;
                        out.write_str(register.name())?;
                        if let Some(lane) = lane {
                            write!(out, "[{lane}]")?;
                        } else if all_lanes {
                            out.write_str("[]")?;
                        }
                    }
                    if i.mnemonic() == Mnemonic::Vscclrm {
                        if count != 0 {
                            out.write_str(", ")?;
                        }
                        out.write_str("vpr")?;
                    }
                    out.write_char('}')?;
                }
                Operand::VectorMemory {
                    base,
                    index,
                    writeback,
                    alignment,
                } => {
                    write!(out, "[{}", base.name())?;
                    if alignment != 0 {
                        write!(out, ":{alignment}")?;
                    }
                    out.write_char(']')?;
                    if writeback && index.is_none() {
                        out.write_char('!')?;
                    }
                    if let Some(index) = index {
                        write!(out, ", {}", index.name())?;
                    }
                }
                Operand::FloatImmediate(bits) => write!(out, "#{:?}", f32::from_bits(bits))?,
                Operand::Register(r) => out.write_str(r.name())?,
                Operand::WritebackRegister(r) => write!(out, "{}!", r.name())?,
                Operand::ShiftedRegister(r, s) => {
                    out.write_str(r.name())?;
                    write_shift(out, s)?;
                }
                Operand::Immediate(v) if i.mnemonic() == Mnemonic::Setend => {
                    out.write_str(if v == 0 { "le" } else { "be" })?
                }
                Operand::Immediate(v)
                    if matches!(i.mnemonic(), Mnemonic::Cpsie | Mnemonic::Cpsid) =>
                {
                    if v & 4 != 0 {
                        out.write_char('a')?;
                    }
                    if v & 2 != 0 {
                        out.write_char('i')?;
                    }
                    if v & 1 != 0 {
                        out.write_char('f')?;
                    }
                }
                Operand::Immediate(v) => write!(out, "#0x{v:x}")?,
                Operand::Immediate64(v) => write!(out, "#0x{v:x}")?,
                Operand::Label(v) => write!(out, "0x{v:x}")?,
                Operand::Condition(c) => out.write_str(c.name())?,
                Operand::RegisterList(mask) | Operand::UserRegisterList(mask) => {
                    out.write_char('{')?;
                    let mut first = true;
                    for n in 0..16 {
                        if mask & (1 << n) != 0 {
                            if !first {
                                out.write_str(", ")?;
                            }
                            first = false;
                            if i.mnemonic() == Mnemonic::Clrm && n == 15 {
                                out.write_str("apsr")?;
                                continue;
                            }
                            if let Some(r) = Register::from_u8(n) {
                                out.write_str(r.name())?;
                            }
                        }
                    }
                    out.write_char('}')?;
                    if matches!(op, Operand::UserRegisterList(_)) {
                        out.write_char('^')?;
                    }
                }
                Operand::Memory(m) => {
                    write!(out, "[{}", m.base.name())?;
                    if m.mode == IndexMode::PostIndex {
                        out.write_char(']')?;
                    }
                    if let Some(r) = m.index {
                        write!(out, ", {}{}", if m.add { "" } else { "-" }, r.name())?;
                        if let Some(s) = m.shift {
                            write_shift(out, s)?;
                        }
                    } else if m.displacement != 0 || m.mode == IndexMode::PostIndex {
                        write!(
                            out,
                            ", #{}0x{:x}",
                            if m.displacement < 0 { "-" } else { "" },
                            m.displacement.unsigned_abs()
                        )?;
                    }
                    if m.mode != IndexMode::PostIndex {
                        out.write_char(']')?;
                    }
                    if m.mode == IndexMode::PreIndex {
                        out.write_char('!')?;
                    }
                }
            }
        }
        Ok(())
    }
}

fn write_shift(out: &mut impl Write, s: Shift) -> fmt::Result {
    match s {
        Shift::Immediate(ShiftKind::Rrx, _) => out.write_str(", rrx"),
        Shift::Immediate(kind, n) => write!(out, ", {} #0x{n:x}", kind.name()),
        Shift::Register(kind, r) => write!(out, ", {} {}", kind.name(), r.name()),
    }
}
