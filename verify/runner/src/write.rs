use crate::trace::{Account, Emit, Ending, Enter, Event, Leave, Outcome, Run, Trace};
use crate::value::{Address, encode_hex};

pub const VERSION: &str = "1";
const RETURNED: &str = "returned";
const REVERTED: &str = "reverted";
const HALTED: &str = "halted";

pub fn write_trace(trace: &Trace, out: &mut String) {
    write_run(&trace.run, out);
    for (address, account) in &trace.before {
        write_account("before", *address, account, out);
    }
    for event in &trace.events {
        write_event(event, out);
    }
    write_end(&trace.outcome, out);
    let mut refund = 0;
    if let Outcome::Returned { after, refund: kept, .. } = &trace.outcome {
        for (address, account) in after {
            write_account("after", *address, account, out);
        }
        refund = *kept;
    }
    write_spent(trace.gas, refund, out);
}

fn write_run(run: &Run, out: &mut String) {
    Line::new(out, "run")
        .text("version", VERSION)
        .text("fork", run.fork.name())
        .text("chain", &run.chain.to_string())
        .text("block", &run.block.to_string())
        .text("time", &run.time.to_string())
        .text("sender", &run.sender.to_hex())
        .text("op", run.op.name())
        .text("target", &run.target.to_hex())
        .text("wei", &run.wei.to_decimal())
        .text("input", &encode_hex(&run.input))
        .text("gas", &run.gas.to_string())
        .close();
}

fn write_account(event: &str, address: Address, account: &Account, out: &mut String) {
    let slots: Vec<String> = account
        .slots
        .iter()
        .map(|(key, word)| format!("{{\"key\":\"{}\",\"word\":\"{}\"}}", key.to_hex(), word.to_hex()))
        .collect();
    Line::new(out, event)
        .text("address", &address.to_hex())
        .text("wei", &account.wei.to_decimal())
        .text("nonce", &account.nonce.to_string())
        .text("code", &encode_hex(&account.code))
        .list("slots", &slots)
        .close();
}

fn write_event(event: &Event, out: &mut String) {
    match event {
        Event::Enter(enter) => write_enter(enter, out),
        Event::Emit(emit) => write_emit(emit, out),
        Event::Leave(leave) => write_leave(leave, out),
    }
}

fn write_enter(enter: &Enter, out: &mut String) {
    Line::new(out, "enter")
        .text("depth", &enter.depth.to_string())
        .text("op", enter.op.name())
        .text("caller", &enter.caller.to_hex())
        .text("callee", &enter.callee.to_hex())
        .text("wei", &enter.wei.to_decimal())
        .text("input", &encode_hex(&enter.input))
        .close();
}

fn write_emit(emit: &Emit, out: &mut String) {
    let topics: Vec<String> = emit.topics.iter().map(|topic| format!("\"{}\"", topic.to_hex())).collect();
    Line::new(out, "emit")
        .text("depth", &emit.depth.to_string())
        .text("address", &emit.address.to_hex())
        .list("topics", &topics)
        .text("data", &encode_hex(&emit.data))
        .close();
}

fn write_leave(leave: &Leave, out: &mut String) {
    let (outcome, output) = ending_parts(&leave.ending);
    Line::new(out, "leave")
        .text("depth", &leave.depth.to_string())
        .text("outcome", outcome)
        .text("output", &output)
        .text("gas", &leave.gas.to_string())
        .close();
}

fn write_end(outcome: &Outcome, out: &mut String) {
    let (name, output) = match outcome {
        Outcome::Returned { output, .. } => (RETURNED, encode_hex(output)),
        Outcome::Reverted(output) => (REVERTED, encode_hex(output)),
        Outcome::Halted => (HALTED, encode_hex(&[])),
    };
    Line::new(out, "end").text("outcome", name).text("output", &output).close();
}

