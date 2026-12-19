use std::fmt;

use crate::case::Case;
use crate::trace::{Ending, Event, Fork, Message, Outcome, Run, State, Trace, changes};
use crate::write::write_trace;

/// EIP-7825: the most gas one transaction may carry.
pub const TRANSACTION_GAS_CAP: u64 = 16_777_216;
/// EIP-3860: the longest init code a creation may carry.
pub const INIT_CODE_LIMIT: usize = 49_152;

/// Which judge wrote a trace, kept beside it and never in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Judge {
    pub name: &'static str,
    pub version: &'static str,
    pub commit: &'static str,
}

/// What a judge saw: the frames and logs in order, how the run's frame closed, and every
/// account as the judge left it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observation {
    pub events: Vec<Event>,
    pub ending: Ending,
    pub gas: u64,
    pub refund: u64,
    pub state: State,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Execution {
    pub trace: Trace,
    pub state: State,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    SenderMissing,
    SenderHasCode,
    SenderCannotPay,
    HookeAtTimeZero,
    GasAboveCap(u64),
    InitCodeTooLong(usize),
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SenderMissing => write!(f, "the pre-state lacks the sender"),
            Self::SenderHasCode => write!(f, "the sender has code"),
            Self::SenderCannotPay => write!(f, "the sender's balance is below the wei it sends"),
            Self::HookeAtTimeZero => write!(f, "hooke needs a time after jenner's, so above 0"),
            Self::GasAboveCap(gas) => write!(f, "gas {gas} exceeds {TRANSACTION_GAS_CAP}"),
            Self::InitCodeTooLong(length) => {
                write!(f, "init code of {length} bytes exceeds {INIT_CODE_LIMIT}")
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    Refused(Refusal),
    Judge(String),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(refusal) => write!(f, "refused: {refusal}"),
            Self::Judge(reason) => write!(f, "judge failed: {reason}"),
        }
    }
}

impl std::error::Error for Failure {}

impl From<Refusal> for Failure {
    fn from(refusal: Refusal) -> Self {
        Self::Refused(refusal)
    }
}

/// One of BSC's EVMs, driven so that its run can be written as a trace.
pub trait Runner {
    fn judge(&self) -> Judge;

    fn observe(&mut self, run: &Run, pre: &State) -> Result<Observation, Failure>;

    fn run(&mut self, run: &Run, pre: &State) -> Result<Execution, Failure> {
        refuse_impossible(run, pre)?;
        let observation = self.observe(run, pre)?;
        Ok(execution(run, pre, observation))
    }
}

/// Runs every run of `case` in turn and returns their traces, one after another.
pub fn run_case(runner: &mut dyn Runner, case: &Case) -> Result<String, Failure> {
    let mut state = case.state.clone();
    let mut text = String::new();
    for run in &case.runs {
        let execution = runner.run(run, &state)?;
        write_trace(&execution.trace, &mut text);
        state = execution.state;
    }
    Ok(text)
}

/// Refuses what no real transaction could carry.
pub fn refuse_impossible(run: &Run, pre: &State) -> Result<(), Refusal> {
    let sender = pre.get(&run.sender).ok_or(Refusal::SenderMissing)?;
    if !sender.code.is_empty() {
        return Err(Refusal::SenderHasCode);
    }
    if sender.wei < run.wei {
        return Err(Refusal::SenderCannotPay);
    }
    if run.fork == Fork::Hooke && run.time == 0 {
        return Err(Refusal::HookeAtTimeZero);
    }
    if run.gas > TRANSACTION_GAS_CAP {
        return Err(Refusal::GasAboveCap(run.gas));
    }
    if run.op == Message::Create && run.input.len() > INIT_CODE_LIMIT {
        return Err(Refusal::InitCodeTooLong(run.input.len()));
    }
    Ok(())
}

fn execution(run: &Run, pre: &State, observation: Observation) -> Execution {
    let Observation { events, ending, gas, refund, state } = observation;
    let outcome = match ending {
        Ending::Returned(output) => {
            Outcome::Returned { output, after: changes(pre, &state, run.sender), refund }
        }
        Ending::Reverted(output) => Outcome::Reverted(output),
        Ending::Halted => Outcome::Halted,
    };
    let trace = Trace { run: run.clone(), before: pre.clone(), events, outcome, gas };
    Execution { trace, state: next_state(run, pre, state) }
}

