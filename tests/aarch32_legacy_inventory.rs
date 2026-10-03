use fARM64::arm32::{Decoder, DecoderOptions, Formatter, Instruction};
mod fixtures {
    include!("fixtures/aarch32_legacy.rs");
}
#[test]
fn historical_source_diagrams_decode_format_and_rebuild_without_a_source_word() {
    assert_eq!(fixtures::LEGACY_FIXTURES.len(), 288);
    for &(word, mask, value, length, is_arm, expected) in fixtures::LEGACY_FIXTURES {
        assert_eq!(word & mask, value, "source mask {word:08x}");
        let bytes = if is_arm {
            word.to_le_bytes()
        } else if length == 2 {
            [word as u8, (word >> 8) as u8, 0, 0]
        } else {
            [
                (word >> 16) as u8,
                (word >> 24) as u8,
                word as u8,
                (word >> 8) as u8,
            ]
        };
        let options = if is_arm {
            DecoderOptions::ARM
        } else {
            DecoderOptions::THUMB
        };
        let i = Decoder::new(&bytes[..length], 0, options).decode();
        assert!(!i.is_invalid(), "{word:08x}");
        assert_eq!(i.len(), length);
        let mut text = String::new();
        Formatter::new().format(&i, &mut text).unwrap();
        assert_eq!(text, expected, "{word:08x}");
        let mut fresh = Instruction::new(i.isa(), i.mnemonic(), i.ip());
        assert!(fresh.set_len(i.len()));
        fresh.set_condition(i.condition());
        fresh.set_flags(i.sets_flags());
        fresh.set_immediate_carry(i.immediate_carry());
        fresh.set_vector_suffix(i.vector_suffix());
        for &op in i.operands() {
            assert!(fresh.push_op(op));
        }
        assert_eq!(fresh.word(), 0);
        let rebuilt = fresh.encode().unwrap();
        // Canonical encoding may choose a semantically equivalent alias.
        let encoded = fresh.encode_bytes(options.endianness).unwrap();
        let decoded = Decoder::new(encoded.as_slice(), 0, options).decode();
        assert!(!decoded.is_invalid(), "{word:08x}->{rebuilt:08x}");
        text.clear();
        Formatter::new().format(&decoded, &mut text).unwrap();
        assert_eq!(text, expected, "{word:08x}->{rebuilt:08x}");
    }
}
