//! Commits as git records them: who made each and its message.

use crate::git::{Git, GitError};

const RECORD: char = '\u{1e}';
const FIELD: char = '\u{1f}';
const FORMAT: &str = "--format=%x1e%H%x1f%an <%ae>%x1f%cn <%ce>%x1f%B";

/// One commit.
#[derive(Debug, PartialEq, Eq)]
pub struct Commit {
    pub id: String,
    pub author: String,
    pub committer: String,
    pub message: String,
}

impl Commit {
    /// The first twelve characters of the commit's ID.
    pub fn short_id(&self) -> &str {
        self.id.get(..12).unwrap_or(&self.id)
    }
}

/// Every commit reachable from `HEAD`, oldest first.
pub fn read(git: &Git) -> Result<Vec<Commit>, GitError> {
    let log = git.run(&["log", "--reverse", FORMAT, "HEAD"])?;
    Ok(parse(&String::from_utf8_lossy(&log)))
}

fn parse(log: &str) -> Vec<Commit> {
    log.split(RECORD).filter(|record| !record.is_empty()).filter_map(parse_record).collect()
}

fn parse_record(record: &str) -> Option<Commit> {
    let mut fields = record.splitn(4, FIELD);
    let id = fields.next()?.to_owned();
    let author = fields.next()?.to_owned();
    let committer = fields.next()?.to_owned();
    let message = fields.next()?.trim_end().to_owned();
    Some(Commit { id, author, committer, message })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_each_commit_with_its_people_and_message() {
        let commits = parse("\u{1e}abc\u{1f}A <a@x>\u{1f}C <c@x>\u{1f}feat(x): y\n\nWhy.\n\u{1e}def\u{1f}A\u{1f}C\u{1f}fix(x): z\n");
        assert_eq!(commits.len(), 2);
        assert_eq!(commits[0].author, "A <a@x>");
        assert_eq!(commits[0].message, "feat(x): y\n\nWhy.");
    }
}
