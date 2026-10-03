//! Allocation-free AArch32 decoding: ARM (A32) and Thumb (T16/T32).
//!
//! Select the instruction set explicitly; interworking branches do not change
//! the decoder's mode. Thumb IT state is tracked during sequential decoding and
//! reset by seeking. Unsupported encodings produce invalid instructions while
//! still consuming their architectural width. See `docs/AARCH32.md` for coverage.

mod base_extra;
mod cde;
mod decode;
mod dsp;
mod encode;
mod features;
mod format;
mod info;
mod integer_encode;
mod m_profile;
mod m_profile_branch;
mod m_profile_fp;
mod mve;
mod profile_guard;
mod register;
mod shared_fp;
mod system;
mod types;
mod vector;
pub use encode::{encode, EncodedInstruction};
pub use features::{Feature, FeatureSet};
pub use info::{FlagAccess, InstructionInfo, UsedMemory, UsedRegister, UsedSystemRegister};
pub use register::{Register, RegisterClass};
pub use types::{
    ImmediateCarry, MveMemory, Profile, SystemRegister, VectorElement, VectorPredicate,
};

use crate::{Condition, DecodeError, FlowControl};
pub use format::Formatter;

/// Instruction set, independently of instruction width.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Isa {
    /// Fixed-width 32-bit ARM instructions.
    Arm = 0,
    /// Mixed 16-bit and 32-bit Thumb instructions.
    Thumb = 1,
}

/// Byte order of instruction words (or individual Thumb halfwords).
/// BE8 executable bytes use `Little`; `Big` describes BE32 instruction storage.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Endianness {
    Little = 0,
    Big = 1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DecoderOptions {
    pub isa: Isa,
    pub endianness: Endianness,
    pub profile: Profile,
    pub features: FeatureSet,
}

impl DecoderOptions {
    pub const ARM: Self = Self {
        isa: Isa::Arm,
        endianness: Endianness::Little,
        profile: Profile::Application,
        features: FeatureSet::ALL,
    };
    pub const THUMB: Self = Self {
        isa: Isa::Thumb,
        endianness: Endianness::Little,
        profile: Profile::Application,
        features: FeatureSet::ALL,
    };
}

