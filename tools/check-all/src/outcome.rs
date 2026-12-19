//! What one check found.

use std::fmt::Write as _;

/// One thing a check refuses or warns about, and where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    place: String,
    problem: String,
}

impl Finding {
    /// A finding at `place`, such as a path with its line or a commit.
    pub fn new(place: impl Into<String>, problem: impl Into<String>) -> Self {
        Self { place: place.into(), problem: problem.into() }
    }
}

/// How a check's run ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The check ran; it passed when it refused nothing.
    Ran { refused: Vec<Finding>, warnings: Vec<Finding> },
    /// The check could not run, which counts as not passing.
    Skipped { reason: String },
}

impl Outcome {
    /// A run whose findings are all refusals.
    pub fn refusing(refused: Vec<Finding>) -> Self {
        Self::Ran { refused, warnings: Vec::new() }
    }

    /// A run that could not start or finish.
    pub fn skipped(reason: impl Into<String>) -> Self {
        Self::Skipped { reason: reason.into() }
    }

    /// Whether the check ran and refused nothing.
    pub fn is_pass(&self) -> bool {
        matches!(self, Self::Ran { refused, .. } if refused.is_empty())
    }

    /// The lines `check-all` prints for this outcome of the check `name`, which enforces `rules`.
    pub fn report(&self, name: &str, rules: &str) -> String {
        let status = match self {
            Self::Ran { refused, .. } if refused.is_empty() => "passed",
            Self::Ran { .. } => "failed",
            Self::Skipped { .. } => "skipped",
        };
        let mut text = format!("{status:<8} {name} ({rules})\n");
        match self {
            Self::Ran { refused, warnings } => {
                append(&mut text, "refused", refused);
                append(&mut text, "warning", warnings);
            }
            Self::Skipped { reason } => {
                let _ = writeln!(text, "         {reason}");
            }
        }
        text
    }
}

fn append(text: &mut String, label: &str, findings: &[Finding]) {
    for finding in findings {
        let _ = writeln!(text, "         {label}: {}: {}", finding.place, finding.problem);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passes_only_a_run_that_refused_nothing() {
        let warned = Outcome::Ran { refused: Vec::new(), warnings: vec![Finding::new("a", "b")] };
        assert!(warned.is_pass());
        assert!(!Outcome::refusing(vec![Finding::new("a", "b")]).is_pass());
        assert!(!Outcome::skipped("no list").is_pass());
    }

    #[test]
    fn reports_the_status_then_each_finding() {
        let report = Outcome::refusing(vec![Finding::new("README.md:3", "holds a date")]).report("comments", "RX-11");
        assert_eq!(report, "failed   comments (RX-11)\n         refused: README.md:3: holds a date\n");
    }

    #[test]
    fn reports_why_a_check_was_skipped() {
        let report = Outcome::skipped("the list is not set").report("private", "RX-12");
        assert_eq!(report, "skipped  private (RX-12)\n         the list is not set\n");
    }
}
