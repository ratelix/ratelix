use std::collections::BTreeMap;
use std::fmt;

use crate::diff::first_difference;
use crate::expect::{Mismatch, check};
use crate::expression::{Scope, WORD_BYTES};
use crate::port::{Execution, Failure, Runner, TRANSACTION_GAS_CAP};
use crate::program::{Call, Deploy, Expect, Program, ProgramCase};
use crate::trace::{Fork, Message, Outcome, Run, State};
use crate::value::{Address, Amount, Word};
use crate::write::write_trace;

/// BSC mainnet, whose PancakeSwap and WBNB addresses the cases name.
const CHAIN: u64 = 56;
const FORK: Fork = Fork::Hooke;
const FIRST_TIME: u64 = 1_800_000_000;
/// EIP-161: a contract starts with nonce 1.
const CREATED_NONCE: u64 = 1;
const EXPECTED: &str = "expected";
const ENDED: &str = "(trace ended)";

/// 2^96 wei for every sender: more than any case sends.
const SENDER_WEI: Amount = {
    let mut bytes = [0; 32];
    bytes[19] = 1;
    Amount(bytes)
};

/// The two judges, the init code of each program, and accounts every case starts with.
pub struct Bench<'a> {
    pub judges: [&'a mut dyn Runner; 2],
    pub codes: &'a BTreeMap<String, Vec<u8>>,
    pub base: &'a State,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Passed,
    Skipped(Vec<String>),
    Failed(Report),
}

/// The smallest useful difference: which step, what part of it, and each side's view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub step: String,
    pub subject: String,
    pub lines: Vec<(String, String)>,
}

/// Why a case could not be judged at all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    UnknownName(String),
    MissingCode(String),
    NotAWord(usize),
    NoTarget,
    Judge { judge: &'static str, failure: Failure },
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownName(name) => write!(f, "no account is named {name:?}"),
            Self::MissingCode(program) => write!(f, "no init code was given for {program:?}"),
            Self::NotAWord(length) => write!(f, "an ABI head of {length} bytes is not a word"),
            Self::NoTarget => write!(f, "a call names no `to` and nothing was deployed"),
            Self::Judge { judge, failure } => write!(f, "{judge}: {failure}"),
        }
    }
}

impl std::error::Error for Problem {}

enum Stop {
    Problem(Problem),
    Failed(Report),
}

impl From<Problem> for Stop {
    fn from(problem: Problem) -> Self {
        Self::Problem(problem)
    }
}

/// Deploys the program as the case says, then runs its calls in order in both judges.
pub fn play(bench: &mut Bench, program: &Program, case: &ProgramCase) -> Result<Verdict, Problem> {
    let missing = missing_mainnet(&program.accounts, bench.base, &case.mainnet)?;
    if !missing.is_empty() {
        return Ok(Verdict::Skipped(missing));
    }
    let deploys = case.deploy.as_ref().unwrap_or(&program.deploy);
    let state = starting_state(bench.base, &program.accounts, deploys, &case.calls)?;
    let mut session =
        Session { bench, names: program.accounts.clone(), states: [state.clone(), state], block: 0, target: None };
    match session.play(deploys, case) {
        Ok(()) => Ok(Verdict::Passed),
        Err(Stop::Failed(report)) => Ok(Verdict::Failed(report)),
        Err(Stop::Problem(problem)) => Err(problem),
    }
}

fn missing_mainnet(
    names: &BTreeMap<String, Address>,
    base: &State,
    needed: &[String],
) -> Result<Vec<String>, Problem> {
    let mut missing = Vec::new();
    for name in needed {
        let address = names.get(name).ok_or_else(|| Problem::UnknownName(name.clone()))?;
        if base.get(address).is_none_or(|account| account.code.is_empty()) {
            missing.push(name.clone());
        }
    }
    Ok(missing)
}

fn starting_state(
    base: &State,
    names: &BTreeMap<String, Address>,
    deploys: &[Deploy],
    calls: &[Call],
) -> Result<State, Problem> {
    let mut state = base.clone();
    let senders = deploys.iter().map(|deploy| &deploy.from).chain(calls.iter().map(|call| &call.from));
    for sender in senders {
        let address = names.get(sender).ok_or_else(|| Problem::UnknownName(sender.clone()))?;
        state.entry(*address).or_default().wei = SENDER_WEI;
    }
    Ok(state)
}

struct Session<'s, 'a> {
    bench: &'s mut Bench<'a>,
    names: BTreeMap<String, Address>,
    states: [State; 2],
    block: u64,
    target: Option<Address>,
}

impl Session<'_, '_> {
    fn play(&mut self, deploys: &[Deploy], case: &ProgramCase) -> Result<(), Stop> {
        for (index, deploy) in deploys.iter().enumerate() {
            self.deploy(&format!("deploy {}", index + 1), deploy)?;
        }
        for (name, slots) in &case.storage {
            let address = self.address(name)?;
            for state in &mut self.states {
                let account = state.entry(address).or_default();
                for (key, word) in slots {
                    account.set_slot(*key, *word);
                }
            }
        }
        for (index, call) in case.calls.iter().enumerate() {
            self.call(&format!("call {} of {}", index + 1, case.calls.len()), call)?;
        }
        Ok(())
    }

