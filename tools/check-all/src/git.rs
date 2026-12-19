//! Git, run so that nothing outside the repository can change its answers.

use std::env;
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const SHIELD: [(&str, &str); 5] = [
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_NO_REPLACE_OBJECTS", "1"),
    ("GIT_GRAFT_FILE", "/dev/null"),
    ("LC_ALL", "C"),
];

/// A repository's git, with no system or user configuration, replace refs, grafts or inherited git variables.
pub struct Git {
    root: PathBuf,
}

/// A git command that could not start or did not succeed.
#[derive(Debug)]
pub struct GitError {
    command: String,
    cause: String,
}

impl GitError {
    fn new(arguments: &[&str], cause: &str) -> Self {
        Self { command: arguments.join(" "), cause: cause.to_owned() }
    }
}

impl fmt::Display for GitError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "git {} failed: {}", self.command, self.cause)
    }
}

impl Git {
    /// Git for the repository at `root`.
    pub fn new(root: &Path) -> Self {
        Self { root: root.to_path_buf() }
    }

    /// The standard output of `git arguments`.
    pub fn run(&self, arguments: &[&str]) -> Result<Vec<u8>, GitError> {
        let output = self.output(arguments)?;
        if output.status.success() {
            Ok(output.stdout)
        } else {
            Err(GitError::new(arguments, String::from_utf8_lossy(&output.stderr).trim()))
        }
    }

    /// Whether `git arguments` succeeds, for commands that answer by their exit status.
    pub fn succeeds(&self, arguments: &[&str]) -> Result<bool, GitError> {
        Ok(self.output(arguments)?.status.success())
    }

    fn output(&self, arguments: &[&str]) -> Result<Output, GitError> {
        self.command(arguments).output().map_err(|error| GitError::new(arguments, &error.to_string()))
    }

    fn command(&self, arguments: &[&str]) -> Command {
        let mut command = Command::new("git");
        command.env_clear();
        if let Some(path) = env::var_os("PATH") {
            command.env("PATH", path);
        }
        command
            .envs(SHIELD)
            .args(["--no-replace-objects", "-c", "core.fsmonitor=false", "-c", "core.quotePath=false", "-C"])
            .arg(&self.root)
            .args(arguments);
        command
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shuts_out_configuration_replace_refs_and_grafts() {
        let command = Git::new(Path::new("/repository")).command(&["log"]);
        let variables: Vec<_> = command.get_envs().map(|(name, _)| name.to_owned()).collect();
        for (name, _) in SHIELD {
            assert!(variables.iter().any(|variable| variable == name), "{name} is not set");
        }
        assert!(command.get_args().any(|argument| argument == "--no-replace-objects"));
    }

    #[test]
    fn inherits_no_git_variable() {
        let command = Git::new(Path::new("/repository")).command(&["status"]);
        let inherited = command.get_envs().any(|(name, _)| name == "GIT_DIR" || name == "GIT_WORK_TREE");
        assert!(!inherited);
    }
}
