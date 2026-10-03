//! Integer DSP, saturation, parallel arithmetic and table branches.
//!
//! Fixed opcode/field descriptions are derived from Arm's BSD 3-clause
//! AARCHMRS 2026-03, build 751. See docs/AARCH32_COVERAGE.md for provenance
//! and the full copyright notice, license conditions and disclaimer.

use super::{
    IndexMode, Instruction, Isa, MemoryOperand, Mnemonic as M, Operand as O, Register as R,
    RegisterClass, Shift, ShiftKind as S,
};
use crate::{Condition, EncodeError};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Registers,
    Saturate,
    SignedSaturate,
    SaturateAsr,
    SignedSaturateAsr,
    Rotate,
    PackLsl,
    PackAsr,
    TableByte,
    TableHalf,
}

#[derive(Clone, Copy)]
struct Row {
    mnemonic: M,
    isa: Isa,
    mask: u32,
    bits: u32,
    kind: Kind,
    registers: [u8; 4],
    count: u8,
    immediate: u8,
    immediate_width: u8,
    shift: u8,
    shift_low: u8,
}

macro_rules! row {
    ($m:ident,$isa:ident,$mask:expr,$bits:expr,$kind:ident,$regs:expr,$count:expr,$imm:expr,$width:expr,$shift:expr,$low:expr) => {
        Row {
            mnemonic: M::$m,
            isa: Isa::$isa,
            mask: $mask,
            bits: $bits,
            kind: Kind::$kind,
            registers: $regs,
            count: $count,
            immediate: $imm,
            immediate_width: $width,
            shift: $shift,
            shift_low: $low,
        }
    };
}