/// The state the next run starts from. The sender's nonce follows the message, not the
/// judge, since the two judges treat the transaction's nonce differently.
fn next_state(run: &Run, pre: &State, left: State) -> State {
    let mut state: State = left.into_iter().filter(|(_, account)| !account.is_empty()).collect();
    let nonce = pre.get(&run.sender).map_or(0, |sender| sender.nonce);
    let raised = nonce + u64::from(run.op == Message::Create);
    state.entry(run.sender).or_default().nonce = raised;
    state
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trace::Account;
    use crate::value::{Address, Amount};

    struct Fixed(Observation);

    impl Runner for Fixed {
        fn judge(&self) -> Judge {
            Judge { name: "fixed", version: "0", commit: "0" }
        }

        fn observe(&mut self, _: &Run, _: &State) -> Result<Observation, Failure> {
            Ok(self.0.clone())
        }
    }

    const SENDER: Address = Address([0xa1; 20]);
    const TARGET: Address = Address([0xc0; 20]);

    fn run(op: Message) -> Run {
        Run {
            fork: Fork::Hooke,
            chain: 97,
            block: 1,
            time: 1,
            sender: SENDER,
            op,
            target: TARGET,
            wei: Amount::ZERO,
            input: Vec::new(),
            gas: 50_000,
        }
    }

    fn funded(wei: u64, nonce: u64) -> Account {
        Account { wei: Amount::from(wei), nonce, ..Account::default() }
    }

    #[test]
    fn refuses_what_no_transaction_carries() {
        let pre = State::from([(SENDER, funded(1, 0))]);
        let mut hooke_at_zero = run(Message::Call);
        hooke_at_zero.time = 0;
        assert_eq!(refuse_impossible(&hooke_at_zero, &pre), Err(Refusal::HookeAtTimeZero));
        let mut heavy = run(Message::Call);
        heavy.gas = TRANSACTION_GAS_CAP + 1;
        assert_eq!(refuse_impossible(&heavy, &pre), Err(Refusal::GasAboveCap(heavy.gas)));
        assert_eq!(refuse_impossible(&run(Message::Call), &State::new()), Err(Refusal::SenderMissing));
        let mut rich = run(Message::Call);
        rich.wei = Amount::from(2);
        assert_eq!(refuse_impossible(&rich, &pre), Err(Refusal::SenderCannotPay));
        let mut long = run(Message::Create);
        long.input = vec![0; INIT_CODE_LIMIT + 1];
        assert_eq!(refuse_impossible(&long, &pre), Err(Refusal::InitCodeTooLong(INIT_CODE_LIMIT + 1)));
    }

    #[test]
    fn a_creation_raises_the_next_runs_sender_nonce_whatever_the_judge_did() {
        let pre = State::from([(SENDER, funded(5, 3))]);
        let left = State::from([(SENDER, funded(5, 9)), (TARGET, funded(0, 1)), (Address([7; 20]), Account::default())]);
        let mut fixed = Fixed(Observation {
            events: Vec::new(),
            ending: Ending::Returned(Vec::new()),
            gas: 7,
            refund: 2,
            state: left,
        });
        let execution = fixed.run(&run(Message::Create), &pre).unwrap();
        assert_eq!(execution.state, State::from([(SENDER, funded(5, 4)), (TARGET, funded(0, 1))]));
        let Outcome::Returned { after, refund, .. } = execution.trace.outcome else {
            panic!("the run returned");
        };
        assert_eq!(after, State::from([(TARGET, funded(0, 1))]));
        assert_eq!(refund, 2);
    }

    #[test]
    fn a_run_that_reverted_keeps_no_refund_or_changes() {
        let pre = State::from([(SENDER, funded(5, 0))]);
        let mut fixed = Fixed(Observation {
            events: Vec::new(),
            ending: Ending::Reverted(vec![1]),
            gas: 7,
            refund: 2,
            state: pre.clone(),
        });
        let execution = fixed.run(&run(Message::Call), &pre).unwrap();
        assert_eq!(execution.trace.outcome, Outcome::Reverted(vec![1]));
    }
}
