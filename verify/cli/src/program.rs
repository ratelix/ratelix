use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use geth_judge::Geth;
use reth_judge::Reth;
use runner::{
    Bench, Program, ProgramCase, Report, State, Verdict as CaseVerdict, decode_hex, parse_accounts, parse_program,
    play,
};

use crate::Verdict;

const CASES_FILE: &str = "tests/cases.json";
const INIT_SUFFIX: &str = ".init.hex";
const BYTECODE_FLAG: &str = "--bytecode";
const STATE_FLAG: &str = "--state";

pub struct Options {
    folder: PathBuf,
    bytecode: PathBuf,
    state: Option<PathBuf>,
}

#[derive(Default)]
struct Tally {
    passed: usize,
    failed: usize,
    skipped: usize,
    broken: usize,
}

pub fn parse_options(folder: &str, flags: &[String]) -> Result<Options, String> {
    let mut bytecode = None;
    let mut state = None;
    for pair in flags.chunks(2) {
        match pair {
            [flag, value] if flag == BYTECODE_FLAG => bytecode = Some(PathBuf::from(value)),
            [flag, value] if flag == STATE_FLAG => state = Some(PathBuf::from(value)),
            _ => return Err(format!("unexpected {}", pair.join(" "))),
        }
    }
    let bytecode = bytecode.ok_or_else(|| format!("{BYTECODE_FLAG} <folder> is required"))?;
    Ok(Options { folder: PathBuf::from(folder), bytecode, state })
}

pub fn program(options: &Options) -> Result<Verdict, String> {
    let program = read_program(&options.folder.join(CASES_FILE))?;
    let codes = read_codes(&options.bytecode, &program)?;
    let base = match &options.state {
        Some(path) => read_accounts(path)?,
        None => State::new(),
    };
    let mut reth = Reth;
    let mut geth = Geth::from_environment().map_err(|failure| failure.to_string())?;
    let mut bench = Bench { judges: [&mut reth, &mut geth], codes: &codes, base: &base };
    let mut tally = Tally::default();
    for case in &program.cases {
        judge_case(&mut bench, &program, case, &mut tally);
    }
    let Tally { passed, failed, skipped, broken } = tally;
    println!("{passed} passed, {failed} failed, {skipped} skipped, {broken} could not run");
    if broken > 0 {
        return Err(format!("{broken} of {} cases could not run", program.cases.len()));
    }
    Ok(if failed > 0 { Verdict::Differ } else { Verdict::Same })
}

fn judge_case(bench: &mut Bench, program: &Program, case: &ProgramCase, tally: &mut Tally) {
    let name = &case.name;
    match play(bench, program, case) {
        Ok(CaseVerdict::Passed) => {
            println!("pass {name}");
            tally.passed += 1;
        }
        Ok(CaseVerdict::Skipped(missing)) => {
            println!("skip {name}: needs BSC mainnet's code at {}; give it with {STATE_FLAG}", missing.join(", "));
            tally.skipped += 1;
        }
        Ok(CaseVerdict::Failed(report)) => {
            print_failure(name, &report);
            tally.failed += 1;
        }
        Err(problem) => {
            println!("failed {name}: {problem}");
            tally.broken += 1;
        }
    }
}

fn print_failure(name: &str, report: &Report) {
    println!("fail {name}: {}: {}", report.step, report.subject);
    let width = report.lines.iter().map(|(label, _)| label.len()).max().unwrap_or(0);
    for (label, text) in &report.lines {
        println!("  {label:width$}  {text}");
    }
}

fn read_program(path: &Path) -> Result<Program, String> {
    let text = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    parse_program(&text).map_err(|error| format!("{}: {error}", path.display()))
}

fn read_accounts(path: &Path) -> Result<State, String> {
    let text = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    parse_accounts(&text).map_err(|error| format!("{}: {error}", path.display()))
}

fn read_codes(folder: &Path, program: &Program) -> Result<BTreeMap<String, Vec<u8>>, String> {
    program
        .programs()
        .into_iter()
        .map(|name| {
            let code = read_code(folder, &name)?;
            Ok((name, code))
        })
        .collect()
}

/// Reads `<name>.init.hex` from the folder itself, or from its `<name>` folder, as Bazel lays out its outputs.
fn read_code(folder: &Path, name: &str) -> Result<Vec<u8>, String> {
    let file = format!("{name}{INIT_SUFFIX}");
    let candidates = [folder.join(&file), folder.join(name).join(&file)];
    let path = candidates
        .iter()
        .find(|path| path.is_file())
        .ok_or_else(|| format!("{} holds no {file}", folder.display()))?;
    let text = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    decode_hex(&format!("0x{}", text.trim())).map_err(|error| format!("{}: {error}", path.display()))
}
