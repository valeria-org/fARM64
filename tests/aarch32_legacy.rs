use fARM64::arm32::{
    Decoder, DecoderOptions, Feature, FeatureSet, Instruction, Isa, Mnemonic as M, Operand as O,
};
use fARM64::DecodeError;
fn bytes(word: u32) -> [u8; 4] {
    let a = ((word >> 16) as u16).to_le_bytes();
    let b = (word as u16).to_le_bytes();
    [a[0], a[1], b[0], b[1]]
}
#[test]
fn pre_thumb2_bl_and_blx_pairs_preserve_all_high_offsets_and_boundary_lows() {
    // DDI0100I A7.1.17: H=10 supplies signed high11, H=11/01 calls.
    // All 2048 high fields are checked; representative low fields include edges.
    for high in 0..2048u32 {
        for low in [0, 2, 1022, 1024, 2046] {
            for (suffix, m) in [(0xf800, M::Bl), (0xe800, M::Blx)] {
                let word = ((0xf000 | high) << 16) | (suffix | low);
                for ip in [0x00800000, 0x00800002] {
                    let i = Decoder::new(
                        &bytes(word),
                        ip,
                        DecoderOptions {
                            features: FeatureSet::BASE.with(Feature::Thumb),
                            ..DecoderOptions::THUMB
                        },
                    )
                    .decode();
                    assert_eq!(i.mnemonic(), m, "{word:08x}");
                    assert_eq!(i.len(), 4);
                    let offset = (((high << 12) as i32) << 9 >> 9) + (low as i32 * 2);
                    let target = ip.wrapping_add(4).wrapping_add(offset as u32)
                        & if m == M::Blx { !3 } else { !0 };
                    assert_eq!(i.near_branch_target(), Some(target));
                    let mut n = Instruction::new(Isa::Thumb, m, ip);
                    n.push_op(O::Label(target));
                    assert_eq!(n.encode().unwrap(), word, "{word:08x}");
                }
            }
        }
    }
}
#[test]
fn pre_thumb2_bl_pairs_are_atomic_and_truncation_does_not_consume() {
    let options = DecoderOptions::THUMB;
    for len in 1..4 {
        let data = bytes(0xf000f800);
        let mut d = Decoder::new(&data[..len], 0, options);
        assert!(d.decode().is_invalid());
        assert_eq!(d.last_error(), DecodeError::EndOfInstruction);
        assert_eq!(d.position(), 0);
    }
    // A lone second half is not a complete call.
    let mut d = Decoder::new(&[0x00, 0xf8], 0, options);
    assert!(d.decode().is_invalid());
    assert_eq!(d.position(), 0);
}
#[test]
fn thumb_ee_transition_encodings_are_profile_and_extension_gated() {
    // DDI0406C.b A9.3.1. Modern LLVM no longer accepts these removed spellings.
    for (word, m) in [(0xf3bf8f1f, M::Enterx), (0xf3bf8f0f, M::Leavex)] {
        let i = Decoder::new(&bytes(word), 0, DecoderOptions::THUMB).decode();
        assert_eq!(i.mnemonic(), m);
        assert_eq!(i.flag_access().written, (1 << 24) | (1 << 5));
        let n = Instruction::new(Isa::Thumb, m, 0);
        assert_eq!(n.encode().unwrap(), word);
        let opts = DecoderOptions {
            features: FeatureSet::ALL.without(Feature::ThumbEe),
            ..DecoderOptions::THUMB
        };
        assert!(Decoder::new(&bytes(word), 0, opts).decode().is_invalid());
    }
}
