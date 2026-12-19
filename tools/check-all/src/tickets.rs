//! Ticket IDs: a word of one capital letter, digits, a hyphen and digits may appear in no tracked text file and no
//! commit message.

use crate::history;
use crate::outcome::{Finding, Outcome};
use crate::repository::Repository;

/// Runs the check on every tracked file and every commit message.
pub fn run(repository: &Repository) -> Outcome {
    let commits = match history::read(repository.git()) {
        Ok(commits) => commits,
        Err(error) => return Outcome::skipped(error.to_string()),
    };
    let mut refused = Vec::new();
    for path in repository.files() {
        match repository.read(path) {
            Ok(bytes) => refused.extend(in_text(path, &bytes)),
            Err(error) => refused.push(Finding::new(path, format!("can't be read: {error}"))),
        }
    }
    for commit in &commits {
        if let Some(id) = first_ticket_id(&commit.message) {
            refused.push(Finding::new(format!("commit {}", commit.short_id()), format!("its message holds {id}")));
        }
    }
    Outcome::refusing(refused)
}

fn in_text(path: &str, bytes: &[u8]) -> Vec<Finding> {
    let Ok(text) = std::str::from_utf8(bytes) else { return Vec::new() };
    text.lines()
        .enumerate()
        .filter_map(|(index, line)| first_ticket_id(line).map(|id| (index + 1, id)))
        .map(|(number, id)| Finding::new(format!("{path}:{number}"), format!("holds the ticket ID {id}")))
        .collect()
}

/// The first ticket ID in `text`, if any: it starts and ends at a word's edge.
fn first_ticket_id(text: &str) -> Option<&str> {
    let bytes = text.as_bytes();
    (0..bytes.len()).find_map(|start| {
        let at_word_start = start == 0 || !is_word_byte(bytes[start - 1]);
        let end = at_word_start.then(|| ticket_id_end(bytes, start)).flatten()?;
        text.get(start..end)
    })
}

fn ticket_id_end(bytes: &[u8], start: usize) -> Option<usize> {
    if !bytes.get(start)?.is_ascii_uppercase() {
        return None;
    }
    let first_digits_end = digits_end(bytes, start + 1)?;
    if bytes.get(first_digits_end) != Some(&b'-') {
        return None;
    }
    let end = digits_end(bytes, first_digits_end + 1)?;
    let at_word_end = bytes.get(end).is_none_or(|byte| !is_word_byte(*byte));
    at_word_end.then_some(end)
}

fn digits_end(bytes: &[u8], start: usize) -> Option<usize> {
    let count = bytes[start.min(bytes.len())..].iter().take_while(|byte| byte.is_ascii_digit()).count();
    (count > 0).then_some(start + count)
}

fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ticket(letter: char, numbers: &str) -> String {
        format!("{letter}{numbers}")
    }

    #[test]
    fn finds_a_ticket_id_inside_a_sentence() {
        let line = format!("as {} says", ticket('B', "0-3"));
        assert_eq!(first_ticket_id(&line), Some(ticket('B', "0-3").as_str()));
    }

    #[test]
    fn finds_a_ticket_id_at_the_start_and_the_end() {
        assert!(first_ticket_id(&ticket('S', "12-40")).is_some());
    }

    #[test]
    fn passes_standards_and_rule_ids() {
        for text in ["BEP-20", "EIP-1559", "RX-11", "x86-64", "F-001", "U256", "AB1-2"] {
            assert_eq!(first_ticket_id(text), None, "{text}");
        }
    }

    #[test]
    fn passes_an_id_glued_to_a_longer_word() {
        assert_eq!(first_ticket_id(&format!("{}x", ticket('B', "1-2"))), None);
    }

    #[test]
    fn reports_the_line_of_each_ticket_id() {
        let text = format!("one\nsee {}\n", ticket('B', "2-1"));
        let findings = in_text("docs/a.md", text.as_bytes());
        assert_eq!(findings, vec![Finding::new("docs/a.md:2", format!("holds the ticket ID {}", ticket('B', "2-1")))]);
    }
}
