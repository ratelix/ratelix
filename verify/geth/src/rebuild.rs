use runner::{Address, Amount, Emit, Ending, Enter, Event, FrameOp, Leave, Word};

use crate::lines::{Exit, Line, Step};

const REVERTED: &str = "execution reverted";
const CREATE: u8 = 0xf0;
const CALL: u8 = 0xf1;
const CALLCODE: u8 = 0xf2;
const DELEGATECALL: u8 = 0xf4;
const CREATE2: u8 = 0xf5;
const STATICCALL: u8 = 0xfa;
const LOG0: u8 = 0xa0;
const LOG4: u8 = 0xa4;

/// The frames and logs of one run, rebuilt from the steps and frame exits Geth prints.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rebuilt {
    pub events: Vec<Event>,
    pub ending: Ending,
    pub gas: u64,
    pub refund: u64,
}

/// `origin` is the account the run's own frame works on: the target, or the created contract.
pub fn rebuild(lines: &[Line], origin: Address) -> Result<Rebuilt, String> {
    let mut builder = Builder::new(origin);
    for line in lines {
        builder.read(line)?;
    }
    builder.finish()
}

/// Whose storage a frame works on. A creation's address is known only once its parent's next
/// step shows it on the stack, so lines that name it wait for that step.
#[derive(Clone, Copy, Debug)]
enum Owner {
    Known(Address),
    Created(usize),
}

#[derive(Debug)]
struct Frame {
    owner: Owner,
    created: Option<usize>,
    awaiting: Option<usize>,
}

#[derive(Clone, Copy, Debug)]
enum Patch {
    Caller(usize),
    Callee(usize),
    Address(usize),
}

/// A call, create or log only happened if the next line is not a fault of the same step.
#[derive(Debug)]
enum Pending {
    Frame(Step, FrameOp),
    Log(Step, usize),
}

impl Pending {
    fn step(&self) -> &Step {
        match self {
            Self::Frame(step, _) | Self::Log(step, _) => step,
        }
    }
}

struct Arguments {
    callee: Address,
    wei: Amount,
    input: Vec<u8>,
}

#[derive(Debug)]
struct Builder {
    events: Vec<Event>,
    frames: Vec<Frame>,
    creations: Vec<Vec<Patch>>,
    pending: Option<Pending>,
    closed: Option<(Ending, u64)>,
    refund: u64,
}

impl Builder {
    fn new(origin: Address) -> Self {
        Self {
            events: Vec::new(),
            frames: vec![Frame { owner: Owner::Known(origin), created: None, awaiting: None }],
            creations: Vec::new(),
            pending: None,
            closed: None,
            refund: 0,
        }
    }

    fn read(&mut self, line: &Line) -> Result<(), String> {
        if self.closed.is_some() {
            return Err("a line after the run's frame closed".to_owned());
        }
        match line {
            Line::Step(step) => {
                self.settle(Some(step))?;
                self.step(step)
            }
            Line::Exit(exit) => {
                self.settle(None)?;
                self.exit(exit)
            }
        }
    }

    fn finish(self) -> Result<Rebuilt, String> {
        let (ending, gas) = self.closed.ok_or("the run's frame never closed")?;
        Ok(Rebuilt { events: self.events, ending, gas, refund: self.refund })
    }

    fn step(&mut self, step: &Step) -> Result<(), String> {
        if step.depth != self.frames.len() {
            return Err(format!("a step at depth {} with {} frames open", step.depth, self.frames.len()));
        }
        self.name_creation(step)?;
        if step.depth == 1 {
            self.refund = step.refund;
        }
        if !step.failed {
            self.pending = pending(step);
        }
        Ok(())
    }

    fn settle(&mut self, next: Option<&Step>) -> Result<(), String> {
        let Some(pending) = self.pending.take() else {
            return Ok(());
        };
        if next.is_some_and(|next| faults(pending.step(), next)) {
            return Ok(());
        }
        match pending {
            Pending::Frame(step, op) => self.open(&step, op),
            Pending::Log(step, topics) => self.emit(&step, topics),
        }
    }

