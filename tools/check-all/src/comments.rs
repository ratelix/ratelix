//! Comments: no banned marker, date, local path, commented-out code, pointer to this repository's own documents, rule
//! ID outside tests and proofs, or block of more than three lines.

use crate::outcome::{Finding, Outcome};
use crate::repository::Repository;

const MOST_LINES: usize = 3;
const BANNED_MARKERS: [&str; 4] = ["TODO", "FIXME", "HACK", "XXX"];
const LOCAL_PATH_STARTS: [&str; 3] = ["/home/", "~/", ":\\"];
const OWN_DOCUMENT_POINTERS: [&str; 8] =
    ["docs/", "CONTRIBUTING", "AGENTS", "per the design", "see the design", "see the study", "milestone", "decision 0"];
const CODE_ENDINGS: [&str; 4] = ["{", "}", ");", "];"];
const CODE_STARTS: [&str; 5] = ["fn ", "let ", "use ", "pub ", "impl "];
const RULE_ID_SHAPES: [(&str, usize); 4] = [("RX-", 2), ("RK-", 2), ("EX-", 3), ("F-", 3)];
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const HEADER_STARTS: [&str; 2] = ["Copyright ", "SPDX-License-Identifier:"];
const TEST_MODULE_MARK: &str = "#[cfg(test)]";

/// Runs the check on every tracked file whose comment syntax it knows.
pub fn run(repository: &Repository) -> Outcome {
    let mut refused = Vec::new();
    for path in repository.files() {
        let Some(syntax) = Syntax::of(path) else { continue };
        match repository.read_text(path) {
            Ok(text) => refused.extend(inspect(path, &text, syntax)),
            Err(error) => refused.push(Finding::new(path, format!("can't be read: {error}"))),
        }
    }
    Outcome::refusing(refused)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Syntax {
    Slashes,
    Dashes,
    Hash,
}

impl Syntax {
    fn of(path: &str) -> Option<Self> {
        let name = path.rsplit('/').next().unwrap_or(path);
        let extension = name.rsplit_once('.').map_or("", |(_, extension)| extension);
        match extension {
            "rs" | "rt" => Some(Self::Slashes),
            "antt" => Some(Self::Dashes),
            "sh" | "bzl" | "bazel" | "toml" => Some(Self::Hash),
            _ if name == "Dockerfile" || is_extensionless_script(path, name) => Some(Self::Hash),
            _ => None,
        }
    }

    fn marker(self) -> &'static str {
        match self {
            Self::Slashes => "//",
            Self::Dashes => "--",
            Self::Hash => "#",
        }
    }
}

fn is_extensionless_script(path: &str, name: &str) -> bool {
    path.starts_with("toolchain/") && !name.contains('.')
}

/// A run of full-line comments, with the number of its first line.
#[derive(Debug, PartialEq, Eq)]
struct Block {
    first_line: usize,
    lines: Vec<String>,
    in_tests: bool,
}

fn blocks(text: &str, syntax: Syntax, path_is_test: bool) -> Vec<Block> {
    let mut found: Vec<Block> = Vec::new();
    let mut in_tests = path_is_test;
    let mut previous_was_comment = false;
    for (index, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        in_tests |= trimmed.starts_with(TEST_MODULE_MARK);
        let Some(comment) = comment_text(trimmed, syntax, index) else {
            previous_was_comment = false;
            continue;
        };
        if previous_was_comment && let Some(block) = found.last_mut() {
            block.lines.push(comment);
        } else {
            found.push(Block { first_line: index + 1, lines: vec![comment], in_tests });
        }
        previous_was_comment = true;
    }
    found
}

fn comment_text(trimmed: &str, syntax: Syntax, index: usize) -> Option<String> {
    if syntax == Syntax::Hash && index == 0 && trimmed.starts_with("#!") {
        return None;
    }
    let rest = trimmed.strip_prefix(syntax.marker())?;
    let rest = rest.trim_start_matches(['/', '!', '-']);
    Some(rest.strip_prefix(' ').unwrap_or(rest).to_owned())
}

fn inspect(path: &str, text: &str, syntax: Syntax) -> Vec<Finding> {
    let path_is_test = path.split('/').any(|folder| folder == "tests" || folder == "proofs");
    let may_be_long = syntax == Syntax::Dashes && path.split('/').any(|folder| folder == "spec" || folder == "specs");
    blocks(text, syntax, path_is_test)
        .into_iter()
        .filter(|block| !is_licence_header(block))
        .flat_map(|block| {
            let place = format!("{path}:{}", block.first_line);
            block_problems(&block, may_be_long).into_iter().map(move |problem| Finding::new(&place, problem))
        })
        .collect()
}

fn is_licence_header(block: &Block) -> bool {
    block.first_line <= 2 && block.lines.iter().all(|line| HEADER_STARTS.iter().any(|start| line.starts_with(start)))
}

fn block_problems(block: &Block, may_be_long: bool) -> Vec<String> {
    let mut found = Vec::new();
    if block.lines.len() > MOST_LINES && !may_be_long {
        found.push(format!("a comment of {} lines; at most {MOST_LINES}", block.lines.len()));
    }
    for line in &block.lines {
        found.extend(line_problems(line, block.in_tests));
    }
    found
}

