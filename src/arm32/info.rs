//! Register, memory and architectural status analysis without allocation.
use super::{
    IndexMode, Instruction, Mnemonic as M, Operand as O, Register as R, Shift, SystemRegister as SR,
};
use crate::{Condition, FlowControl, OpAccess};

/// Architectural CPSR fields used by integer instructions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FlagAccess {
    pub read: u32,
    pub written: u32,
}
impl FlagAccess {
    pub const N: u32 = 1 << 31;
    pub const Z: u32 = 1 << 30;
    pub const C: u32 = 1 << 29;
    pub const V: u32 = 1 << 28;
    pub const Q: u32 = 1 << 27;
    pub const GE: u32 = 15 << 16;
    pub const NZCV: u32 = 15 << 28;
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UsedRegister {
    pub register: R,
    pub access: OpAccess,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UsedSystemRegister {
    pub register: SR,
    pub access: OpAccess,
}
/// One contiguous memory access; multiple transfers retain their total size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UsedMemory {
    pub base: R,
    /// Explicit processor-mode bank used in place of the current GP base.
    pub banked_base: Option<SR>,
    pub index: Option<R>,
    pub displacement: i32,
    pub shift: Option<Shift>,
    pub add: bool,
    pub mode: IndexMode,
    pub size_bytes: u16,
    pub access: OpAccess,
}
#[derive(Debug, Clone)]
pub struct InstructionInfo {
    regs: [UsedRegister; 128],
    reg_count: u8,
    systems: [UsedSystemRegister; 32],
    system_count: u8,
    memory: [UsedMemory; 16],
    memory_count: u8,
    operands: [OpAccess; 8],
    flags: FlagAccess,
    flow: FlowControl,
}
impl InstructionInfo {
    pub fn used_registers(&self) -> &[UsedRegister] {
        &self.regs[..self.reg_count as usize]
    }
    pub fn used_system_registers(&self) -> &[UsedSystemRegister] {
        &self.systems[..self.system_count as usize]
    }
    pub fn used_memory(&self) -> &[UsedMemory] {
        &self.memory[..self.memory_count as usize]
    }
    pub fn op_access(&self, index: usize) -> OpAccess {
        self.operands.get(index).copied().unwrap_or(OpAccess::None)
    }
    pub const fn flag_access(&self) -> FlagAccess {
        self.flags
    }
    pub const fn flags_read(&self) -> bool {
        self.flags.read != 0
    }
    pub const fn flags_written(&self) -> bool {
        self.flags.written != 0
    }
    pub const fn flow_control(&self) -> FlowControl {
        self.flow
    }
    fn reg(&mut self, r: R, a: OpAccess) {
        if r == R::Zr {
            return;
        }
        if let Some(old) = self.regs[..self.reg_count as usize]
            .iter_mut()
            .find(|v| v.register == r)
        {
            old.access = old.access.merge(a);
            return;
        }
        self.regs[self.reg_count as usize] = UsedRegister {
            register: r,
            access: a,
        };
        self.reg_count += 1;
    }
    fn sys(&mut self, r: SR, a: OpAccess) {
        if let Some(old) = self.systems[..self.system_count as usize]
            .iter_mut()
            .find(|v| v.register == r)
        {
            old.access = old.access.merge(a);
            return;
        }
        self.systems[self.system_count as usize] = UsedSystemRegister {
            register: r,
            access: a,
        };
        self.system_count += 1;
        match r {
            SR::Cpsr | SR::Apsr | SR::ApsrNzcv => self.reg(R::Cpsr, a),
            SR::Spsr => self.reg(R::Spsr, a),
            SR::Fpscr | SR::FpscrNzcvqc => self.reg(R::Fpscr, a),
            SR::Fpexc => self.reg(R::Fpexc, a),
            SR::Vpr => self.reg(R::Vpr, a),
            SR::P0 => self.reg(R::P0, a),
            _ => {}
        }
    }
    fn mem(&mut self, m: UsedMemory) {
        self.memory[self.memory_count as usize] = m;
        self.memory_count += 1;
    }
}
fn cond_flags(c: Condition) -> u32 {
    match c {
        Condition::Eq | Condition::Ne => FlagAccess::Z,
        Condition::Cs | Condition::Cc => FlagAccess::C,
        Condition::Mi | Condition::Pl => FlagAccess::N,
        Condition::Vs | Condition::Vc => FlagAccess::V,
        Condition::Hi | Condition::Ls => FlagAccess::C | FlagAccess::Z,
        Condition::Ge | Condition::Lt => FlagAccess::N | FlagAccess::V,
        Condition::Gt | Condition::Le => FlagAccess::N | FlagAccess::V | FlagAccess::Z,
        _ => 0,
    }
}
impl Instruction {
    pub fn flag_access(&self) -> FlagAccess {
        if self.is_invalid() {
            return FlagAccess::default();
        }
        let mut f = FlagAccess {
            read: cond_flags(self.condition()),
            written: 0,
        };
        if super::m_profile_branch::required_features(self) != super::FeatureSet::BASE {
            for op in self.operands() {
                if let O::Condition(c) = op {
                    f.read |= cond_flags(*c);
                }
            }
        }
        if matches!(self.mnemonic(), M::Adc | M::Sbc | M::Rsc | M::Rrx)
            || self.operands().iter().any(|o| {
                matches!(
                    o,
                    O::ShiftedRegister(_, Shift::Immediate(super::ShiftKind::Rrx, _))
                )
            })
        {
            f.read |= FlagAccess::C;
        }
        if self.sets_flags() {
            f.written = if matches!(
                self.mnemonic(),
                M::And
                    | M::Eor
                    | M::Orr
                    | M::Orn
                    | M::Bic
                    | M::Mov
                    | M::Mvn
                    | M::Tst
                    | M::Teq
                    | M::Lsl
                    | M::Lsr
                    | M::Asr
                    | M::Ror
                    | M::Rrx
            ) {
                FlagAccess::N | FlagAccess::Z | FlagAccess::C
            } else if matches!(
                self.mnemonic(),
                M::Mul | M::Mla | M::Umull | M::Smull | M::Umlal | M::Smlal
            ) {
                FlagAccess::N | FlagAccess::Z
            } else {
                FlagAccess::NZCV
            };
            if matches!(self.op(0), O::Register(R::Pc)) {
                f.written = u32::MAX;
            }
        }
        if matches!(
            self.mnemonic(),
            M::Qadd
                | M::Qsub
                | M::Qdadd
                | M::Qdsub
                | M::Ssat
                | M::Ssat16
                | M::Usat
                | M::Usat16
                | M::Smlabb
                | M::Smlabt
                | M::Smlatb
                | M::Smlatt
                | M::Smlawb
                | M::Smlawt
                | M::Smlad
                | M::Smladx
                | M::Smlsd
                | M::Smlsdx
                | M::Smuad
                | M::Smuadx
        ) {
            f.read |= FlagAccess::Q;
            f.written |= FlagAccess::Q;
        }
        if matches!(
            self.mnemonic(),
            M::Sadd16
                | M::Sasx
                | M::Ssax
                | M::Ssub16
                | M::Sadd8
                | M::Ssub8
                | M::Uadd16
                | M::Uasx
                | M::Usax
                | M::Usub16
                | M::Uadd8
                | M::Usub8
        ) {
            f.written |= FlagAccess::GE;
        }
        if self.mnemonic() == M::Sel {
            f.read |= FlagAccess::GE;
        }
        f.read |= match self.mnemonic() {
            M::Vseleq => FlagAccess::Z,
            M::Vselge => FlagAccess::N | FlagAccess::V,
            M::Vselgt => FlagAccess::N | FlagAccess::V | FlagAccess::Z,
            M::Vselvs => FlagAccess::V,
            _ => 0,
        };
        if self.immediate_carry() == super::ImmediateCarry::Preserve && self.sets_flags() {
            f.read |= FlagAccess::C;
        }
        // A zero or run-time-zero shift retains carry; the source dependency
        // exists even though the logical operation updates N and Z.
        if self.sets_flags()
            && matches!(
                self.mnemonic(),
                M::And
                    | M::Eor
                    | M::Orr
                    | M::Orn
                    | M::Bic
                    | M::Mov
                    | M::Mvn
                    | M::Tst
                    | M::Teq
                    | M::Lsl
                    | M::Lsr
                    | M::Asr
                    | M::Ror
            )
        {
            let src = self.op(self.op_count().saturating_sub(1));
            if matches!(
                src,
                O::Register(_)
                    | O::ShiftedRegister(_, Shift::Register(..))
                    | O::ShiftedRegister(_, Shift::Immediate(super::ShiftKind::Lsl, 0))
            ) {
                f.read |= FlagAccess::C;
            }
        }
        for o in self.operands() {
            if let O::StatusRegister { spsr: false, mask } = o {
                let bits = if *mask == 0 && self.mnemonic() == M::Mrs {
                    u32::MAX
                } else if mask & 8 != 0 {
                    FlagAccess::NZCV | FlagAccess::Q
                } else {
                    0
                } | if mask & 4 != 0 { FlagAccess::GE } else { 0 };
                if self.mnemonic() == M::Msr {
                    f.written |= bits;
                } else {
                    f.read |= bits;
                }
            }
        }
        if self.profile() != super::Profile::Microcontroller
            && self.mnemonic() == M::Mrs
            && matches!(self.op(1), O::SystemRegister(SR::Cpsr | SR::Apsr))
        {
            f.read |= u32::MAX;
        }
        if self.mnemonic() == M::Vmrs && self.op(0) == O::SystemRegister(SR::ApsrNzcv) {
            f.written |= FlagAccess::NZCV;
        }
        if matches!(self.mnemonic(), M::Mrc | M::Mrc2)
            && matches!(
                self.op(2),
                O::Register(R::Pc) | O::SystemRegister(SR::ApsrNzcv)
            )
        {
            f.written |= FlagAccess::NZCV;
        }
        if matches!(
            self.mnemonic(),
            M::Eret | M::Rfeia | M::Rfeib | M::Rfeda | M::Rfedb
        ) || self.mnemonic().name().starts_with("ldm")
            && self
                .operands()
                .iter()
                .any(|o| matches!(o, O::UserRegisterList(mask) if mask & 0x8000 != 0))
        {
            f.written = u32::MAX;
        }
        let extra = super::m_profile::status_flags(self);
        f.read |= extra.read;
        f.written |= extra.written;
        let extra = super::mve::status_flags(self);
        f.read |= extra.read;
        f.written |= extra.written;
        if matches!(self.mnemonic(), M::Enterx | M::Leavex) {
            f.written |= (1 << 24) | (1 << 5);
        }
        for n in 0..self.op_count() {
            if self.op(n) == O::SystemRegister(SR::ApsrNzcv) {
                if let Some(a) = super::cde::op_access(self, n) {
                    if matches!(a, OpAccess::Read | OpAccess::ReadWrite) {
                        f.read |= FlagAccess::NZCV;
                    }
                    if matches!(a, OpAccess::Write | OpAccess::ReadWrite) {
                        f.written |= FlagAccess::NZCV;
                    }
                }
            }
        }
        f
    }
    pub fn info(&self) -> InstructionInfo {
        use OpAccess::{None, Read, ReadWrite, Write};
        let mut info = InstructionInfo {
            regs: [UsedRegister {
                register: R::R0,
                access: None,
            }; 128],
            reg_count: 0,
            systems: [UsedSystemRegister {
                register: SR::Cpsr,
                access: None,
            }; 32],
            system_count: 0,
            memory: [UsedMemory {
                base: R::R0,
                banked_base: Option::None,
                index: Option::None,
                displacement: 0,
                shift: Option::None,
                add: true,
                mode: IndexMode::Offset,
                size_bytes: 0,
                access: None,
            }; 16],
            memory_count: 0,
            operands: [None; 8],
            flags: self.flag_access(),
            flow: self.flow_control(),
        };
        if self.is_invalid() {
            return info;
        }
        let name = self.mnemonic().name();
        let srs = matches!(self.mnemonic(), M::Srsia | M::Srsib | M::Srsda | M::Srsdb);
        // SRS addresses the SP of its mode operand, which can differ from the
        // current mode. User and System share the same SP bank.
        let srs_bank = if srs {
            match self.op(1) {
                O::Immediate(mode) => match mode {
                    0x10 | 0x1f => Some(5),
                    0x11 => Some(13),
                    0x12 => Some(17),
                    0x13 => Some(19),
                    0x16 => Some(29),
                    0x17 => Some(21),
                    0x1a => Some(31),
                    0x1b => Some(23),
                    _ => Option::None,
                },
                _ => Option::None,
            }
            .map(|encoding| SR::Banked {
                spsr: false,
                encoding,
            })
        } else {
            Option::None
        };
        let load = name.starts_with("ldr")
            || name.starts_with("fldm")
            || name.starts_with("lda")
            || name.starts_with("ldm")
            || name.starts_with("ldc")
            || name.starts_with("vld")
            || name == "vpop"
            || name == "pop";
        let store = name.starts_with("str")
            || name.starts_with("fstm")
            || name.starts_with("stl")
            || name.starts_with("stm")
            || name.starts_with("stc")
            || name.starts_with("vst")
            || name == "vpush"
            || name == "push";
        let compare = matches!(
            self.mnemonic(),
            M::Cmp | M::Cmn | M::Tst | M::Teq | M::Vcmp | M::Vcmpe
        );
        let branch = matches!(
            self.mnemonic(),
            M::B | M::Bl | M::Bx | M::Blx | M::Bxj | M::Cbz | M::Cbnz | M::Tbb | M::Tbh
        );
        let exclusive_status = name.starts_with("strex") || name.starts_with("stlex");
        let long = matches!(
            self.mnemonic(),
            M::Umull
                | M::Smull
                | M::Umlal
                | M::Smlal
                | M::Umaal
                | M::Smlalbb
                | M::Smlalbt
                | M::Smlaltb
                | M::Smlaltt
                | M::Smlald
                | M::Smlaldx
                | M::Smlsld
                | M::Smlsldx
        );
        let accumulate = matches!(
            self.mnemonic(),
            M::Bfi
                | M::Bfc
                | M::Movt
                | M::Umlal
                | M::Smlal
                | M::Umaal
                | M::Vbit
                | M::Vbif
                | M::Vbsl
                | M::Vaba
                | M::Vabal
                | M::Vpadal
                | M::Vdot
                | M::Vsdot
                | M::Vudot
                | M::Vsudot
                | M::Vusdot
                | M::Vsmmla
                | M::Vummla
                | M::Vusmmla
        ) || name.starts_with("vmla")
            || name.starts_with("vmls")
            || name.starts_with("vfma")
            || name.starts_with("vfms")
            || name.starts_with("vqdm")
            || name.starts_with("smlal")
            || name.starts_with("smlsl");
        let dual = matches!(
            self.mnemonic(),
            M::Ldrd | M::Strd | M::Ldrexd | M::Ldaexd | M::Strexd | M::Stlexd
        );
        let size = if name.ends_with('b')
            || matches!(self.mnemonic(), M::Ldrbt | M::Strbt | M::Ldrsbt)
        {
            1
        } else if name.ends_with('h') || matches!(self.mnemonic(), M::Ldrht | M::Strht | M::Ldrsht)
        {
            2
        } else if dual {
            8
        } else {
            4
        };
        for (n, operand) in self.operands().iter().copied().enumerate() {
            let coproc_dest = matches!(self.mnemonic(), M::Mrc | M::Mrc2) && n == 2
                || matches!(self.mnemonic(), M::Mrrc | M::Mrrc2) && matches!(n, 2 | 3);
            let multiple_base = n == 0 && (name.starts_with("ldm") || name.starts_with("stm"));
            let multiple_base =
                multiple_base || n == 0 && (name.starts_with("rfe") || name.starts_with("srs"));
            let a = if multiple_base || compare || branch || store && !exclusive_status {
                Read
            } else if coproc_dest
                || exclusive_status && n == 0
                || load && (n == 0 || dual && n == 1)
                || !load && !store && (n == 0 || long && n == 1)
            {
                if accumulate {
                    ReadWrite
                } else {
                    Write
                }
            } else {
                Read
            };
            let a = super::m_profile::op_access(self, n)
                .or_else(|| super::cde::op_access(self, n))
                .or_else(|| super::m_profile_branch::op_access(self, n))
                .or_else(|| super::m_profile_fp::op_access(self, n))
                .or_else(|| super::mve::op_access(self, n))
                .or_else(|| super::vector::op_access(self, n))
                .unwrap_or(a);
            match operand {
                O::MveMemory(m) => {
                    info.reg(m.base, if m.writeback { ReadWrite } else { Read });
                    if let Some(r) = m.index {
                        info.reg(r, Read);
                    }
                    let a = if store { Write } else { Read };
                    info.operands[n] = a;
                    info.mem(UsedMemory {
                        base: m.base,
                        banked_base: Option::None,
                        index: m.index,
                        displacement: m.displacement,
                        shift: if m.shift == 0 {
                            Option::None
                        } else {
                            Some(Shift::Immediate(super::ShiftKind::Lsl, m.shift))
                        },
                        add: true,
                        mode: if !m.writeback {
                            IndexMode::Offset
                        } else if m.pre_index {
                            IndexMode::PreIndex
                        } else {
                            IndexMode::PostIndex
                        },
                        size_bytes: super::mve::memory_size(self).unwrap_or(0) as u16,
                        access: a,
                    });
                }
                O::Register(r) => {
                    info.operands[n] = a;
                    if r == R::Pc && matches!(self.mnemonic(), M::Mrc | M::Mrc2) && n == 2 {
                        info.sys(SR::Cpsr, Write);
                    } else if !(srs_bank.is_some() && n == 0) {
                        info.reg(r, a);
                    }
                }
                O::ShiftedRegister(r, s) => {
                    info.operands[n] = a;
                    info.reg(r, a);
                    if let Shift::Register(_, r) = s {
                        info.reg(r, Read);
                    }
                }
                O::WritebackRegister(r) => {
                    info.operands[n] = ReadWrite;
                    if !(srs_bank.is_some() && n == 0) {
                        info.reg(r, ReadWrite);
                    }
                }
                O::Memory(m) => {
                    let access = if matches!(self.mnemonic(), M::Swp | M::Swpb) {
                        ReadWrite
                    } else if store {
                        Write
                    } else {
                        Read
                    };
                    info.operands[n] = access;
                    info.reg(
                        m.base,
                        if m.mode == IndexMode::Offset {
                            Read
                        } else {
                            ReadWrite
                        },
                    );
                    if let Some(r) = m.index {
                        info.reg(r, Read);
                    }
                    if let Some(Shift::Register(_, r)) = m.shift {
                        info.reg(r, Read);
                    }
                    info.mem(UsedMemory {
                        base: m.base,
                        banked_base: Option::None,
                        index: m.index,
                        displacement: m.displacement,
                        shift: m.shift,
                        add: m.add,
                        mode: m.mode,
                        size_bytes: if self.profile() == super::Profile::Microcontroller
                            && matches!(self.mnemonic(), M::Vldr | M::Vstr)
                            && matches!(self.op(0), O::SystemRegister(_))
                        {
                            Some(4)
                        } else {
                            super::mve::memory_size(self)
                                .or_else(|| super::vector::memory_size(self))
                        }
                        .map(|n| n as u16)
                        .unwrap_or(
                            if name.starts_with("pl")
                                || name.starts_with("ldc")
                                || name.starts_with("stc")
                            {
                                0
                            } else {
                                size
                            },
                        ),
                        access,
                    });
                }
                O::RegisterList(mask) | O::UserRegisterList(mask) => {
                    if self.mnemonic() == M::Clrm {
                        info.operands[n] = Write;
                        for r in 0..15 {
                            if mask & (1 << r) != 0 {
                                info.reg(R::from_u8(r).unwrap_or(R::R0), Write);
                            }
                        }
                        if mask & 0x8000 != 0 {
                            info.sys(SR::Apsr, Write);
                        }
                        continue;
                    }
                    let access = if load { Write } else { Read };
                    info.operands[n] = access;
                    for r in 0..16 {
                        if mask & (1 << r) != 0 {
                            if matches!(operand, O::UserRegisterList(_))
                                && !(load && mask & 0x8000 != 0)
                                && (8..15).contains(&r)
                            {
                                info.sys(
                                    SR::Banked {
                                        spsr: false,
                                        encoding: r - 8,
                                    },
                                    access,
                                );
                            } else {
                                info.reg(R::from_u8(r).unwrap_or(R::R0), access);
                            }
                        }
                    }
                    let base = if matches!(self.mnemonic(), M::Push | M::Pop) {
                        R::Sp
                    } else {
                        match self.op(0) {
                            O::Register(r) | O::WritebackRegister(r) => r,
                            _ => R::R0,
                        }
                    };
                    let bytes = (mask.count_ones() * 4) as u16;
                    let down = name.ends_with("db") || name.ends_with("da") || name == "push";
                    let pre = name.ends_with("ib") || name.ends_with("db") || name == "push";
                    let offset = if down {
                        -(bytes as i32) + if pre { 0 } else { 4 }
                    } else if pre {
                        4
                    } else {
                        0
                    };
                    info.reg(
                        base,
                        if matches!(self.op(0), O::WritebackRegister(_))
                            || matches!(self.mnemonic(), M::Push | M::Pop)
                        {
                            ReadWrite
                        } else {
                            Read
                        },
                    );
                    info.mem(UsedMemory {
                        base,
                        banked_base: Option::None,
                        index: Option::None,
                        displacement: offset,
                        shift: Option::None,
                        add: true,
                        mode: IndexMode::Offset,
                        size_bytes: bytes,
                        access: if load { Read } else { Write },
                    });
                    if matches!(operand, O::UserRegisterList(_)) && load && mask & 0x8000 != 0 {
                        info.sys(SR::Spsr, Read);
                        info.sys(SR::Cpsr, Write);
                    }
                }
                O::SystemRegister(r) => {
                    info.operands[n] = a;
                    info.sys(r, a);
                }
                O::StatusRegister { spsr, .. } => {
                    let a = if self.mnemonic() == M::Msr {
                        Write
                    } else {
                        Read
                    };
                    info.operands[n] = a;
                    info.sys(if spsr { SR::Spsr } else { SR::Cpsr }, a);
                }
                O::VectorRegister { reg, lane, .. } => {
                    let a = if a == Write && lane.is_some() {
                        ReadWrite
                    } else {
                        a
                    };
                    info.operands[n] = a;
                    info.reg(reg, a);
                }
                O::VectorList {
                    first,
                    count,
                    stride,
                    lane,
                    ..
                } => {
                    let a = if self.mnemonic() == M::Vlstm {
                        ReadWrite
                    } else {
                        super::m_profile_fp::op_access(self, n)
                            .or_else(|| super::mve::op_access(self, n))
                            .or_else(|| super::vector::op_access(self, n))
                            .unwrap_or(if load {
                                if lane.is_some() {
                                    ReadWrite
                                } else {
                                    Write
                                }
                            } else {
                                Read
                            })
                    };
                    info.operands[n] = a;
                    for k in 0..count {
                        if matches!(self.mnemonic(), M::Vlldm | M::Vlstm) && k >= 16 {
                            break;
                        }
                        let num = first.number().saturating_add(k.saturating_mul(stride));
                        if let Some(r) = if self.mnemonic() == M::Vscclrm
                            && first.width_bits() == 32
                            && num >= 32
                        {
                            R::d(num / 2)
                        } else if first.width_bits() == 32 {
                            R::s(num)
                        } else if first.width_bits() == 128 {
                            R::q(num)
                        } else {
                            R::d(num)
                        } {
                            info.reg(r, a);
                        }
                    }
                    if matches!(
                        self.mnemonic(),
                        M::Vpush
                            | M::Vpop
                            | M::Vldmia
                            | M::Vldmdb
                            | M::Vstmia
                            | M::Vstmdb
                            | M::Fldmiax
                            | M::Fldmdbx
                            | M::Fstmiax
                            | M::Fstmdbx
                    ) {
                        let (base, wb) = if matches!(self.mnemonic(), M::Vpush | M::Vpop) {
                            (R::Sp, true)
                        } else {
                            match self.op(0) {
                                O::Register(r) => (r, false),
                                O::WritebackRegister(r) => (r, true),
                                _ => (R::R0, false),
                            }
                        };
                        let bytes = super::vector::memory_size(self).unwrap_or(0) as u16;
                        info.reg(base, if wb { ReadWrite } else { Read });
                        info.mem(UsedMemory {
                            base,
                            banked_base: Option::None,
                            index: Option::None,
                            displacement: if name.ends_with("db")
                                || name.ends_with("dbx")
                                || name == "vpush"
                            {
                                -(bytes as i32)
                            } else {
                                0
                            },
                            shift: Option::None,
                            add: true,
                            mode: IndexMode::Offset,
                            size_bytes: bytes,
                            access: if store { Write } else { Read },
                        });
                    }
                }
                O::VectorMemory {
                    base,
                    index,
                    writeback,
                    ..
                } => {
                    info.reg(base, if writeback { ReadWrite } else { Read });
                    if let Some(r) = index {
                        info.reg(r, Read);
                    }
                    let bytes = self
                        .operands()
                        .iter()
                        .find_map(|o| {
                            if let O::VectorList {
                                first,
                                count,
                                element,
                                lane,
                                all_lanes,
                                ..
                            } = o
                            {
                                Some(if lane.is_some() || *all_lanes {
                                    (*count as u16) * element.bits() / 8
                                } else {
                                    (*count as u16) * first.width_bits() / 8
                                })
                            } else {
                                Option::None
                            }
                        })
                        .unwrap_or(0);
                    let bytes = super::vector::memory_size(self)
                        .map(|n| n as u16)
                        .unwrap_or(bytes);
                    let a = if store { Write } else { Read };
                    info.operands[n] = a;
                    info.mem(UsedMemory {
                        base,
                        banked_base: Option::None,
                        index,
                        displacement: if writeback && index.is_none() {
                            bytes as i32
                        } else {
                            0
                        },
                        shift: Option::None,
                        add: true,
                        // The index is the post-transfer writeback increment,
                        // never part of the structure transfer's address.
                        mode: if writeback {
                            IndexMode::PostIndex
                        } else {
                            IndexMode::Offset
                        },
                        size_bytes: bytes,
                        access: a,
                    });
                }
                _ => {}
            }
        }
        if matches!(self.mnemonic(), M::Bl | M::Blx | M::Blxns) {
            info.reg(R::Lr, Write);
        }
        if self.mnemonic() == M::Adr {
            info.reg(R::Pc, Read);
        }
        match self.mnemonic() {
            M::Cps | M::Cpsie | M::Cpsid | M::Setend | M::Setpan => info.sys(SR::Cpsr, ReadWrite),
            M::Eret => {
                info.sys(
                    SR::Banked {
                        spsr: false,
                        encoding: 30,
                    },
                    Read,
                );
                info.sys(
                    SR::Banked {
                        spsr: true,
                        encoding: 30,
                    },
                    Read,
                );
                info.sys(SR::Cpsr, Write);
                info.reg(R::Pc, Write);
            }
            M::Rfeia
            | M::Rfeib
            | M::Rfeda
            | M::Rfedb
            | M::Srsia
            | M::Srsib
            | M::Srsda
            | M::Srsdb => {
                let srs = matches!(self.mnemonic(), M::Srsia | M::Srsib | M::Srsda | M::Srsdb);
                let (base, wb) = match self.op(0) {
                    O::WritebackRegister(r) => (r, true),
                    O::Register(r) => (r, false),
                    _ => (R::Sp, false),
                };
                let down = matches!(self.mnemonic(), M::Rfeda | M::Rfedb | M::Srsda | M::Srsdb);
                let pre = matches!(self.mnemonic(), M::Rfeib | M::Rfedb | M::Srsib | M::Srsdb);
                if let Some(bank) = srs_bank {
                    info.sys(bank, if wb { ReadWrite } else { Read });
                } else {
                    info.reg(base, if wb { ReadWrite } else { Read });
                }
                info.mem(UsedMemory {
                    base,
                    banked_base: srs_bank,
                    index: Option::None,
                    displacement: if down {
                        if pre {
                            -8
                        } else {
                            -4
                        }
                    } else if pre {
                        4
                    } else {
                        0
                    },
                    shift: Option::None,
                    add: true,
                    mode: IndexMode::Offset,
                    size_bytes: 8,
                    access: if srs { Write } else { Read },
                });
                if srs {
                    info.reg(R::Lr, Read);
                    info.sys(SR::Spsr, Read);
                } else {
                    info.reg(R::Pc, Write);
                    info.sys(SR::Cpsr, Write);
                }
            }
            _ => {}
        }
        if info.flags.read != 0 {
            info.reg(R::Cpsr, Read);
        }
        if info.flags.written != 0 {
            info.reg(R::Cpsr, Write);
        }
        if let Some(access) =
            super::mve::fpscr_access(self).or_else(|| super::vector::fpscr_access(self))
        {
            info.reg(R::Fpscr, access);
        }
        if let Some(access) = super::mve::vpr_access(self) {
            info.sys(SR::Vpr, access);
        }
        if self.mnemonic() == M::Vscclrm {
            info.sys(SR::Vpr, Write);
        }
        for &(register, access) in super::m_profile_fp::implicit_systems(self) {
            info.sys(register, access);
        }
        if matches!(self.mnemonic(), M::Vlldm | M::Vlstm) {
            if let O::Register(base) = self.op(0) {
                for &(displacement, size_bytes) in super::m_profile_fp::memory_regions(self) {
                    info.mem(UsedMemory {
                        base,
                        banked_base: Option::None,
                        index: Option::None,
                        displacement,
                        shift: Option::None,
                        add: true,
                        mode: IndexMode::Offset,
                        size_bytes: size_bytes as u16,
                        access: if self.mnemonic() == M::Vlldm {
                            OpAccess::CondRead
                        } else {
                            OpAccess::CondWrite
                        },
                    });
                }
            }
        }
        for &(register, access) in super::shared_fp::implicit_systems(self) {
            info.sys(register, access);
        }
        if matches!(
            self.mnemonic(),
            M::Bf
                | M::Bfx
                | M::Bfl
                | M::Bflx
                | M::Bfcsel
                | M::Dls
                | M::Wls
                | M::Le
                | M::Dlstp
                | M::Wlstp
                | M::Letp
                | M::Lctp
        ) {
            info.sys(SR::LoBranchInfo, ReadWrite);
            info.sys(SR::Ccr, Read);
        }
        if self.vector_predicate() != super::VectorPredicate::None {
            info.sys(SR::Vpr, Read);
        }
        if self.sets_flags() && self.op(0) == O::Register(R::Pc) {
            info.sys(SR::Spsr, Read);
        }
        info
    }
}
