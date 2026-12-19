//! Commit messages: from the commit after the one that adds this check on, each has the agreed form, none is a merge
//! or a commit meant to be folded away, and a large one draws a warning.

use crate::git::{Git, GitError};
use crate::history::{self, Commit};
use crate::outcome::{Finding, Outcome};
use crate::repository::Repository;

const CHECK_FILE: &str = "tools/check-all/src/commits.rs";
/// Published commits whose subjects run over the limit; published history is never rewritten.
const PUBLISHED_LONG_SUBJECTS: [&str; 2] =
    ["3e40f1f8c38ac2c32bc8c77a91f0845e36ee1e81", "8c11d23900e9b92ee9400bc99a5a08f32ee22e51"];
const TYPES: [&str; 11] =
    ["build", "chore", "docs", "feat", "fix", "perf", "proof", "refactor", "spec", "test", "theory"];
const FOLDED_PREFIXES: [&str; 3] = ["wip:", "fixup!", "squash!"];
const LONGEST_SUBJECT_CHARACTERS: usize = 72;
const MOST_LINES_WITHOUT_WARNING: u64 = 200;

/// Runs the check on every commit reachable from `HEAD`.
pub fn run(repository: &Repository) -> Outcome {
    let git = repository.git();
    let commits = match history::read(git) {
        Ok(commits) => commits,
        Err(error) => return Outcome::skipped(error.to_string()),
    };
    let mut refused = Vec::new();
    let mut warnings = Vec::new();
    for commit in after_the_check_arrived(&commits) {
        let place = format!("commit {}", commit.short_id());
        refused.extend(problems(commit).into_iter().map(|problem| Finding::new(&place, problem)));
        match missing_evidence(git, commit) {
            Ok(missing) => refused.extend(missing.into_iter().map(|path| {
                Finding::new(&place, format!("its evidence {path} is not in the commit"))
            })),
            Err(error) => return Outcome::skipped(error.to_string()),
        }
        if commit.changed_lines() > MOST_LINES_WITHOUT_WARNING {
            warnings.push(Finding::new(&place, format!("it changes {} lines", commit.changed_lines())));
        }
    }
    Outcome::Ran { refused, warnings }
}

fn after_the_check_arrived(commits: &[Commit]) -> &[Commit] {
    let adds_the_check = |commit: &Commit| commit.changes.iter().any(|change| change.path == CHECK_FILE);
    match commits.iter().position(adds_the_check) {
        Some(index) => &commits[index + 1..],
        None => &[],
    }
}

fn problems(commit: &Commit) -> Vec<String> {
    let mut found = Vec::new();
    if commit.parents.len() > 1 {
        found.push("it is a merge commit".to_owned());
    }
    let subject = commit.message.lines().next().unwrap_or_default();
    if FOLDED_PREFIXES.iter().any(|prefix| subject.starts_with(prefix)) {
        found.push("it is a commit meant to be folded into another".to_owned());
    }
    match Subject::parse(subject) {
        Ok(parsed) if !touches_scope(commit, parsed.scope) => {
            found.push(format!("its scope {} names no folder or file it touches", parsed.scope));
        }
        Ok(_) => {}
        Err(problem) => found.push(problem),
    }
    if subject.chars().count() > LONGEST_SUBJECT_CHARACTERS && !PUBLISHED_LONG_SUBJECTS.contains(&commit.id.as_str()) {
        found.push(format!("its subject is longer than {LONGEST_SUBJECT_CHARACTERS} characters"));
    }
    found.extend(body_problems(&commit.message));
    found
}

struct Subject<'a> {
    scope: &'a str,
}

impl<'a> Subject<'a> {
    fn parse(subject: &'a str) -> Result<Self, String> {
        let malformed = || format!("its subject is not type(scope): summary: {subject}");
        let (kind, rest) = subject.split_once('(').ok_or_else(malformed)?;
        let (scope, summary) = rest.split_once("): ").ok_or_else(malformed)?;
        if !TYPES.contains(&kind) {
            return Err(format!("its type {kind} is not one of {}", TYPES.join(", ")));
        }
        if scope.is_empty() || !scope.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
            return Err(format!("its scope {scope} is not lowercase letters, digits and -"));
        }
        if summary.trim().is_empty() || summary.ends_with('.') {
            return Err("its summary is empty or ends with a full stop".to_owned());
        }
        Ok(Self { scope })
    }
}

