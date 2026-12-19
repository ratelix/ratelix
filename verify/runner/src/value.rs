use std::fmt;

const HEX_PREFIX: &str = "0x";
const HEX_DIGITS: &[u8; 16] = b"0123456789abcdef";
const BYTE_RADIX: u16 = 256;
const RISE: char = '+';
const FALL: char = '-';

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Address(pub [u8; 20]);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Word(pub [u8; 32]);

/// An unsigned 256-bit quantity, big-endian.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Amount(pub [u8; 32]);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ValueError {
    MissingPrefix(String),
    NotLowercaseHex(String),
    OddLength(String),
    WrongLength { text: String, bytes: usize },
    NotDecimal(String),
    LeadingZero(String),
    TooLarge(String),
    Unsigned(String),
    NoChange(String),
}

impl fmt::Display for ValueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingPrefix(text) => write!(f, "{text:?} does not start with 0x"),
            Self::NotLowercaseHex(text) => write!(f, "{text:?} is not lowercase hex"),
            Self::OddLength(text) => write!(f, "{text:?} has an odd number of hex digits"),
            Self::WrongLength { text, bytes } => write!(f, "{text:?} is not {bytes} bytes"),
            Self::NotDecimal(text) => write!(f, "{text:?} is not a string of decimal digits"),
            Self::LeadingZero(text) => write!(f, "{text:?} has a leading zero"),
            Self::TooLarge(text) => write!(f, "{text:?} is too large"),
            Self::Unsigned(text) => write!(f, "{text:?} does not start with {RISE} or {FALL}"),
            Self::NoChange(text) => write!(f, "{text:?} changes nothing"),
        }
    }
}

impl std::error::Error for ValueError {}

pub fn encode_hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(HEX_PREFIX.len() + 2 * bytes.len());
    text.push_str(HEX_PREFIX);
    for byte in bytes {
        text.push(char::from(HEX_DIGITS[usize::from(byte >> 4)]));
        text.push(char::from(HEX_DIGITS[usize::from(byte & 0x0f)]));
    }
    text
}

pub fn decode_hex(text: &str) -> Result<Vec<u8>, ValueError> {
    let digits = text
        .strip_prefix(HEX_PREFIX)
        .ok_or_else(|| ValueError::MissingPrefix(text.to_owned()))?;
    if !digits.len().is_multiple_of(2) {
        return Err(ValueError::OddLength(text.to_owned()));
    }
    digits
        .as_bytes()
        .chunks(2)
        .map(|pair| match (nibble(pair[0]), nibble(pair[1])) {
            (Some(high), Some(low)) => Ok((high << 4) | low),
            _ => Err(ValueError::NotLowercaseHex(text.to_owned())),
        })
        .collect()
}

fn nibble(digit: u8) -> Option<u8> {
    match digit {
        b'0'..=b'9' => Some(digit - b'0'),
        b'a'..=b'f' => Some(digit - b'a' + 10),
        _ => None,
    }
}

fn decode_fixed<const N: usize>(text: &str) -> Result<[u8; N], ValueError> {
    decode_hex(text)?
        .try_into()
        .map_err(|_| ValueError::WrongLength { text: text.to_owned(), bytes: N })
}

fn check_decimal(text: &str) -> Result<(), ValueError> {
    if text.is_empty() || !text.bytes().all(|digit| digit.is_ascii_digit()) {
        return Err(ValueError::NotDecimal(text.to_owned()));
    }
    if text.len() > 1 && text.starts_with('0') {
        return Err(ValueError::LeadingZero(text.to_owned()));
    }
    Ok(())
}

pub fn parse_count(text: &str) -> Result<u64, ValueError> {
    check_decimal(text)?;
    text.parse().map_err(|_| ValueError::TooLarge(text.to_owned()))
}

impl Address {
    pub const ZERO: Self = Self([0; 20]);

    pub fn parse(text: &str) -> Result<Self, ValueError> {
        decode_fixed(text).map(Self)
    }

    pub fn to_hex(&self) -> String {
        encode_hex(&self.0)
    }
}

