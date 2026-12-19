//! Geth's own spellings: quantities with `0x` and no leading zeros, data with or without `0x`.

use runner::Word;

pub fn quantity_word(text: &str) -> Result<Word, String> {
    let digits = text.strip_prefix("0x").ok_or_else(|| format!("{text:?} lacks 0x"))?;
    let padded = if digits.len().is_multiple_of(2) { digits.to_owned() } else { format!("0{digits}") };
    let bytes = bytes_of(&padded).ok_or_else(|| format!("{text:?} is not hex"))?;
    Word::from_low_bytes(&bytes).ok_or_else(|| format!("{text:?} is wider than a word"))
}

pub fn quantity_u64(text: &str) -> Result<u64, String> {
    let digits = text.strip_prefix("0x").ok_or_else(|| format!("{text:?} lacks 0x"))?;
    if !is_hex(digits) {
        return Err(format!("{text:?} is not hex"));
    }
    u64::from_str_radix(digits, 16).map_err(|error| format!("{text:?}: {error}"))
}

pub fn prefixed_bytes(text: &str) -> Result<Vec<u8>, String> {
    let digits = text.strip_prefix("0x").ok_or_else(|| format!("{text:?} lacks 0x"))?;
    unprefixed_bytes(digits)
}

pub fn unprefixed_bytes(text: &str) -> Result<Vec<u8>, String> {
    bytes_of(text).ok_or_else(|| format!("{text:?} is not an even number of hex digits"))
}

fn bytes_of(digits: &str) -> Option<Vec<u8>> {
    if !digits.len().is_multiple_of(2) || !is_hex(digits) {
        return None;
    }
    (0..digits.len())
        .step_by(2)
        .map(|start| u8::from_str_radix(&digits[start..start + 2], 16).ok())
        .collect()
}

fn is_hex(digits: &str) -> bool {
    digits.bytes().all(|digit| digit.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_stack_quantities() {
        assert_eq!(quantity_word("0x0").unwrap(), Word::ZERO);
        assert_eq!(quantity_word("0xa").unwrap(), Word::from_low_bytes(&[0x0a]).unwrap());
        assert_eq!(quantity_word("0x1f4").unwrap(), Word::from_low_bytes(&[0x01, 0xf4]).unwrap());
        assert!(quantity_word("1f4").is_err());
        assert!(quantity_word(&format!("0x1{}", "0".repeat(64))).is_err());
    }

    #[test]
    fn reads_gas_and_data() {
        assert_eq!(quantity_u64("0x5208").unwrap(), 21_000);
        assert_eq!(unprefixed_bytes("").unwrap(), Vec::<u8>::new());
        assert_eq!(unprefixed_bytes("03e8").unwrap(), vec![0x03, 0xe8]);
        assert_eq!(prefixed_bytes("0x6001").unwrap(), vec![0x60, 0x01]);
        assert!(unprefixed_bytes("3e8").is_err());
    }
}