fn touches_scope(commit: &Commit, scope: &str) -> bool {
    commit.changes.is_empty() || commit.changes.iter().any(|change| names_in_path(&change.path).any(|name| name == scope))
}

/// Each folder of a path, and its file's name up to the first dot, in lowercase.
fn names_in_path(path: &str) -> impl Iterator<Item = String> {
    path.split('/').map(|part| part.split('.').next().unwrap_or(part).to_lowercase())
}

fn paragraphs(message: &str) -> Vec<Vec<&str>> {
    message
        .split("\n\n")
        .map(|paragraph| paragraph.lines().filter(|line| !line.trim().is_empty()).collect::<Vec<_>>())
        .filter(|lines| !lines.is_empty())
        .collect()
}

fn body_problems(message: &str) -> Vec<String> {
    let paragraphs = paragraphs(message);
    let Some((last, before)) = paragraphs.split_last() else {
        return vec!["it has no message".to_owned()];
    };
    let has_trailers = paragraphs.len() > 2 && last.iter().all(|line| Trailer::parse(line).is_some());
    let body_paragraphs = if has_trailers { before.len() } else { paragraphs.len() };
    let mut found = Vec::new();
    if body_paragraphs < 2 || !message.lines().nth(1).unwrap_or_default().is_empty() {
        found.push("it has no body after a blank line".to_owned());
    }
    if has_trailers {
        found.extend(trailer_problems(last));
    }
    found
}

struct Trailer<'a> {
    key: &'a str,
    value: &'a str,
}

impl<'a> Trailer<'a> {
    fn parse(line: &'a str) -> Option<Self> {
        let (key, value) = line.split_once(": ")?;
        let is_key = key.chars().next().is_some_and(|c| c.is_ascii_uppercase()) && key.chars().all(char::is_alphabetic);
        is_key.then_some(Self { key, value })
    }
}

fn trailer_problems(lines: &[&str]) -> Vec<String> {
    let trailers: Vec<Trailer> = lines.iter().filter_map(|line| Trailer::parse(line)).collect();
    let mut found = Vec::new();
    for (index, trailer) in trailers.iter().enumerate() {
        if trailers[..index].iter().any(|earlier| earlier.key == trailer.key) {
            found.push(format!("its trailer {} appears twice", trailer.key));
        }
        let Some(shape) = id_shape(trailer.key) else {
            if trailer.key != "Evidence" {
                found.push(format!("its trailer key {} is not Rule, Risk, Evidence, Decision or Exception", trailer.key));
            }
            continue;
        };
        for id in trailer.value.split(", ").filter(|id| !shape.matches(id)) {
            found.push(format!("its {} trailer holds {id}, not an ID of the form {}", trailer.key, shape.example));
        }
    }
    found
}

struct IdShape {
    prefix: &'static str,
    digits: usize,
    example: &'static str,
}

impl IdShape {
    fn matches(&self, id: &str) -> bool {
        id.strip_prefix(self.prefix)
            .is_some_and(|number| number.len() == self.digits && number.chars().all(|c| c.is_ascii_digit()))
    }
}

fn id_shape(key: &str) -> Option<IdShape> {
    let (prefix, digits, example) = match key {
        "Rule" => ("RX-", 2, "RX-01"),
        "Risk" => ("RK-", 2, "RK-01"),
        "Decision" => ("", 3, "001"),
        "Exception" => ("EX-", 3, "EX-001"),
        _ => return None,
    };
    Some(IdShape { prefix, digits, example })
}