    /// A creation cannot choose its address, so the init code runs as the code of `at`, and
    /// what it returns replaces it.
    fn deploy(&mut self, step: &str, deploy: &Deploy) -> Result<(), Stop> {
        let at = self.address(&deploy.at)?;
        let from = self.address(&deploy.from)?;
        let init = self.bench.codes.get(&deploy.program);
        let mut code = init.cloned().ok_or_else(|| Problem::MissingCode(deploy.program.clone()))?;
        code.extend(deploy.input.resolve(&self.scope())?);
        for state in &mut self.states {
            let account = state.entry(at).or_default();
            account.code.clone_from(&code);
            account.nonce = CREATED_NONCE;
        }
        let run = self.next_run(from, at, Amount::ZERO, Vec::new());
        let outcomes = self.step(step, &run, &deploy.expect)?;
        for (state, outcome) in self.states.iter_mut().zip(outcomes) {
            match outcome {
                Outcome::Returned { output, .. } => state.entry(at).or_default().code = output,
                Outcome::Reverted(_) | Outcome::Halted => {
                    state.remove(&at);
                }
            }
        }
        self.target = Some(at);
        Ok(())
    }

    fn call(&mut self, step: &str, call: &Call) -> Result<(), Stop> {
        let from = self.address(&call.from)?;
        let to = match &call.to {
            Some(name) => self.address(name)?,
            None => self.target.ok_or(Problem::NoTarget)?,
        };
        let input = call.input.resolve(&self.scope())?;
        let run = self.next_run(from, to, call.wei, input);
        let [left, _] = self.step(step, &run, &call.expect)?;
        self.bind(step, &call.names, left.output())
    }

    /// Names the accounts whose addresses a call returned, one word each.
    fn bind(&mut self, step: &str, names: &[String], output: &[u8]) -> Result<(), Stop> {
        let words: Vec<&[u8]> = output.chunks_exact(WORD_BYTES).collect();
        if words.len() < names.len() {
            return Err(Stop::Failed(Report {
                step: step.to_owned(),
                subject: "names".to_owned(),
                lines: vec![
                    (EXPECTED.to_owned(), format!("{} words", names.len())),
                    ("returned".to_owned(), format!("{} words", words.len())),
                ],
            }));
        }
        for (name, word) in names.iter().zip(words) {
            let word = Word::from_low_bytes(word).unwrap_or_default();
            self.names.insert(name.clone(), word.low_address());
        }
        Ok(())
    }

    fn step(&mut self, step: &str, run: &Run, expect: &Expect) -> Result<[Outcome; 2], Stop> {
        let [left_state, right_state] = &self.states;
        let [left_judge, right_judge] = &mut self.bench.judges;
        let left = execute(&mut **left_judge, run, left_state)?;
        let right = execute(&mut **right_judge, run, right_state)?;
        let names = [left_judge.judge().name, right_judge.judge().name];
        compare_traces(step, names, &left, &right)?;
        let scope = Scope { names: &self.names, codes: self.bench.codes };
        for ((execution, pre), judge) in [&left, &right].into_iter().zip(&self.states).zip(names) {
            if let Some(mismatch) = check(expect, run.target, pre, execution, &scope)? {
                return Err(Stop::Failed(mismatch_report(step, judge, mismatch)));
            }
        }
        self.states = [left.state, right.state];
        Ok([left.trace.outcome, right.trace.outcome])
    }

    fn next_run(&mut self, sender: Address, target: Address, wei: Amount, input: Vec<u8>) -> Run {
        self.block += 1;
        Run {
            fork: FORK,
            chain: CHAIN,
            block: self.block,
            time: FIRST_TIME + self.block,
            sender,
            op: Message::Call,
            target,
            wei,
            input,
            gas: TRANSACTION_GAS_CAP,
        }
    }

    fn address(&self, name: &str) -> Result<Address, Problem> {
        self.names.get(name).copied().ok_or_else(|| Problem::UnknownName(name.to_owned()))
    }

    fn scope(&self) -> Scope<'_> {
        Scope { names: &self.names, codes: self.bench.codes }
    }
}

fn execute(judge: &mut dyn Runner, run: &Run, pre: &State) -> Result<Execution, Problem> {
    let name = judge.judge().name;
    judge.run(run, pre).map_err(|failure| Problem::Judge { judge: name, failure })
}

fn compare_traces(step: &str, names: [&str; 2], left: &Execution, right: &Execution) -> Result<(), Stop> {
    let [left_text, right_text] = [left, right].map(|execution| {
        let mut text = String::new();
        write_trace(&execution.trace, &mut text);
        text
    });
    let Some(difference) = first_difference(&left_text, &right_text) else {
        return Ok(());
    };
    Err(Stop::Failed(Report {
        step: step.to_owned(),
        subject: format!("the judges differ at trace line {}", difference.line),
        lines: vec![
            (names[0].to_owned(), difference.left.unwrap_or(ENDED).to_owned()),
            (names[1].to_owned(), difference.right.unwrap_or(ENDED).to_owned()),
        ],
    }))
}

fn mismatch_report(step: &str, judge: &str, mismatch: Mismatch) -> Report {
    Report {
        step: step.to_owned(),
        subject: mismatch.subject,
        lines: vec![(EXPECTED.to_owned(), mismatch.expected), (judge.to_owned(), mismatch.actual)],
    }
}
