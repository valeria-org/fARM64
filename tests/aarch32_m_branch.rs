use fARM64::arm32::{
    Decoder, DecoderOptions, Feature as F, FeatureSet, Instruction, Isa, Mnemonic as M,
    Operand as O, Profile, Register as R,
};
use fARM64::{Condition, OpAccess};
fn decode(word: u32) -> Instruction {
    let a = ((word >> 16) as u16).to_le_bytes();
    let b = (word as u16).to_le_bytes();
    Decoder::new(
        &[a[0], a[1], b[0], b[1]],
        0,
        DecoderOptions {
            profile: Profile::Microcontroller,
            ..DecoderOptions::THUMB
        },
    )
    .decode()
}
fn fresh(i: &Instruction) -> Instruction {
    let mut n = Instruction::new(Isa::Thumb, i.mnemonic(), i.ip());
    n.set_profile(i.profile());
    for op in i.operands() {
        assert!(n.push_op(*op));
    }
    n
}
fn text(i: &Instruction) -> String {
    let mut s = String::new();
    fARM64::arm32::Formatter::new().format(i, &mut s).unwrap();
    s
}
#[test]
fn llvm_select_and_future_witnesses_semantically_encode() {
    for (word, name) in [
        (0xea518002, M::Csel),
        (0xea5fa384, M::Csinv),
        (0xea56b5df, M::Csneg),
        (0xea519011, M::Cinc),
        (0xea5f92af, M::Cset),
        (0xea5fae3f, M::Csetm),
        (0xf140e005, M::Bf),
        (0xf7d0e001, M::Bf),
        (0xf0bfcfff, M::Bfl),
        (0xf16ee001, M::Bfx),
        (0xf1fce001, M::Bflx),
        (0xf102e005, M::Bfcsel),
        (0xf105e001, M::Bfcsel),
    ] {
        let i = decode(word);
        assert_eq!(i.mnemonic(), name, "{word:08x}");
        assert_eq!(fresh(&i).encode().unwrap(), word, "{word:08x} {}", text(&i));
        let mut relocated = fresh(&i);
        relocated.relocate(0x1000);
        assert_eq!(relocated.encode().unwrap(), word);
    }
}
#[test]
fn selects_zero_aliases_and_condition_flags() {
    let i = decode(0xea51800f);
    assert_eq!(i.op(2), O::Register(R::Zr));
    assert_eq!(text(&i), "csel r0, r1, zr, eq");
    let info = i.info();
    assert_eq!(info.op_access(0), OpAccess::Write);
    assert!(!info
        .used_registers()
        .iter()
        .any(|r| r.register == R::Zr || r.register == R::Pc));
    assert_eq!(i.flag_access().read, fARM64::arm32::FlagAccess::Z);
    for kind in 0..4 {
        for n in [0, 12, 14, 15] {
            for m in [0, 12, 14, 15] {
                for c in 0..14 {
                    let word = 0xea508000 | kind << 12 | n << 16 | m | c << 4;
                    let i = decode(word);
                    assert!(!i.is_invalid(), "{word:08x}");
                    assert_eq!(fresh(&i).encode().unwrap(), word);
                }
            }
        }
    }
    for word in [0xea518d02, 0xea518f02, 0xea5d8002, 0xea51800d, 0xea5180e2] {
        assert!(decode(word).is_invalid(), "{word:08x}");
    }
}
#[test]
fn future_branches_preserve_all_targets_and_ranges() {
    let i = decode(0xf102e005);
    assert_eq!(
        i.operands(),
        &[
            O::Label(8),
            O::Label(12),
            O::Label(12),
            O::Condition(Condition::Eq)
        ]
    );
    assert_eq!(i.near_branch_target(), Some(12));
    let mut edited = fresh(&i);
    assert!(edited.set_near_branch_target(16));
    assert_eq!(edited.op(0), O::Label(8));
    assert_eq!(edited.near_branch_target(), Some(16));
    assert_eq!(decode(0xf16ee001).near_branch_target(), None);
    let mut n = fresh(&i);
    n.set_op(2, O::Label(10));
    assert_eq!(n.encode().unwrap(), 0xf100e005);
    n.set_op(2, O::Label(14));
    assert!(n.encode().is_err());
    for (mnemonic, limit) in [(M::Bf, 65536i32), (M::Bfl, 262144), (M::Bfcsel, 4096)] {
        let mut n = Instruction::new(Isa::Thumb, mnemonic, 0);
        n.set_profile(Profile::Microcontroller);
        n.set_op_count(if mnemonic == M::Bfcsel { 4 } else { 2 });
        n.set_op(0, O::Label(8));
        n.set_op(1, O::Label(4u32.wrapping_add((-limit) as u32)));
        if mnemonic == M::Bfcsel {
            n.set_op(2, O::Label(10));
            n.set_op(3, O::Condition(Condition::Ne));
        }
        assert!(n.encode().is_ok());
        n.set_op(1, O::Label(4u32.wrapping_add((limit - 2) as u32)));
        assert!(n.encode().is_ok());
        n.set_op(1, O::Label(4u32.wrapping_add(limit as u32)));
        assert!(n.encode().is_err());
    }
    assert!(decode(0xf16de001).is_invalid());
    assert!(decode(0xf16fe001).is_invalid());
    let i = decode(0xf140e005);
    assert!(!i.is_supported_by(FeatureSet::ALL.without(F::LowOverheadBranch)));
}
#[test]
fn baseline_m_wide_instructions_do_not_require_thumb2() {
    let features = FeatureSet::BASE.with(F::Thumb).with(F::Security);
    for word in [
        0xf000f800, 0xf3ef8010, 0xf3808810, 0xf3bf8f5f, 0xf3bf8f4f, 0xf3bf8f6f, 0xe97fe97f,
    ] {
        let i = decode(word);
        assert!(!i.is_invalid(), "{word:08x}");
        assert!(
            i.is_supported_by(features),
            "{}: {:?}",
            text(&i),
            i.required_features()
        );
    }
}
#[test]
fn every_standalone_narrow_m_profile_encoding_rebuilds_from_semantics() {
    let mut admitted = 0;
    for word in 0..=u16::MAX {
        let bytes = word.to_le_bytes();
        let i = Decoder::new(
            &bytes,
            0x1000,
            DecoderOptions {
                profile: Profile::Microcontroller,
                ..DecoderOptions::THUMB
            },
        )
        .decode();
        if i.is_invalid() {
            continue;
        }
        admitted += 1;
        let mut n = fresh(&i);
        assert!(n.set_len(2));
        n.set_flags(i.sets_flags());
        assert!(n.set_condition(i.condition()));
        assert!(n.set_it_mask(i.it_mask()));
        n.set_immediate_carry(i.immediate_carry());
        assert_eq!(n.encode().unwrap(), word as u32, "{word:04x} {}", text(&i));
    }
    assert!(
        admitted > 40000,
        "unexpectedly small M-profile narrow space: {admitted}"
    );
}