impl Word {
    pub const ZERO: Self = Self([0; 32]);

    pub fn parse(text: &str) -> Result<Self, ValueError> {
        decode_fixed(text).map(Self)
    }

    /// Places `bytes` at the low end of a word, as the EVM widens a shorter value.
    pub fn from_low_bytes(bytes: &[u8]) -> Option<Self> {
        let start = 32usize.checked_sub(bytes.len())?;
        let mut word = [0; 32];
        word[start..].copy_from_slice(bytes);
        Some(Self(word))
    }

    /// A word written with up to 32 bytes, widened at the low end.
    pub fn parse_short(text: &str) -> Result<Self, ValueError> {
        let bytes = decode_hex(text)?;
        Self::from_low_bytes(&bytes).ok_or_else(|| ValueError::WrongLength { text: text.to_owned(), bytes: 32 })
    }

    pub fn to_hex(&self) -> String {
        encode_hex(&self.0)
    }

    pub fn is_zero(&self) -> bool {
        *self == Self::ZERO
    }

    pub fn low_address(&self) -> Address {
        let mut address = [0; 20];
        address.copy_from_slice(&self.0[12..]);
        Address(address)
    }

    /// The word as a `usize`, if its value fits.
    pub fn to_usize(&self) -> Option<usize> {
        let width = size_of::<usize>();
        let (high, low) = self.0.split_at(32 - width);
        if high.iter().any(|byte| *byte != 0) {
            return None;
        }
        Some(usize::from_be_bytes(low.try_into().ok()?))
    }
}

impl Amount {
    pub const ZERO: Self = Self([0; 32]);

    pub fn parse(text: &str) -> Result<Self, ValueError> {
        check_decimal(text)?;
        let mut amount = Self::ZERO;
        for digit in text.bytes() {
            if !amount.times_ten_plus(digit - b'0') {
                return Err(ValueError::TooLarge(text.to_owned()));
            }
        }
        Ok(amount)
    }

    pub fn is_zero(&self) -> bool {
        *self == Self::ZERO
    }

    pub fn to_decimal(&self) -> String {
        if self.is_zero() {
            return "0".to_owned();
        }
        let mut rest = *self;
        let mut digits = Vec::new();
        while !rest.is_zero() {
            digits.push(char::from(b'0' + rest.divide_by_ten()));
        }
        digits.iter().rev().collect()
    }

    /// `self - other`, unless `other` is larger.
    pub fn checked_sub(&self, other: &Self) -> Option<Self> {
        if self < other {
            return None;
        }
        let mut difference = Self::ZERO;
        let mut borrow = 0u16;
        for index in (0..self.0.len()).rev() {
            let value = BYTE_RADIX + u16::from(self.0[index]) - u16::from(other.0[index]) - borrow;
            difference.0[index] = value.to_le_bytes()[0];
            borrow = u16::from(value < BYTE_RADIX);
        }
        Some(difference)
    }

    fn times_ten_plus(&mut self, digit: u8) -> bool {
        let mut carry = u16::from(digit);
        for byte in self.0.iter_mut().rev() {
            let [low, high] = (u16::from(*byte) * 10 + carry).to_le_bytes();
            *byte = low;
            carry = u16::from(high);
        }
        carry == 0
    }

    fn divide_by_ten(&mut self) -> u8 {
        let mut remainder = 0u16;
        for byte in &mut self.0 {
            let value = remainder * BYTE_RADIX + u16::from(*byte);
            *byte = (value / 10).to_le_bytes()[0];
            remainder = value % 10;
        }
        remainder.to_le_bytes()[0]
    }
}

/// A balance's change: a rise or a fall of a nonzero amount.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change {
    pub rise: bool,
    pub amount: Amount,
}

impl Change {
    pub fn parse(text: &str) -> Result<Self, ValueError> {
        let (rise, digits) = if let Some(digits) = text.strip_prefix(RISE) {
            (true, digits)
        } else if let Some(digits) = text.strip_prefix(FALL) {
            (false, digits)
        } else {
            return Err(ValueError::Unsigned(text.to_owned()));
        };
        let amount = Amount::parse(digits)?;
        if amount.is_zero() {
            return Err(ValueError::NoChange(text.to_owned()));
        }
        Ok(Self { rise, amount })
    }