    fn open(&mut self, step: &Step, op: FrameOp) -> Result<(), String> {
        let parent = self.owner()?;
        let arguments = arguments(op, step)?;
        let index = self.events.len();
        let caller = self.address_of(parent, Patch::Caller(index));
        self.events.push(Event::Enter(Enter {
            depth: self.frames.len() + 1,
            op,
            caller,
            callee: arguments.callee,
            wei: arguments.wei,
            input: arguments.input,
        }));
        let frame = match op {
            FrameOp::Call | FrameOp::StaticCall => {
                Frame { owner: Owner::Known(arguments.callee), created: None, awaiting: None }
            }
            FrameOp::CallCode | FrameOp::DelegateCall => {
                Frame { owner: parent, created: None, awaiting: None }
            }
            FrameOp::Create | FrameOp::Create2 => {
                let creation = self.creations.len();
                self.creations.push(vec![Patch::Callee(index)]);
                Frame { owner: Owner::Created(creation), created: Some(creation), awaiting: None }
            }
        };
        self.frames.push(frame);
        Ok(())
    }

    fn emit(&mut self, step: &Step, topics: usize) -> Result<(), String> {
        let data = read_memory(&step.memory, from_top(&step.stack, 0)?, from_top(&step.stack, 1)?)?;
        let topics = (0..topics)
            .map(|position| from_top(&step.stack, 2 + position))
            .collect::<Result<Vec<_>, _>>()?;
        let owner = self.owner()?;
        let address = self.address_of(owner, Patch::Address(self.events.len()));
        self.events.push(Event::Emit(Emit { depth: self.frames.len(), address, topics, data }));
        Ok(())
    }

    fn exit(&mut self, exit: &Exit) -> Result<(), String> {
        let frame = self.frames.pop().ok_or("a frame closed that never opened")?;
        if frame.awaiting.is_some() {
            return Err("a creation's address never reached its parent's stack".to_owned());
        }
        let ending = ending(exit);
        let Some(parent) = self.frames.last_mut() else {
            self.closed = Some((ending, exit.gas_used));
            return Ok(());
        };
        parent.awaiting = frame.created;
        let depth = self.frames.len() + 1;
        self.events.push(Event::Leave(Leave { depth, ending, gas: exit.gas_used }));
        Ok(())
    }

    fn name_creation(&mut self, step: &Step) -> Result<(), String> {
        let Some(creation) = self.frames.last_mut().and_then(|frame| frame.awaiting.take()) else {
            return Ok(());
        };
        let address = from_top(&step.stack, 0)?.low_address();
        for patch in std::mem::take(&mut self.creations[creation]) {
            self.apply(patch, address);
        }
        Ok(())
    }

    fn apply(&mut self, patch: Patch, address: Address) {
        let (Patch::Caller(index) | Patch::Callee(index) | Patch::Address(index)) = patch;
        match (patch, self.events.get_mut(index)) {
            (Patch::Caller(_), Some(Event::Enter(enter))) => enter.caller = address,
            (Patch::Callee(_), Some(Event::Enter(enter))) => enter.callee = address,
            (Patch::Address(_), Some(Event::Emit(emit))) => emit.address = address,
            _ => {}
        }
    }

    fn owner(&self) -> Result<Owner, String> {
        self.frames.last().map(|frame| frame.owner).ok_or_else(|| "no frame is open".to_owned())
    }

    fn address_of(&mut self, owner: Owner, patch: Patch) -> Address {
        match owner {
            Owner::Known(address) => address,
            Owner::Created(creation) => {
                self.creations[creation].push(patch);
                Address::ZERO
            }
        }
    }
}

fn faults(step: &Step, next: &Step) -> bool {
    next.failed && next.depth == step.depth && next.pc == step.pc
}

fn pending(step: &Step) -> Option<Pending> {
    if let Some(op) = frame_op(step.op) {
        return Some(Pending::Frame(step.clone(), op));
    }
    (LOG0..=LOG4)
        .contains(&step.op)
        .then(|| Pending::Log(step.clone(), usize::from(step.op - LOG0)))
}

fn frame_op(op: u8) -> Option<FrameOp> {
    match op {
        CREATE => Some(FrameOp::Create),
        CALL => Some(FrameOp::Call),
        CALLCODE => Some(FrameOp::CallCode),
        DELEGATECALL => Some(FrameOp::DelegateCall),
        CREATE2 => Some(FrameOp::Create2),
        STATICCALL => Some(FrameOp::StaticCall),
        _ => None,
    }
}

