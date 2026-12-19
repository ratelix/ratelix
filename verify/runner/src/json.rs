use serde_json::{Map, Value};

use crate::case::CaseError;
use crate::value::ValueError;

pub type Object = Map<String, Value>;

pub fn parse_json(text: &str) -> Result<Value, CaseError> {
    serde_json::from_str(text).map_err(|error| CaseError::Json(error.to_string()))
}

/// The object `value`, holding every `required` member, any `optional` ones, and nothing else.
pub fn members<'a>(
    value: &'a Value,
    place: &'static str,
    required: &[&'static str],
    optional: &[&'static str],
) -> Result<&'a Object, CaseError> {
    let object = value.as_object().ok_or(CaseError::NotObject(place))?;
    let known = |key: &str| required.iter().chain(optional).any(|member| *member == key);
    if let Some(member) = object.keys().find(|key| !known(key.as_str())) {
        return Err(CaseError::Unknown { place, member: member.clone() });
    }
    if let Some(member) = required.iter().copied().find(|member| !object.contains_key(*member)) {
        return Err(CaseError::Missing { place, member });
    }
    Ok(object)
}

pub fn string<'a>(object: &'a Object, member: &'static str) -> Result<&'a str, CaseError> {
    object.get(member).and_then(Value::as_str).ok_or(CaseError::NotText(member))
}

pub fn list<'a>(object: &'a Object, member: &'static str) -> Result<&'a [Value], CaseError> {
    object
        .get(member)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .ok_or(CaseError::NotList(member))
}

pub fn map<'a>(object: &'a Object, member: &'static str) -> Result<&'a Object, CaseError> {
    object.get(member).and_then(Value::as_object).ok_or(CaseError::NotObject(member))
}

pub fn typed<T>(
    object: &Object,
    member: &'static str,
    parse: impl Fn(&str) -> Result<T, ValueError>,
) -> Result<T, CaseError> {
    parse(string(object, member)?).map_err(|error| CaseError::Value { member, error })
}

pub fn text_of<'a>(value: &'a Value, member: &'static str) -> Result<&'a str, CaseError> {
    value.as_str().ok_or(CaseError::NotText(member))
}

pub fn texts(object: &Object, member: &'static str) -> Result<Vec<String>, CaseError> {
    list(object, member)?.iter().map(|value| text_of(value, member).map(str::to_owned)).collect()
}