    /// How `before` became `after`, if it changed.
    pub fn between(before: &Amount, after: &Amount) -> Option<Self> {
        if let Some(amount) = after.checked_sub(before) {
            return (!amount.is_zero()).then_some(Self { rise: true, amount });
        }
        before.checked_sub(after).map(|amount| Self { rise: false, amount })
    }
}

impl fmt::Display for Change {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.rise { RISE } else { FALL };
        write!(f, "{sign}{}", self.amount.to_decimal())
    }
}

impl From<u64> for Amount {
    fn from(value: u64) -> Self {
        let mut amount = Self::ZERO;
        amount.0[24..].copy_from_slice(&value.to_be_bytes());
        amount
    }
}

impl From<Word> for Amount {
    fn from(word: Word) -> Self {
        Self(word.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAX: &str =
        "115792089237316195423570985008687907853269984665640564039457584007913129639935";

    #[test]
    fn amounts_survive_decimal() {
        for text in ["0", "1", "10", "29563", "1000000000000000000", MAX] {
            assert_eq!(Amount::parse(text).unwrap().to_decimal(), text);
        }
    }

    #[test]
    fn amounts_refuse_other_spellings() {
        for text in ["", "01", "-1", "1e3", " 1", "0x10"] {
            assert!(Amount::parse(text).is_err(), "{text}");
        }
        let above_max = "115792089237316195423570985008687907853269984665640564039457584007913129639936";
        assert_eq!(Amount::parse(above_max), Err(ValueError::TooLarge(above_max.to_owned())));
    }

    #[test]
    fn hex_is_lowercase_with_prefix() {
        assert_eq!(encode_hex(&[]), "0x");
        assert_eq!(encode_hex(&[0xa9, 0x05, 0x9c, 0xbb]), "0xa9059cbb");
        assert_eq!(decode_hex("0xa9059cbb").unwrap(), vec![0xa9, 0x05, 0x9c, 0xbb]);
        assert!(decode_hex("0xA9").is_err());
        assert!(decode_hex("a9").is_err());
        assert!(decode_hex("0xa").is_err());
    }

    #[test]
    fn addresses_and_words_have_fixed_lengths() {
        let address = "0x00000000000000000000000000000000000a11ce";
        assert_eq!(Address::parse(address).unwrap().to_hex(), address);
        assert!(Address::parse("0x0a11ce").is_err());
        let word = Word::from_low_bytes(&[0x0a]).unwrap();
        assert_eq!(
            word.to_hex(),
            "0x000000000000000000000000000000000000000000000000000000000000000a"
        );
        assert_eq!(word.to_usize(), Some(10));
    }

    #[test]
    fn changes_carry_a_sign_and_survive_subtraction() {
        let before = Amount::parse("1000000000000000000").unwrap();
        let after = Amount::parse("518605002942907593").unwrap();
        let fall = Change::between(&before, &after).unwrap();
        assert_eq!(fall.to_string(), "-481394997057092407");
        assert_eq!(Change::parse("-481394997057092407"), Ok(fall));
        assert_eq!(Change::between(&after, &before).unwrap().to_string(), "+481394997057092407");
        assert_eq!(Change::between(&before, &before), None);
        assert_eq!(Change::parse("5"), Err(ValueError::Unsigned("5".to_owned())));
        assert_eq!(Change::parse("+0"), Err(ValueError::NoChange("+0".to_owned())));
    }

    #[test]
    fn short_words_widen_at_the_low_end() {
        assert_eq!(Word::parse_short("0x01").unwrap(), Word::from_low_bytes(&[1]).unwrap());
        assert!(Word::parse_short(&format!("0x{}", "00".repeat(33))).is_err());
    }

    #[test]
    fn counts_are_plain_decimal() {
        assert_eq!(parse_count("100000"), Ok(100_000));
        assert!(parse_count("007").is_err());
        assert!(parse_count("18446744073709551616").is_err());
    }
}