// TABLE_START
#[rustfmt::skip]
const ROWS: &[Row] = &[
    row!(Sxtb16,Arm,0x0fff03f0,0x068f0070,Rotate,[12,0,255,255],2,255,0,10,255),
    row!(Sxtb,Arm,0x0fff03f0,0x06af0070,Rotate,[12,0,255,255],2,255,0,10,255),
    row!(Sxth,Arm,0x0fff03f0,0x06bf0070,Rotate,[12,0,255,255],2,255,0,10,255),
    row!(Uxtb16,Arm,0x0fff03f0,0x06cf0070,Rotate,[12,0,255,255],2,255,0,10,255),
    row!(Uxtb,Arm,0x0fff03f0,0x06ef0070,Rotate,[12,0,255,255],2,255,0,10,255),
    row!(Uxth,Arm,0x0fff03f0,0x06ff0070,Rotate,[12,0,255,255],2,255,0,10,255),
    row!(Qadd16,Arm,0x0ff00ff0,0x06200f10,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Qadd8,Arm,0x0ff00ff0,0x06200f90,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Qadd,Arm,0x0ff00ff0,0x01000050,Registers,[12,0,16,255],3,255,0,255,255),
    row!(Qasx,Arm,0x0ff00ff0,0x06200f30,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Qdadd,Arm,0x0ff00ff0,0x01400050,Registers,[12,0,16,255],3,255,0,255,255),
    row!(Qdsub,Arm,0x0ff00ff0,0x01600050,Registers,[12,0,16,255],3,255,0,255,255),
    row!(Qsax,Arm,0x0ff00ff0,0x06200f50,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Qsub16,Arm,0x0ff00ff0,0x06200f70,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Qsub8,Arm,0x0ff00ff0,0x06200ff0,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Qsub,Arm,0x0ff00ff0,0x01200050,Registers,[12,0,16,255],3,255,0,255,255),
    row!(Sadd16,Arm,0x0ff00ff0,0x06100f10,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Sadd8,Arm,0x0ff00ff0,0x06100f90,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Sasx,Arm,0x0ff00ff0,0x06100f30,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Sel,Arm,0x0ff00ff0,0x06800fb0,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Shadd16,Arm,0x0ff00ff0,0x06300f10,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Shadd8,Arm,0x0ff00ff0,0x06300f90,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Shasx,Arm,0x0ff00ff0,0x06300f30,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Shsax,Arm,0x0ff00ff0,0x06300f50,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Shsub16,Arm,0x0ff00ff0,0x06300f70,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Shsub8,Arm,0x0ff00ff0,0x06300ff0,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Smmulr,Arm,0x0ff0f0f0,0x0750f030,Registers,[16,0,8,255],3,255,0,255,255),
    row!(Smmul,Arm,0x0ff0f0f0,0x0750f010,Registers,[16,0,8,255],3,255,0,255,255),
    row!(Smuadx,Arm,0x0ff0f0f0,0x0700f030,Registers,[16,0,8,255],3,255,0,255,255),
    row!(Smuad,Arm,0x0ff0f0f0,0x0700f010,Registers,[16,0,8,255],3,255,0,255,255),
    row!(Smulbb,Arm,0x0ff0f0f0,0x01600080,Registers,[16,0,8,255],3,255,0,255,255),
    row!(Smulbt,Arm,0x0ff0f0f0,0x016000c0,Registers,[16,0,8,255],3,255,0,255,255),
    row!(Smultb,Arm,0x0ff0f0f0,0x016000a0,Registers,[16,0,8,255],3,255,0,255,255),
    row!(Smultt,Arm,0x0ff0f0f0,0x016000e0,Registers,[16,0,8,255],3,255,0,255,255),
    row!(Smulwb,Arm,0x0ff0f0f0,0x012000a0,Registers,[16,0,8,255],3,255,0,255,255),
    row!(Smulwt,Arm,0x0ff0f0f0,0x012000e0,Registers,[16,0,8,255],3,255,0,255,255),
    row!(Smusdx,Arm,0x0ff0f0f0,0x0700f070,Registers,[16,0,8,255],3,255,0,255,255),
    row!(Smusd,Arm,0x0ff0f0f0,0x0700f050,Registers,[16,0,8,255],3,255,0,255,255),
    row!(Ssat16,Arm,0x0ff00ff0,0x06a00f30,SignedSaturate,[12,0,255,255],2,16,4,255,255),
    row!(Ssax,Arm,0x0ff00ff0,0x06100f50,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Ssub16,Arm,0x0ff00ff0,0x06100f70,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Ssub8,Arm,0x0ff00ff0,0x06100ff0,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Uadd16,Arm,0x0ff00ff0,0x06500f10,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Uadd8,Arm,0x0ff00ff0,0x06500f90,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Uasx,Arm,0x0ff00ff0,0x06500f30,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Uhadd16,Arm,0x0ff00ff0,0x06700f10,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Uhadd8,Arm,0x0ff00ff0,0x06700f90,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Uhasx,Arm,0x0ff00ff0,0x06700f30,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Uhsax,Arm,0x0ff00ff0,0x06700f50,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Uhsub16,Arm,0x0ff00ff0,0x06700f70,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Uhsub8,Arm,0x0ff00ff0,0x06700ff0,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Uqadd16,Arm,0x0ff00ff0,0x06600f10,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Uqadd8,Arm,0x0ff00ff0,0x06600f90,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Uqasx,Arm,0x0ff00ff0,0x06600f30,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Uqsax,Arm,0x0ff00ff0,0x06600f50,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Uqsub16,Arm,0x0ff00ff0,0x06600f70,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Uqsub8,Arm,0x0ff00ff0,0x06600ff0,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Usad8,Arm,0x0ff0f0f0,0x0780f010,Registers,[16,0,8,255],3,255,0,255,255),
    row!(Usat16,Arm,0x0ff00ff0,0x06e00f30,Saturate,[12,0,255,255],2,16,4,255,255),
    row!(Usax,Arm,0x0ff00ff0,0x06500f50,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Usub16,Arm,0x0ff00ff0,0x06500f70,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Usub8,Arm,0x0ff00ff0,0x06500ff0,Registers,[12,16,0,255],3,255,0,255,255),
    row!(Sxtab16,Arm,0x0ff003f0,0x06800070,Rotate,[12,16,0,255],3,255,0,10,255),
    row!(Sxtab,Arm,0x0ff003f0,0x06a00070,Rotate,[12,16,0,255],3,255,0,10,255),
    row!(Sxtah,Arm,0x0ff003f0,0x06b00070,Rotate,[12,16,0,255],3,255,0,10,255),
    row!(Uxtab16,Arm,0x0ff003f0,0x06c00070,Rotate,[12,16,0,255],3,255,0,10,255),
    row!(Uxtab,Arm,0x0ff003f0,0x06e00070,Rotate,[12,16,0,255],3,255,0,10,255),
    row!(Uxtah,Arm,0x0ff003f0,0x06f00070,Rotate,[12,16,0,255],3,255,0,10,255),
    row!(Smlabb,Arm,0x0ff000f0,0x01000080,Registers,[16,0,8,12],4,255,0,255,255),
    row!(Smlabt,Arm,0x0ff000f0,0x010000c0,Registers,[16,0,8,12],4,255,0,255,255),
    row!(Smladx,Arm,0x0ff000f0,0x07000030,Registers,[16,0,8,12],4,255,0,255,255),
    row!(Smlad,Arm,0x0ff000f0,0x07000010,Registers,[16,0,8,12],4,255,0,255,255),
    row!(Smlalbb,Arm,0x0ff000f0,0x01400080,Registers,[12,16,0,8],4,255,0,255,255),
    row!(Smlalbt,Arm,0x0ff000f0,0x014000c0,Registers,[12,16,0,8],4,255,0,255,255),
    row!(Smlaldx,Arm,0x0ff000f0,0x07400030,Registers,[12,16,0,8],4,255,0,255,255),
    row!(Smlald,Arm,0x0ff000f0,0x07400010,Registers,[12,16,0,8],4,255,0,255,255),
    row!(Smlaltb,Arm,0x0ff000f0,0x014000a0,Registers,[12,16,0,8],4,255,0,255,255),
    row!(Smlaltt,Arm,0x0ff000f0,0x014000e0,Registers,[12,16,0,8],4,255,0,255,255),
    row!(Smlatb,Arm,0x0ff000f0,0x010000a0,Registers,[16,0,8,12],4,255,0,255,255),
    row!(Smlatt,Arm,0x0ff000f0,0x010000e0,Registers,[16,0,8,12],4,255,0,255,255),
    row!(Smlawb,Arm,0x0ff000f0,0x01200080,Registers,[16,0,8,12],4,255,0,255,255),
    row!(Smlawt,Arm,0x0ff000f0,0x012000c0,Registers,[16,0,8,12],4,255,0,255,255),
    row!(Smlsdx,Arm,0x0ff000f0,0x07000070,Registers,[16,0,8,12],4,255,0,255,255),
    row!(Smlsd,Arm,0x0ff000f0,0x07000050,Registers,[16,0,8,12],4,255,0,255,255),
    row!(Smlsldx,Arm,0x0ff000f0,0x07400070,Registers,[12,16,0,8],4,255,0,255,255),
    row!(Smlsld,Arm,0x0ff000f0,0x07400050,Registers,[12,16,0,8],4,255,0,255,255),
    row!(Smmlar,Arm,0x0ff000f0,0x07500030,Registers,[16,0,8,12],4,255,0,255,255),
    row!(Smmla,Arm,0x0ff000f0,0x07500010,Registers,[16,0,8,12],4,255,0,255,255),
    row!(Smmlsr,Arm,0x0ff000f0,0x075000f0,Registers,[16,0,8,12],4,255,0,255,255),
    row!(Smmls,Arm,0x0ff000f0,0x075000d0,Registers,[16,0,8,12],4,255,0,255,255),
    row!(Usada8,Arm,0x0ff000f0,0x07800010,Registers,[16,0,8,12],4,255,0,255,255),
    row!(Pkhbt,Arm,0x0ff00070,0x06800010,PackLsl,[12,16,0,255],3,255,0,7,255),
    row!(Pkhtb,Arm,0x0ff00070,0x06800050,PackAsr,[12,16,0,255],3,255,0,7,255),
    row!(Ssat,Arm,0x0fe00070,0x06a00050,SignedSaturateAsr,[12,0,255,255],2,16,5,7,255),
    row!(Ssat,Arm,0x0fe00070,0x06a00010,SignedSaturate,[12,0,255,255],2,16,5,7,255),
    row!(Usat,Arm,0x0fe00070,0x06e00050,SaturateAsr,[12,0,255,255],2,16,5,7,255),
    row!(Usat,Arm,0x0fe00070,0x06e00010,Saturate,[12,0,255,255],2,16,5,7,255),
    row!(Tbb,Thumb,0xfff0fff0,0xe8d0f000,TableByte,[16,0,255,255],2,255,0,255,255),
    row!(Tbh,Thumb,0xfff0fff0,0xe8d0f010,TableHalf,[16,0,255,255],2,255,0,255,255),
    row!(Sxtb16,Thumb,0xfffff0c0,0xfa2ff080,Rotate,[8,0,255,255],2,255,0,4,255),
    row!(Sxtb,Thumb,0xfffff0c0,0xfa4ff080,Rotate,[8,0,255,255],2,255,0,4,255),
    row!(Sxth,Thumb,0xfffff0c0,0xfa0ff080,Rotate,[8,0,255,255],2,255,0,4,255),
    row!(Uxtb16,Thumb,0xfffff0c0,0xfa3ff080,Rotate,[8,0,255,255],2,255,0,4,255),
    row!(Uxtb,Thumb,0xfffff0c0,0xfa5ff080,Rotate,[8,0,255,255],2,255,0,4,255),
    row!(Uxth,Thumb,0xfffff0c0,0xfa1ff080,Rotate,[8,0,255,255],2,255,0,4,255),
    row!(Qadd16,Thumb,0xfff0f0f0,0xfa90f010,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Qadd8,Thumb,0xfff0f0f0,0xfa80f010,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Qadd,Thumb,0xfff0f0f0,0xfa80f080,Registers,[8,0,16,255],3,255,0,255,255),
    row!(Qasx,Thumb,0xfff0f0f0,0xfaa0f010,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Qdadd,Thumb,0xfff0f0f0,0xfa80f090,Registers,[8,0,16,255],3,255,0,255,255),
    row!(Qdsub,Thumb,0xfff0f0f0,0xfa80f0b0,Registers,[8,0,16,255],3,255,0,255,255),
    row!(Qsax,Thumb,0xfff0f0f0,0xfae0f010,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Qsub16,Thumb,0xfff0f0f0,0xfad0f010,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Qsub8,Thumb,0xfff0f0f0,0xfac0f010,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Qsub,Thumb,0xfff0f0f0,0xfa80f0a0,Registers,[8,0,16,255],3,255,0,255,255),
    row!(Sadd16,Thumb,0xfff0f0f0,0xfa90f000,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Sadd8,Thumb,0xfff0f0f0,0xfa80f000,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Sasx,Thumb,0xfff0f0f0,0xfaa0f000,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Sel,Thumb,0xfff0f0f0,0xfaa0f080,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Shadd16,Thumb,0xfff0f0f0,0xfa90f020,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Shadd8,Thumb,0xfff0f0f0,0xfa80f020,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Shasx,Thumb,0xfff0f0f0,0xfaa0f020,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Shsax,Thumb,0xfff0f0f0,0xfae0f020,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Shsub16,Thumb,0xfff0f0f0,0xfad0f020,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Shsub8,Thumb,0xfff0f0f0,0xfac0f020,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Smmulr,Thumb,0xfff0f0f0,0xfb50f010,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Smmul,Thumb,0xfff0f0f0,0xfb50f000,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Smuadx,Thumb,0xfff0f0f0,0xfb20f010,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Smuad,Thumb,0xfff0f0f0,0xfb20f000,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Smulbb,Thumb,0xfff0f0f0,0xfb10f000,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Smulbt,Thumb,0xfff0f0f0,0xfb10f010,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Smultb,Thumb,0xfff0f0f0,0xfb10f020,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Smultt,Thumb,0xfff0f0f0,0xfb10f030,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Smulwb,Thumb,0xfff0f0f0,0xfb30f000,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Smulwt,Thumb,0xfff0f0f0,0xfb30f010,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Smusdx,Thumb,0xfff0f0f0,0xfb40f010,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Smusd,Thumb,0xfff0f0f0,0xfb40f000,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Ssat16,Thumb,0xfff0f0f0,0xf3200000,SignedSaturate,[8,16,255,255],2,0,4,255,255),
    row!(Ssax,Thumb,0xfff0f0f0,0xfae0f000,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Ssub16,Thumb,0xfff0f0f0,0xfad0f000,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Ssub8,Thumb,0xfff0f0f0,0xfac0f000,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Uadd16,Thumb,0xfff0f0f0,0xfa90f040,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Uadd8,Thumb,0xfff0f0f0,0xfa80f040,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Uasx,Thumb,0xfff0f0f0,0xfaa0f040,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Uhadd16,Thumb,0xfff0f0f0,0xfa90f060,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Uhadd8,Thumb,0xfff0f0f0,0xfa80f060,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Uhasx,Thumb,0xfff0f0f0,0xfaa0f060,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Uhsax,Thumb,0xfff0f0f0,0xfae0f060,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Uhsub16,Thumb,0xfff0f0f0,0xfad0f060,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Uhsub8,Thumb,0xfff0f0f0,0xfac0f060,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Uqadd16,Thumb,0xfff0f0f0,0xfa90f050,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Uqadd8,Thumb,0xfff0f0f0,0xfa80f050,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Uqasx,Thumb,0xfff0f0f0,0xfaa0f050,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Uqsax,Thumb,0xfff0f0f0,0xfae0f050,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Uqsub16,Thumb,0xfff0f0f0,0xfad0f050,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Uqsub8,Thumb,0xfff0f0f0,0xfac0f050,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Usad8,Thumb,0xfff0f0f0,0xfb70f000,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Usat16,Thumb,0xfff0f0f0,0xf3a00000,Saturate,[8,16,255,255],2,0,4,255,255),
    row!(Usax,Thumb,0xfff0f0f0,0xfae0f040,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Usub16,Thumb,0xfff0f0f0,0xfad0f040,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Usub8,Thumb,0xfff0f0f0,0xfac0f040,Registers,[8,16,0,255],3,255,0,255,255),
    row!(Sxtab16,Thumb,0xfff0f0c0,0xfa20f080,Rotate,[8,16,0,255],3,255,0,4,255),
    row!(Sxtab,Thumb,0xfff0f0c0,0xfa40f080,Rotate,[8,16,0,255],3,255,0,4,255),
    row!(Sxtah,Thumb,0xfff0f0c0,0xfa00f080,Rotate,[8,16,0,255],3,255,0,4,255),
    row!(Uxtab16,Thumb,0xfff0f0c0,0xfa30f080,Rotate,[8,16,0,255],3,255,0,4,255),
    row!(Uxtab,Thumb,0xfff0f0c0,0xfa50f080,Rotate,[8,16,0,255],3,255,0,4,255),
    row!(Uxtah,Thumb,0xfff0f0c0,0xfa10f080,Rotate,[8,16,0,255],3,255,0,4,255),
    row!(Smlabb,Thumb,0xfff000f0,0xfb100000,Registers,[8,16,0,12],4,255,0,255,255),
    row!(Smlabt,Thumb,0xfff000f0,0xfb100010,Registers,[8,16,0,12],4,255,0,255,255),
    row!(Smladx,Thumb,0xfff000f0,0xfb200010,Registers,[8,16,0,12],4,255,0,255,255),
    row!(Smlad,Thumb,0xfff000f0,0xfb200000,Registers,[8,16,0,12],4,255,0,255,255),
    row!(Smlalbb,Thumb,0xfff000f0,0xfbc00080,Registers,[12,8,16,0],4,255,0,255,255),
    row!(Smlalbt,Thumb,0xfff000f0,0xfbc00090,Registers,[12,8,16,0],4,255,0,255,255),
    row!(Smlaldx,Thumb,0xfff000f0,0xfbc000d0,Registers,[12,8,16,0],4,255,0,255,255),
    row!(Smlald,Thumb,0xfff000f0,0xfbc000c0,Registers,[12,8,16,0],4,255,0,255,255),
    row!(Smlaltb,Thumb,0xfff000f0,0xfbc000a0,Registers,[12,8,16,0],4,255,0,255,255),
    row!(Smlaltt,Thumb,0xfff000f0,0xfbc000b0,Registers,[12,8,16,0],4,255,0,255,255),
    row!(Smlatb,Thumb,0xfff000f0,0xfb100020,Registers,[8,16,0,12],4,255,0,255,255),
    row!(Smlatt,Thumb,0xfff000f0,0xfb100030,Registers,[8,16,0,12],4,255,0,255,255),
    row!(Smlawb,Thumb,0xfff000f0,0xfb300000,Registers,[8,16,0,12],4,255,0,255,255),
    row!(Smlawt,Thumb,0xfff000f0,0xfb300010,Registers,[8,16,0,12],4,255,0,255,255),
    row!(Smlsdx,Thumb,0xfff000f0,0xfb400010,Registers,[8,16,0,12],4,255,0,255,255),
    row!(Smlsd,Thumb,0xfff000f0,0xfb400000,Registers,[8,16,0,12],4,255,0,255,255),
    row!(Smlsldx,Thumb,0xfff000f0,0xfbd000d0,Registers,[12,8,16,0],4,255,0,255,255),
    row!(Smlsld,Thumb,0xfff000f0,0xfbd000c0,Registers,[12,8,16,0],4,255,0,255,255),
    row!(Smmlar,Thumb,0xfff000f0,0xfb500010,Registers,[8,16,0,12],4,255,0,255,255),
    row!(Smmla,Thumb,0xfff000f0,0xfb500000,Registers,[8,16,0,12],4,255,0,255,255),
    row!(Smmlsr,Thumb,0xfff000f0,0xfb600010,Registers,[8,16,0,12],4,255,0,255,255),
    row!(Smmls,Thumb,0xfff000f0,0xfb600000,Registers,[8,16,0,12],4,255,0,255,255),
    row!(Usada8,Thumb,0xfff000f0,0xfb700000,Registers,[8,16,0,12],4,255,0,255,255),
    row!(Pkhbt,Thumb,0xfff08030,0xeac00000,PackLsl,[8,16,0,255],3,255,0,12,6),
    row!(Pkhtb,Thumb,0xfff08030,0xeac00020,PackAsr,[8,16,0,255],3,255,0,12,6),
    row!(Ssat,Thumb,0xfff08020,0xf3200000,SignedSaturateAsr,[8,16,255,255],2,0,5,12,6),
    row!(Ssat,Thumb,0xfff08020,0xf3000000,SignedSaturate,[8,16,255,255],2,0,5,12,6),
    row!(Usat,Thumb,0xfff08020,0xf3a00000,SaturateAsr,[8,16,255,255],2,0,5,12,6),
    row!(Usat,Thumb,0xfff08020,0xf3800000,Saturate,[8,16,255,255],2,0,5,12,6),
];
// TABLE_END

