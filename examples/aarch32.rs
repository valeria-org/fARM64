//! Decode hexadecimal code bytes: `cargo run --example aarch32 -- thumb 01207047`.
use fARM64::arm32::{Decoder, DecoderOptions, Endianness, Formatter};

fn main() {
    let mut args = std::env::args().skip(1);
    let mode = args.next().expect("mode: arm, arm-be, thumb, or thumb-be");
    let mut options = match mode.as_str() {
        "arm" | "arm-be" => DecoderOptions::ARM,
        "thumb" | "thumb-be" | "mthumb" | "mthumb-be" => DecoderOptions::THUMB,
        _ => panic!("mode: arm, arm-be, thumb, or thumb-be"),
    };
    if mode.starts_with("mthumb") {
        options.profile = fARM64::arm32::Profile::Microcontroller;
    }
    if mode.ends_with("-be") {
        options.endianness = Endianness::Big;
    }
    let hex = args.next().unwrap_or_else(|| {
        use std::io::Read;
        let mut input = String::new();
        std::io::stdin().read_to_string(&mut input).unwrap();
        input
    });
    let hex: String = hex.chars().filter(|c| !c.is_whitespace()).collect();
    assert_eq!(hex.len() % 2, 0, "expected pairs of hex digits");
    let bytes: Vec<u8> = hex
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| {
            u8::from_str_radix(std::str::from_utf8(pair).expect("ASCII hex"), 16).expect("hex byte")
        })
        .collect();
    let mut decoder = Decoder::new(&bytes, 0, options);
    while decoder.can_decode() {
        let i = decoder.decode();
        if std::env::var_os("FARM64_VERIFY_ENCODE").is_some() {
            i.encode().unwrap_or_else(|error| {
                panic!(
                    "encode {:08x} {:?} {:?}: {:?}",
                    i.word(),
                    i.mnemonic(),
                    i.operands(),
                    error
                )
            });
        }
        let mut text = String::new();
        Formatter::new().format(&i, &mut text).unwrap();
        println!("{:08x}\t{}\t{}", i.ip(), i.len(), text);
    }
    if decoder.position() != bytes.len() {
        eprintln!("truncated instruction at byte {}", decoder.position());
        std::process::exit(1);
    }
}
