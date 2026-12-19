use std::collections::BTreeMap;
use std::fmt;

use serde_json::{Map, Value};

use crate::trace::{Account, Fork, Message, Run, State};
use crate::value::{Address, Amount, ValueError, Word, decode_hex, parse_count};
use crate::write::VERSION;

const CASE_MEMBERS: [&str; 3] = ["version", "state", "runs"];
const ACCOUNT_MEMBERS: [&str; 5] = ["address", "wei", "nonce", "code", "slots"];
const SLOT_MEMBERS: [&str; 2] = ["key", "word"];
const RUN_MEMBERS: [&str; 10] =
    ["fork", "chain", "block", "time", "sender", "op", "target", "wei", "input", "gas"];

/// A starting state and the runs that follow one another from it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Case {
    pub state: State,
    pub runs: Vec<Run>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CaseError {
    Json(String),
    NotObject(&'static str),
    NotList(&'static str),
    NotText(&'static str),
    Unknown { place: &'static str, member: String },
    Missing { place: &'static str, member: &'static str },
    Value { member: &'static str, error: ValueError },
    Version(String),
    Fork(String),
    Op(String),
    TwiceListed(String),
    ZeroSlot(String),
    NoRuns,
}

impl fmt::Display for CaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => write!(f, "not JSON: {error}"),
            Self::NotObject(place) => write!(f, "{place} is not an object"),
            Self::NotList(member) => write!(f, "{member} is not a list"),
            Self::NotText(member) => write!(f, "{member} is not a string"),
            Self::Unknown { place, member } => write!(f, "{place} has an unknown member {member:?}"),
            Self::Missing { place, member } => write!(f, "{place} lacks {member:?}"),
            Self::Value { member, error } => write!(f, "{member}: {error}"),
            Self::Version(version) => write!(f, "version {version:?} is not {VERSION:?}"),
            Self::Fork(fork) => write!(f, "unknown fork {fork:?}"),
            Self::Op(op) => write!(f, "unknown op {op:?}"),
            Self::TwiceListed(what) => write!(f, "{what} is listed twice"),
            Self::ZeroSlot(key) => write!(f, "slot {key} holds zero, which a case never lists"),
            Self::NoRuns => write!(f, "the case has no runs"),
        }
    }
}

impl std::error::Error for CaseError {}

pub fn parse_case(text: &str) -> Result<Case, CaseError> {
    let value: Value = serde_json::from_str(text).map_err(|error| CaseError::Json(error.to_string()))?;
    let case = members(&value, "the case", &CASE_MEMBERS)?;
    let version = string(case, "version")?;
    if version != VERSION {
        return Err(CaseError::Version(version.to_owned()));
    }
    let state = parse_state(list(case, "state")?)?;
    let runs = list(case, "runs")?.iter().map(parse_run).collect::<Result<Vec<_>, _>>()?;
    if runs.is_empty() {
        return Err(CaseError::NoRuns);
    }
    Ok(Case { state, runs })
}

fn parse_state(accounts: &[Value]) -> Result<State, CaseError> {
    let mut state = State::new();
    for value in accounts {
        let (address, account) = parse_account(value)?;
        if state.insert(address, account).is_some() {
            return Err(CaseError::TwiceListed(address.to_hex()));
        }
    }
    Ok(state)
}

fn parse_account(value: &Value) -> Result<(Address, Account), CaseError> {
    let object = members(value, "an account", &ACCOUNT_MEMBERS)?;
    let address = typed(object, "address", Address::parse)?;
    let mut account = Account {
        wei: typed(object, "wei", Amount::parse)?,
        nonce: typed(object, "nonce", parse_count)?,
        code: typed(object, "code", decode_hex)?,
        slots: BTreeMap::new(),
    };
    for slot in list(object, "slots")? {
        let slot = members(slot, "a slot", &SLOT_MEMBERS)?;
        let key = typed(slot, "key", Word::parse)?;
        let word = typed(slot, "word", Word::parse)?;
        if word.is_zero() {
            return Err(CaseError::ZeroSlot(key.to_hex()));
        }
        if account.slots.insert(key, word).is_some() {
            return Err(CaseError::TwiceListed(key.to_hex()));
        }
    }
    Ok((address, account))
}

fn parse_run(value: &Value) -> Result<Run, CaseError> {
    let object = members(value, "a run", &RUN_MEMBERS)?;
    let fork = string(object, "fork")?;
    let op = string(object, "op")?;
    Ok(Run {
        fork: Fork::parse(fork).ok_or_else(|| CaseError::Fork(fork.to_owned()))?,
        chain: typed(object, "chain", parse_count)?,
        block: typed(object, "block", parse_count)?,
        time: typed(object, "time", parse_count)?,
        sender: typed(object, "sender", Address::parse)?,
        op: Message::parse(op).ok_or_else(|| CaseError::Op(op.to_owned()))?,
        target: typed(object, "target", Address::parse)?,
        wei: typed(object, "wei", Amount::parse)?,
        input: typed(object, "input", decode_hex)?,
        gas: typed(object, "gas", parse_count)?,
    })
}

fn members<'a>(
    value: &'a Value,
    place: &'static str,
    expected: &[&'static str],
) -> Result<&'a Map<String, Value>, CaseError> {
    let object = value.as_object().ok_or(CaseError::NotObject(place))?;
    if let Some(member) = object.keys().find(|key| !expected.iter().any(|member| *member == key.as_str())) {
        return Err(CaseError::Unknown { place, member: member.clone() });
    }
    if let Some(member) = expected.iter().copied().find(|member| !object.contains_key(*member)) {
        return Err(CaseError::Missing { place, member });
    }
    Ok(object)
}

fn string<'a>(object: &'a Map<String, Value>, member: &'static str) -> Result<&'a str, CaseError> {
    object.get(member).and_then(Value::as_str).ok_or(CaseError::NotText(member))
}

fn list<'a>(object: &'a Map<String, Value>, member: &'static str) -> Result<&'a [Value], CaseError> {
    object
        .get(member)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .ok_or(CaseError::NotList(member))
}

fn typed<T>(
    object: &Map<String, Value>,
    member: &'static str,
    parse: impl Fn(&str) -> Result<T, ValueError>,
) -> Result<T, CaseError> {
    parse(string(object, member)?).map_err(|error| CaseError::Value { member, error })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOCUMENT: &str = include_str!("../../../docs/trace-format.md");

    fn documented_case() -> &'static str {
        let inputs = DOCUMENT.split("## Inputs").nth(1).unwrap();
        inputs.split("```json\n").nth(1).unwrap().split("```").next().unwrap()
    }

    #[test]
    fn parses_the_documented_case() {
        let case = parse_case(documented_case()).unwrap();
        assert_eq!(case.state.len(), 2);
        assert_eq!(case.runs.len(), 2);
        let first = &case.runs[0];
        assert_eq!(first.fork, Fork::Hooke);
        assert_eq!(first.op, Message::Call);
        assert_eq!(case.runs[1].block, 2);
        let sender = &case.state[&first.sender];
        assert_eq!(sender.wei.to_decimal(), "1000000000000000000");
    }

    #[test]
    fn refuses_unknown_and_missing_members() {
        let text = documented_case();
        let unknown = text.replacen("\"version\": \"1\"", "\"version\": \"1\", \"note\": \"x\"", 1);
        assert_eq!(
            parse_case(&unknown),
            Err(CaseError::Unknown { place: "the case", member: "note".to_owned() })
        );
        let missing = text.replacen("\"gas\": \"100000\"", "\"gaz\": \"100000\"", 1);
        assert!(matches!(parse_case(&missing), Err(CaseError::Unknown { place: "a run", .. })));
    }

    #[test]
    fn refuses_numbers_where_strings_belong() {
        let text = documented_case().replacen("\"chain\": \"97\"", "\"chain\": 97", 1);
        assert_eq!(parse_case(&text), Err(CaseError::NotText("chain")));
    }

    #[test]
    fn refuses_another_version() {
        let text = documented_case().replacen("\"version\": \"1\"", "\"version\": \"2\"", 1);
        assert_eq!(parse_case(&text), Err(CaseError::Version("2".to_owned())));
    }
}
