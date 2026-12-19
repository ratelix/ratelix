//! Built bytecode: no forbidden opcode, and no opcode outside the call table, as an instruction outside push data.
//! Its opcode list is kept apart from the compiler's on purpose: a check sharing its subject's table can only agree.

use std::ffi::OsStr;
use std::path::Path;

use crate::outcome::{Finding, Outcome};
use crate::repository::Repository;

const PROGRAMS: &str = "programs/";
const BYTES_EXTENSION: &str = "bin";
const HEX_EXTENSION: &str = "hex";
const PUSH1: u8 = 0x60;
const PUSH32: u8 = 0x7f;

/// What an opcode is to a contract, by the Yellow Paper's Appendix H and EIP-1153, EIP-3855, EIP-5656 and EIP-7939.
#[derive(Debug, PartialEq, Eq)]
enum Kind {
    Allowed,
    Forbidden(&'static str),
    OutsideCallTable(&'static str),
    Unassigned,
}

/// Runs the check on every tracked bytecode file under `programs/`: `.bin` holds bytes, `.hex` hex text.
pub fn run(repository: &Repository) -> Outcome {
    let mut refused = Vec::new();
    for path in repository.files().iter().filter(|path| path.starts_with(PROGRAMS)) {
        let decode: fn(&[u8]) -> Result<Vec<u8>, String> = match Path::new(path).extension().and_then(OsStr::to_str) {
            Some(BYTES_EXTENSION) => |bytes| Ok(bytes.to_vec()),
            Some(HEX_EXTENSION) => decode_hex,
            _ => continue,
        };
        match repository.read(path).map_err(|error| error.to_string()).and_then(|bytes| decode(&bytes)) {
            Ok(code) => refused.extend(refused_instructions(&code).into_iter().map(|problem| Finding::new(path, problem))),
            Err(problem) => refused.push(Finding::new(path, format!("can't be read as bytecode: {problem}"))),
        }
    }
    Outcome::refusing(refused)
}

fn decode_hex(text: &[u8]) -> Result<Vec<u8>, String> {
    let digits: Vec<u8> = text.iter().copied().filter(|byte| !byte.is_ascii_whitespace()).collect();
    let digits = digits.strip_prefix(b"0x").unwrap_or(&digits);
    if digits.len() % 2 != 0 {
        return Err("an odd number of hex digits".to_owned());
    }
    digits
        .chunks(2)
        .map(|pair| {
            let text = std::str::from_utf8(pair).map_err(|error| error.to_string())?;
            u8::from_str_radix(text, 16).map_err(|_| format!("{text} is not a hex byte"))
        })
        .collect()
}

fn refused_instructions(code: &[u8]) -> Vec<String> {
    let mut found = Vec::new();
    let mut offset = 0;
    while let Some(&opcode) = code.get(offset) {
        match kind(opcode) {
            Kind::Allowed => {}
            Kind::Forbidden(name) => found.push(format!("offset {offset}: {name} is forbidden")),
            Kind::OutsideCallTable(name) => found.push(format!("offset {offset}: {name} is not in the call table")),
            Kind::Unassigned => found.push(format!("offset {offset}: 0x{opcode:02x} is no opcode")),
        }
        offset += 1 + push_data_bytes(opcode);
    }
    found
}

fn push_data_bytes(opcode: u8) -> usize {
    if (PUSH1..=PUSH32).contains(&opcode) { usize::from(opcode - PUSH1) + 1 } else { 0 }
}

fn kind(opcode: u8) -> Kind {
    match opcode {
        0x00..=0x0b
        | 0x10..=0x1e
        | 0x20
        | 0x30
        | 0x31
        | 0x33..=0x39
        | 0x3d
        | 0x3e
        | 0x42
        | 0x43
        | 0x46
        | 0x47
        | 0x50..=0xa4
        | 0xf1
        | 0xf3
        | 0xf5
        | 0xfa
        | 0xfd
        | 0xfe => Kind::Allowed,
        0xf0 => Kind::Forbidden("CREATE"),
        0xf2 => Kind::Forbidden("CALLCODE"),
        0xf4 => Kind::Forbidden("DELEGATECALL"),
        0xff => Kind::Forbidden("SELFDESTRUCT"),
        _ => outside_call_table(opcode).map_or(Kind::Unassigned, Kind::OutsideCallTable),
    }
}

fn outside_call_table(opcode: u8) -> Option<&'static str> {
    let name = match opcode {
        0x32 => "ORIGIN",
        0x3a => "GASPRICE",
        0x3b => "EXTCODESIZE",
        0x3c => "EXTCODECOPY",
        0x3f => "EXTCODEHASH",
        0x40 => "BLOCKHASH",
        0x41 => "COINBASE",
        0x44 => "PREVRANDAO",
        0x45 => "GASLIMIT",
        0x48 => "BASEFEE",
        0x49 => "BLOBHASH",
        0x4a => "BLOBBASEFEE",
        _ => return None,
    };
    Some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_code_built_from_allowed_opcodes() {
        assert!(refused_instructions(&[0x60, 0x01, 0x60, 0x02, 0x01, 0x00]).is_empty());
    }

    #[test]
    fn refuses_each_forbidden_opcode() {
        assert_eq!(refused_instructions(&[0xf0, 0xf2, 0xf4, 0xff]).len(), 4);
    }

    #[test]
    fn refuses_an_opcode_outside_the_call_table() {
        assert_eq!(refused_instructions(&[0x32]), vec!["offset 0: ORIGIN is not in the call table"]);
    }

    #[test]
    fn refuses_a_byte_that_is_no_opcode() {
        assert_eq!(refused_instructions(&[0x0c]), vec!["offset 0: 0x0c is no opcode"]);
    }

    #[test]
    fn skips_push_data_that_looks_like_a_forbidden_opcode() {
        assert!(refused_instructions(&[0x61, 0xf4, 0xff, 0x00]).is_empty());
        let mut push32 = vec![PUSH32];
        push32.extend([0xf4; 32]);
        assert!(refused_instructions(&push32).is_empty());
    }

    #[test]
    fn finds_a_forbidden_opcode_right_after_push_data() {
        assert_eq!(refused_instructions(&[0x60, 0x00, 0xf4]), vec!["offset 2: DELEGATECALL is forbidden"]);
    }

    #[test]
    fn decodes_hex_with_a_prefix_and_line_breaks() {
        assert_eq!(decode_hex(b"0x6001\n00\n"), Ok(vec![0x60, 0x01, 0x00]));
        assert!(decode_hex(b"600").is_err());
    }
}
