use std::collections::BTreeMap;

use crate::expression::Scope;
use crate::play::Problem;
use crate::port::Execution;
use crate::program::{Expect, ExpectedLog};
use crate::trace::{Account, Emit, Ending, Event, Status, State};
use crate::value::{Address, Change, Word, encode_hex};

const NONE: &str = "none";
const UNCHANGED: &str = "unchanged";

/// The first thing a step did that its expectation did not allow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mismatch {
    pub subject: String,
    pub expected: String,
    pub actual: String,
}

/// Checks one judge's execution of a step that ran from `pre` on `target`.
pub fn check(
    expect: &Expect,
    target: Address,
    pre: &State,
    execution: &Execution,
    scope: &Scope,
) -> Result<Option<Mismatch>, Problem> {
    let outcome = &execution.trace.outcome;
    if outcome.status() != expect.outcome {
        return Ok(Some(Mismatch {
            subject: "outcome".to_owned(),
            expected: expect.outcome.name().to_owned(),
            actual: format!("{} {}", outcome.status().name(), encode_hex(outcome.output())),
        }));
    }
    if let Some(output) = &expect.output {
        let expected = output.resolve(scope)?;
        if expected != outcome.output() {
            return Ok(Some(Mismatch {
                subject: "output".to_owned(),
                expected: encode_hex(&expected),
                actual: encode_hex(outcome.output()),
            }));
        }
    }
    if let Some(logs) = &expect.logs {
        let returned = outcome.status() == Status::Returned;
        let kept = kept_logs(&execution.trace.events, returned);
        let actual: Vec<&Emit> = kept.into_iter().filter(|emit| emit.address == target).collect();
        if let Some(mismatch) = check_logs(logs, &actual, scope)? {
            return Ok(Some(mismatch));
        }
    }
    if let Some(slots) = &expect.storage {
        let actual = changed_slots(pre.get(&target), execution.state.get(&target));
        if let Some((key, expected, actual)) = first_unequal(slots, &actual) {
            return Ok(Some(Mismatch {
                subject: format!("slot {}", key.to_hex()),
                expected: expected.map_or_else(|| UNCHANGED.to_owned(), Word::to_hex),
                actual: actual.map_or_else(|| UNCHANGED.to_owned(), Word::to_hex),
            }));
        }
    }
    if let Some(balances) = &expect.balances {
        return check_balances(balances, pre, &execution.state, scope);
    }
    Ok(None)
}

fn check_logs(expected: &[ExpectedLog], actual: &[&Emit], scope: &Scope) -> Result<Option<Mismatch>, Problem> {
    let count = expected.len().max(actual.len());
    for index in 0..count {
        let wanted = expected.get(index).map(|log| resolve_log(log, scope)).transpose()?;
        let found = actual.get(index).copied().map(observed_log);
        if wanted != found {
            return Ok(Some(Mismatch {
                subject: format!("log {}", index + 1),
                expected: wanted.as_ref().map_or_else(|| NONE.to_owned(), describe_log),
                actual: found.as_ref().map_or_else(|| NONE.to_owned(), describe_log),
            }));
        }
    }
    Ok(None)
}

type Log = (Vec<Vec<u8>>, Vec<u8>);

fn resolve_log(log: &ExpectedLog, scope: &Scope) -> Result<Log, Problem> {
    let topics = log.topics.iter().map(|topic| topic.resolve(scope)).collect::<Result<_, _>>()?;
    Ok((topics, log.data.resolve(scope)?))
}

fn observed_log(emit: &Emit) -> Log {
    (emit.topics.iter().map(|topic| topic.0.to_vec()).collect(), emit.data.clone())
}

fn describe_log((topics, data): &Log) -> String {
    let topics: Vec<String> = topics.iter().map(|topic| encode_hex(topic)).collect();
    format!("topics [{}] data {}", topics.join(", "), encode_hex(data))
}

fn check_balances(
    expected: &BTreeMap<String, Change>,
    pre: &State,
    post: &State,
    scope: &Scope,
) -> Result<Option<Mismatch>, Problem> {
    let mut wanted = BTreeMap::new();
    for (name, change) in expected {
        let address = scope.names.get(name).ok_or_else(|| Problem::UnknownName(name.clone()))?;
        wanted.insert(*address, *change);
    }
    let actual = balance_changes(pre, post);
    Ok(first_unequal(&wanted, &actual).map(|(address, expected, actual)| Mismatch {
        subject: format!("balance of {}", name_of(address, scope)),
        expected: describe_change(expected),
        actual: describe_change(actual),
    }))
}

fn describe_change(change: Option<&Change>) -> String {
    change.map_or_else(|| UNCHANGED.to_owned(), Change::to_string)
}

