//! Commits as git records them: who made each, its parents, its message and the files it changed.

use crate::git::{Git, GitError};

const RECORD: char = '\u{1e}';
const FIELD: char = '\u{1f}';
const FORMAT: &str = "--format=%x1e%H%x1f%P%x1f%an <%ae>%x1f%cn <%ce>%x1f%B%x1f";

/// One commit.
#[derive(Debug, PartialEq, Eq)]
pub struct Commit {
    pub id: String,
    pub parents: Vec<String>,
    pub author: String,
    pub committer: String,
    pub message: String,
    pub changes: Vec<Change>,
}

/// A file a commit changed, with its added and removed lines, or `None` for a binary file.
#[derive(Debug, PartialEq, Eq)]
pub struct Change {
    pub path: String,
    pub lines: Option<u64>,
}

impl Commit {
    /// The first twelve characters of the commit's ID.
    pub fn short_id(&self) -> &str {
        self.id.get(..12).unwrap_or(&self.id)
    }

    /// The number of lines the commit added and removed, binary files left out.
    pub fn changed_lines(&self) -> u64 {
        self.changes.iter().filter_map(|change| change.lines).sum()
    }
}

/// Every commit reachable from `HEAD`, oldest first.
pub fn read(git: &Git) -> Result<Vec<Commit>, GitError> {
    let log = git.run(&["log", "--reverse", "--no-renames", "--numstat", FORMAT, "HEAD"])?;
    Ok(parse(&String::from_utf8_lossy(&log)))
}

fn parse(log: &str) -> Vec<Commit> {
    log.split(RECORD).filter(|record| !record.is_empty()).filter_map(parse_record).collect()
}

fn parse_record(record: &str) -> Option<Commit> {
    let mut fields = record.splitn(6, FIELD);
    let id = fields.next()?.to_owned();
    let parents = fields.next()?.split_whitespace().map(str::to_owned).collect();
    let author = fields.next()?.to_owned();
    let committer = fields.next()?.to_owned();
    let message = fields.next()?.trim_end().to_owned();
    let changes = fields.next().unwrap_or_default().lines().filter_map(parse_change).collect();
    Some(Commit { id, parents, author, committer, message, changes })
}

fn parse_change(line: &str) -> Option<Change> {
    let mut columns = line.splitn(3, '\t');
    let added = columns.next()?;
    let removed = columns.next()?;
    let path = columns.next()?.to_owned();
    let lines = added.parse::<u64>().ok().zip(removed.parse::<u64>().ok()).map(|(added, removed)| added + removed);
    Some(Change { path, lines })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_commit_with_its_changes() {
        let log = "\u{1e}abc\u{1f}p1 p2\u{1f}A <a@x>\u{1f}C <c@x>\u{1f}feat(x): y\n\nWhy.\n\u{1f}\n3\t1\tx/a.rs\n-\t-\tx/b.png\n";
        let commits = parse(log);
        assert_eq!(commits.len(), 1);
        let commit = &commits[0];
        assert_eq!(commit.parents, vec!["p1", "p2"]);
        assert_eq!(commit.message, "feat(x): y\n\nWhy.");
        assert_eq!(commit.changed_lines(), 4);
        assert_eq!(commit.changes[1], Change { path: "x/b.png".into(), lines: None });
    }

    #[test]
    fn reads_a_root_commit_without_parents() {
        let commits = parse("\u{1e}abc\u{1f}\u{1f}A\u{1f}C\u{1f}chore(readme): start\u{1f}\n");
        assert!(commits[0].parents.is_empty());
        assert!(commits[0].changes.is_empty());
    }
}