/// Reads an opcode's operands from the stack Geth prints, whose top is its last item.
fn arguments(op: FrameOp, step: &Step) -> Result<Arguments, String> {
    let stack = &step.stack;
    let (callee, wei, input_at) = match op {
        FrameOp::Call | FrameOp::CallCode => {
            (from_top(stack, 1)?.low_address(), Amount::from(from_top(stack, 2)?), 3)
        }
        FrameOp::DelegateCall | FrameOp::StaticCall => (from_top(stack, 1)?.low_address(), Amount::ZERO, 2),
        FrameOp::Create | FrameOp::Create2 => (Address::ZERO, Amount::from(from_top(stack, 0)?), 1),
    };
    let input = read_memory(&step.memory, from_top(stack, input_at)?, from_top(stack, input_at + 1)?)?;
    Ok(Arguments { callee, wei, input })
}

fn from_top(stack: &[Word], position: usize) -> Result<Word, String> {
    stack
        .len()
        .checked_sub(position + 1)
        .map(|index| stack[index])
        .ok_or_else(|| format!("a stack of {} items has no item {position} from the top", stack.len()))
}

/// Memory as the step saw it, before the opcode grew it: bytes past its end read as zero.
fn read_memory(memory: &[u8], offset: Word, size: Word) -> Result<Vec<u8>, String> {
    if size.is_zero() {
        return Ok(Vec::new());
    }
    let range = offset.to_usize().zip(size.to_usize()).and_then(|(offset, size)| {
        offset.checked_add(size).map(|end| (offset, size, end))
    });
    let (offset, size, end) = range.ok_or("a memory range no step could reach")?;
    let mut bytes = vec![0; size];
    if offset < memory.len() {
        let present = &memory[offset..end.min(memory.len())];
        bytes[..present.len()].copy_from_slice(present);
    }
    Ok(bytes)
}

