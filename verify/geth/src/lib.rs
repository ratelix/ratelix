//! BSC Geth's `evm run` as a judge: a separate program, run once per run, whose step lines
//! and state dump are read back into frames, logs and accounts.

mod dump;
mod genesis;
mod hex;
mod lines;
mod rebuild;

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use runner::{Failure, Judge, Message, Observation, Run, Runner, State, encode_hex};

use crate::dump::parse_dump;
use crate::genesis::genesis;
use crate::lines::parse_lines;
use crate::rebuild::{Rebuilt, rebuild};

pub const PROGRAM_VARIABLE: &str = "RATELIX_BSC_EVM";

const JUDGE: Judge = Judge {
    name: "bsc-geth",
    version: "v1.8.3",
    commit: "51bc0a1158d93e30c02113d188dab676c4dd1c7f",
};
const STDERR_TAIL: usize = 2_000;

#[derive(Debug)]
pub struct Geth {
    program: PathBuf,
    runs: u64,
}

impl Geth {
    pub fn new(program: PathBuf) -> Self {
        Self { program, runs: 0 }
    }

    /// The `evm` built from BSC Geth at the pinned commit, named by `RATELIX_BSC_EVM`.
    pub fn from_environment() -> Result<Self, Failure> {
        std::env::var_os(PROGRAM_VARIABLE)
            .map(|program| Self::new(PathBuf::from(program)))
            .ok_or_else(|| Failure::Judge(format!("{PROGRAM_VARIABLE} does not name BSC Geth's evm")))
    }

    fn folder(&mut self) -> Result<PathBuf, Failure> {
        self.runs += 1;
        let folder = std::env::temp_dir().join(format!("ratelix-judge-{}-{}", std::process::id(), self.runs));
        fs::create_dir_all(&folder).map_err(|error| io_failure(&folder, &error))?;
        Ok(folder)
    }

    fn observe_in(&self, folder: &Path, run: &Run, pre: &State) -> Result<Observation, Failure> {
        let genesis_file = folder.join("genesis.json");
        let payload_file = folder.join("payload.hex");
        write(&genesis_file, &genesis(run, pre).to_string())?;
        write(&payload_file, &encode_hex(&run.input))?;
        let output = Command::new(&self.program)
            .args(arguments(run, &genesis_file, &payload_file))
            .output()
            .map_err(|error| io_failure(&self.program, &error))?;
        let errors = String::from_utf8_lossy(&output.stderr);
        if !output.status.success() {
            return Err(Failure::Judge(format!("evm exited with {}: {}", output.status, tail(&errors))));
        }
        let lines = parse_lines(&errors).map_err(Failure::Judge)?;
        let Rebuilt { events, ending, gas, refund } = rebuild(&lines, run.target).map_err(Failure::Judge)?;
        let state = parse_dump(&String::from_utf8_lossy(&output.stdout)).map_err(Failure::Judge)?;
        Ok(Observation { events, ending, gas, refund, state })
    }
}

impl Runner for Geth {
    fn judge(&self) -> Judge {
        JUDGE
    }

    fn observe(&mut self, run: &Run, pre: &State) -> Result<Observation, Failure> {
        let folder = self.folder()?;
        let observation = self.observe_in(&folder, run, pre);
        let removal = fs::remove_dir_all(&folder).map_err(|error| io_failure(&folder, &error));
        let observation = observation?;
        removal?;
        Ok(observation)
    }
}

/// The run's frame alone, traced with memory so calls' inputs and logs' data can be read,
/// and the state dumped once it is over. A creation's init code goes in as the code.
fn arguments(run: &Run, genesis: &Path, payload: &Path) -> Vec<OsString> {
    let mut arguments: Vec<OsString> = [
        "run",
        "--trace",
        "--trace.format=json",
        "--trace.nomemory=false",
        "--trace.noreturndata=true",
        "--dump",
        "--prestate",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    arguments.push(genesis.into());
    for (flag, value) in [
        ("--sender", run.sender.to_hex()),
        ("--value", run.wei.to_decimal()),
        ("--gas", run.gas.to_string()),
    ] {
        arguments.push(flag.into());
        arguments.push(value.into());
    }
    match run.op {
        Message::Call => {
            arguments.extend([
                OsString::from("--receiver"),
                OsString::from(run.target.to_hex()),
                OsString::from("--inputfile"),
            ]);
        }
        Message::Create => arguments.extend([OsString::from("--create"), OsString::from("--codefile")]),
    }
    arguments.push(payload.into());
    arguments
}

fn write(path: &Path, text: &str) -> Result<(), Failure> {
    fs::write(path, text).map_err(|error| io_failure(path, &error))
}

fn io_failure(path: &Path, error: &std::io::Error) -> Failure {
    Failure::Judge(format!("{}: {error}", path.display()))
}

fn tail(text: &str) -> &str {
    let skipped = text.chars().count().saturating_sub(STDERR_TAIL);
    text.char_indices().nth(skipped).map_or("", |(start, _)| &text[start..])
}

#[cfg(test)]
mod tests {
    use super::*;
    use runner::{Address, Amount, Fork};

    fn run(op: Message) -> Run {
        Run {
            fork: Fork::Hooke,
            chain: 97,
            block: 1,
            time: 1,
            sender: Address([0xa1; 20]),
            op,
            target: Address([0xc0; 20]),
            wei: Amount::from(5),
            input: vec![0x60, 0x00],
            gas: 100_000,
        }
    }

    fn words(arguments: &[OsString]) -> Vec<&str> {
        arguments.iter().map(|argument| argument.to_str().unwrap()).collect()
    }

    #[test]
    fn a_call_names_its_receiver_and_reads_its_input_from_a_file() {
        let arguments = arguments(&run(Message::Call), Path::new("g.json"), Path::new("p.hex"));
        let words = words(&arguments);
        assert_eq!(words[0], "run");
        assert!(words.windows(2).any(|pair| pair == ["--receiver", "0xc0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0"]));
        assert!(words.windows(2).any(|pair| pair == ["--inputfile", "p.hex"]));
        assert!(words.windows(2).any(|pair| pair == ["--value", "5"]));
        assert!(!words.contains(&"--create"));
    }

    #[test]
    fn a_creation_runs_its_init_code_as_code() {
        let arguments = arguments(&run(Message::Create), Path::new("g.json"), Path::new("p.hex"));
        let words = words(&arguments);
        assert!(words.windows(3).any(|three| three == ["--create", "--codefile", "p.hex"]));
        assert!(!words.contains(&"--receiver"));
    }
}
