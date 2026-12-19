//! Private words: none may appear in a tracked path or file, a commit message or a commit's people, and no local
//! notes file may be tracked. A finding never names the entry it found.

use std::env;
use std::fs;

use crate::history::{self, Commit};
use crate::outcome::{Finding, Outcome};
use crate::repository::Repository;

const LIST_VARIABLE: &str = "RATELIX_PRIVATE_WORDS";
const LOCAL_NOTES_SUFFIX: &str = ".local.md";

/// Runs the check against the list that `RATELIX_PRIVATE_WORDS` names.
pub fn run(repository: &Repository) -> Outcome {
    let Some(list_path) = env::var_os(LIST_VARIABLE) else {
        return Outcome::skipped(format!("{LIST_VARIABLE} is not set"));
    };
    let list = match fs::read_to_string(&list_path) {
        Ok(list) => PrivateList::parse(&list),
        Err(error) => return Outcome::skipped(format!("the list that {LIST_VARIABLE} names can't be read: {error}")),
    };
    if list.is_empty() {
        return Outcome::skipped(format!("the list that {LIST_VARIABLE} names has no entries"));
    }
    let commits = match history::read(repository.git()) {
        Ok(commits) => commits,
        Err(error) => return Outcome::skipped(error.to_string()),
    };
    let mut refused = local_notes(repository.files());
    refused.extend(in_files(repository, &list));
    refused.extend(commits.iter().flat_map(|commit| in_commit(commit, &list)));
    Outcome::refusing(refused)
}

/// The list's entries.
struct PrivateList {
    entries: Vec<Entry>,
}

/// An entry: its lowercase letters and digits, and the marks it starts and ends with, such as the slashes of a path.
#[derive(Debug, PartialEq, Eq)]
struct Entry {
    before: String,
    core: Vec<char>,
    after: String,
}

impl PrivateList {
    fn parse(text: &str) -> Self {
        let entries = text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .map(Entry::parse)
            .filter(|entry| !entry.core.is_empty())
            .collect();
        Self { entries }
    }

    fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn is_found_in(&self, text: &str) -> bool {
        let reduced = Reduced::of(text);
        self.entries.iter().any(|entry| entry.is_found_in(text, &reduced))
    }
}

impl Entry {
    fn parse(line: &str) -> Self {
        let is_mark = |character: char| !character.is_alphanumeric();
        let before = line.chars().take_while(|character| is_mark(*character)).collect();
        let after_length = line.chars().rev().take_while(|character| is_mark(*character)).count();
        let after = line.chars().skip(line.chars().count().saturating_sub(after_length)).collect();
        Self { before, core: Reduced::of(line).characters, after }
    }

    /// Anything may fall between the letters and digits, so an entry split by marks or line breaks is still found.
    fn is_found_in(&self, text: &str, reduced: &Reduced) -> bool {
        let length = self.core.len();
        reduced.characters.windows(length).enumerate().any(|(index, window)| {
            let start = reduced.spans[index].0;
            let end = reduced.spans[index + length - 1].1;
            window == self.core.as_slice() && text[..start].ends_with(&self.before) && text[end..].starts_with(&self.after)
        })
    }
}

/// A text's letters and digits in lowercase, each with the byte span of the character it came from.
struct Reduced {
    characters: Vec<char>,
    spans: Vec<(usize, usize)>,
}

impl Reduced {
    fn of(text: &str) -> Self {
        let mut reduced = Self { characters: Vec::new(), spans: Vec::new() };
        for (start, character) in text.char_indices().filter(|(_, character)| character.is_alphanumeric()) {
            for lower in character.to_lowercase() {
                reduced.characters.push(lower);
                reduced.spans.push((start, start + character.len_utf8()));
            }
        }
        reduced
    }
}

fn local_notes(files: &[String]) -> Vec<Finding> {
    files
        .iter()
        .filter(|path| path.ends_with(LOCAL_NOTES_SUFFIX))
        .map(|path| Finding::new(path, "a file ending .local.md is tracked"))
        .collect()
}

fn in_files(repository: &Repository, list: &PrivateList) -> Vec<Finding> {
    let mut refused = Vec::new();
    for path in repository.files() {
        if list.is_found_in(path) {
            refused.push(Finding::new(path, "the path holds a private word"));
        }
        match repository.read_text(path) {
            Ok(text) if list.is_found_in(&text) => refused.push(Finding::new(path, "the file holds a private word")),
            Ok(_) => {}
            Err(error) => refused.push(Finding::new(path, format!("can't be read: {error}"))),
        }
    }
    refused
}

fn in_commit(commit: &Commit, list: &PrivateList) -> Vec<Finding> {
    let parts = [("message", &commit.message), ("author", &commit.author), ("committer", &commit.committer)];
    parts
        .into_iter()
        .filter(|(_, text)| list.is_found_in(text))
        .map(|(part, _)| Finding::new(format!("commit {}", commit.short_id()), format!("its {part} holds a private word")))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list() -> PrivateList {
        PrivateList::parse("# a comment\n\nQuokka-Seven\n/wombat/\n")
    }

    #[test]
    fn finds_an_entry_split_by_marks_and_line_breaks() {
        assert!(list().is_found_in("see quo.kka\nse-ven later"));
    }

    #[test]
    fn finds_an_entry_in_another_case() {
        assert!(list().is_found_in("QUOKKASEVEN"));
    }

    #[test]
    fn passes_text_without_the_entry() {
        assert!(!list().is_found_in("a quokka with six"));
    }

    #[test]
    fn ignores_comments_and_blank_lines_of_the_list() {
        assert_eq!(list().entries.len(), 2);
    }

    #[test]
    fn needs_the_marks_an_entry_starts_and_ends_with() {
        assert!(list().is_found_in("in /wom.bat/ there"));
        assert!(!list().is_found_in("a wombat there"));
    }

    #[test]
    fn refuses_a_tracked_local_notes_file() {
        let files = vec!["AGENTS.local.md".to_owned(), "README.md".to_owned()];
        assert_eq!(local_notes(&files).len(), 1);
    }

    #[test]
    fn never_names_the_entry_it_found() {
        let commit = Commit {
            id: "0123456789abcdef".into(),
            parents: Vec::new(),
            author: "Quokka Seven <q@example.org>".into(),
            committer: "Someone <s@example.org>".into(),
            message: "feat(x): y".into(),
            changes: Vec::new(),
        };
        let findings = in_commit(&commit, &list());
        assert_eq!(findings, vec![Finding::new("commit 0123456789ab", "its author holds a private word")]);
    }
}
