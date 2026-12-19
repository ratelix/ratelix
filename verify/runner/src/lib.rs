//! The runner port: a case in, a trace out, written byte for byte as the trace format says.

mod case;
mod diff;
mod port;
mod trace;
mod value;
mod write;

pub use case::{Case, CaseError, parse_case};
pub use diff::{Difference, first_difference};
pub use port::{
    Execution, Failure, INIT_CODE_LIMIT, Judge, Observation, Refusal, Runner, TRANSACTION_GAS_CAP,
    refuse_impossible, run_case,
};
pub use trace::{
    Account, Emit, Ending, Enter, Event, FrameOp, Fork, Leave, Message, Outcome, Run, State, Trace,
    changes,
};
pub use value::{Address, Amount, ValueError, Word, decode_hex, encode_hex, parse_count};
pub use write::{VERSION, write_trace};