fn evidence(message: &str) -> Vec<&str> {
    let paragraphs = paragraphs(message);
    let Some(last) = paragraphs.last().filter(|_| paragraphs.len() > 2) else { return Vec::new() };
    last.iter()
        .copied()
        .filter_map(Trailer::parse)
        .filter(|trailer| trailer.key == "Evidence")
        .flat_map(|trailer| trailer.value.split(", "))
        .collect()
}

fn missing_evidence(git: &Git, commit: &Commit) -> Result<Vec<String>, GitError> {
    let mut missing = Vec::new();
    for path in evidence(&commit.message) {
        let object = format!("{}:{path}", commit.id);
        if !git.succeeds(&["cat-file", "-e", &object])? {
            missing.push(path.to_owned());
        }
    }
    Ok(missing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::Change;

    fn commit(message: &str, paths: &[&str]) -> Commit {
        Commit {
            id: "0123456789abcdef".into(),
            parents: vec!["p".into()],
            author: String::new(),
            committer: String::new(),
            message: message.into(),
            changes: paths.iter().map(|path| Change { path: (*path).into(), lines: Some(1) }).collect(),
        }
    }

    const GOOD: &str = "fix(abi): refuse calldata shorter than a selector\n\nThe decoder read past the end.\n\nRule: RX-31\nEvidence: verify/cases/short.jsonl";

    #[test]
    fn accepts_a_message_in_the_agreed_form() {
        assert!(problems(&commit(GOOD, &["library/abi/src/reader.rt"])).is_empty());
    }

    #[test]
    fn refuses_an_unknown_type() {
        let found = problems(&commit("feature(abi): x\n\nWhy.", &["library/abi/a.rt"]));
        assert!(found[0].contains("type feature"));
    }

    #[test]
    fn refuses_a_scope_the_commit_does_not_touch() {
        let found = problems(&commit("fix(kit): x\n\nWhy.", &["library/abi/a.rt"]));
        assert!(found[0].contains("scope kit"));
    }

    #[test]
    fn takes_a_file_name_without_its_extension_as_a_scope() {
        assert!(problems(&commit("docs(contributing): x\n\nWhy.", &["CONTRIBUTING.md"])).is_empty());
    }

    #[test]
    fn refuses_a_subject_ending_with_a_full_stop() {
        assert_eq!(problems(&commit("fix(abi): x.\n\nWhy.", &["abi/a"])).len(), 1);
    }

    #[test]
    fn refuses_a_message_without_a_body() {
        assert_eq!(problems(&commit("fix(abi): x", &["abi/a"])), vec!["it has no body after a blank line"]);
    }

    #[test]
    fn refuses_a_merge_and_a_commit_meant_to_be_folded() {
        let mut merge = commit("fixup! fix(abi): x\n\nWhy.", &["abi/a"]);
        merge.parents.push("q".into());
        let found = problems(&merge);
        assert!(found.iter().any(|problem| problem.contains("merge")));
        assert!(found.iter().any(|problem| problem.contains("folded")));
    }

    #[test]
    fn refuses_an_unknown_trailer_and_a_malformed_id() {
        let message = "fix(abi): x\n\nWhy.\n\nRule: R-1\nTicket: 7";
        assert_eq!(problems(&commit(message, &["abi/a"])).len(), 2);
    }

    #[test]
    fn reads_the_evidence_paths() {
        assert_eq!(evidence(GOOD), vec!["verify/cases/short.jsonl"]);
    }

    #[test]
    fn starts_after_the_commit_that_adds_this_check() {
        let commits = vec![commit("x", &["README.md"]), commit("y", &[CHECK_FILE]), commit("z", &["b"])];
        assert_eq!(after_the_check_arrived(&commits).len(), 1);
    }

    #[test]
    fn refuses_a_long_subject_unless_it_was_published_before() {
        let long = format!("fix(abi): {}\n\nWhy.", "x".repeat(LONGEST_SUBJECT_CHARACTERS));
        assert_eq!(problems(&commit(&long, &["abi/a"])).len(), 1);
        let mut published = commit(&long, &["abi/a"]);
        published.id = PUBLISHED_LONG_SUBJECTS[0].into();
        assert!(problems(&published).is_empty());
    }
}
