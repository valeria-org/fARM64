//! Runtime extension admission, independent of crate build features.
use super::{Instruction, Isa, Mnemonic as M, Operand as O};
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Feature {
    Thumb,
    Thumb2,
    Dsp,
    Divide,
    Vfp,
    AdvancedSimd,
    Fp16,
    Bf16,
    Fhm,
    Fcma,
    DotProd,
    I8mm,
    Jscvt,
    Aes,
    Sha1,
    Sha256,
    Crc32,
    AcquireRelease,
    Virtualization,
    Security,
    Jazelle,
    Pan,
    Trf,
    Clrbhb,
    Sb,
    Ras,
    Rdm,
    /// Older VFP/NEON half-to-single/double conversion capability.
    HalfConvert,
    Mve,
    MveFloat,
    LowOverheadBranch,
    MMain,
    PacBti,
    Cde,
    /// Double-precision arithmetic and conversions (64-bit transfers remain available).
    FpDouble,
    /// Upper half of the D register bank, including Q8-Q15.
    FpD32,
    ThumbEe,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FeatureSet(u64);
impl FeatureSet {
    pub const BASE: Self = Self(0);
    pub const ALL: Self = Self((1u64 << 37) - 1);
    pub const fn from_bits(bits: u64) -> Self {
        let bits = bits & Self::ALL.0;
        Self(
            bits | if bits & (1 << (Feature::Fp16 as u8)) != 0 {
                1 << (Feature::HalfConvert as u8)
            } else {
                0
            },
        )
    }
    pub const fn bits(self) -> u64 {
        self.0
    }
    pub const fn with(self, f: Feature) -> Self {
        Self(
            self.0
                | (1 << (f as u8))
                | if matches!(f, Feature::Fp16) {
                    1 << (Feature::HalfConvert as u8)
                } else {
                    0
                },
        )
    }
    pub const fn without(self, f: Feature) -> Self {
        Self(self.0 & !(1 << (f as u8)))
    }
    pub const fn contains(self, f: Feature) -> bool {
        self.0 & (1 << (f as u8)) != 0
    }
    pub const fn contains_all(self, required: Self) -> bool {
        self.0 & required.0 == required.0
    }
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}
impl Default for FeatureSet {
    fn default() -> Self {
        Self::ALL
    }
}
impl Instruction {
    /// Extensions needed for this semantic instruction and selected width.
    pub fn required_features(&self) -> FeatureSet {
        let mut f = FeatureSet::BASE;
        if self.is_invalid() {
            return f;
        }
        if self.isa() == Isa::Thumb {
            f = f.with(Feature::Thumb);
            if self.len() == 4
                && !matches!(self.mnemonic(), M::Bl | M::Blx)
                && !(self.profile() == super::Profile::Microcontroller
                    && matches!(
                        self.mnemonic(),
                        M::Mrs | M::Msr | M::Dmb | M::Dsb | M::Isb | M::Sg
                    ))
            {
                f = f.with(Feature::Thumb2);
            }
        }
        let m = self.mnemonic();
        let shared = super::shared_fp::requires_mve_or_vfp(self);
        if matches!(m, M::Enterx | M::Leavex) {
            f = f.with(Feature::ThumbEe);
        }
        for operand in self.operands() {
            let high = match *operand {
                O::Register(r) | O::VectorRegister { reg: r, .. } => {
                    r.width_bits() == 64
                        && r.number() >= 16
                        && r.class() == super::RegisterClass::ScalarFloat
                        || r.width_bits() == 128 && r.number() >= 8
                }
                O::VectorList {
                    first,
                    count,
                    stride,
                    ..
                } if count != 0 && !matches!(m, M::Vlldm | M::Vlstm) => {
                    let last = first.number() as u16 + (count as u16 - 1) * stride as u16;
                    first.width_bits() == 64 && last >= 16 || first.width_bits() == 32 && last >= 32
                }
                _ => false,
            };
            if high {
                f = f.with(Feature::FpD32);
            }
        }
        if !shared && self.vector_suffix().split('.').any(|s| s == "f64") {
            f = f.with(Feature::FpDouble);
        }
        if let Some(mve) = super::mve::required_features(self) {
            return f
                .union(if shared {
                    mve.without(Feature::Mve).without(Feature::MveFloat)
                } else {
                    mve
                })
                .union(super::profile_guard::required_features(self))
                .union(super::shared_fp::additional_features(self));
        }
        if shared {
            return f
                .union(super::profile_guard::required_features(self))
                .union(super::shared_fp::additional_features(self))
                .union(super::m_profile_fp::required_features(self));
        }
        let cde = super::cde::required_features(self);
        if cde != FeatureSet::BASE {
            return f
                .union(cde)
                .union(super::profile_guard::required_features(self));
        }
        if self.profile() == super::Profile::Microcontroller
            && (matches!(m, M::Vscclrm | M::Vlldm | M::Vlstm)
                || matches!(m, M::Vldr | M::Vstr) && matches!(self.op(0), O::SystemRegister(_)))
        {
            return f
                .union(super::m_profile_fp::required_features(self))
                .union(super::profile_guard::required_features(self));
        }
        let name = m.name();
        if super::vector::is_advanced_simd(self) {
            f = f.with(Feature::AdvancedSimd);
        } else if name.starts_with('v')
            || name.starts_with("fldm")
            || name.starts_with("fstm")
            || self
                .operands()
                .iter()
                .any(|o| matches!(o, O::VectorRegister { .. } | O::VectorList { .. }))
        {
            f = f.with(Feature::Vfp);
        }
        if name.starts_with("aes") {
            f = f.with(Feature::Aes).with(Feature::AdvancedSimd);
        }
        if name.starts_with("sha1") {
            f = f.with(Feature::Sha1).with(Feature::AdvancedSimd);
        }
        if name.starts_with("sha256") {
            f = f.with(Feature::Sha256).with(Feature::AdvancedSimd);
        }
        if self.vector_suffix().contains("bf16") {
            f = f.with(Feature::Bf16);
        }
        let half = self.vector_suffix().split('.').any(|s| s == "f16");
        // The older packed conversion extension only converts FP16 <-> FP32.
        // FP16 <-> 16-bit integer/fixed-point uses the full FP16 extension.
        let packed_half_conversion = m == M::Vcvt
            && self.vector_suffix().split('.').any(|s| s == "f32")
            && self.operands().iter().any(|o| {
                matches!(o, O::VectorRegister { reg, element: super::VectorElement::F16, lanes: 4, .. } if reg.width_bits() == 64)
            });
        if half && (matches!(m, M::Vcvtb | M::Vcvtt) || packed_half_conversion) {
            f = f.with(Feature::HalfConvert);
        } else if half && !matches!(m, M::Vfmal | M::Vfmsl)
            || matches!(m, M::Vldr | M::Vstr) && self.vector_suffix() == ".16"
        {
            f = f.with(Feature::Fp16);
        }
        match m {
            M::Vfmal | M::Vfmsl => f = f.with(Feature::Fhm),
            M::Vcadd | M::Vcmla => f = f.with(Feature::Fcma),
            M::Vdot | M::Vsdot | M::Vudot if !self.vector_suffix().contains("bf16") => {
                f = f.with(Feature::DotProd)
            }
            M::Vusdot | M::Vsudot | M::Vsmmla | M::Vummla | M::Vusmmla => f = f.with(Feature::I8mm),
            M::Vjcvt => f = f.with(Feature::Jscvt),
            M::Sdiv | M::Udiv => f = f.with(Feature::Divide),
            M::Vfmab | M::Vfmat => f = f.with(Feature::Bf16),
            M::Vqrdmlah | M::Vqrdmlsh => f = f.with(Feature::Rdm),
            M::Crc32b | M::Crc32h | M::Crc32w | M::Crc32cb | M::Crc32ch | M::Crc32cw => {
                f = f.with(Feature::Crc32)
            }
            M::Hvc | M::Eret => f = f.with(Feature::Virtualization),
            M::Smc => f = f.with(Feature::Security),
            M::Bxj => f = f.with(Feature::Jazelle),
            M::Setpan => f = f.with(Feature::Pan),
            M::Tsb => f = f.with(Feature::Trf),
            M::Clrbhb => f = f.with(Feature::Clrbhb),
            M::Sb => f = f.with(Feature::Sb),
            M::Esb => f = f.with(Feature::Ras),
            _ => {}
        }
        if name.starts_with("lda") || name.starts_with("stl") {
            f = f.with(Feature::AcquireRelease);
        }
        for op in self.operands() {
            if let O::SystemRegister(super::SystemRegister::Banked { spsr, encoding }) = op {
                if *encoding == 30 || !spsr && *encoding == 31 {
                    f = f.with(Feature::Virtualization);
                }
                if *encoding == 28 || !spsr && *encoding == 29 {
                    f = f.with(Feature::Security);
                }
            }
        }
        if (m as u16) >= M::Qadd as u16 && (m as u16) <= M::Usada8 as u16 {
            f = f.with(Feature::Dsp);
        }
        f.union(super::m_profile::required_features(self))
            .union(super::m_profile_branch::required_features(self))
            .union(super::m_profile_fp::required_features(self))
            .union(super::profile_guard::required_features(self))
    }
    pub fn is_supported_by(&self, features: FeatureSet) -> bool {
        !self.is_invalid()
            && features.contains_all(self.required_features())
            && (!super::shared_fp::requires_mve_or_vfp(self)
                || features.contains(Feature::Mve)
                || features.contains(Feature::Vfp)
                    && (!super::shared_fp::requires_vfp_double(self)
                        || features.contains(Feature::FpDouble)))
            && (super::cde::required_features(self) == FeatureSet::BASE
                || !matches!(self.op(1), O::Register(r) if r.class() == super::RegisterClass::ScalarFloat)
                || features.contains(Feature::Vfp)
                || features.contains(Feature::Mve))
            && (!(self.profile() == super::Profile::Microcontroller
                && matches!(self.mnemonic(), M::Vldr | M::Vstr)
                && matches!(
                    self.op(0),
                    O::SystemRegister(
                        super::SystemRegister::Fpscr
                            | super::SystemRegister::FpscrNzcvqc
                            | super::SystemRegister::FpcxtS
                            | super::SystemRegister::FpcxtNs
                    )
                ))
                || features.contains(Feature::Vfp)
                || features.contains(Feature::Mve))
    }
}