fn field(w: u32, position: u8, width: u8) -> u32 {
    if position == 255 {
        0
    } else {
        (w >> position) & ((1 << width) - 1)
    }
}
fn amount(row: &Row, w: u32) -> u8 {
    if row.shift == 255 {
        0
    } else if row.kind == Kind::Rotate {
        (field(w, row.shift, 2) * 8) as u8
    } else if row.shift_low != 255 {
        (field(w, row.shift, 3) * 4 + field(w, row.shift_low, 2)) as u8
    } else {
        field(w, row.shift, 5) as u8
    }
}
fn signed(kind: Kind) -> bool {
    matches!(kind, Kind::SignedSaturate | Kind::SignedSaturateAsr)
}
fn asr(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::SaturateAsr | Kind::SignedSaturateAsr | Kind::PackAsr
    )
}
fn long_accumulate(m: M) -> bool {
    matches!(
        m,
        M::Smlalbb
            | M::Smlalbt
            | M::Smlaltb
            | M::Smlaltt
            | M::Smlald
            | M::Smlaldx
            | M::Smlsld
            | M::Smlsldx
    )
}
fn shifted(reg: R, kind: S, amount: u8) -> O {
    if amount == 0 {
        O::Register(reg)
    } else {
        O::ShiftedRegister(reg, Shift::Immediate(kind, amount))
    }
}

