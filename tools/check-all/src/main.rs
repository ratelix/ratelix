//! Runs every check of the repository and reports each one as passed, failed or skipped.

mod commits;
mod comments;
mod git;
mod history;
mod opcodes;
mod outcome;
mod private;
mod repository;
mod structure;
mod tickets;

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

use outcome::Outcome;
use repository::Repository;

struct Check {
    name: &'static str,
    rules: &'static str,
    run: fn(&Repository) -> Outcome,
}

const CHECKS: &[Check] = &[
    Check { name: "private", rules: "RX-12, RX-13, RX-15", run: private::run },
    Check { name: "commits", rules: "RX-10, RX-15", run: commits::run },
    Check { name: "tickets", rules: "RX-11, RX-15", run: tickets::run },
    Check { name: "comments", rules: "RX-11", run: comments::run },
    Check { name: "structure", rules: "RX-02 to RX-06", run: structure::run },
    Check { name: "opcodes", rules: "RX-19", run: opcodes::run },
];

fn main() -> ExitCode {
    let root = env::args_os().nth(1).map_or_else(|| PathBuf::from("."), PathBuf::from);
    let repository = match Repository::open(&root) {
        Ok(repository) => repository,
        Err(error) => {
            eprintln!("check-all: {error}");
            return ExitCode::FAILURE;
        }
    };
    let mut every_check_passed = true;
    for check in CHECKS {
        let outcome = (check.run)(&repository);
        every_check_passed &= outcome.is_pass();
        print!("{}", outcome.report(check.name, check.rules));
    }
    if every_check_passed { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
