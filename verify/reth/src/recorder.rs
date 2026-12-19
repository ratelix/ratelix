use revm::context_interface::ContextTr;
use revm::interpreter::{
    CallInputs, CallOutcome, CallScheme, CallValue, CreateInputs, CreateOutcome, CreateScheme,
    InstructionResult, InterpreterResult,
};
use revm::primitives::Log;
use revm::Inspector;
use runner::{Address, Amount, Emit, Ending, Enter, Event, FrameOp, Leave};

use crate::convert::{amount, from_address, topic};

/// Records frames and logs as revm reports them, counting depth from the run's frame at 1.
#[derive(Debug, Default)]
pub struct Recorder {
    events: Vec<Event>,
    frames: Vec<Frame>,
    closed: Option<Closed>,
}

#[derive(Debug)]
struct Frame {
    gas_limit: u64,
    enter: Option<usize>,
}

/// How the run's own frame closed.
#[derive(Debug)]
pub struct Closed {
    pub ending: Ending,
    pub gas_limit: u64,
    pub gas: u64,
    pub refund: u64,
    pub created: Option<Address>,
}

#[derive(Debug)]
pub struct Recording {
    pub events: Vec<Event>,
    pub closed: Closed,
}

impl Recorder {
    pub fn finish(self) -> Result<Recording, String> {
        if !self.frames.is_empty() {
            return Err(format!("{} frames never closed", self.frames.len()));
        }
        let closed = self.closed.ok_or("the run's frame never closed")?;
        Ok(Recording { events: self.events, closed })
    }

    fn depth(&self) -> usize {
        self.frames.len()
    }

    fn open(&mut self, gas_limit: u64, enter: impl FnOnce(usize) -> Enter) {
        let depth = self.depth() + 1;
        let index = (depth > 1).then(|| {
            self.events.push(Event::Enter(enter(depth)));
            self.events.len() - 1
        });
        self.frames.push(Frame { gas_limit, enter: index });
    }

    fn close(&mut self, result: &InterpreterResult, created: Option<Address>) {
        let depth = self.depth();
        let Some(frame) = self.frames.pop() else {
            return;
        };
        let ending = ending(result);
        let gas = gas_used(result, frame.gas_limit);
        if depth > 1 {
            self.events.push(Event::Leave(Leave { depth, ending, gas }));
            return;
        }
        let refund = match ending {
            Ending::Returned(_) => u64::try_from(result.gas.refunded()).unwrap_or(0),
            Ending::Reverted(_) | Ending::Halted => 0,
        };
        self.closed = Some(Closed { ending, gas_limit: frame.gas_limit, gas, refund, created });
    }

    fn name_creation(&mut self, address: Address) {
        let Some(index) = self.frames.last().and_then(|frame| frame.enter) else {
            return;
        };
        if let Some(Event::Enter(enter)) = self.events.get_mut(index) {
            enter.callee = address;
        }
    }
}

impl<CTX: ContextTr> Inspector<CTX> for Recorder {
    fn call(&mut self, context: &mut CTX, inputs: &mut CallInputs) -> Option<CallOutcome> {
        let input = inputs.input.bytes(&*context).to_vec();
        self.open(inputs.gas_limit, |depth| Enter {
            depth,
            op: call_op(inputs.scheme),
            caller: from_address(storage_owner(inputs)),
            callee: from_address(inputs.bytecode_address),
            wei: transferred(&inputs.value),
            input,
        });
        None
    }

    fn call_end(&mut self, _: &mut CTX, _: &CallInputs, outcome: &mut CallOutcome) {
        self.close(&outcome.result, None);
    }

    fn create(&mut self, _: &mut CTX, inputs: &mut CreateInputs) -> Option<CreateOutcome> {
        self.open(inputs.gas_limit(), |depth| Enter {
            depth,
            op: create_op(inputs.scheme()),
            caller: from_address(inputs.caller()),
            callee: Address::ZERO,
            wei: amount(inputs.value()),
            input: inputs.init_code().to_vec(),
        });
        None
    }

    fn create_end(&mut self, _: &mut CTX, _: &CreateInputs, outcome: &mut CreateOutcome) {
        let created = outcome
            .address
            .filter(|_| outcome.result.result.is_ok())
            .map(from_address);
        if let Some(address) = created {
            self.name_creation(address);
        }
        self.close(&outcome.result, created);
    }

    fn log(&mut self, _: &mut CTX, log: Log) {
        self.events.push(Event::Emit(Emit {
            depth: self.depth(),
            address: from_address(log.address),
            topics: log.data.topics().iter().copied().map(topic).collect(),
            data: log.data.data.to_vec(),
        }));
    }
}

fn ending(result: &InterpreterResult) -> Ending {
    match result.result {
        code if code.is_ok() => Ending::Returned(result.output.to_vec()),
        InstructionResult::Revert => Ending::Reverted(result.output.to_vec()),
        _ => Ending::Halted,
    }
}

/// A frame that failed for any reason but a revert, or a refused call, gives back no gas
/// except where revm returns it whole, as for a call too deep or short of balance.
fn gas_used(result: &InterpreterResult, gas_limit: u64) -> u64 {
    if result.result.is_ok_or_revert() {
        gas_limit.saturating_sub(result.gas.remaining())
    } else {
        gas_limit
    }
}

/// The account whose storage the calling frame works on: a delegate call and a call code
/// keep the caller's storage, so revm names it as the target.
fn storage_owner(inputs: &CallInputs) -> revm::primitives::Address {
    match inputs.scheme {
        CallScheme::Call | CallScheme::StaticCall => inputs.caller,
        CallScheme::CallCode | CallScheme::DelegateCall => inputs.target_address,
    }
}

fn transferred(value: &CallValue) -> Amount {
    match value {
        CallValue::Transfer(wei) => amount(*wei),
        CallValue::Apparent(_) => Amount::ZERO,
    }
}

fn call_op(scheme: CallScheme) -> FrameOp {
    match scheme {
        CallScheme::Call => FrameOp::Call,
        CallScheme::CallCode => FrameOp::CallCode,
        CallScheme::DelegateCall => FrameOp::DelegateCall,
        CallScheme::StaticCall => FrameOp::StaticCall,
    }
}

fn create_op(scheme: CreateScheme) -> FrameOp {
    match scheme {
        CreateScheme::Create | CreateScheme::Custom { .. } => FrameOp::Create,
        CreateScheme::Create2 { .. } => FrameOp::Create2,
    }
}
