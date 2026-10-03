use fARM64::arm32::{Decoder, DecoderOptions, Formatter, Instruction, Isa};

include!("fixtures/aarch32_aliases.rs");

fn decode(word: u32, isa: Isa, len: u8, in_it: bool) -> Instruction {
    let mut bytes = [0u8; 6];
    let offset = if in_it {
        bytes[..2].copy_from_slice(&[0x08, 0xbf]);
        2
    } else {
        0
    };
    let raw = if isa == Isa::Arm || len == 2 {
        word.to_le_bytes()
    } else {
        let high = ((word >> 16) as u16).to_le_bytes();
        let low = (word as u16).to_le_bytes();
        [high[0], high[1], low[0], low[1]]
    };
    bytes[offset..offset + len as usize].copy_from_slice(&raw[..len as usize]);
    let options = if isa == Isa::Arm {
        DecoderOptions::ARM
    } else {
        DecoderOptions::THUMB
    };
    let mut decoder = Decoder::new(&bytes[..offset + len as usize], 0, options);
    if in_it {
        assert!(!decoder.decode().is_invalid());
    }
    decoder.decode()
}

fn format(i: &Instruction) -> String {
    let mut text = String::new();
    Formatter::new().format(i, &mut text).unwrap();
    text
}

#[test]
fn all_primary_aliases_have_reviewed_canonical_spellings() {
    assert_eq!(ALIASES.len(), 319);
    for &(isa, word, len, in_it, source, canonical, mapping) in ALIASES {
        let i = decode(word, isa, len, in_it);
        assert!(!i.is_invalid(), "{source} ({mapping}): {word:08x}");
        assert_eq!(i.len(), len as usize, "{source}");
        assert_eq!(format(&i), canonical, "{source} ({mapping})");
    }
}

#[test]
fn primary_aliases_encode_from_fresh_public_semantics() {
    for &(isa, word, len, in_it, source, canonical, _) in ALIASES {
        let i = decode(word, isa, len, in_it);
        let mut fresh = Instruction::new(isa, i.mnemonic(), i.ip());
        assert!(fresh.set_len(i.len()));
        fresh.set_flags(i.sets_flags());
        fresh.set_in_it_block(i.in_it_block());
        fresh.set_last_in_it(i.last_in_it());
        assert!(fresh.set_it_mask(i.it_mask()));
        fresh.set_vector_suffix(i.vector_suffix());
        fresh.set_vector_predicate(i.vector_predicate());
        assert!(fresh.set_vpt_mask(i.vpt_mask()));
        fresh.set_immediate_carry(i.immediate_carry());
        assert!(fresh.set_condition(i.condition()));
        for &operand in i.operands() {
            assert!(fresh.push_op(operand));
        }
        assert_eq!(fresh.word(), 0, "fresh {source} has no original bits");
        let encoded = fresh
            .encode()
            .unwrap_or_else(|error| panic!("{source}: {error:?}"));
        let roundtrip = decode(encoded, isa, len, in_it);
        assert!(!roundtrip.is_invalid(), "{source}: {encoded:08x}");
        assert_eq!(roundtrip.mnemonic(), i.mnemonic(), "{source}");
        assert_eq!(roundtrip.operands(), i.operands(), "{source}");
        assert_eq!(roundtrip.sets_flags(), i.sets_flags(), "{source}");
        assert_eq!(roundtrip.condition(), i.condition(), "{source}");
        assert_eq!(roundtrip.immediate_carry(), i.immediate_carry(), "{source}");
        assert_eq!(format(&fresh), canonical, "fresh {source}");
        assert_eq!(format(&roundtrip), canonical, "roundtrip {source}");
    }
}