impl Default for DecoderOptions {
    fn default() -> Self {
        Self::ARM
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShiftKind {
    Lsl,
    Lsr,
    Asr,
    Ror,
    Rrx,
}

impl ShiftKind {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Lsl => "lsl",
            Self::Lsr => "lsr",
            Self::Asr => "asr",
            Self::Ror => "ror",
            Self::Rrx => "rrx",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Shift {
    Immediate(ShiftKind, u8),
    Register(ShiftKind, Register),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IndexMode {
    Offset,
    PreIndex,
    PostIndex,
}

/// A memory address. `index` replaces `displacement` when present; `add` gives
/// the sign of the register offset, and `shift` describes its barrel shift.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MemoryOperand {
    pub base: Register,
    pub index: Option<Register>,
    pub displacement: i32,
    pub add: bool,
    pub shift: Option<Shift>,
    pub mode: IndexMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Operand {
    None,
    Register(Register),
    ShiftedRegister(Register, Shift),
    Immediate(u32),
    Immediate64(u64),
    /// Absolute, wrapping 32-bit branch destination.
    Label(u32),
    Memory(MemoryOperand),
    RegisterList(u16),
    /// User-bank multiple transfer, or status-restoring LDM when PC is present.
    UserRegisterList(u16),
    /// A register with writeback (e.g. `ldmia r0!, {r1, r2}`).
    WritebackRegister(Register),
    Condition(Condition),
    Coprocessor(u8),
    CoprocessorRegister(u8),
    CoprocessorOption(u8),
    SystemRegister(SystemRegister),
    StatusRegister {
        spsr: bool,
        mask: u8,
    },
    BarrierOption(u8),
    InterruptMask(u8),
    Endianness(Endianness),
    VectorRegister {
        reg: Register,
        element: VectorElement,
        lanes: u8,
        lane: Option<u8>,
    },
    VectorList {
        first: Register,
        count: u8,
        element: VectorElement,
        lanes: u8,
        lane: Option<u8>,
        stride: u8,
        all_lanes: bool,
    },
    VectorMemory {
        base: Register,
        index: Option<Register>,
        writeback: bool,
        alignment: u16,
    },
    /// IEEE-754 single-precision bits, avoiding host floating-point arithmetic.
    FloatImmediate(u32),
    MveMemory(MveMemory),
}

macro_rules! mnemonics {
    ($($variant:ident => $name:literal),+ $(,)?) => {
        #[repr(u16)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[non_exhaustive]
        pub enum Mnemonic { $($variant),+ }
        impl Mnemonic {
            pub const fn name(self) -> &'static str { match self { $(Self::$variant => $name),+ } }
            pub const fn values()->&'static [Self]{&[$(Self::$variant),+]}
            pub const fn from_u16(id:u16)->Option<Self>{let values=Self::values();if (id as usize)<values.len(){Some(values[id as usize])}else{None}}
        }
    }
}

mnemonics! {
    Cx1 => "cx1", Cx1a => "cx1a", Cx1d => "cx1d", Cx1da => "cx1da", Cx2 => "cx2", Cx2a => "cx2a", Cx2d => "cx2d", Cx2da => "cx2da", Cx3 => "cx3", Cx3a => "cx3a", Cx3d => "cx3d", Cx3da => "cx3da", Vcx1 => "vcx1", Vcx1a => "vcx1a", Vcx2 => "vcx2", Vcx2a => "vcx2a", Vcx3 => "vcx3", Vcx3a => "vcx3a",
    Invalid => ".inst", And => "and", Eor => "eor", Sub => "sub", Rsb => "rsb",
    Add => "add", Adc => "adc", Sbc => "sbc", Rsc => "rsc", Tst => "tst",
    Teq => "teq", Cmp => "cmp", Cmn => "cmn", Orr => "orr", Mov => "mov",
    Bic => "bic", Mvn => "mvn", Lsl => "lsl", Lsr => "lsr", Asr => "asr",
    Ror => "ror", Rrx => "rrx", Mul => "mul", Mla => "mla", Mls => "mls",
    Umull => "umull", Umlal => "umlal", Smull => "smull", Smlal => "smlal",
    B => "b", Bl => "bl", Bx => "bx", Blx => "blx", Cbz => "cbz", Cbnz => "cbnz",
    Ldr => "ldr", Str => "str", Ldrb => "ldrb", Strb => "strb", Ldrh => "ldrh",
    Strh => "strh", Ldrsb => "ldrsb", Ldrsh => "ldrsh", Ldrd => "ldrd", Strd => "strd",
    Ldrt => "ldrt", Strt => "strt", Ldrbt => "ldrbt", Strbt => "strbt",
    Ldmia => "ldmia", Stmia => "stmia", Ldmib => "ldmib", Stmib => "stmib",
    Ldmda => "ldmda", Stmda => "stmda", Ldmdb => "ldmdb", Stmdb => "stmdb",
    Push => "push", Pop => "pop", Adr => "adr", Movw => "movw", Movt => "movt",
    Clz => "clz", Rev => "rev", Rev16 => "rev16", Revsh => "revsh", Rbit => "rbit",
    Sxth => "sxth", Sxtb => "sxtb", Uxth => "uxth", Uxtb => "uxtb",
    Sdiv => "sdiv", Udiv => "udiv", Bfi => "bfi", Bfc => "bfc", Sbfx => "sbfx", Ubfx => "ubfx",
    Nop => "nop", Yield => "yield", Wfe => "wfe", Wfi => "wfi", Sev => "sev",
    Svc => "svc", Bkpt => "bkpt", Udf => "udf", It => "it",
    Dmb => "dmb", Dsb => "dsb", Isb => "isb", Cpsie => "cpsie", Cpsid => "cpsid",
    Setend => "setend",
    Mrs => "mrs", Msr => "msr", Clrex => "clrex", Ldrex => "ldrex", Ldrexb => "ldrexb", Ldrexh => "ldrexh", Ldrexd => "ldrexd",
    Strex => "strex", Strexb => "strexb", Strexh => "strexh", Strexd => "strexd",
    Lda => "lda", Ldab => "ldab", Ldah => "ldah", Ldaex => "ldaex", Ldaexb => "ldaexb", Ldaexh => "ldaexh", Ldaexd => "ldaexd",
    Stl => "stl", Stlb => "stlb", Stlh => "stlh", Stlex => "stlex", Stlexb => "stlexb", Stlexh => "stlexh", Stlexd => "stlexd",
    Swp => "swp", Swpb => "swpb", Mrc => "mrc", Mrc2 => "mrc2", Mcr => "mcr", Mcr2 => "mcr2", Mrrc => "mrrc", Mrrc2 => "mrrc2", Mcrr => "mcrr", Mcrr2 => "mcrr2",
    Cdp => "cdp", Cdp2 => "cdp2", Ldc => "ldc", Ldcl => "ldcl", Ldc2 => "ldc2", Ldc2l => "ldc2l", Stc => "stc", Stcl => "stcl", Stc2 => "stc2", Stc2l => "stc2l",
    Cps => "cps", Hvc => "hvc", Smc => "smc", Eret => "eret", Bxj => "bxj",
    Rfeia => "rfeia", Rfeib => "rfeib", Rfeda => "rfeda", Rfedb => "rfedb", Srsia => "srsia", Srsib => "srsib", Srsda => "srsda", Srsdb => "srsdb",
    Sevl => "sevl", Dbg => "dbg", Pld => "pld", Pldw => "pldw", Pli => "pli",
Vaba => "vaba",
Vabal => "vabal",
Vabd => "vabd",
Vabdl => "vabdl",
Vabs => "vabs",
Vacge => "vacge",
Vacgt => "vacgt",
Vadd => "vadd",
Vaddhn => "vaddhn",
Vaddl => "vaddl",
Vaddw => "vaddw",
Vand => "vand",
Vbic => "vbic",
Vbif => "vbif",
Vbit => "vbit",
Vbsl => "vbsl",
Vcadd => "vcadd",
Vceq => "vceq",
Vcge => "vcge",
Vcgt => "vcgt",
Vcle => "vcle",
Vcls => "vcls",
Vclt => "vclt",
Vclz => "vclz",
Vcmla => "vcmla",
Vcmp => "vcmp",
Vcmpe => "vcmpe",
Vcnt => "vcnt",
Vcvt => "vcvt",
Vcvta => "vcvta",
Vcvtb => "vcvtb",
Vcvtm => "vcvtm",
Vcvtn => "vcvtn",
Vcvtp => "vcvtp",
Vcvtr => "vcvtr",
Vcvtt => "vcvtt",
Vdiv => "vdiv",
Vdot => "vdot",
Vdup => "vdup",
Veor => "veor",
Vext => "vext",
Vfma => "vfma",
Vfmal => "vfmal",
Vfms => "vfms",
Vfmsl => "vfmsl",
Vfnma => "vfnma",
Vfnms => "vfnms",
Vhadd => "vhadd",
Vhsub => "vhsub",
Vjcvt => "vjcvt",
Vld1 => "vld1",
Vld2 => "vld2",
Vld3 => "vld3",
Vld4 => "vld4",
Vldmdb => "vldmdb",
Vldmia => "vldmia",
Vldr => "vldr",
Vmax => "vmax",
Vmaxnm => "vmaxnm",
Vmin => "vmin",
Vminnm => "vminnm",
Vmla => "vmla",
Vmlal => "vmlal",
Vmls => "vmls",
Vmlsl => "vmlsl",
Vmmla => "vmmla",
Vmov => "vmov",
Vmovl => "vmovl",
Vmovn => "vmovn",
Vmrs => "vmrs",
Vmsr => "vmsr",
Vmul => "vmul",
Vmull => "vmull",
Vmvn => "vmvn",
Vneg => "vneg",
Vnmla => "vnmla",
Vnmls => "vnmls",
Vnmul => "vnmul",
Vorn => "vorn",
Vorr => "vorr",
Vpadal => "vpadal",
Vpadd => "vpadd",
Vpaddl => "vpaddl",
Vpmax => "vpmax",
Vpmin => "vpmin",
Vpop => "vpop",
Vpush => "vpush",
Vqabs => "vqabs",
Vqadd => "vqadd",
Vqdmlal => "vqdmlal",
Vqdmlsl => "vqdmlsl",
Vqdmulh => "vqdmulh",
Vqdmull => "vqdmull",
Vqmovn => "vqmovn",
Vqmovun => "vqmovun",
Vqneg => "vqneg",
Vqrdmlah => "vqrdmlah",
Vqrdmlsh => "vqrdmlsh",
Vqrdmulh => "vqrdmulh",
Vqrshl => "vqrshl",
Vqrshrn => "vqrshrn",
Vqrshrun => "vqrshrun",
Vqshl => "vqshl",
Vqshlu => "vqshlu",
Vqshrn => "vqshrn",
Vqshrun => "vqshrun",
Vqsub => "vqsub",
Vraddhn => "vraddhn",
Vrecpe => "vrecpe",
Vrecps => "vrecps",
Vrev16 => "vrev16",
Vrev32 => "vrev32",
Vrev64 => "vrev64",
Vrhadd => "vrhadd",
Vrinta => "vrinta",
Vrintm => "vrintm",
Vrintn => "vrintn",
Vrintp => "vrintp",
Vrintr => "vrintr",
Vrintx => "vrintx",
Vrintz => "vrintz",
Vrshl => "vrshl",
Vrshr => "vrshr",
Vrshrn => "vrshrn",
Vrsqrte => "vrsqrte",
Vrsqrts => "vrsqrts",
Vrsra => "vrsra",
Vrsubhn => "vrsubhn",
Vsdot => "vsdot",
Vseleq => "vseleq",
Vselge => "vselge",
Vselgt => "vselgt",
Vselvs => "vselvs",
Vshl => "vshl",
Vshll => "vshll",
Vshr => "vshr",
Vshrn => "vshrn",
Vsli => "vsli",
Vsmmla => "vsmmla",
Vsqrt => "vsqrt",
Vsra => "vsra",
Vsri => "vsri",
Vst1 => "vst1",
Vst2 => "vst2",
Vst3 => "vst3",
Vst4 => "vst4",
Vstmdb => "vstmdb",
Vstmia => "vstmia",
Vstr => "vstr",
Vsub => "vsub",
Vsubhn => "vsubhn",
Vsubl => "vsubl",
Vsubw => "vsubw",
Vsudot => "vsudot",
Vswp => "vswp",
Vtbl => "vtbl",
Vtbx => "vtbx",
Vtrn => "vtrn",
Vtst => "vtst",
Vudot => "vudot",
Vummla => "vummla",
Vusdot => "vusdot",
Vusmmla => "vusmmla",
Vuzp => "vuzp",
Vzip => "vzip",
Vins => "vins",
Vmovx => "vmovx",
Aesd => "aesd",
Aese => "aese",
Aesimc => "aesimc",
Aesmc => "aesmc",
Sha1c => "sha1c",
Sha1h => "sha1h",
Sha1m => "sha1m",
Sha1p => "sha1p",
Sha1su0 => "sha1su0",
Sha1su1 => "sha1su1",
Sha256h => "sha256h",
Sha256h2 => "sha256h2",
Sha256su0 => "sha256su0",
Sha256su1 => "sha256su1", Vfmab => "vfmab", Vfmat => "vfmat",
Qadd => "qadd",
Qsub => "qsub",
Qdadd => "qdadd",
Qdsub => "qdsub",
Sadd16 => "sadd16",
Sasx => "sasx",
Ssax => "ssax",
Ssub16 => "ssub16",
Sadd8 => "sadd8",
Ssub8 => "ssub8",
Qadd16 => "qadd16",
Qasx => "qasx",
Qsax => "qsax",
Qsub16 => "qsub16",
Qadd8 => "qadd8",
Qsub8 => "qsub8",
Shadd16 => "shadd16",
Shasx => "shasx",
Shsax => "shsax",
Shsub16 => "shsub16",
Shadd8 => "shadd8",
Shsub8 => "shsub8",
Uadd16 => "uadd16",
Uasx => "uasx",
Usax => "usax",
Usub16 => "usub16",
Uadd8 => "uadd8",
Usub8 => "usub8",
Uqadd16 => "uqadd16",
Uqasx => "uqasx",
Uqsax => "uqsax",
Uqsub16 => "uqsub16",
Uqadd8 => "uqadd8",
Uqsub8 => "uqsub8",
Uhadd16 => "uhadd16",
Uhasx => "uhasx",
Uhsax => "uhsax",
Uhsub16 => "uhsub16",
Uhadd8 => "uhadd8",
Uhsub8 => "uhsub8",
Ssat => "ssat",
Usat => "usat",
Ssat16 => "ssat16",
Usat16 => "usat16",
Pkhbt => "pkhbt",
Pkhtb => "pkhtb",
Sel => "sel",
Sxtab => "sxtab",
Sxtah => "sxtah",
Sxtab16 => "sxtab16",
Uxtab => "uxtab",
Uxtah => "uxtah",
Uxtab16 => "uxtab16",
Sxtb16 => "sxtb16",
Uxtb16 => "uxtb16",
Smlabb => "smlabb",
Smlabt => "smlabt",
Smlatb => "smlatb",
Smlatt => "smlatt",
Smlawb => "smlawb",
Smlawt => "smlawt",
Smulbb => "smulbb",
Smulbt => "smulbt",
Smultb => "smultb",
Smultt => "smultt",
Smulwb => "smulwb",
Smulwt => "smulwt",
Smlalbb => "smlalbb",
Smlalbt => "smlalbt",
Smlaltb => "smlaltb",
Smlaltt => "smlaltt",
Smlad => "smlad",
Smladx => "smladx",
Smlsd => "smlsd",
Smlsdx => "smlsdx",
Smlald => "smlald",
Smlaldx => "smlaldx",
Smlsld => "smlsld",
Smlsldx => "smlsldx",
Smuad => "smuad",
Smuadx => "smuadx",
Smusd => "smusd",
Smusdx => "smusdx",
Smmla => "smmla",
Smmlar => "smmlar",
Smmls => "smmls",
Smmlsr => "smmlsr",
Smmul => "smmul",
Smmulr => "smmulr",
Usad8 => "usad8",
Usada8 => "usada8",
Tbb => "tbb",
Tbh => "tbh"
 ,Hlt => "hlt", Ssbb => "ssbb", Pssbb => "pssbb", Sb => "sb", Esb => "esb", Csdb => "csdb",
 Umaal => "umaal", Orn => "orn", Strht => "strht", Ldrht => "ldrht", Ldrsbt => "ldrsbt", Ldrsht => "ldrsht",
 Crc32b => "crc32b", Crc32h => "crc32h", Crc32w => "crc32w", Crc32cb => "crc32cb", Crc32ch => "crc32ch", Crc32cw => "crc32cw",
 Setpan => "setpan", Tsb => "tsb", Clrbhb => "clrbhb", Dcps1 => "dcps1", Dcps2 => "dcps2", Dcps3 => "dcps3",
 Fldmdbx => "fldmdbx", Fldmiax => "fldmiax", Fstmdbx => "fstmdbx", Fstmiax => "fstmiax",
 Pac=>"pac",Pacbti=>"pacbti",Aut=>"aut",Bti=>"bti",Pacg=>"pacg",Autg=>"autg",Bxaut=>"bxaut",Vscclrm=>"vscclrm",
Sg => "sg",
Bxns => "bxns",
Blxns => "blxns",
Tt => "tt",
Ttt => "ttt",
Tta => "tta",
Ttat => "ttat",
Clrm => "clrm",
Bf => "bf",
Bfx => "bfx",
Bfl => "bfl",
Bflx => "bflx",
Bfcsel => "bfcsel",
Csel => "csel",
Csinc => "csinc",
Csinv => "csinv",
Csneg => "csneg",
Cinc => "cinc",
Cinv => "cinv",
Cneg => "cneg",
Cset => "cset",
Csetm => "csetm",
Dls => "dls",
Wls => "wls",
Le => "le",
Asrl => "asrl",
Lsll => "lsll",
Lsrl => "lsrl",
Sqrshr => "sqrshr",
Sqrshrl => "sqrshrl",
Sqshl => "sqshl",
Sqshll => "sqshll",
Srshr => "srshr",
Srshrl => "srshrl",
Uqrshl => "uqrshl",
Uqrshll => "uqrshll",
Uqshl => "uqshl",
Uqshll => "uqshll",
Urshr => "urshr",
Urshrl => "urshrl",
Vabav => "vabav",
Vadc => "vadc",
Vadci => "vadci",
Vaddlv => "vaddlv",
Vaddlva => "vaddlva",
Vaddv => "vaddv",
Vaddva => "vaddva",
Vbrsr => "vbrsr",
Vcmul => "vcmul",
Vctp => "vctp",
Vddup => "vddup",
Vdwdup => "vdwdup",
Vfmas => "vfmas",
Vhcadd => "vhcadd",
Vidup => "vidup",
Viwdup => "viwdup",
Vld20 => "vld20",
Vld21 => "vld21",
Vld40 => "vld40",
Vld41 => "vld41",
Vld42 => "vld42",
Vld43 => "vld43",
Vldrb => "vldrb",
Vldrd => "vldrd",
Vldrh => "vldrh",
Vldrw => "vldrw",
Vmaxa => "vmaxa",
Vmaxav => "vmaxav",
Vmaxnma => "vmaxnma",
Vmaxnmav => "vmaxnmav",
Vmaxnmv => "vmaxnmv",
Vmaxv => "vmaxv",
Vmina => "vmina",
Vminav => "vminav",
Vminnma => "vminnma",
Vminnmav => "vminnmav",
Vminnmv => "vminnmv",
Vminv => "vminv",
Vmladav => "vmladav",
Vmladava => "vmladava",
Vmladavx => "vmladavx",
Vmladavax => "vmladavax",
Vmlaldav => "vmlaldav",
Vmlaldava => "vmlaldava",
Vmlaldavx => "vmlaldavx",
Vmlaldavax => "vmlaldavax",
Vmlalv => "vmlalv",
Vmlalva => "vmlalva",
Vmlas => "vmlas",
Vmlav => "vmlav",
Vmlava => "vmlava",
Vmlsdav => "vmlsdav",
Vmlsdava => "vmlsdava",
Vmlsdavx => "vmlsdavx",
Vmlsdavax => "vmlsdavax",
Vmlsldav => "vmlsldav",
Vmlsldava => "vmlsldava",
Vmlsldavx => "vmlsldavx",
Vmlsldavax => "vmlsldavax",
Vmovlb => "vmovlb",
Vmovlt => "vmovlt",
Vmovnb => "vmovnb",
Vmovnt => "vmovnt",
Vmullb => "vmullb",
Vmullt => "vmullt",
Vmulh => "vmulh",
Vpnot => "vpnot",
Vpsel => "vpsel",
Vpst => "vpst",
Vpt => "vpt",
Vqdmladh => "vqdmladh",
Vqdmladhx => "vqdmladhx",
Vqdmlah => "vqdmlah",
Vqdmlash => "vqdmlash",
Vqdmlsdh => "vqdmlsdh",
Vqdmlsdhx => "vqdmlsdhx",
Vqdmullb => "vqdmullb",
Vqdmullt => "vqdmullt",
Vqmovnb => "vqmovnb",
Vqmovnt => "vqmovnt",
Vqmovunb => "vqmovunb",
Vqmovunt => "vqmovunt",
Vqrdmladh => "vqrdmladh",
Vqrdmladhx => "vqrdmladhx",
Vqrdmlash => "vqrdmlash",
Vqrdmlsdh => "vqrdmlsdh",
Vqrdmlsdhx => "vqrdmlsdhx",
Vqrshrnb => "vqrshrnb",
Vqrshrnt => "vqrshrnt",
Vqrshrunb => "vqrshrunb",
Vqrshrunt => "vqrshrunt",
Vqshrnb => "vqshrnb",
Vqshrnt => "vqshrnt",
Vqshrunb => "vqshrunb",
Vqshrunt => "vqshrunt",
Vrmlaldavh => "vrmlaldavh",
Vrmlaldavha => "vrmlaldavha",
Vrmlaldavhx => "vrmlaldavhx",
Vrmlaldavhax => "vrmlaldavhax",
Vrmlalvh => "vrmlalvh",
Vrmlalvha => "vrmlalvha",
Vrmlsldavh => "vrmlsldavh",
Vrmlsldavha => "vrmlsldavha",
Vrmlsldavhx => "vrmlsldavhx",
Vrmlsldavhax => "vrmlsldavhax",
Vrmulh => "vrmulh",
Vrshrnb => "vrshrnb",
Vrshrnt => "vrshrnt",
Vsbc => "vsbc",
Vsbci => "vsbci",
Vshlc => "vshlc",
Vshllb => "vshllb",
Vshllt => "vshllt",
Vshrnb => "vshrnb",
Vshrnt => "vshrnt",
Vst20 => "vst20",
Vst21 => "vst21",
Vst40 => "vst40",
Vst41 => "vst41",
Vst42 => "vst42",
Vst43 => "vst43",
Vstrb => "vstrb",
Vstrd => "vstrd",
Vstrh => "vstrh",
Vstrw => "vstrw",
Dlstp => "dlstp",
Letp => "letp",
Lctp => "lctp",
Wlstp => "wlstp",
Dfb => "dfb",
Enterx => "enterx",
Leavex => "leavex",
Vlldm => "vlldm",
Vlstm => "vlstm",
Addw => "addw",
Subw => "subw"
}

pub const MAX_OPERANDS: usize = 8;

/// A self-contained instruction with architecture-correct length and address.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Instruction {
    pub(crate) mnemonic: Mnemonic,
    pub(crate) operands: [Operand; MAX_OPERANDS],
    pub(crate) op_count: u8,
    pub(crate) condition: Condition,
    pub(crate) set_flags: bool,
    pub(crate) immediate_carry: ImmediateCarry,
    pub(crate) vector_predicate: VectorPredicate,
    pub(crate) vpt_mask: u8,
    pub(crate) isa: Isa,
    pub(crate) len: u8,
    pub(crate) ip: u32,
    pub(crate) word: u32,
    pub(crate) it_mask: u8,
    pub(crate) in_it: bool,
    pub(crate) last_in_it: bool,
    pub(crate) profile: Profile,
    pub(crate) vector_suffix: &'static str,
    pub(crate) modified: bool,
}

impl Default for Instruction {
    fn default() -> Self {
        Self {
            mnemonic: Mnemonic::Invalid,
            operands: [Operand::None; MAX_OPERANDS],
            op_count: 0,
            condition: Condition::Al,
            set_flags: false,
            immediate_carry: ImmediateCarry::Unspecified,
            vector_predicate: VectorPredicate::None,
            vpt_mask: 0,
            isa: Isa::Arm,
            len: 4,
            ip: 0,
            word: 0,
            it_mask: 0,
            in_it: false,
            last_in_it: false,
            profile: Profile::Application,
            vector_suffix: "",
            modified: false,
        }
    }
}

impl Instruction {
    /// Construct an instruction from semantics. Thumb defaults to wide (4
    /// bytes); choose a narrow form explicitly with `set_len(2)`.
    pub fn new(isa: Isa, mnemonic: Mnemonic, ip: u32) -> Self {
        Self {
            isa,
            mnemonic,
            ip,
            set_flags: matches!(
                mnemonic,
                Mnemonic::Cmp | Mnemonic::Cmn | Mnemonic::Tst | Mnemonic::Teq
            ),
            ..Self::default()
        }
    }
    pub const fn profile(&self) -> Profile {
        self.profile
    }
    pub const fn in_it_block(&self) -> bool {
        self.in_it
    }
    pub const fn last_in_it(&self) -> bool {
        self.last_in_it
    }
    pub fn set_last_in_it(&mut self, last: bool) {
        self.last_in_it = last;
        self.modified = true;
    }
    pub const fn it_mask(&self) -> u8 {
        self.it_mask
    }
    pub fn set_it_mask(&mut self, mask: u8) -> bool {
        if mask > 15 {
            return false;
        }
        self.it_mask = mask;
        self.modified = true;
        true
    }
    pub const fn vector_suffix(&self) -> &'static str {
        self.vector_suffix
    }
    pub const fn vector_predicate(&self) -> VectorPredicate {
        self.vector_predicate
    }
    pub fn set_vector_predicate(&mut self, predicate: VectorPredicate) {
        self.vector_predicate = predicate;
        self.modified = true;
    }
    pub const fn vpt_mask(&self) -> u8 {
        self.vpt_mask
    }
    pub fn set_vpt_mask(&mut self, mask: u8) -> bool {
        if mask > 15 {
            return false;
        }
        self.vpt_mask = mask;
        self.modified = true;
        true
    }
    pub fn set_vector_suffix(&mut self, suffix: &'static str) {
        self.vector_suffix = suffix;
        self.modified = true;
    }
    pub fn set_profile(&mut self, profile: Profile) {
        self.profile = profile;
        self.modified = true;
    }
    pub fn set_in_it_block(&mut self, in_it: bool) {
        self.in_it = in_it;
        self.modified = true;
    }
    pub fn set_mnemonic(&mut self, mnemonic: Mnemonic) {
        self.mnemonic = mnemonic;
        self.modified = true;
    }
    pub fn set_flags(&mut self, sets_flags: bool) {
        self.set_flags = sets_flags;
        self.modified = true;
    }
    pub fn set_len(&mut self, length: usize) -> bool {
        if length != 4 && !(self.isa == Isa::Thumb && length == 2) {
            return false;
        }
        self.len = length as u8;
        self.modified = true;
        true
    }
    pub const fn is_modified(&self) -> bool {
        self.modified
    }
    pub fn set_op(&mut self, index: usize, op: Operand) -> bool {
        if index >= self.op_count() {
            return false;
        }
        self.operands[index] = op;
        self.modified = true;
        true
    }
    pub fn push_op(&mut self, op: Operand) -> bool {
        if self.op_count() >= MAX_OPERANDS {
            return false;
        }
        self.operands[self.op_count()] = op;
        self.op_count += 1;
        self.modified = true;
        true
    }
    pub fn set_op_count(&mut self, count: usize) -> bool {
        if count > MAX_OPERANDS {
            return false;
        }
        let old = self.op_count();
        for op in &mut self.operands[count.min(old)..count.max(old)] {
            *op = Operand::None;
        }
        self.op_count = count as u8;
        self.modified = true;
        true
    }
    pub fn set_op_register(&mut self, index: usize, register: Register) -> bool {
        let old = match self.op(index) {
            Operand::Register(r)
            | Operand::WritebackRegister(r)
            | Operand::ShiftedRegister(r, _)
            | Operand::VectorRegister { reg: r, .. } => r,
            _ => return false,
        };
        if old.class() != register.class() || old.width_bits() != register.width_bits() {
            return false;
        }
        self.set_op_register_unchecked(index, register)
    }
    pub fn set_op_register_unchecked(&mut self, index: usize, register: Register) -> bool {
        let op = match self.op(index) {
            Operand::Register(_) => Operand::Register(register),
            Operand::WritebackRegister(_) => Operand::WritebackRegister(register),
            Operand::ShiftedRegister(_, s) => Operand::ShiftedRegister(register, s),
            Operand::VectorRegister {
                element,
                lanes,
                lane,
                ..
            } => Operand::VectorRegister {
                reg: register,
                element,
                lanes,
                lane,
            },
            _ => return false,
        };
        self.set_op(index, op)
    }
    pub fn set_op_immediate(&mut self, index: usize, value: u64) -> bool {
        let op = match self.op(index) {
            Operand::Immediate(_) if value <= u32::MAX as u64 => Operand::Immediate(value as u32),
            Operand::Immediate64(_) => Operand::Immediate64(value),
            _ => return false,
        };
        self.set_op(index, op)
    }
    pub fn set_near_branch_target(&mut self, value: u32) -> bool {
        if matches!(
            self.mnemonic,
            Mnemonic::Bf | Mnemonic::Bfl | Mnemonic::Bfcsel
        ) {
            return self.set_op(1, Operand::Label(value));
        }
        if matches!(self.mnemonic, Mnemonic::Bfx | Mnemonic::Bflx) {
            return false;
        }
        for n in 0..self.op_count() {
            if matches!(self.operands[n], Operand::Label(_)) {
                return self.set_op(n, Operand::Label(value));
            }
        }
        false
    }
    pub fn set_condition(&mut self, condition: Condition) -> bool {
        if condition == Condition::Nv {
            return false;
        }
        self.condition = condition;
        self.modified = true;
        true
    }
    pub fn set_memory_base(&mut self, base: Register) -> bool {
        if !matches!(base.class(), RegisterClass::General | RegisterClass::Vector) {
            return false;
        }
        for n in 0..self.op_count() {
            match self.operands[n] {
                Operand::Memory(mut m) if base.class() == RegisterClass::General => {
                    m.base = base;
                    return self.set_op(n, Operand::Memory(m));
                }
                Operand::VectorMemory {
                    index,
                    writeback,
                    alignment,
                    ..
                } if base.class() == RegisterClass::General => {
                    return self.set_op(
                        n,
                        Operand::VectorMemory {
                            base,
                            index,
                            writeback,
                            alignment,
                        },
                    )
                }
                Operand::MveMemory(mut m) => {
                    m.base = base;
                    return self.set_op(n, Operand::MveMemory(m));
                }
                _ => {}
            }
        }
        false
    }
    pub fn set_memory_index(&mut self, index: Register) -> bool {
        if !matches!(
            index.class(),
            RegisterClass::General | RegisterClass::Vector
        ) {
            return false;
        }
        for n in 0..self.op_count() {
            match self.operands[n] {
                Operand::Memory(mut m)
                    if m.index.is_some() && index.class() == RegisterClass::General =>
                {
                    m.index = Some(index);
                    return self.set_op(n, Operand::Memory(m));
                }
                Operand::VectorMemory {
                    base,
                    index: Some(_),
                    writeback,
                    alignment,
                } if index.class() == RegisterClass::General => {
                    return self.set_op(
                        n,
                        Operand::VectorMemory {
                            base,
                            index: Some(index),
                            writeback,
                            alignment,
                        },
                    )
                }
                Operand::MveMemory(mut m) if m.index.is_some() => {
                    m.index = Some(index);
                    return self.set_op(n, Operand::MveMemory(m));
                }
                _ => {}
            }
        }
        false
    }
    pub fn set_memory_displacement64(&mut self, value: i64) -> bool {
        let Ok(value) = i32::try_from(value) else {
            return false;
        };
        for n in 0..self.op_count() {
            if let Operand::MveMemory(mut m) = self.operands[n] {
                m.displacement = value;
                return self.set_op(n, Operand::MveMemory(m));
            } else if let Operand::Memory(mut m) = self.operands[n] {
                if m.index.is_some() {
                    return false;
                }
                m.displacement = value;
                return self.set_op(n, Operand::Memory(m));
            }
        }
        false
    }
    pub fn set_ip(&mut self, ip: u32) {
        self.ip = ip;
        self.modified = true;
    }
    pub fn relocate(&mut self, ip: u32) {
        let delta = ip.wrapping_sub(self.ip);
        for op in &mut self.operands {
            if let Operand::Label(label) = op {
                *label = label.wrapping_add(delta);
            }
        }
        self.set_ip(ip);
    }
    pub fn encode(&self) -> Result<u32, crate::EncodeError> {
        encode::encode(self)
    }
    pub fn encode_bytes(
        &self,
        endianness: Endianness,
    ) -> Result<EncodedInstruction, crate::EncodeError> {
        encode::encode_bytes(self, endianness)
    }
    pub fn re_encode(&mut self) -> Result<u32, crate::EncodeError> {
        let word = self.encode()?;
        self.word = word;
        self.modified = false;
        Ok(word)
    }
    pub const fn mnemonic(&self) -> Mnemonic {
        self.mnemonic
    }
    pub const fn is_invalid(&self) -> bool {
        matches!(self.mnemonic, Mnemonic::Invalid)
    }
    pub const fn isa(&self) -> Isa {
        self.isa
    }
    pub const fn len(&self) -> usize {
        self.len as usize
    }
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }
    pub const fn ip(&self) -> u32 {
        self.ip
    }
    pub const fn next_ip(&self) -> u32 {
        self.ip.wrapping_add(self.len as u32)
    }
    /// ARM word, Thumb halfword, or Thumb-2 first halfword in bits 31:16.
    pub const fn word(&self) -> u32 {
        self.word
    }
    pub const fn condition(&self) -> Condition {
        self.condition
    }
    pub const fn sets_flags(&self) -> bool {
        self.set_flags
    }
    pub const fn immediate_carry(&self) -> ImmediateCarry {
        self.immediate_carry
    }
    pub fn set_immediate_carry(&mut self, carry: ImmediateCarry) {
        self.immediate_carry = carry;
        self.modified = true;
    }
    pub(crate) fn decode_immediate_carry(&mut self) {
        if !self.set_flags
            || !matches!(
                self.mnemonic,
                Mnemonic::And
                    | Mnemonic::Eor
                    | Mnemonic::Orr
                    | Mnemonic::Orn
                    | Mnemonic::Bic
                    | Mnemonic::Mov
                    | Mnemonic::Mvn
                    | Mnemonic::Tst
                    | Mnemonic::Teq
            )
            || !self
                .operands()
                .iter()
                .any(|o| matches!(o, Operand::Immediate(_)))
        {
            return;
        }
        let preserve = if self.isa == Isa::Arm {
            self.word & 0x0200_0000 == 0 || self.word & 0xf00 == 0
        } else if self.len == 2 {
            true
        } else {
            // Thumb modified immediates preserve carry when imm12[11:10]==0.
            self.word & 0x0400_4000 == 0
        };
        self.immediate_carry = if preserve {
            ImmediateCarry::Preserve
        } else {
            let value = self
                .operands()
                .iter()
                .find_map(|o| {
                    if let Operand::Immediate(v) = o {
                        Some(*v)
                    } else {
                        None
                    }
                })
                .unwrap_or(0);
            if value & 0x8000_0000 == 0 {
                ImmediateCarry::Clear
            } else {
                ImmediateCarry::Set
            }
        };
    }
    pub const fn op_count(&self) -> usize {
        self.op_count as usize
    }
    pub fn op(&self, index: usize) -> Operand {
        self.operands.get(index).copied().unwrap_or(Operand::None)
    }
    pub fn operands(&self) -> &[Operand] {
        &self.operands[..self.op_count()]
    }
    pub fn near_branch_target(&self) -> Option<u32> {
        if matches!(
            self.mnemonic,
            Mnemonic::Bf | Mnemonic::Bfl | Mnemonic::Bfcsel
        ) {
            return if let Operand::Label(target) = self.op(1) {
                Some(target)
            } else {
                None
            };
        }
        if matches!(self.mnemonic, Mnemonic::Bfx | Mnemonic::Bflx) {
            return None;
        }
        self.operands().iter().find_map(|op| {
            if let Operand::Label(v) = op {
                Some(*v)
            } else {
                None
            }
        })
    }
    pub fn flow_control(&self) -> FlowControl {
        use Mnemonic::*;
        match self.mnemonic {
            Bl => FlowControl::Call,
            Blx if matches!(self.op(0), Operand::Label(_)) => FlowControl::Call,
            Blx => FlowControl::IndirectCall,
            Blxns => FlowControl::IndirectCall,
            Bxns if self.op(0) == Operand::Register(Register::Lr) => FlowControl::Return,
            Bxns => FlowControl::IndirectBranch,
            Wls | Wlstp => FlowControl::ConditionalBranch,
            Le if self.op_count() == 1 => FlowControl::UnconditionalBranch,
            Le | Letp => FlowControl::ConditionalBranch,
            B if self.condition != Condition::Al => FlowControl::ConditionalBranch,
            B => FlowControl::UnconditionalBranch,
            Cbz | Cbnz => FlowControl::ConditionalBranch,
            Bx if self.op(0) == Operand::Register(Register::Lr) => FlowControl::Return,
            Bx => FlowControl::IndirectBranch,
            Bxj => FlowControl::IndirectBranch,
            Tbb | Tbh => FlowControl::IndirectBranch,
            Eret | Rfeia | Rfeib | Rfeda | Rfedb => FlowControl::Return,
            Sub if self.set_flags
                && self.op(0) == Operand::Register(Register::Pc)
                && self.op(1) == Operand::Register(Register::Lr) =>
            {
                FlowControl::Return
            }
            Hvc | Smc | Hlt | Dcps1 | Dcps2 | Dcps3 => FlowControl::Exception,
            Pop if matches!(self.op(0), Operand::RegisterList(mask) if mask & 0x8000 != 0) => {
                FlowControl::Return
            }
            Svc | Bkpt | Udf => FlowControl::Exception,
            Ldmia | Ldmib | Ldmda | Ldmdb if matches!(self.op(1), Operand::UserRegisterList(mask) if mask & 0x8000 != 0) => {
                FlowControl::Return
            }
            Ldmia | Ldmib | Ldmda | Ldmdb if matches!(self.op(1), Operand::RegisterList(mask) if mask & 0x8000 != 0) => {
                FlowControl::IndirectBranch
            }
            Mov if self.op(0) == Operand::Register(Register::Pc)
                && self.op(1) == Operand::Register(Register::Lr) =>
            {
                FlowControl::Return
            }
            _ if self.op(0) == Operand::Register(Register::Pc)
                && !matches!(
                    self.mnemonic,
                    Cmp | Cmn | Tst | Teq | Str | Strb | Strh | Strd | Strt | Strbt
                ) =>
            {
                FlowControl::IndirectBranch
            }
            _ => FlowControl::Next,
        }
    }
    pub(crate) fn build(&mut self, mnemonic: Mnemonic, ops: &[Operand]) {
        self.mnemonic = mnemonic;
        self.op_count = ops.len() as u8;
        self.operands[..ops.len()].copy_from_slice(ops);
    }
}

/// Streaming decoder. `ip` is a 32-bit architectural address; it wraps on
/// overflow. Thumb PC-relative data uses aligned `ip + 4`; ARM uses `ip + 8`.
#[derive(Debug, Clone)]
pub struct Decoder<'a> {
    data: &'a [u8],
    pos: usize,
    ip: u32,
    options: DecoderOptions,
    last_error: DecodeError,
    it_state: u8,
    vpt_state: u8,
}