fn write_spent(gas: u64, refund: u64, out: &mut String) {
    Line::new(out, "spent")
        .text("gas", &gas.to_string())
        .text("refund", &refund.to_string())
        .close();
}

fn ending_parts(ending: &Ending) -> (&'static str, String) {
    match ending {
        Ending::Returned(output) => (RETURNED, encode_hex(output)),
        Ending::Reverted(output) => (REVERTED, encode_hex(output)),
        Ending::Halted => (HALTED, encode_hex(&[])),
    }
}

/// One compact JSON object. Every value is a name, decimal or hex, so nothing needs escaping.
struct Line<'a>(&'a mut String);

impl<'a> Line<'a> {
    fn new(out: &'a mut String, event: &str) -> Self {
        out.push_str("{\"event\":\"");
        out.push_str(event);
        out.push('"');
        Self(out)
    }

    fn text(self, name: &str, value: &str) -> Self {
        self.member(name);
        self.0.push('"');
        self.0.push_str(value);
        self.0.push('"');
        self
    }

    fn list(self, name: &str, items: &[String]) -> Self {
        self.member(name);
        self.0.push('[');
        self.0.push_str(&items.join(","));
        self.0.push(']');
        self
    }

    fn member(&mut self, name: &str) {
        self.0.push_str(",\"");
        self.0.push_str(name);
        self.0.push_str("\":");
    }

    fn close(self) {
        self.0.push_str("}\n");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trace::{FrameOp, Fork, Message, State};
    use crate::value::{Amount, Word, decode_hex};

    const DOCUMENT: &str = include_str!("../../../docs/trace-format.md");

    fn example(index: usize) -> &'static str {
        let examples = DOCUMENT.split("## Examples").nth(1).unwrap();
        examples.split("```\n").filter(|block| block.starts_with('{')).nth(index).unwrap()
    }

    fn address(text: &str) -> Address {
        Address::parse(text).unwrap()
    }

    fn word(text: &str) -> Word {
        Word::parse(text).unwrap()
    }

    fn bytes(text: &str) -> Vec<u8> {
        decode_hex(text).unwrap()
    }

    fn token(slots: &[(&str, &str)]) -> Account {
        Account {
            wei: Amount::ZERO,
            nonce: 1,
            code: bytes("0x6080604052348015600e575f5ffd5b50"),
            slots: slots.iter().map(|(key, value)| (word(key), word(value))).collect(),
        }
    }

    const TOKEN: &str = "0x000000000000000000000000000000000000c0de";
    const ALICE: &str = "0x00000000000000000000000000000000000a11ce";
    const ALICE_SLOT: &str = "0x1f4c1e6b1d3b2f0a9e8c7d6b5a4938271605f4e3d2c1b0a99887766554433221";
    const BOB_SLOT: &str = "0x7a2d4e9c0b1f3e5d7c9a8b6f4e2d0c1b3a5f7e9d8c6b4a2f0e1d3c5b7a9f8e6d";
    const CREATED: &str = "0x5b2f8d3e1a7c9046b8e2d1f3a5c7e9b0d2f4a6c8";