fn decode(i: &mut Instruction, isa: Isa) -> bool {
    let w = i.word;
    if isa == Isa::Arm && w >> 28 == 15 {
        return false;
    }
    let mut matched = false;
    for row in ROWS {
        if row.isa != isa || w & row.mask != row.bits {
            continue;
        }
        matched = true;
        let mut regs = [R::R0; 4];
        let mut valid = true;
        for (index, reg) in regs.iter_mut().enumerate().take(row.count as usize) {
            let n = field(w, row.registers[index], 4) as u8;
            // Table branches alone permit PC as their base (architectural PC+4).
            if n == 15 && !(index == 0 && matches!(row.kind, Kind::TableByte | Kind::TableHalf)) {
                valid = false;
                break;
            }
            *reg = R::from_u8(n).unwrap_or(R::R0);
        }
        if !valid {
            continue;
        }
        if long_accumulate(row.mnemonic) && regs[0] == regs[1] {
            continue;
        }
        let mut n = amount(row, w);
        if asr(row.kind) && n == 0 {
            // In T32 the zero shift spelling is the separate SAT16 instruction.
            if row.isa == Isa::Thumb
                && matches!(row.kind, Kind::SaturateAsr | Kind::SignedSaturateAsr)
            {
                continue;
            }
            n = 32;
        }
        let mut ops = [O::None; 4];
        let count = match row.kind {
            Kind::Registers => {
                for index in 0..row.count as usize {
                    ops[index] = O::Register(regs[index]);
                }
                row.count as usize
            }
            Kind::Rotate | Kind::PackLsl | Kind::PackAsr => {
                for index in 0..row.count as usize {
                    ops[index] = O::Register(regs[index]);
                }
                let k = if row.kind == Kind::Rotate {
                    S::Ror
                } else if asr(row.kind) {
                    S::Asr
                } else {
                    S::Lsl
                };
                ops[row.count as usize - 1] = shifted(regs[row.count as usize - 1], k, n);
                row.count as usize
            }
            Kind::Saturate | Kind::SignedSaturate | Kind::SaturateAsr | Kind::SignedSaturateAsr => {
                ops[0] = O::Register(regs[0]);
                ops[1] = O::Immediate(
                    field(w, row.immediate, row.immediate_width) + u32::from(signed(row.kind)),
                );
                ops[2] = shifted(regs[1], if asr(row.kind) { S::Asr } else { S::Lsl }, n);
                3
            }
            Kind::TableByte | Kind::TableHalf => {
                ops[0] = O::Memory(MemoryOperand {
                    base: regs[0],
                    index: Some(regs[1]),
                    displacement: 0,
                    add: true,
                    shift: if row.kind == Kind::TableHalf {
                        Some(Shift::Immediate(S::Lsl, 1))
                    } else {
                        None
                    },
                    mode: IndexMode::Offset,
                });
                1
            }
        };
        if isa == Isa::Arm {
            i.condition = Condition::from_bits((w >> 28) as u8);
        }
        i.build(row.mnemonic, &ops[..count]);
        return true;
    }
    // A recognized but invalid DSP pattern must not fall through into the
    // overlapping generic data-processing/load-store decoder.
    matched
}