#[test]
fn every_narrow_word_rebuilds_in_last_and_nonlast_it_positions_by_profile() {
    for profile in [
        Profile::Application,
        Profile::RealTime,
        Profile::Microcontroller,
    ] {
        for mask in [4u8, 8] {
            let mut admitted = 0;
            for word in 0..=u16::MAX {
                if word >> 11 >= 29 {
                    continue;
                }
                let raw = word.to_le_bytes();
                let bytes = [mask, 0xbf, raw[0], raw[1]];
                let mut decoder = Decoder::new(
                    &bytes,
                    0x1000,
                    DecoderOptions {
                        profile,
                        ..DecoderOptions::THUMB
                    },
                );
                assert!(!decoder.decode().is_invalid());
                let i = decoder.decode();
                if i.is_invalid() {
                    continue;
                }
                admitted += 1;
                let mut n = fresh(&i);
                assert!(n.set_len(2));
                n.set_flags(i.sets_flags());
                assert!(n.set_condition(i.condition()));
                assert!(n.set_it_mask(i.it_mask()));
                n.set_in_it_block(i.in_it_block());
                n.set_last_in_it(i.last_in_it());
                n.set_immediate_carry(i.immediate_carry());
                let encoded = n.encode().unwrap_or_else(|error| {
                    panic!(
                        "{profile:?} IT mask {mask} {word:04x} {}: {error:?}",
                        text(&i)
                    )
                });
                // IT suppresses flags on narrow arithmetic. Distinct MOV/LSL
                // encodings can then share the same semantic instruction.
                let raw = (encoded as u16).to_le_bytes();
                let rebuilt_bytes = [mask, 0xbf, raw[0], raw[1]];
                let mut rebuilt = Decoder::new(
                    &rebuilt_bytes,
                    0x1000,
                    DecoderOptions {
                        profile,
                        ..DecoderOptions::THUMB
                    },
                );
                rebuilt.decode();
                let rebuilt = rebuilt.decode();
                assert_eq!(
                    (text(&rebuilt), rebuilt.flag_access()),
                    (text(&i), i.flag_access()),
                    "{profile:?} IT mask {mask} {word:04x}->{encoded:04x}"
                );
            }
            assert!(admitted > 30000, "{profile:?} mask {mask}: {admitted}");
        }
    }
}
