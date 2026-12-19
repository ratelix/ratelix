use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::case::CaseError;
use crate::json::{members, text_of};
use crate::play::Problem;
use crate::value::{Address, Amount, Word, decode_hex};

pub const WORD_BYTES: usize = 32;
const PART_MEMBERS: [&str; 4] = ["word", "uint", "init", "abi"];
const BYTES_FIELD: &str = "bytes";

/// Bytes written as parts joined in order; some parts are known only when the case runs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Expression(pub Vec<Part>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    Hex(Vec<u8>),
    Word(String),
    Uint(Amount),
    Init(String),
    Abi(Vec<Field>),
}

/// One argument of an ABI tuple: a 32-byte head, or `bytes` placed in the tail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Field {
    Head(Part),
    Bytes(Expression),
}

/// What the parts that name something refer to.
pub struct Scope<'a> {
    pub names: &'a BTreeMap<String, Address>,
    pub codes: &'a BTreeMap<String, Vec<u8>>,
}

impl Expression {
    pub fn parse(value: &Value, member: &'static str) -> Result<Self, CaseError> {
        match value {
            Value::Array(parts) => {
                parts.iter().map(|part| parse_part(part, member)).collect::<Result<Vec<_>, _>>().map(Self)
            }
            _ => parse_part(value, member).map(|part| Self(vec![part])),
        }
    }

    pub fn resolve(&self, scope: &Scope) -> Result<Vec<u8>, Problem> {
        let mut bytes = Vec::new();
        for part in &self.0 {
            bytes.extend(part.resolve(scope)?);
        }
        Ok(bytes)
    }

    /// Every program whose init code the expression holds.
    pub fn programs(&self, into: &mut BTreeSet<String>) {
        for part in &self.0 {
            part.programs(into);
        }
    }
}

impl Part {
    fn resolve(&self, scope: &Scope) -> Result<Vec<u8>, Problem> {
        match self {
            Self::Hex(bytes) => Ok(bytes.clone()),
            Self::Word(name) => {
                let address = scope.names.get(name).ok_or_else(|| Problem::UnknownName(name.clone()))?;
                Ok(low_word(&address.0).to_vec())
            }
            Self::Uint(amount) => Ok(amount.0.to_vec()),
            Self::Init(program) => {
                scope.codes.get(program).cloned().ok_or_else(|| Problem::MissingCode(program.clone()))
            }
            Self::Abi(fields) => encode_tuple(fields, scope),
        }
    }

    fn programs(&self, into: &mut BTreeSet<String>) {
        match self {
            Self::Init(program) => {
                into.insert(program.clone());
            }
            Self::Abi(fields) => {
                for field in fields {
                    match field {
                        Field::Head(part) => part.programs(into),
                        Field::Bytes(expression) => expression.programs(into),
                    }
                }
            }
            Self::Hex(_) | Self::Word(_) | Self::Uint(_) => {}
        }
    }
}

fn parse_part(value: &Value, member: &'static str) -> Result<Part, CaseError> {
    if let Some(text) = value.as_str() {
        return decode_hex(text).map(Part::Hex).map_err(|error| CaseError::Value { member, error });
    }
    let object = members(value, "a part", &[], &PART_MEMBERS)?;
    let mut entries = object.iter();
    let (Some((kind, inner)), None) = (entries.next(), entries.next()) else {
        return Err(CaseError::Part(member));
    };
    match kind.as_str() {
        "word" => Ok(Part::Word(text_of(inner, "word")?.to_owned())),
        "uint" => {
            let text = text_of(inner, "uint")?;
            Amount::parse(text).map(Part::Uint).map_err(|error| CaseError::Value { member: "uint", error })
        }
        "init" => Ok(Part::Init(text_of(inner, "init")?.to_owned())),
        _ => parse_fields(inner).map(Part::Abi),
    }
}

fn parse_fields(value: &Value) -> Result<Vec<Field>, CaseError> {
    let fields = value.as_array().ok_or(CaseError::NotList("abi"))?;
    fields.iter().map(parse_field).collect()
}

fn parse_field(value: &Value) -> Result<Field, CaseError> {
    if value.get(BYTES_FIELD).is_none() {
        return parse_part(value, "abi").map(Field::Head);
    }
    let object = members(value, "a bytes field", &[BYTES_FIELD], &[])?;
    Expression::parse(&object[BYTES_FIELD], BYTES_FIELD).map(Field::Bytes)
}

fn encode_tuple(fields: &[Field], scope: &Scope) -> Result<Vec<u8>, Problem> {
    let head_length = fields.len() * WORD_BYTES;
    let mut head = Vec::with_capacity(head_length);
    let mut tail = Vec::new();
    for field in fields {
        match field {
            Field::Head(part) => {
                let word = part.resolve(scope)?;
                if word.len() != WORD_BYTES {
                    return Err(Problem::NotAWord(word.len()));
                }
                head.extend(word);
            }
            Field::Bytes(expression) => {
                let bytes = expression.resolve(scope)?;
                head.extend(low_word(&(head_length + tail.len()).to_be_bytes()));
                tail.extend(low_word(&bytes.len().to_be_bytes()));
                tail.extend(&bytes);
                tail.resize(tail.len().next_multiple_of(WORD_BYTES), 0);
            }
        }
    }
    head.extend(tail);
    Ok(head)
}

fn low_word(bytes: &[u8]) -> [u8; WORD_BYTES] {
    Word::from_low_bytes(bytes).unwrap_or_default().0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Expression {
        Expression::parse(&serde_json::from_str(text).unwrap(), "input").unwrap()
    }

    #[test]
    fn joins_hex_and_named_words() {
        let names = BTreeMap::from([("alice".to_owned(), Address([0xa1; 20]))]);
        let codes = BTreeMap::new();
        let scope = Scope { names: &names, codes: &codes };
        let bytes = parse(r#"["0x70a08231", {"word": "alice"}]"#).resolve(&scope).unwrap();
        assert_eq!(bytes.len(), 4 + WORD_BYTES);
        assert_eq!(bytes[..16], [0x70, 0xa0, 0x82, 0x31, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(bytes[16..], [0xa1; 20]);
        let unknown = parse(r#"{"word": "bob"}"#).resolve(&scope);
        assert_eq!(unknown, Err(Problem::UnknownName("bob".to_owned())));
    }

    #[test]
    fn encodes_heads_then_bytes_tails() {
        let names = BTreeMap::new();
        let codes = BTreeMap::from([("token".to_owned(), vec![0x60, 0x80])]);
        let scope = Scope { names: &names, codes: &codes };
        let expression = parse(r#"[{"abi": [{"uint": "7"}, {"bytes": {"init": "token"}}]}]"#);
        let mut programs = BTreeSet::new();
        expression.programs(&mut programs);
        assert_eq!(programs, BTreeSet::from(["token".to_owned()]));
        let mut expected = vec![0; 4 * WORD_BYTES];
        expected[WORD_BYTES - 1] = 7;
        expected[2 * WORD_BYTES - 1] = 0x40;
        expected[3 * WORD_BYTES - 1] = 2;
        expected[3 * WORD_BYTES] = 0x60;
        expected[3 * WORD_BYTES + 1] = 0x80;
        assert_eq!(expression.resolve(&scope).unwrap(), expected);
    }

    #[test]
    fn refuses_a_part_of_two_kinds() {
        let value = serde_json::from_str(r#"{"word": "alice", "uint": "1"}"#).unwrap();
        assert_eq!(Expression::parse(&value, "input"), Err(CaseError::Part("input")));
    }
}
