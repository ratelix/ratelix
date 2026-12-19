use std::collections::BTreeMap;

use crate::value::{Address, Amount, Word};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fork {
    Jenner,
    Hooke,
}

impl Fork {
    pub fn name(self) -> &'static str {
        match self {
            Self::Jenner => "jenner",
            Self::Hooke => "hooke",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        [Self::Jenner, Self::Hooke].into_iter().find(|fork| fork.name() == text)
    }
}

/// What the sender's message does: call `target`, or create the contract at `target`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Message {
    Call,
    Create,
}

impl Message {
    pub fn name(self) -> &'static str {
        match self {
            Self::Call => "call",
            Self::Create => "create",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        [Self::Call, Self::Create].into_iter().find(|message| message.name() == text)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub fork: Fork,
    pub chain: u64,
    pub block: u64,
    pub time: u64,
    pub sender: Address,
    pub op: Message,
    pub target: Address,
    pub wei: Amount,
    pub input: Vec<u8>,
    pub gas: u64,
}

/// An account; slots holding zero are never stored.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Account {
    pub wei: Amount,
    pub nonce: u64,
    pub code: Vec<u8>,
    pub slots: BTreeMap<Word, Word>,
}

impl Account {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub fn set_slot(&mut self, key: Word, word: Word) {
        if word.is_zero() {
            self.slots.remove(&key);
        } else {
            self.slots.insert(key, word);
        }
    }
}

pub type State = BTreeMap<Address, Account>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameOp {
    Call,
    CallCode,
    DelegateCall,
    StaticCall,
    Create,
    Create2,
}

impl FrameOp {
    pub fn name(self) -> &'static str {
        match self {
            Self::Call => "call",
            Self::CallCode => "callcode",
            Self::DelegateCall => "delegatecall",
            Self::StaticCall => "staticcall",
            Self::Create => "create",
            Self::Create2 => "create2",
        }
    }
}

/// How a frame closed, without its output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Returned,
    Reverted,
    Halted,
}

impl Status {
    pub fn name(self) -> &'static str {
        match self {
            Self::Returned => "returned",
            Self::Reverted => "reverted",
            Self::Halted => "halted",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        [Self::Returned, Self::Reverted, Self::Halted].into_iter().find(|status| status.name() == text)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ending {
    Returned(Vec<u8>),
    Reverted(Vec<u8>),
    Halted,
}

impl Ending {
    pub fn status(&self) -> Status {
        match self {
            Self::Returned(_) => Status::Returned,
            Self::Reverted(_) => Status::Reverted,
            Self::Halted => Status::Halted,
        }
    }

    /// The return or revert data; nothing when the frame halted.
    pub fn output(&self) -> &[u8] {
        match self {
            Self::Returned(output) | Self::Reverted(output) => output,
            Self::Halted => &[],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Enter {
    pub depth: usize,
    pub op: FrameOp,
    pub caller: Address,
    pub callee: Address,
    pub wei: Amount,
    pub input: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Emit {
    pub depth: usize,
    pub address: Address,
    pub topics: Vec<Word>,
    pub data: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Leave {
    pub depth: usize,
    pub ending: Ending,
    pub gas: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Enter(Enter),
    Emit(Emit),
    Leave(Leave),
}

/// How the run's own frame closed. Only a run that returned changes state or keeps a refund.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Returned { output: Vec<u8>, after: State, refund: u64 },
    Reverted(Vec<u8>),
    Halted,
}

impl Outcome {
    pub fn status(&self) -> Status {
        match self {
            Self::Returned { .. } => Status::Returned,
            Self::Reverted(_) => Status::Reverted,
            Self::Halted => Status::Halted,
        }
    }

    pub fn output(&self) -> &[u8] {
        match self {
            Self::Returned { output, .. } | Self::Reverted(output) => output,
            Self::Halted => &[],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trace {
    pub run: Run,
    pub before: State,
    pub events: Vec<Event>,
    pub outcome: Outcome,
    pub gas: u64,
}

/// Every account other than the sender that `after` holds in a different condition from
/// `before`, where a missing account is the empty one.
pub fn changes(before: &State, after: &State, sender: Address) -> State {
    let empty = Account::default();
    before
        .keys()
        .chain(after.keys())
        .filter(|address| **address != sender)
        .filter_map(|address| {
            let old = before.get(address).unwrap_or(&empty);
            let new = after.get(address).unwrap_or(&empty);
            (old != new).then(|| (*address, new.clone()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(wei: u64) -> Account {
        Account { wei: Amount::from(wei), ..Account::default() }
    }

    #[test]
    fn changes_skip_the_sender_and_treat_missing_as_empty() {
        let sender = Address([1; 20]);
        let kept = Address([2; 20]);
        let deleted = Address([3; 20]);
        let born = Address([4; 20]);
        let touched = Address([5; 20]);
        let before = State::from([(sender, account(9)), (kept, account(1)), (deleted, account(2))]);
        let after = State::from([
            (sender, account(8)),
            (kept, account(1)),
            (born, account(3)),
            (touched, Account::default()),
        ]);
        let changed = changes(&before, &after, sender);
        assert_eq!(changed, State::from([(deleted, Account::default()), (born, account(3))]));
    }

    #[test]
    fn zero_slots_are_not_kept() {
        let mut account = Account::default();
        let key = Word([7; 32]);
        account.set_slot(key, Word([1; 32]));
        account.set_slot(key, Word::ZERO);
        assert!(account.is_empty());
    }
}