pub(super) fn arm(i: &mut Instruction) -> bool {
    decode(i, Isa::Arm)
}
pub(super) fn thumb32(i: &mut Instruction) -> bool {
    decode(i, Isa::Thumb)
}

fn register(op: O, permit_pc: bool) -> Result<u32, EncodeError> {
    if let O::Register(reg) = op {
        if reg.class() == RegisterClass::General && (reg != R::Pc || permit_pc) {
            return Ok(u32::from(reg.number()));
        }
    }
    Err(EncodeError::InvalidOperand)
}
fn source(op: O, expected: S) -> Result<(O, u8), EncodeError> {
    match op {
        O::Register(_) => Ok((op, 0)),
        O::ShiftedRegister(reg, Shift::Immediate(kind, n)) if kind == expected => {
            Ok((O::Register(reg), n))
        }
        _ => Err(EncodeError::InvalidOperand),
    }
}
fn write_shift(row: &Row, w: &mut u32, amount: u8) -> Result<(), EncodeError> {
    if row.kind == Kind::Rotate {
        if amount > 24 || amount % 8 != 0 {
            return Err(EncodeError::InvalidImmediate);
        }
        *w |= u32::from(amount / 8) << row.shift;
    } else {
        let n = if asr(row.kind) {
            if amount == 0 || amount > 32 {
                return Err(EncodeError::InvalidImmediate);
            }
            if amount == 32
                && row.isa == Isa::Thumb
                && matches!(row.kind, Kind::SaturateAsr | Kind::SignedSaturateAsr)
            {
                return Err(EncodeError::InvalidImmediate);
            }
            amount & 31
        } else {
            if amount > 31 {
                return Err(EncodeError::InvalidImmediate);
            }
            amount
        };
        if row.shift == 255 {
            if n != 0 {
                return Err(EncodeError::InvalidImmediate);
            }
        } else if row.shift_low == 255 {
            *w |= u32::from(n) << row.shift;
        } else {
            *w |= u32::from(n >> 2) << row.shift;
            *w |= u32::from(n & 3) << row.shift_low;
        }
    }
    Ok(())
}

