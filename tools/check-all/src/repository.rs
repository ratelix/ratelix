//! The tracked files of a repository and its git.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::git::{Git, GitError};

/// A repository: its root, its shielded git and the paths git tracks, with `/` between folders.
pub struct Repository {
    root: PathBuf,
    git: Git,
    files: Vec<String>,
}

impl Repository {
    /// Reads the list of tracked files of the repository at `root`.
    pub fn open(root: &Path) -> Result<Self, GitError> {
        let git = Git::new(root);
        let files = split_on_nul(&git.run(&["ls-files", "-z"])?);
        Ok(Self { root: root.to_path_buf(), git, files })
    }

    /// The tracked paths, relative to the root.
    pub fn files(&self) -> &[String] {
        &self.files
    }

    /// Whether `path` is tracked.
    pub fn tracks(&self, path: &str) -> bool {
        self.files.binary_search_by(|file| file.as_str().cmp(path)).is_ok()
    }

    /// The repository's git.
    pub fn git(&self) -> &Git {
        &self.git
    }

    /// The bytes of a tracked file as they are in the working tree.
    pub fn read(&self, path: &str) -> io::Result<Vec<u8>> {
        fs::read(self.root.join(path))
    }

    /// The text of a tracked file, with any bytes that are not UTF-8 replaced.
    pub fn read_text(&self, path: &str) -> io::Result<String> {
        self.read(path).map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
    }
}

/// Splits git's NUL-separated output into its entries, in byte order.
pub fn split_on_nul(bytes: &[u8]) -> Vec<String> {
    let mut entries: Vec<String> = bytes
        .split(|byte| *byte == 0)
        .filter(|entry| !entry.is_empty())
        .map(|entry| String::from_utf8_lossy(entry).into_owned())
        .collect();
    entries.sort();
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_nul_separated_paths_in_order() {
        assert_eq!(split_on_nul(b"b/c.rs\0a.md\0"), vec!["a.md", "b/c.rs"]);
    }

    #[test]
    fn splits_nothing_into_no_paths() {
        assert!(split_on_nul(b"").is_empty());
    }
}