fn line_problems(line: &str, in_tests: bool) -> Vec<String> {
    let mut found = Vec::new();
    let words: Vec<&str> = line.split(|c: char| !c.is_alphanumeric() && c != '-').collect();
    if let Some(marker) = BANNED_MARKERS.iter().find(|marker| words.contains(marker)) {
        found.push(format!("a comment holds the marker {marker}"));
    }
    if holds_date(line) {
        found.push("a comment holds a date".to_owned());
    }
    if LOCAL_PATH_STARTS.iter().any(|start| line.contains(start)) {
        found.push("a comment holds a local path".to_owned());
    }
    if looks_like_code(line) {
        found.push("a comment holds code".to_owned());
    }
    if points_at_own_document(line) {
        found.push("a comment points at this repository's own documents".to_owned());
    }
    if !in_tests && words.iter().any(|word| is_rule_id(word)) {
        found.push("a comment outside tests and proofs holds a rule ID".to_owned());
    }
    found
}

fn holds_date(line: &str) -> bool {
    let words: Vec<&str> = line.split(|c: char| c.is_whitespace() || c == ',').collect();
    words.iter().any(|word| is_iso_date(word))
        || words.windows(2).any(|pair| is_month(pair[0]) && is_year(pair[1]))
}

fn is_iso_date(word: &str) -> bool {
    let parts: Vec<&str> = word.trim_matches(|c: char| !c.is_ascii_digit()).split('-').collect();
    matches!(parts.as_slice(), [year, month, day] if is_year(year) && month.len() == 2 && day.len() == 2
        && month.chars().chain(day.chars()).all(|c| c.is_ascii_digit()))
}

fn is_month(word: &str) -> bool {
    MONTHS.iter().any(|month| word.starts_with(month) && word.chars().all(char::is_alphabetic))
}

fn is_year(word: &str) -> bool {
    let digits = word.trim_end_matches(['.', ';', ':', ')']);
    digits.len() == 4 && digits.chars().all(|c| c.is_ascii_digit()) && (digits.starts_with("19") || digits.starts_with("20"))
}

fn looks_like_code(line: &str) -> bool {
    let trimmed = line.trim();
    CODE_ENDINGS.iter().any(|ending| trimmed.ends_with(ending)) || CODE_STARTS.iter().any(|start| trimmed.starts_with(start))
}

fn points_at_own_document(line: &str) -> bool {
    let is_link = |word: &&str| word.starts_with("http://") || word.starts_with("https://");
    let local_markdown = line.split_whitespace().filter(|word| !is_link(word)).any(|word| word.contains(".md"));
    local_markdown || OWN_DOCUMENT_POINTERS.iter().any(|pointer| line.contains(pointer))
}

fn is_rule_id(word: &str) -> bool {
    RULE_ID_SHAPES.iter().any(|(prefix, digits)| {
        word.strip_prefix(prefix).is_some_and(|number| number.len() == *digits && number.chars().all(|c| c.is_ascii_digit()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn problems_in(path: &str, text: &str) -> Vec<Finding> {
        inspect(path, text, Syntax::of(path).unwrap())
    }

    #[test]
    fn passes_a_comment_that_gives_a_reason() {
        assert!(problems_in("a/b.rs", "// The EVM pads short calldata with zeros.\nfn f() {}\n").is_empty());
    }

    #[test]
    fn skips_the_licence_header() {
        let text = "# Copyright 2026 The Ratelix Authors\n# SPDX-License-Identifier: Apache-2.0\n";
        assert!(problems_in("a/BUILD.bazel", text).is_empty());
    }

    #[test]
    fn refuses_a_banned_marker() {
        assert_eq!(problems_in("a/b.rt", &format!("// {} later\n", "TODO")).len(), 1);
    }

    #[test]
    fn refuses_a_date_in_either_form() {
        assert_eq!(problems_in("a/b.rs", "// since 2026-12-19\n").len(), 1);
        assert_eq!(problems_in("a/b.rs", "// since 19 Dec 2026\n").len(), 1);
    }

    #[test]
    fn refuses_a_local_path() {
        assert_eq!(problems_in("a/b.rs", "// built in /home/someone/x\n").len(), 1);
    }

    #[test]
    fn refuses_commented_out_code() {
        assert_eq!(problems_in("a/b.rs", "// let x = 1;\n").len(), 1);
        assert_eq!(problems_in("a/b.rs", "// emit(code);\n").len(), 1);
    }

    #[test]
    fn passes_prose_that_ends_a_clause_with_a_semicolon() {
        assert!(problems_in("a/b.rs", "// shifting wraps modulo 2^64;\n// dividing does not.\n").is_empty());
    }

    #[test]
    fn refuses_a_pointer_to_our_documents_but_not_a_public_link() {
        assert_eq!(problems_in("a/b.antt", "-- as design.md says\n").len(), 1);
        assert!(problems_in("a/b.antt", "-- https://eips.ethereum.org/EIPS/eip-1153.md\n").is_empty());
    }

    #[test]
    fn refuses_a_rule_id_outside_tests_only() {
        let text = format!("// guards {}\n", "RX-11");
        assert_eq!(problems_in("a/b.rs", &text).len(), 1);
        assert!(problems_in("a/tests/b.rs", &text).is_empty());
        assert!(problems_in("a/b.rs", &format!("#[cfg(test)]\nmod tests {{\n{text}}}\n")).is_empty());
    }

    #[test]
    fn refuses_a_block_of_four_lines_except_in_specs() {
        let text = "-- one\n-- two\n-- three\n-- four\n";
        assert_eq!(problems_in("a/b.antt", text).len(), 1);
        assert!(problems_in("programs/x/specs/Lib.antt", text).is_empty());
    }

    #[test]
    fn counts_separate_blocks_separately() {
        assert!(problems_in("a/b.rs", "// one\n// two\nfn f() {}\n// three\n// four\n").is_empty());
    }

    #[test]
    fn ignores_the_shebang() {
        assert!(problems_in("a/b.sh", "#!/usr/bin/env bash\n").is_empty());
    }
}