fn name_of(address: Address, scope: &Scope) -> String {
    scope
        .names
        .iter()
        .find(|(_, named)| **named == address)
        .map_or_else(|| address.to_hex(), |(name, _)| name.clone())
}

/// The logs that took effect: those of frames that returned, all the way up.
pub fn kept_logs(events: &[Event], returned: bool) -> Vec<&Emit> {
    let mut frames: Vec<Vec<&Emit>> = vec![Vec::new()];
    for event in events {
        match event {
            Event::Enter(_) => frames.push(Vec::new()),
            Event::Emit(emit) => {
                if let Some(frame) = frames.last_mut() {
                    frame.push(emit);
                }
            }
            Event::Leave(leave) => close_frame(&mut frames, &leave.ending),
        }
    }
    if !returned {
        return Vec::new();
    }
    frames.into_iter().next().unwrap_or_default()
}

fn close_frame<'a>(frames: &mut Vec<Vec<&'a Emit>>, ending: &Ending) {
    if frames.len() < 2 {
        return;
    }
    let inner = frames.pop().unwrap_or_default();
    if let (Ending::Returned(_), Some(outer)) = (ending, frames.last_mut()) {
        outer.extend(inner);
    }
}

/// Each slot whose word differs between the two, with its new word; zero when cleared.
pub fn changed_slots(before: Option<&Account>, after: Option<&Account>) -> BTreeMap<Word, Word> {
    let empty = BTreeMap::new();
    let old = before.map_or(&empty, |account| &account.slots);
    let new = after.map_or(&empty, |account| &account.slots);
    old.keys()
        .chain(new.keys())
        .filter_map(|key| {
            let word = new.get(key).copied().unwrap_or(Word::ZERO);
            (old.get(key).copied().unwrap_or(Word::ZERO) != word).then_some((*key, word))
        })
        .collect()
}

pub fn balance_changes(before: &State, after: &State) -> BTreeMap<Address, Change> {
    let wei = |state: &State, address: &Address| state.get(address).map(|account| account.wei).unwrap_or_default();
    before
        .keys()
        .chain(after.keys())
        .filter_map(|address| {
            Change::between(&wei(before, address), &wei(after, address)).map(|change| (*address, change))
        })
        .collect()
}

fn first_unequal<'a, K: Ord + Copy, V: PartialEq>(
    expected: &'a BTreeMap<K, V>,
    actual: &'a BTreeMap<K, V>,
) -> Option<(K, Option<&'a V>, Option<&'a V>)> {
    expected
        .keys()
        .chain(actual.keys())
        .copied()
        .map(|key| (key, expected.get(&key), actual.get(&key)))
        .filter(|(_, left, right)| left != right)
        .min_by_key(|(key, _, _)| *key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trace::{Enter, FrameOp, Leave};
    use crate::value::Amount;

    const TARGET: Address = Address([0xc0; 20]);

    fn emit(depth: usize, byte: u8) -> Event {
        Event::Emit(Emit { depth, address: TARGET, topics: Vec::new(), data: vec![byte] })
    }

    fn enter() -> Event {
        Event::Enter(Enter {
            depth: 2,
            op: FrameOp::Call,
            caller: TARGET,
            callee: TARGET,
            wei: Amount::ZERO,
            input: Vec::new(),
        })
    }

    fn leave(ending: Ending) -> Event {
        Event::Leave(Leave { depth: 2, ending, gas: 0 })
    }

    #[test]
    fn keeps_only_logs_of_frames_that_returned() {
        let events = [
            emit(1, 1),
            enter(),
            emit(2, 2),
            leave(Ending::Reverted(Vec::new())),
            enter(),
            emit(2, 3),
            leave(Ending::Returned(Vec::new())),
        ];
        let data: Vec<u8> = kept_logs(&events, true).iter().map(|emit| emit.data[0]).collect();
        assert_eq!(data, [1, 3]);
        assert!(kept_logs(&events, false).is_empty());
    }

    #[test]
    fn slot_changes_name_cleared_slots_with_zero() {
        let key = Word([1; 32]);
        let other = Word([2; 32]);
        let before = Account { slots: BTreeMap::from([(key, Word([9; 32]))]), ..Account::default() };
        let after = Account { slots: BTreeMap::from([(other, Word([8; 32]))]), ..Account::default() };
        let changes = changed_slots(Some(&before), Some(&after));
        assert_eq!(changes, BTreeMap::from([(key, Word::ZERO), (other, Word([8; 32]))]));
    }

    #[test]
    fn the_first_unequal_key_is_the_lowest() {
        let expected = BTreeMap::from([(1, 'a'), (3, 'c')]);
        let actual = BTreeMap::from([(1, 'a'), (2, 'b'), (3, 'x')]);
        assert_eq!(first_unequal(&expected, &actual), Some((2, None, Some(&'b'))));
    }
}