fn encode_row(row: &Row, i: &Instruction) -> Result<u32, EncodeError> {
    let mut w = row.bits;
    if row.isa == Isa::Arm {
        if i.condition as u8 >= 15 {
            return Err(EncodeError::InvalidOperand);
        }
        w |= (i.condition as u32) << 28;
    }
    if i.set_flags {
        return Err(EncodeError::InvalidOperand);
    }
    let mut regs = [O::None; 4];
    match row.kind {
        Kind::Registers => {
            if i.op_count() != row.count as usize {
                return Err(EncodeError::InvalidOperand);
            }
            regs[..row.count as usize].copy_from_slice(i.operands());
        }
        Kind::Rotate | Kind::PackLsl | Kind::PackAsr => {
            if i.op_count() != row.count as usize {
                return Err(EncodeError::InvalidOperand);
            }
            regs[..row.count as usize].copy_from_slice(i.operands());
            let index = row.count as usize - 1;
            let kind = if row.kind == Kind::Rotate {
                S::Ror
            } else if asr(row.kind) {
                S::Asr
            } else {
                S::Lsl
            };
            let (reg, n) = source(regs[index], kind)?;
            regs[index] = reg;
            write_shift(row, &mut w, n)?;
        }
        Kind::Saturate | Kind::SignedSaturate | Kind::SaturateAsr | Kind::SignedSaturateAsr => {
            if i.op_count() != 3 {
                return Err(EncodeError::InvalidOperand);
            }
            regs[0] = i.op(0);
            let sat = match i.op(1) {
                O::Immediate(n) => n,
                _ => return Err(EncodeError::InvalidOperand),
            };
            let biased = sat
                .checked_sub(u32::from(signed(row.kind)))
                .ok_or(EncodeError::InvalidImmediate)?;
            if biased >= 1 << row.immediate_width {
                return Err(EncodeError::InvalidImmediate);
            }
            w |= biased << row.immediate;
            let (reg, n) = source(i.op(2), if asr(row.kind) { S::Asr } else { S::Lsl })?;
            regs[1] = reg;
            write_shift(row, &mut w, n)?;
        }
        Kind::TableByte | Kind::TableHalf => {
            if i.op_count() != 1 {
                return Err(EncodeError::InvalidOperand);
            }
            let mem = match i.op(0) {
                O::Memory(mem) => mem,
                _ => return Err(EncodeError::InvalidOperand),
            };
            let expected = if row.kind == Kind::TableHalf {
                Some(Shift::Immediate(S::Lsl, 1))
            } else {
                None
            };
            if mem.displacement != 0
                || !mem.add
                || mem.mode != IndexMode::Offset
                || mem.shift != expected
            {
                return Err(EncodeError::InvalidOperand);
            }
            regs[0] = O::Register(mem.base);
            regs[1] = O::Register(mem.index.ok_or(EncodeError::InvalidOperand)?);
        }
    }
    if long_accumulate(row.mnemonic) && regs[0] == regs[1] {
        return Err(EncodeError::InvalidOperand);
    }
    for (index, reg) in regs.iter().copied().enumerate().take(row.count as usize) {
        w |= register(
            reg,
            index == 0 && matches!(row.kind, Kind::TableByte | Kind::TableHalf),
        )? << row.registers[index];
    }
    Ok(w)
}

