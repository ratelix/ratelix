//! A strict JSON reader, enough for project files.

use std::fmt;

/// A JSON value. Project files are read for their strings and objects, so the rest is checked and set aside.
#[derive(Debug, PartialEq, Eq)]
pub enum Json {
    Text(String),
    Object(Vec<(String, Json)>),
    Other,
}

/// Where the text stopped being JSON, and what was expected there.
#[derive(Debug, PartialEq, Eq)]
pub struct JsonError {
    offset: usize,
    expected: &'static str,
}

impl fmt::Display for JsonError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "expected {} at byte {}", self.expected, self.offset)
    }
}

impl Json {
    /// The value of `key`, when this is an object that has it.
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Self::Object(entries) => entries.iter().find(|(name, _)| name == key).map(|(_, value)| value),
            _ => None,
        }
    }

    /// The entries, when this is an object.
    pub fn entries(&self) -> Option<&[(String, Json)]> {
        match self {
            Self::Object(entries) => Some(entries),
            _ => None,
        }
    }

    /// The text, when this is a string.
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            _ => None,
        }
    }
}

/// Parses the whole of `text` as one JSON value.
pub fn parse(text: &str) -> Result<Json, JsonError> {
    let mut reader = Reader { bytes: text.as_bytes(), offset: 0 };
    let value = reader.value()?;
    reader.skip_space();
    if reader.offset == reader.bytes.len() { Ok(value) } else { Err(reader.error("the end of the text")) }
}

struct Reader<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl Reader<'_> {
    fn value(&mut self) -> Result<Json, JsonError> {
        self.skip_space();
        match self.peek() {
            Some(b'{') => self.object(),
            Some(b'[') => self.list(),
            Some(b'"') => self.text().map(Json::Text),
            Some(b't') => self.word("true"),
            Some(b'f') => self.word("false"),
            Some(b'n') => self.word("null"),
            Some(b'-' | b'0'..=b'9') => Ok(self.number()),
            _ => Err(self.error("a value")),
        }
    }

    fn object(&mut self) -> Result<Json, JsonError> {
        self.offset += 1;
        let mut entries = Vec::new();
        self.skip_space();
        if self.eat(b'}') {
            return Ok(Json::Object(entries));
        }
        loop {
            self.skip_space();
            let key = self.text()?;
            self.skip_space();
            self.expect(b':', "a colon")?;
            entries.push((key, self.value()?));
            self.skip_space();
            if self.eat(b'}') {
                return Ok(Json::Object(entries));
            }
            self.expect(b',', "a comma or a closing brace")?;
        }
    }

    fn list(&mut self) -> Result<Json, JsonError> {
        self.offset += 1;
        self.skip_space();
        if self.eat(b']') {
            return Ok(Json::Other);
        }
        loop {
            self.value()?;
            self.skip_space();
            if self.eat(b']') {
                return Ok(Json::Other);
            }
            self.expect(b',', "a comma or a closing bracket")?;
        }
    }

    fn text(&mut self) -> Result<String, JsonError> {
        self.expect(b'"', "a string")?;
        let mut text = String::new();
        loop {
            let character = self.next_char().ok_or_else(|| self.error("a closing quote"))?;
            match character {
                '"' => return Ok(text),
                '\\' => text.push(self.escape()?),
                c if u32::from(c) < 0x20 => return Err(self.error("no control character")),
                c => text.push(c),
            }
        }
    }

    fn escape(&mut self) -> Result<char, JsonError> {
        let escaped = match self.next_char() {
            Some('"') => '"',
            Some('\\') => '\\',
            Some('/') => '/',
            Some('b') => '\u{8}',
            Some('f') => '\u{c}',
            Some('n') => '\n',
            Some('r') => '\r',
            Some('t') => '\t',
            Some('u') => return self.unicode_escape(),
            _ => return Err(self.error("an escape")),
        };
        Ok(escaped)
    }

    fn unicode_escape(&mut self) -> Result<char, JsonError> {
        let digits = self.bytes.get(self.offset..self.offset + 4).ok_or_else(|| self.error("four hex digits"))?;
        let code = std::str::from_utf8(digits)
            .ok()
            .and_then(|digits| u32::from_str_radix(digits, 16).ok())
            .and_then(char::from_u32)
            .ok_or_else(|| self.error("a character's four hex digits"))?;
        self.offset += 4;
        Ok(code)
    }

    fn number(&mut self) -> Json {
        while self.peek().is_some_and(|byte| matches!(byte, b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9')) {
            self.offset += 1;
        }
        Json::Other
    }

    fn word(&mut self, word: &'static str) -> Result<Json, JsonError> {
        if self.bytes[self.offset..].starts_with(word.as_bytes()) {
            self.offset += word.len();
            Ok(Json::Other)
        } else {
            Err(self.error(word))
        }
    }

    fn next_char(&mut self) -> Option<char> {
        let rest = std::str::from_utf8(&self.bytes[self.offset..]).ok()?;
        let character = rest.chars().next()?;
        self.offset += character.len_utf8();
        Some(character)
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.offset).copied()
    }

    fn eat(&mut self, byte: u8) -> bool {
        let found = self.peek() == Some(byte);
        if found {
            self.offset += 1;
        }
        found
    }

    fn expect(&mut self, byte: u8, expected: &'static str) -> Result<(), JsonError> {
        if self.eat(byte) { Ok(()) } else { Err(self.error(expected)) }
    }

    fn skip_space(&mut self) {
        while self.peek().is_some_and(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r')) {
            self.offset += 1;
        }
    }

    fn error(&self, expected: &'static str) -> JsonError {
        JsonError { offset: self.offset, expected }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_project_file() {
        let project = parse(r#"{"name": "A", "mounts": {"std": "../lib"}, "native-extensions": ["nat"]}"#).unwrap();
        assert_eq!(project.get("name").and_then(Json::as_text), Some("A"));
        let mounts = project.get("mounts").and_then(Json::entries).unwrap();
        assert_eq!(mounts[0].0, "std");
        assert_eq!(mounts[0].1.as_text(), Some("../lib"));
    }

    #[test]
    fn reads_escapes() {
        assert_eq!(parse(r#""a\"b\u0041""#), Ok(Json::Text("a\"bA".into())));
    }

    #[test]
    fn reads_literals_and_numbers() {
        assert_eq!(parse("[true, null, -1.5e3, false]"), Ok(Json::Other));
        assert!(parse("[ture]").is_err());
    }

    #[test]
    fn refuses_trailing_text_and_a_missing_comma() {
        assert!(parse("{} x").is_err());
        assert!(parse(r#"{"a": 1 "b": 2}"#).is_err());
        assert!(parse(r#"{"a": }"#).is_err());
    }
}