    #[test]
    fn writes_the_transfer_example() {
        let mut before = State::new();
        before.insert(
            address(TOKEN),
            token(&[(ALICE_SLOT, "0x00000000000000000000000000000000000000000000000000000000000003e8")]),
        );
        before.insert(
            address(ALICE),
            Account { wei: Amount::parse("1000000000000000000").unwrap(), ..Account::default() },
        );
        let after = State::from([(
            address(TOKEN),
            token(&[
                (ALICE_SLOT, "0x00000000000000000000000000000000000000000000000000000000000003de"),
                (BOB_SLOT, "0x000000000000000000000000000000000000000000000000000000000000000a"),
            ]),
        )]);
        let trace = Trace {
            run: Run {
                fork: Fork::Hooke,
                chain: 97,
                block: 1,
                time: 1_800_000_000,
                sender: address(ALICE),
                op: Message::Call,
                target: address(TOKEN),
                wei: Amount::ZERO,
                input: bytes(
                    "0xa9059cbb0000000000000000000000000000000000000000000000000000000000000b0b000000000000000000000000000000000000000000000000000000000000000a",
                ),
                gas: 100_000,
            },
            before,
            events: vec![Event::Emit(Emit {
                depth: 1,
                address: address(TOKEN),
                topics: vec![
                    word("0xddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef"),
                    word("0x00000000000000000000000000000000000000000000000000000000000a11ce"),
                    word("0x0000000000000000000000000000000000000000000000000000000000000b0b"),
                ],
                data: bytes("0x000000000000000000000000000000000000000000000000000000000000000a"),
            })],
            outcome: Outcome::Returned {
                output: bytes("0x0000000000000000000000000000000000000000000000000000000000000001"),
                after,
                refund: 0,
            },
            gas: 29_563,
        };
        let mut out = String::new();
        write_trace(&trace, &mut out);
        assert_eq!(out, example(0));
    }

    #[test]
    fn writes_the_nested_frames_example() {
        let token = address(TOKEN);
        let events = [
            Event::Enter(Enter {
                depth: 2,
                op: FrameOp::StaticCall,
                caller: token,
                callee: address("0x0000000000000000000000000000000000000004"),
                wei: Amount::ZERO,
                input: bytes("0x68656c6c6f"),
            }),
            Event::Leave(Leave { depth: 2, ending: Ending::Returned(bytes("0x68656c6c6f")), gas: 18 }),
            Event::Enter(Enter {
                depth: 2,
                op: FrameOp::Call,
                caller: token,
                callee: address("0x0000000000000000000000000000000000000b0b"),
                wei: Amount::from(5),
                input: Vec::new(),
            }),
            Event::Leave(Leave { depth: 2, ending: Ending::Returned(Vec::new()), gas: 0 }),
            Event::Enter(Enter {
                depth: 2,
                op: FrameOp::Create2,
                caller: token,
                callee: address(CREATED),
                wei: Amount::ZERO,
                input: bytes("0x6001600c60003960016000f300"),
            }),
            Event::Leave(Leave { depth: 2, ending: Ending::Returned(bytes("0x00")), gas: 32_051 }),
        ];
        let mut out = String::new();
        for event in &events {
            write_event(event, &mut out);
        }
        write_end(&Outcome::Reverted(bytes("0x82b42900")), &mut out);
        write_spent(36_172, 0, &mut out);
        assert_eq!(out, example(1));
    }

    #[test]
    fn writes_the_fragments_example() {
        let mut out = String::new();
        write_end(&Outcome::Halted, &mut out);
        write_spent(100_000, 0, &mut out);
        write_event(
            &Event::Emit(Emit { depth: 2, address: address(CREATED), topics: Vec::new(), data: Vec::new() }),
            &mut out,
        );
        write_account("after", address(CREATED), &Account::default(), &mut out);
        assert_eq!(out, example(2));
    }

    #[test]
    fn a_run_that_did_not_return_has_no_after_lines_and_no_refund() {
        let run = Run {
            fork: Fork::Jenner,
            chain: 56,
            block: 0,
            time: 0,
            sender: address(ALICE),
            op: Message::Create,
            target: address(CREATED),
            wei: Amount::ZERO,
            input: Vec::new(),
            gas: 21,
        };
        let trace =
            Trace { run, before: State::new(), events: Vec::new(), outcome: Outcome::Halted, gas: 21 };
        let mut out = String::new();
        write_trace(&trace, &mut out);
        let kinds: Vec<&str> = out.lines().map(|line| line.split('"').nth(3).unwrap()).collect();
        assert_eq!(kinds, ["run", "end", "spent"]);
        assert!(out.ends_with("{\"event\":\"spent\",\"gas\":\"21\",\"refund\":\"0\"}\n"));
    }
}
