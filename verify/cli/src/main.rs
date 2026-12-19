//! `judge`: runs cases in both of BSC's EVMs and says whether their traces agree.

mod program;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use geth_judge::Geth;
use reth_judge::Reth;
use runner::{Case, Judge, Runner, first_difference, parse_case, run_case};

const USAGE: &str = "usage: judge run <case.json> | judge compare <folder> \
                     | judge program <folder> --bytecode <folder> [--state <accounts.json>]";
const CASE_EXTENSION: &str = "json";
const DIFFER: u8 = 1;
const FAILED: u8 = 2;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Verdict {
    Same,
    Differ,
}

struct Traced {
    judge: Judge,
    text: String,
}

struct Pair {
    left: Traced,
    right: Traced,
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let result = match arguments.as_slice() {
        [command, case] if command == "run" => run(Path::new(case)),
        [command, folder] if command == "compare" => compare(Path::new(folder)),
        [command, folder, flags @ ..] if command == "program" => {
            program::parse_options(folder, flags).and_then(|options| program::program(&options))
        }
        _ => Err(USAGE.to_owned()),
    };
    match result {
        Ok(Verdict::Same) => ExitCode::SUCCESS,
        Ok(Verdict::Differ) => ExitCode::from(DIFFER),
        Err(message) => {
            eprintln!("judge: {message}");
            ExitCode::from(FAILED)
        }
    }
}

fn run(path: &Path) -> Result<Verdict, String> {
    let pair = trace_both(&read_case(path)?)?;
    for traced in [&pair.left, &pair.right] {
        let Judge { name, version, commit } = traced.judge;
        println!("== {name} {version} {commit}");
        print!("{}", traced.text);
    }
    println!("== difference");
    let Some(difference) = first_difference(&pair.left.text, &pair.right.text) else {
        println!("none");
        return Ok(Verdict::Same);
    };
    println!("line {}", difference.line);
    println!("{}: {}", pair.left.judge.name, difference.left.unwrap_or("(trace ended)"));
    println!("{}: {}", pair.right.judge.name, difference.right.unwrap_or("(trace ended)"));
    Ok(Verdict::Differ)
}

fn compare(folder: &Path) -> Result<Verdict, String> {
    let cases = case_files(folder)?;
    if cases.is_empty() {
        return Err(format!("{} holds no *.{CASE_EXTENSION} cases", folder.display()));
    }
    let mut verdict = Verdict::Same;
    let mut failures = 0;
    for path in &cases {
        let name = path.display();
        match read_case(path).and_then(|case| trace_both(&case)) {
            Ok(pair) => match first_difference(&pair.left.text, &pair.right.text) {
                None => println!("same {name}"),
                Some(difference) => {
                    println!("differ {name} at line {}", difference.line);
                    verdict = Verdict::Differ;
                }
            },
            Err(message) => {
                println!("failed {name}: {message}");
                failures += 1;
            }
        }
    }
    if failures > 0 {
        return Err(format!("{failures} of {} cases could not run", cases.len()));
    }
    Ok(verdict)
}

fn trace_both(case: &Case) -> Result<Pair, String> {
    let mut geth = Geth::from_environment().map_err(|failure| failure.to_string())?;
    Ok(Pair { left: traced(&mut Reth, case)?, right: traced(&mut geth, case)? })
}

fn traced(runner: &mut dyn Runner, case: &Case) -> Result<Traced, String> {
    let judge = runner.judge();
    let text = run_case(runner, case).map_err(|failure| format!("{}: {failure}", judge.name))?;
    Ok(Traced { judge, text })
}

fn read_case(path: &Path) -> Result<Case, String> {
    let text = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    parse_case(&text).map_err(|error| format!("{}: {error}", path.display()))
}

fn case_files(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let entries = fs::read_dir(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let mut cases = Vec::new();
    for entry in entries {
        let path = entry.map_err(|error| format!("{}: {error}", folder.display()))?.path();
        if path.extension().is_some_and(|extension| extension == CASE_EXTENSION) {
            cases.push(path);
        }
    }
    cases.sort();
    Ok(cases)
}