/// Reconstruct from mnemonic/operands/condition only. No stored word is read.
pub(super) fn encode(i: &Instruction) -> Result<u32, EncodeError> {
    if i.len != 4 {
        return Err(EncodeError::Unsupported);
    }
    // The unshifted PKHTB assembly alias swaps its inputs and uses PKHBT #0.
    // An explicit ASR #32 is a different instruction, encoded by its own row.
    if i.mnemonic == M::Pkhtb && i.op_count() == 3 && matches!(i.op(2), O::Register(_)) {
        let mut alias = Instruction {
            mnemonic: M::Pkhbt,
            isa: i.isa,
            condition: i.condition,
            set_flags: i.set_flags,
            op_count: 3,
            ..Instruction::default()
        };
        alias.operands[..3].copy_from_slice(&[i.op(0), i.op(2), i.op(1)]);
        return encode(&alias);
    }
    let mut error = EncodeError::Unsupported;
    for row in ROWS {
        if row.mnemonic != i.mnemonic || row.isa != i.isa {
            continue;
        }
        match encode_row(row, i) {
            Ok(w) => return Ok(w),
            Err(e) => error = e,
        }
    }
    Err(error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_rows_semantic_roundtrip_and_operand_mutation() {
        for row in ROWS {
            let mut w = row.bits;
            if row.isa == Isa::Arm {
                w |= 0xe0000000;
            }
            for index in 0..row.count as usize {
                w |= (index as u32 + 1) << row.registers[index];
            }
            // ASR saturation zero is reserved for the separate Thumb SAT16 row.
            if row.isa == Isa::Thumb
                && matches!(row.kind, Kind::SaturateAsr | Kind::SignedSaturateAsr)
            {
                w |= 1 << row.shift_low;
            }
            let mut i = Instruction {
                word: w,
                isa: row.isa,
                ..Instruction::default()
            };
            assert!(decode(&mut i, row.isa), "{:?} {w:08x}", row.mnemonic);
            assert_eq!(i.mnemonic, row.mnemonic);
            i.word = 0;
            assert_eq!(encode(&i), Ok(w), "{:?}", row.mnemonic);
            if matches!(i.op(0), O::Register(_)) {
                i.operands[0] = O::Register(R::R7);
                let encoded = encode(&i).unwrap();
                assert_ne!(encoded, w, "{:?}", row.mnemonic);
                let mut changed = Instruction {
                    word: encoded,
                    isa: row.isa,
                    ..Instruction::default()
                };
                assert!(decode(&mut changed, row.isa));
                assert_eq!(changed.op(0), O::Register(R::R7));
            }
        }
    }
}