/// A cursor snapshot that preserves Thumb IT state. Restore only against the
/// same byte stream and options; use `set_position` for an independent seek.
#[derive(Debug, Clone, Copy)]
pub struct DecoderState {
    pos: usize,
    ip: u32,
    it_state: u8,
    vpt_state: u8,
}

impl<'a> Decoder<'a> {
    pub fn new(data: &'a [u8], ip: u32, options: DecoderOptions) -> Self {
        Self {
            data,
            pos: 0,
            ip,
            options,
            last_error: DecodeError::None,
            it_state: 0,
            vpt_state: 0,
        }
    }
    fn halfword(&self, bytes: &[u8]) -> u16 {
        match self.options.endianness {
            Endianness::Little => u16::from_le_bytes([bytes[0], bytes[1]]),
            Endianness::Big => u16::from_be_bytes([bytes[0], bytes[1]]),
        }
    }
    fn next_len(&self) -> Option<usize> {
        let rest = self.data.get(self.pos..)?;
        let len = match self.options.isa {
            Isa::Arm => 4,
            Isa::Thumb => {
                if rest.len() < 2 {
                    return None;
                }
                if self.halfword(rest) >> 11 >= 0b11101 {
                    4
                } else {
                    2
                }
            }
        };
        (rest.len() >= len).then_some(len)
    }
    pub fn can_decode(&self) -> bool {
        self.next_len().is_some()
    }
    pub fn decode(&mut self) -> Instruction {
        let mut out = Instruction::default();
        self.decode_into(&mut out);
        out
    }
    pub fn decode_into(&mut self, out: &mut Instruction) {
        *out = Instruction {
            isa: self.options.isa,
            profile: self.options.profile,
            ip: self.ip,
            len: 0,
            ..Instruction::default()
        };
        let Some(len) = self.next_len() else {
            self.last_error = DecodeError::EndOfInstruction;
            return;
        };
        let bytes = &self.data[self.pos..self.pos + len];
        out.len = len as u8;
        match self.options.isa {
            Isa::Arm => {
                out.word = match self.options.endianness {
                    Endianness::Little => {
                        u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
                    }
                    Endianness::Big => u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
                };
                if !vector::arm(out) && !system::arm(out) && !dsp::arm(out) && !base_extra::arm(out)
                {
                    decode::arm(out);
                }
            }
            Isa::Thumb => {
                let first = self.halfword(bytes);
                out.word = if len == 4 {
                    ((first as u32) << 16) | self.halfword(&bytes[2..]) as u32
                } else {
                    first as u32
                };
                let in_it = self.it_state != 0;
                out.in_it = in_it;
                out.last_in_it = in_it && self.it_state & 7 == 0;
                if self.vpt_state != 0 {
                    out.vector_predicate = if self.vpt_state & 16 != 0 {
                        VectorPredicate::Then
                    } else {
                        VectorPredicate::Else
                    };
                }
                if in_it {
                    out.condition = Condition::from_bits(self.it_state >> 4);
                }
                if len == 2 {
                    if !m_profile::thumb16(out)
                        && !system::thumb16(out)
                        && !base_extra::thumb16(out)
                    {
                        decode::thumb16(out, in_it);
                    }
                } else {
                    if !cde::thumb32(out)
                        && !m_profile_branch::thumb32(out)
                        && !m_profile::thumb32(out)
                        && !m_profile_fp::thumb32(out)
                        && !shared_fp::thumb32(out)
                        && !mve::thumb32(out)
                        && !vector::thumb32(out)
                        && !system::thumb32(out)
                        && !dsp::thumb32(out)
                        && !base_extra::thumb32(out)
                    {
                        decode::thumb32(out);
                    }
                }
                if in_it {
                    if out.mnemonic == Mnemonic::It {
                        out.mnemonic = Mnemonic::Invalid;
                    }
                    if self.it_state & 7 == 0 {
                        self.it_state = 0;
                    } else {
                        self.it_state = (self.it_state & 0xe0) | ((self.it_state << 1) & 0x1f);
                    }
                } else if out.mnemonic == Mnemonic::It {
                    self.it_state = ((out.condition as u8) << 4) | out.it_mask;
                    out.condition = Condition::Al;
                }
                if self.vpt_state != 0 {
                    if matches!(out.mnemonic, Mnemonic::Vpt | Mnemonic::Vpst)
                        || out.mnemonic != Mnemonic::Bkpt
                            && !mve::is_vpt_compatible(out)
                            && !cde::is_vpt_compatible(out)
                    {
                        out.mnemonic = Mnemonic::Invalid;
                    }
                    if self.vpt_state & 7 == 0 {
                        self.vpt_state = 0;
                    } else {
                        let predicate =
                            (self.vpt_state & 16) ^ if self.vpt_state & 8 != 0 { 16 } else { 0 };
                        self.vpt_state = predicate | ((self.vpt_state << 1) & 15);
                    }
                } else if matches!(out.mnemonic, Mnemonic::Vpt | Mnemonic::Vpst) {
                    if in_it || out.vpt_mask == 0 {
                        out.mnemonic = Mnemonic::Invalid;
                    } else {
                        self.vpt_state = 16 | out.vpt_mask;
                    }
                }
            }
        }
        out.decode_immediate_carry();
        if self.options.profile == Profile::RealTime {
            if out.mnemonic == Mnemonic::Dsb && out.op(0) == Operand::BarrierOption(12) {
                out.build(Mnemonic::Dfb, &[]);
            }
            if matches!(out.mnemonic, Mnemonic::Smc | Mnemonic::Dcps3)
                || out.operands().iter().any(|o| {
                    matches!(
                        o,
                        Operand::SystemRegister(SystemRegister::Banked {
                            encoding: 28 | 29,
                            ..
                        })
                    )
                })
            {
                out.mnemonic = Mnemonic::Invalid;
            }
        }
        if self.options.profile == Profile::Microcontroller
            && (!profile_guard::allows(
                out.word,
                out.len(),
                out.in_it,
                out.last_in_it,
                out.vector_predicate != VectorPredicate::None,
            ) || mve::required_features(out).is_none()
                && vector::is_advanced_simd(out)
                && !shared_fp::requires_mve_or_vfp(out))
        {
            out.mnemonic = Mnemonic::Invalid;
        }
        if self.options.profile == Profile::Microcontroller && self.options.isa == Isa::Arm {
            out.mnemonic = Mnemonic::Invalid;
        }
        if !out.is_invalid() && !out.is_supported_by(self.options.features) {
            out.mnemonic = Mnemonic::Invalid;
        }
        self.last_error = if out.is_invalid() {
            DecodeError::Unmatched
        } else {
            DecodeError::None
        };
        self.pos += len;
        self.ip = self.ip.wrapping_add(len as u32);
    }
    pub fn position(&self) -> usize {
        self.pos
    }
    pub fn ip(&self) -> u32 {
        self.ip
    }
    pub fn options(&self) -> DecoderOptions {
        self.options
    }
    pub fn last_error(&self) -> DecodeError {
        self.last_error
    }
    pub fn state(&self) -> DecoderState {
        DecoderState {
            pos: self.pos,
            ip: self.ip,
            it_state: self.it_state,
            vpt_state: self.vpt_state,
        }
    }
    pub fn restore_state(&mut self, state: DecoderState) {
        self.pos = state.pos;
        self.ip = state.ip;
        self.it_state = state.it_state;
        self.vpt_state = state.vpt_state;
        self.last_error = DecodeError::None;
    }
    /// Seeking resets IT state, even when the position is unchanged.
    pub fn set_position(&mut self, pos: usize) {
        self.ip = self.ip.wrapping_add(pos.wrapping_sub(self.pos) as u32);
        self.pos = pos;
        self.it_state = 0;
        self.vpt_state = 0;
    }
    pub fn set_ip(&mut self, ip: u32) {
        self.ip = ip;
        self.it_state = 0;
        self.vpt_state = 0;
    }
}

impl Iterator for Decoder<'_> {
    type Item = Instruction;
    fn next(&mut self) -> Option<Self::Item> {
        self.can_decode().then(|| self.decode())
    }
}
