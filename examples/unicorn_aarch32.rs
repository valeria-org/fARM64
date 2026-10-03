//! Batch semantic exporter for an independent execution oracle.
//!
//! One stdin TSV request per line:
//! `mode<TAB>ip_hex<TAB>prefix_hex_or_-<TAB>target_hex[<TAB>edits]`
//! Modes: arm/thumb (Application), rarm/rthumb (RealTime), mthumb (M).
//! Edits apply to the target: reg:operand:id;imm:operand:value;
//! mem_base:id;mem_index:id;mem_disp:signed;branch:hex_target.
//! Numeric edit values are decimal or explicitly prefixed with 0x; IP and
//! branch targets are hexadecimal. Output is one JSON object per request.
//! Every instruction is freshly rebuilt using public semantic fields, keeping
//! IT/VPT context. This host example uses std; the library needs no allocator.
use fARM64::arm32::{Decoder, DecoderOptions, Formatter, Instruction, Profile, Register, Shift};
use std::fmt::Write as _;
use std::io::{self, BufRead, Write as _};

fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 32 => write!(out, "\\u{:04x}", c as u32).unwrap(),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(out, "{byte:02x}").unwrap();
    }
    out
}
fn bytes(text: &str) -> Result<Vec<u8>, String> {
    if text == "-" || text.is_empty() {
        return Ok(Vec::new());
    }
    if !text.is_ascii() || text.len() % 2 != 0 {
        return Err("hex must contain complete ASCII byte pairs".into());
    }
    text.as_bytes()
        .chunks_exact(2)
        .map(|pair| {
            let pair = std::str::from_utf8(pair).map_err(|_| "invalid hex")?;
            u8::from_str_radix(pair, 16).map_err(|_| "invalid hex byte".into())
        })
        .collect()
}
fn number(text: &str) -> Result<u64, String> {
    if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16).map_err(|_| "invalid integer".into())
    } else {
        text.parse().map_err(|_| "invalid integer".into())
    }
}
fn hex_ip(text: &str) -> Result<u32, String> {
    u32::from_str_radix(
        text.strip_prefix("0x")
            .or_else(|| text.strip_prefix("0X"))
            .unwrap_or(text),
        16,
    )
    .map_err(|_| "IP/branch target must be a 32-bit hexadecimal integer".into())
}
fn register(text: &str) -> Result<Register, String> {
    let id = u8::try_from(number(text)?).map_err(|_| "register ID out of range")?;
    Register::from_id(id).ok_or_else(|| "unknown register ID".into())
}
fn fresh(i: &Instruction) -> Result<Instruction, String> {
    let mut out = Instruction::new(i.isa(), i.mnemonic(), i.ip());
    if !out.set_len(i.len()) || !out.set_condition(i.condition()) {
        return Err("invalid semantic width/condition".into());
    }
    out.set_profile(i.profile());
    out.set_flags(i.sets_flags());
    out.set_immediate_carry(i.immediate_carry());
    out.set_vector_suffix(i.vector_suffix());
    out.set_in_it_block(i.in_it_block());
    out.set_last_in_it(i.last_in_it());
    out.set_vector_predicate(i.vector_predicate());
    if !out.set_it_mask(i.it_mask()) || !out.set_vpt_mask(i.vpt_mask()) {
        return Err("invalid semantic predication mask".into());
    }
    for &operand in i.operands() {
        if !out.push_op(operand) {
            return Err("too many operands".into());
        }
    }
    Ok(out)
}
fn edits(i: &mut Instruction, text: &str) -> Result<(), String> {
    for edit in text.split(';').filter(|s| !s.is_empty()) {
        let fields: Vec<_> = edit.split(':').collect();
        let success = match fields.as_slice() {
            ["reg", index, id] => i.set_op_register(
                usize::try_from(number(index)?).map_err(|_| "operand index out of range")?,
                register(id)?,
            ),
            ["imm", index, value] => i.set_op_immediate(
                usize::try_from(number(index)?).map_err(|_| "operand index out of range")?,
                number(value)?,
            ),
            ["mem_base", id] => i.set_memory_base(register(id)?),
            ["mem_index", id] => i.set_memory_index(register(id)?),
            ["mem_disp", value] => i.set_memory_displacement64(
                value.parse().map_err(|_| "invalid signed displacement")?,
            ),
            ["branch", target] => i.set_near_branch_target(hex_ip(target)?),
            _ => return Err(format!("unknown edit syntax: {edit}")),
        };
        if !success {
            return Err(format!("edit does not apply to the target: {edit}"));
        }
    }
    Ok(())
}
fn optional_register(register: Option<Register>) -> String {
    register.map_or_else(|| "null".into(), |r| (r as u8).to_string())
}

