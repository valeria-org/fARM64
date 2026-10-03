#![cfg(feature = "no-alloc-audit")]

//! Allocation audit for the guaranteed zero-heap decode and format path.
//!
//! The allocator counts calls instead of panicking inside `GlobalAlloc`:
//! panicking while servicing an allocation can abort the process or recurse
//! through panic formatting. The audit window is disabled by a guard during
//! unwinding, and this integration-test binary contains only this one test so
//! unrelated tests cannot contribute allocator calls while the gate is open.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use fARM64::decode::decode_into;
use fARM64::format::{BufSink, FmtFormatter, Formatter};
use fARM64::{FeatureSet, Instruction};

static AUDITING: AtomicBool = AtomicBool::new(false);
static ALLOCATION_CALLS: AtomicUsize = AtomicUsize::new(0);

struct CountingAllocator;

#[global_allocator]
static GLOBAL_ALLOCATOR: CountingAllocator = CountingAllocator;

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        record_allocation();
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        record_allocation();
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        record_allocation();
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[inline]
fn record_allocation() {
    if AUDITING.load(Ordering::Relaxed) {
        ALLOCATION_CALLS.fetch_add(1, Ordering::Relaxed);
    }
}

struct AuditGuard;

impl AuditGuard {
    fn start() -> Self {
        AUDITING.store(false, Ordering::SeqCst);
        ALLOCATION_CALLS.store(0, Ordering::SeqCst);
        AUDITING.store(true, Ordering::SeqCst);
        AuditGuard
    }
}

impl Drop for AuditGuard {
    fn drop(&mut self) {
        AUDITING.store(false, Ordering::SeqCst);
    }
}

#[test]
fn decode_into_and_fixed_buffer_format_do_not_allocate() {
    // Exercise several independent base-ISA decoder groups. Keep all test
    // harness setup and assertions outside the audit window.
    let words = [
        0x9100_0420, // add x0, x1, #1
        0xD65F_03C0, // ret
        0x1400_0000, // b <pc>
        0xF940_0020, // ldr x0, [x1]
        0x4E22_8420, // add v0.16b, v1.16b, v2.16b
        0xD503_201F, // nop
    ];
    let mut rendered_lengths = [0usize; 6];
    let mut overflowed = false;
    let mut m_profile_failure = false;

    let audit = AuditGuard::start();
    for ((word, rendered_len), index) in words.iter().zip(rendered_lengths.iter_mut()).zip(0u64..) {
        let mut instruction = Instruction::default();
        decode_into(*word, 0x1000 + index * 4, FeatureSet::ALL, &mut instruction);

        let formatter = FmtFormatter::new();
        let mut buffer = [0u8; 128];
        let mut sink = BufSink::new(&mut buffer);
        formatter.format(&instruction, &mut sink);
        *rendered_len = sink.len();
        overflowed |= sink.overflowed();
    }
    // Both new AArch32 modes use the same caller-owned fixed-buffer path.
    for (options, bytes) in [
        (
            fARM64::arm32::DecoderOptions::ARM,
            &[0x01, 0x00, 0x81, 0xe2][..],
        ),
        (
            fARM64::arm32::DecoderOptions::THUMB,
            &[0x08, 0xbf, 0x01, 0x20, 0x4a, 0xf6, 0xcd, 0x30][..],
        ),
    ] {
        let mut decoder = fARM64::arm32::Decoder::new(bytes, 0x1000, options);
        let mut instruction = fARM64::arm32::Instruction::default();
        while decoder.can_decode() {
            decoder.decode_into(&mut instruction);
            let mut buffer = [0u8; 128];
            let mut sink = BufSink::new(&mut buffer);
            let _ = fARM64::arm32::Formatter::new().format(&instruction, &mut sink);
            overflowed |= sink.overflowed();
        }
    }
    // New semantic encoding, feature selection and analysis share the core's
    // allocation guarantee across vector, crypto, DSP and atomic families.
    for word in [
        0xee30_0a81u32,
        0xf421_020d,
        0xf3b0_0302,
        0xe6a7_0011,
        0xe191_0f9f,
    ] {
        let bytes = word.to_le_bytes();
        let instruction =
            fARM64::arm32::Decoder::new(&bytes, 0x1000, fARM64::arm32::DecoderOptions::ARM)
                .decode();
        let _ = instruction.encode();
        let _ = instruction.info();
        let _ = instruction.required_features();
        let mut buffer = [0u8; 512];
        let mut sink = BufSink::new(&mut buffer);
        let _ = fARM64::arm32::Formatter::new().format(&instruction, &mut sink);
        overflowed |= sink.overflowed();
    }
    let m_options = fARM64::arm32::DecoderOptions {
        profile: fARM64::arm32::Profile::Microcontroller,
        ..fARM64::arm32::DecoderOptions::THUMB
    };
    for word in [
        0xef220844u32,
        0xef020d44,
        0xfe230f04,
        0xfc901e00,
        0xec800e90,
        0xeea10fc0,
        0xec202045,
        0xea51800f,
        0xedd0ef80,
        0xf140e005,
        0xec300a00,
        0xec200a80,
        0xeef12a10,
    ] {
        let first = ((word >> 16) as u16).to_le_bytes();
        let second = (word as u16).to_le_bytes();
        let bytes = [first[0], first[1], second[0], second[1]];
        let instruction = fARM64::arm32::Decoder::new(&bytes, 0x1000, m_options).decode();
        m_profile_failure |= instruction.is_invalid() || instruction.encode().is_err();
        let _ = instruction.info();
        let _ = instruction.required_features();
        let mut buffer = [0u8; 512];
        let mut sink = BufSink::new(&mut buffer);
        m_profile_failure |= fARM64::arm32::Formatter::new()
            .format(&instruction, &mut sink)
            .is_err();
        overflowed |= sink.overflowed();
    }
    let stream = [0x61, 0xfe, 0x02, 0x0f, 0x26, 0xef, 0x48, 0x48];
    let mut decoder = fARM64::arm32::Decoder::new(&stream, 0x1000, m_options);
    while decoder.can_decode() {
        let instruction = decoder.decode();
        let state = decoder.state();
        decoder.restore_state(state);
        m_profile_failure |= instruction.is_invalid() || instruction.encode().is_err();
        let _ = instruction.info();
        let _ = instruction.required_features();
        let mut buffer = [0u8; 512];
        let mut sink = BufSink::new(&mut buffer);
        m_profile_failure |= fARM64::arm32::Formatter::new()
            .format(&instruction, &mut sink)
            .is_err();
        overflowed |= sink.overflowed();
    }
    drop(audit);
    assert!(
        !m_profile_failure,
        "audited M-profile semantics must decode, encode and format"
    );

    let allocation_calls = ALLOCATION_CALLS.load(Ordering::SeqCst);
    assert_eq!(
        allocation_calls, 0,
        "decode_into + FmtFormatter + BufSink performed {allocation_calls} allocation(s)"
    );
    assert!(
        !overflowed,
        "fixed formatting buffer unexpectedly overflowed"
    );
    assert!(
        rendered_lengths.iter().all(|&len| len > 0),
        "every audited instruction should render output: {rendered_lengths:?}"
    );
}