fn ending(exit: &Exit) -> Ending {
    match exit.error.as_deref() {
        None => Ending::Returned(exit.output.clone()),
        Some(REVERTED) => Ending::Reverted(exit.output.clone()),
        Some(_) => Ending::Halted,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use runner::decode_hex;

    const TOKEN: Address = Address([
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xc0, 0xde,
    ]);

    fn word(value: &[u8]) -> Word {
        Word::from_low_bytes(value).unwrap()
    }

    fn address_word(text: &str) -> Word {
        Word::from_low_bytes(&Address::parse(text).unwrap().0).unwrap()
    }

    fn step(pc: u64, op: u8, depth: usize, stack: Vec<Word>, memory: &[u8]) -> Line {
        Line::Step(Step { pc, op, depth, stack, memory: memory.to_vec(), refund: 0, failed: false })
    }

    fn fault(pc: u64, op: u8, depth: usize) -> Line {
        Line::Step(Step { pc, op, depth, stack: Vec::new(), memory: Vec::new(), refund: 0, failed: true })
    }

    fn exit(output: &[u8], gas_used: u64, error: Option<&str>) -> Line {
        Line::Exit(Exit { output: output.to_vec(), gas_used, error: error.map(str::to_owned) })
    }

    const STOP: u8 = 0x00;
    const POP: u8 = 0x50;
    const LOG1: u8 = 0xa1;
    const REVERT: u8 = 0xfd;

    #[test]
    fn rebuilds_the_nested_frames_example() {
        let created = "0x5b2f8d3e1a7c9046b8e2d1f3a5c7e9b0d2f4a6c8";
        let init_code = decode_hex("0x6001600c60003960016000f300").unwrap();
        let lines = [
            step(0, STATICCALL, 1, vec![word(&[0]), word(&[0]), word(&[5]), word(&[0]), word(&[4]), word(&[0xff])], b"hello"),
            exit(b"hello", 18, None),
            step(1, POP, 1, vec![word(&[1])], b"hello"),
            step(2, CALL, 1, vec![word(&[0]), word(&[0]), word(&[0]), word(&[0]), word(&[5]), word(&[0x0b, 0x0b]), word(&[0xff])], &[]),
            exit(&[], 0, None),
            step(3, POP, 1, vec![word(&[1])], &[]),
            step(4, CREATE2, 1, vec![word(&[0]), word(&[13]), word(&[0]), word(&[0])], &init_code),
            step(0, 0x60, 2, Vec::new(), &[]),
            exit(&[0], 32_051, None),
            step(5, POP, 1, vec![address_word(created)], &[]),
            step(6, REVERT, 1, vec![word(&[4]), word(&[0])], &[]),
            fault(6, REVERT, 1),
            exit(&[0x82, 0xb4, 0x29, 0x00], 36_172, Some(REVERTED)),
        ];
        let rebuilt = rebuild(&lines, TOKEN).unwrap();
        assert_eq!(rebuilt.ending, Ending::Reverted(vec![0x82, 0xb4, 0x29, 0x00]));
        assert_eq!(rebuilt.gas, 36_172);
        let callees: Vec<(FrameOp, String, String)> = rebuilt
            .events
            .iter()
            .filter_map(|event| match event {
                Event::Enter(enter) => Some((enter.op, enter.callee.to_hex(), enter.wei.to_decimal())),
                _ => None,
            })
            .collect();
        assert_eq!(
            callees,
            [
                (FrameOp::StaticCall, "0x0000000000000000000000000000000000000004".to_owned(), "0".to_owned()),
                (FrameOp::Call, "0x0000000000000000000000000000000000000b0b".to_owned(), "5".to_owned()),
                (FrameOp::Create2, created.to_owned(), "0".to_owned()),
            ]
        );
        let Event::Enter(first) = &rebuilt.events[0] else { panic!("an enter") };
        assert_eq!(first.input, b"hello");
        assert_eq!(first.caller, TOKEN);
        let Event::Enter(creation) = &rebuilt.events[4] else { panic!("an enter") };
        assert_eq!(creation.input, init_code);
        assert_eq!(rebuilt.events[5], Event::Leave(Leave { depth: 2, ending: Ending::Returned(vec![0]), gas: 32_051 }));
    }

    #[test]
    fn a_log_that_faults_is_not_emitted() {
        let lines = [
            step(0, LOG0, 1, vec![word(&[0]), word(&[0])], &[]),
            fault(0, LOG0, 1),
            exit(&[], 100, Some("write protection")),
        ];
        let rebuilt = rebuild(&lines, TOKEN).unwrap();
        assert!(rebuilt.events.is_empty());
        assert_eq!(rebuilt.ending, Ending::Halted);
    }

    #[test]
    fn a_call_that_faults_before_its_frame_opens_has_no_enter() {
        let lines = [
            step(0, CALL, 1, vec![word(&[0]); 7], &[]),
            fault(0, CALL, 1),
            exit(&[], 100, Some("out of gas")),
        ];
        assert!(rebuild(&lines, TOKEN).unwrap().events.is_empty());
    }

    #[test]
    fn lines_inside_a_creation_name_the_created_contract() {
        let created = "0x00000000000000000000000000000000000000aa";
        let lines = [
            step(0, CREATE, 1, vec![word(&[0]), word(&[0]), word(&[0])], &[]),
            step(0, LOG1, 2, vec![word(&[7]), word(&[0]), word(&[0])], &[]),
            step(1, CALL, 2, vec![word(&[0]), word(&[0]), word(&[0]), word(&[0]), word(&[0]), word(&[0x0b]), word(&[0xff])], &[]),
            exit(&[], 0, None),
            step(2, STOP, 2, vec![word(&[1])], &[]),
            exit(&[], 500, None),
            step(1, STOP, 1, vec![address_word(created)], &[]),
            exit(&[], 600, None),
        ];
        let rebuilt = rebuild(&lines, TOKEN).unwrap();
        let created = Address::parse(created).unwrap();
        let Event::Emit(emit) = &rebuilt.events[1] else { panic!("an emit") };
        assert_eq!((emit.depth, emit.address, emit.topics.clone()), (2, created, vec![word(&[7])]));
        let Event::Enter(inner) = &rebuilt.events[2] else { panic!("an enter") };
        assert_eq!(inner.caller, created);
        let Event::Enter(outer) = &rebuilt.events[0] else { panic!("an enter") };
        assert_eq!(outer.callee, created);
    }
}