fn export(line: &str) -> Result<String, String> {
    let fields: Vec<_> = line.split('\t').collect();
    if !(4..=5).contains(&fields.len()) {
        return Err("expected mode<TAB>ip_hex<TAB>prefix_or_-<TAB>target_hex[<TAB>edits]".into());
    }
    let mode = fields[0];
    let mut options = match mode {
        "arm" | "rarm" => DecoderOptions::ARM,
        "thumb" | "rthumb" | "mthumb" => DecoderOptions::THUMB,
        _ => return Err("unknown mode; use arm/thumb/rarm/rthumb/mthumb".into()),
    };
    options.profile = match mode {
        "rarm" | "rthumb" => Profile::RealTime,
        "mthumb" => Profile::Microcontroller,
        _ => Profile::Application,
    };
    let ip = hex_ip(fields[1])?;
    let prefix = bytes(fields[2])?;
    let target_bytes = bytes(fields[3])?;
    if target_bytes.is_empty() {
        return Err("target instruction cannot be empty".into());
    }
    let mut original = prefix.clone();
    original.extend_from_slice(&target_bytes);
    if original.len() as u64 + ip as u64 > u32::MAX as u64 + 1 {
        return Err("instruction stream crosses the address-space boundary".into());
    }
    let mut decoder = Decoder::new(&original, ip, options);
    let mut encoded = Vec::with_capacity(original.len());
    let mut prefix_instruction_count = 0;
    while decoder.position() < prefix.len() {
        let old_position = decoder.position();
        let i = decoder.decode();
        if i.is_invalid() || decoder.position() <= old_position || decoder.position() > prefix.len()
        {
            return Err(format!(
                "invalid/incomplete prefix instruction at byte {old_position}"
            ));
        }
        let rebuilt = fresh(&i)?;
        let bytes = rebuilt
            .encode_bytes(options.endianness)
            .map_err(|e| format!("prefix encoding failed: {e:?}"))?;
        if bytes.len() != i.len() {
            return Err("semantic prefix encoding changed instruction width".into());
        }
        encoded.extend_from_slice(bytes.as_slice());
        prefix_instruction_count += 1;
    }
    let target = decoder.decode();
    if target.is_invalid() || decoder.position() != original.len() {
        return Err("target must contain exactly one complete, valid instruction".into());
    }
    let mut target = fresh(&target)?;
    let edit_text = fields.get(4).copied().unwrap_or("");
    edits(&mut target, edit_text)?;
    let encoded_target = target
        .encode_bytes(options.endianness)
        .map_err(|e| format!("target encoding failed: {e:?}"))?;
    encoded.extend_from_slice(encoded_target.as_slice());
    let mut text = String::new();
    Formatter::new()
        .format(&target, &mut text)
        .map_err(|_| "format failed")?;
    let info = target.info();
    let mut output = format!(
        "{{\"mode\":{},\"ip\":{ip},\"target_ip\":{},\"prefix_hex\":{},\"prefix_len\":{},\"prefix_instruction_count\":{prefix_instruction_count},\"original_hex\":{},\"encoded_hex\":{},\"target_original_hex\":{},\"target_encoded_hex\":{},\"len\":{},\"text\":{},\"edited\":{},\"fresh_word\":{},\"mnemonic\":{},\"condition\":{},\"in_it\":{},\"last_in_it\":{},\"vector_predicate\":{},\"vpt_mask\":{},\"flow\":{},\"flags\":{{\"read\":{},\"written\":{}}},\"operand_access\":[",
        quote(mode), target.ip(), quote(&hex(&prefix)), prefix.len(), quote(&hex(&original)), quote(&hex(&encoded)),
        quote(&hex(&target_bytes)), quote(&hex(encoded_target.as_slice())), target.len(), quote(&text), !edit_text.is_empty(), target.word(),
        quote(target.mnemonic().name()), target.condition() as u8, target.in_it_block(), target.last_in_it(),
        target.vector_predicate() as u8, target.vpt_mask(), info.flow_control() as u8, info.flag_access().read, info.flag_access().written
    );
    for index in 0..target.op_count() {
        if index != 0 {
            output.push(',');
        }
        write!(output, "{}", info.op_access(index) as u8).unwrap();
    }
    write!(
        output,
        "],\"required_features\":{},\"registers\":[",
        target.required_features().bits()
    )
    .unwrap();
    for (index, used) in info.used_registers().iter().enumerate() {
        if index != 0 {
            output.push(',');
        }
        let r = used.register;
        write!(
            output,
            "{{\"id\":{},\"width\":{},\"number\":{},\"access\":{},\"name\":{},\"class\":{}}}",
            r as u8,
            r.width_bits(),
            r.number(),
            used.access as u8,
            quote(r.name()),
            r.class() as u8
        )
        .unwrap();
    }
    output.push_str("],\"systems\":[");
    for (index, used) in info.used_system_registers().iter().enumerate() {
        if index != 0 {
            output.push(',');
        }
        write!(
            output,
            "{{\"name\":{},\"access\":{}}}",
            quote(used.register.name()),
            used.access as u8
        )
        .unwrap();
    }
    output.push_str("],\"memory\":[");
    for (index, memory) in info.used_memory().iter().enumerate() {
        if index != 0 {
            output.push(',');
        }
        let (kind, amount, shift_register) = match memory.shift {
            Some(Shift::Immediate(kind, amount)) => (quote(kind.name()), amount, "null".into()),
            Some(Shift::Register(kind, register)) => {
                (quote(kind.name()), 0, (register as u8).to_string())
            }
            None => ("null".into(), 0, "null".into()),
        };
        write!(output, "{{\"base_id\":{},\"index_id\":{},\"banked_base\":{},\"displacement\":{},\"size\":{},\"access\":{},\"shift_kind\":{},\"shift_amount\":{},\"shift_register\":{},\"add\":{},\"mode\":{}}}",
               memory.base as u8, optional_register(memory.index), memory.banked_base.map_or_else(|| "null".into(), |r| quote(r.name())),
               memory.displacement, memory.size_bytes, memory.access as u8, kind, amount, shift_register, memory.add, memory.mode as u8).unwrap();
    }
    output.push_str("]}");
    Ok(output)
}
fn main() -> io::Result<()> {
    if std::env::args().any(|s| s == "--help" || s == "-h") {
        println!("stdin TSV: mode\\tip_hex\\tprefix_hex_or_-\\ttarget_hex[\\tedits]\nmodes: arm/thumb/rarm/rthumb/mthumb\nedits: reg:operand:id;imm:operand:value;mem_base:id;mem_index:id;mem_disp:signed;branch:hex_target\nstdout: one JSON result/error per request; IP is hexadecimal");
        return Ok(());
    }
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    for line in stdin.lock().lines() {
        let line = line?;
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let result = export(&line).unwrap_or_else(|error| {
            let mut fields = line.split('\t');
            let mode = fields.next().unwrap_or("");
            let ip = fields.next().and_then(|ip| hex_ip(ip).ok()).unwrap_or(0);
            format!(
                "{{\"mode\":{},\"ip\":{ip},\"error\":{}}}",
                quote(mode),
                quote(&error)
            )
        });
        writeln!(out, "{result}")?;
        out.flush()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reconstructs_and_exports_edits_and_scalar_predication() {
        let arm = export("arm\t10000\t-\t010081e2\treg:0:3;imm:2:9").unwrap();
        assert!(arm.contains("\"target_encoded_hex\":\"093081e2\""));
        assert!(arm.contains("\"fresh_word\":0"));
        let thumb = export("thumb\t10000\t08bf\t0120").unwrap();
        assert!(thumb.contains("\"encoded_hex\":\"08bf0120\""));
        assert!(thumb.contains("\"target_ip\":65538"));
        assert!(thumb.contains("\"in_it\":true"));
        assert!(thumb.contains("\"last_in_it\":true"));
        assert!(thumb.contains("\"flags\":{\"read\":1073741824,\"written\":0}"));
    }
    #[test]
    fn reconstructs_vector_predication_and_shifted_memory() {
        let vector = export("mthumb\t10000\t71fe4d8f\t22ef4408").unwrap();
        assert!(vector.contains("\"encoded_hex\":\"71fe4d8f22ef4408\""));
        assert!(vector.contains("\"vector_predicate\":1"));
        assert!(vector.contains("\"required_features\":"));
        let memory = export("rarm\t10000\t-\t020191e7").unwrap();
        assert!(memory.contains("\"base_id\":1,\"index_id\":2"));
        assert!(memory.contains("\"shift_kind\":\"lsl\",\"shift_amount\":2"));
    }
    #[test]
    fn rejects_incomplete_streams_and_invalid_edits() {
        for request in [
            "arm\t10000\t-\t01",
            "thumb\t10000\t00f0\t0120",
            "thumb\t10000\t-\t01200221",
            "arm\t10000\t-\t010081e2\treg:0:999",
            "arm\t10000\t-\t010081e2\tmem_base:1",
        ] {
            assert!(export(request).is_err(), "{request}");
        }
        assert_eq!(quote("\"\\\t\u{1}"), "\"\\\"\\\\\\t\\u0001\"");
    }
}
