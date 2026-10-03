//! AArch32 general-purpose, scalar floating-point, vector and state registers.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Register {
    R0,
    R1,
    R2,
    R3,
    R4,
    R5,
    R6,
    R7,
    R8,
    R9,
    R10,
    R11,
    R12,
    Sp,
    Lr,
    Pc,
    S0,
    S1,
    S2,
    S3,
    S4,
    S5,
    S6,
    S7,
    S8,
    S9,
    S10,
    S11,
    S12,
    S13,
    S14,
    S15,
    S16,
    S17,
    S18,
    S19,
    S20,
    S21,
    S22,
    S23,
    S24,
    S25,
    S26,
    S27,
    S28,
    S29,
    S30,
    S31,
    D0,
    D1,
    D2,
    D3,
    D4,
    D5,
    D6,
    D7,
    D8,
    D9,
    D10,
    D11,
    D12,
    D13,
    D14,
    D15,
    D16,
    D17,
    D18,
    D19,
    D20,
    D21,
    D22,
    D23,
    D24,
    D25,
    D26,
    D27,
    D28,
    D29,
    D30,
    D31,
    Q0,
    Q1,
    Q2,
    Q3,
    Q4,
    Q5,
    Q6,
    Q7,
    Q8,
    Q9,
    Q10,
    Q11,
    Q12,
    Q13,
    Q14,
    Q15,
    Cpsr,
    Spsr,
    Fpscr,
    Fpexc,
    Vpr,
    P0,
    /// Constant zero source used by M-profile conditional selects.
    Zr,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RegisterClass {
    General,
    ScalarFloat,
    Vector,
    State,
    Zero,
}
impl Register {
    /// Resolve a stable register ID, including the overlapping FP/SIMD banks.
    pub const fn from_id(id: u8) -> Option<Self> {
        match id {
            0..=15 => Self::from_u8(id),
            16..=47 => Self::s(id - 16),
            48..=79 => Self::d(id - 48),
            80..=95 => Self::q(id - 80),
            96 => Some(Self::Cpsr),
            97 => Some(Self::Spsr),
            98 => Some(Self::Fpscr),
            99 => Some(Self::Fpexc),
            100 => Some(Self::Vpr),
            101 => Some(Self::P0),
            102 => Some(Self::Zr),
            _ => None,
        }
    }
    /// True when two names refer to any of the same physical register bits.
    pub const fn overlaps(self, other: Self) -> bool {
        let a = self as u8;
        let b = other as u8;
        if (a == 100 && b == 101) || (a == 101 && b == 100) {
            return true;
        }
        if a < 16 || a >= 96 || b < 16 || b >= 96 {
            return a == b;
        }
        let (start_a, size_a) = if a < 48 {
            (a - 16, 1)
        } else if a < 80 {
            ((a - 48) * 2, 2)
        } else {
            ((a - 80) * 4, 4)
        };
        let (start_b, size_b) = if b < 48 {
            (b - 16, 1)
        } else if b < 80 {
            ((b - 48) * 2, 2)
        } else {
            ((b - 80) * 4, 4)
        };
        start_a < start_b + size_b && start_b < start_a + size_a
    }
    pub const fn from_u8(n: u8) -> Option<Self> {
        const GP: [Register; 16] = [
            Register::R0,
            Register::R1,
            Register::R2,
            Register::R3,
            Register::R4,
            Register::R5,
            Register::R6,
            Register::R7,
            Register::R8,
            Register::R9,
            Register::R10,
            Register::R11,
            Register::R12,
            Register::Sp,
            Register::Lr,
            Register::Pc,
        ];
        if n < 16 {
            Some(GP[n as usize])
        } else {
            None
        }
    }
    pub const fn s(n: u8) -> Option<Self> {
        const VALUES: [Register; 32] = [
            Register::S0,
            Register::S1,
            Register::S2,
            Register::S3,
            Register::S4,
            Register::S5,
            Register::S6,
            Register::S7,
            Register::S8,
            Register::S9,
            Register::S10,
            Register::S11,
            Register::S12,
            Register::S13,
            Register::S14,
            Register::S15,
            Register::S16,
            Register::S17,
            Register::S18,
            Register::S19,
            Register::S20,
            Register::S21,
            Register::S22,
            Register::S23,
            Register::S24,
            Register::S25,
            Register::S26,
            Register::S27,
            Register::S28,
            Register::S29,
            Register::S30,
            Register::S31,
        ];
        if n < 32 {
            Some(VALUES[n as usize])
        } else {
            None
        }
    }
    pub const fn d(n: u8) -> Option<Self> {
        const VALUES: [Register; 32] = [
            Register::D0,
            Register::D1,
            Register::D2,
            Register::D3,
            Register::D4,
            Register::D5,
            Register::D6,
            Register::D7,
            Register::D8,
            Register::D9,
            Register::D10,
            Register::D11,
            Register::D12,
            Register::D13,
            Register::D14,
            Register::D15,
            Register::D16,
            Register::D17,
            Register::D18,
            Register::D19,
            Register::D20,
            Register::D21,
            Register::D22,
            Register::D23,
            Register::D24,
            Register::D25,
            Register::D26,
            Register::D27,
            Register::D28,
            Register::D29,
            Register::D30,
            Register::D31,
        ];
        if n < 32 {
            Some(VALUES[n as usize])
        } else {
            None
        }
    }
    pub const fn q(n: u8) -> Option<Self> {
        const VALUES: [Register; 16] = [
            Register::Q0,
            Register::Q1,
            Register::Q2,
            Register::Q3,
            Register::Q4,
            Register::Q5,
            Register::Q6,
            Register::Q7,
            Register::Q8,
            Register::Q9,
            Register::Q10,
            Register::Q11,
            Register::Q12,
            Register::Q13,
            Register::Q14,
            Register::Q15,
        ];
        if n < 16 {
            Some(VALUES[n as usize])
        } else {
            None
        }
    }
    pub const fn number(self) -> u8 {
        if matches!(self, Self::Zr) {
            return 15;
        }
        let id = self as u8;
        if id < 16 {
            id
        } else if id < 48 {
            id - 16
        } else if id < 80 {
            id - 48
        } else if id < 96 {
            id - 80
        } else {
            id - 96
        }
    }
    pub const fn class(self) -> RegisterClass {
        if matches!(self, Self::Zr) {
            return RegisterClass::Zero;
        }
        let id = self as u8;
        if id < 16 {
            RegisterClass::General
        } else if id < 80 {
            RegisterClass::ScalarFloat
        } else if id < 96 {
            RegisterClass::Vector
        } else {
            RegisterClass::State
        }
    }
    pub const fn width_bits(self) -> u16 {
        if matches!(self, Self::P0) {
            return 16;
        }
        let id = self as u8;
        if id >= 48 && id < 80 {
            64
        } else if id >= 80 && id < 96 {
            128
        } else {
            32
        }
    }
    pub const fn name(self) -> &'static str {
        [
            "r0", "r1", "r2", "r3", "r4", "r5", "r6", "r7", "r8", "r9", "r10", "r11", "r12", "sp",
            "lr", "pc", "s0", "s1", "s2", "s3", "s4", "s5", "s6", "s7", "s8", "s9", "s10", "s11",
            "s12", "s13", "s14", "s15", "s16", "s17", "s18", "s19", "s20", "s21", "s22", "s23",
            "s24", "s25", "s26", "s27", "s28", "s29", "s30", "s31", "d0", "d1", "d2", "d3", "d4",
            "d5", "d6", "d7", "d8", "d9", "d10", "d11", "d12", "d13", "d14", "d15", "d16", "d17",
            "d18", "d19", "d20", "d21", "d22", "d23", "d24", "d25", "d26", "d27", "d28", "d29",
            "d30", "d31", "q0", "q1", "q2", "q3", "q4", "q5", "q6", "q7", "q8", "q9", "q10", "q11",
            "q12", "q13", "q14", "q15", "cpsr", "spsr", "fpscr", "fpexc", "vpr", "p0", "zr",
        ][self as usize]
    }
}
