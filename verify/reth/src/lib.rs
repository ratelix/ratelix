//! reth-bsc's `BscEvm` as a judge: one transaction under an inspector that records frames.

mod convert;
mod recorder;
mod setup;
mod state;

use reth_bsc::evm::api::BscEvm;
use revm::{ExecuteEvm, InspectEvm};
use runner::{Address, Failure, Judge, Message, Observation, Run, Runner, State};

use crate::recorder::{Recorder, Recording};
use crate::setup::{database, environment, transaction};
use crate::state::final_state;

const JUDGE: Judge = Judge {
    name: "reth-bsc",
    version: "v1.0.1",
    commit: "287abd0dab34405869de8159277fe3038e5013d5",
};

#[derive(Debug, Default)]
pub struct Reth;

impl Runner for Reth {
    fn judge(&self) -> Judge {
        JUDGE
    }

    fn observe(&mut self, run: &Run, pre: &State) -> Result<Observation, Failure> {
        let env = environment(run);
        let transaction = transaction(run, pre, &env.cfg_env).map_err(Failure::Judge)?;
        let db = database(pre).map_err(Failure::Judge)?;
        let mut recorder = Recorder::default();
        let mut evm = BscEvm::new(env, db, &mut recorder, true, false);
        evm.inspect_one_tx(transaction)
            .map(drop)
            .map_err(|error| Failure::Judge(error.to_string()))?;
        let loaded = evm.finalize();
        drop(evm);
        let Recording { events, closed } = recorder.finish().map_err(Failure::Judge)?;
        if closed.gas_limit != run.gas {
            return Err(Failure::Judge(format!(
                "the run's frame began with {} gas, not {}",
                closed.gas_limit, run.gas
            )));
        }
        if run.op == Message::Create {
            check_created(run, closed.created)?;
        }
        Ok(Observation {
            events,
            ending: closed.ending,
            gas: closed.gas,
            refund: closed.refund,
            state: final_state(pre, &loaded),
        })
    }
}

fn check_created(run: &Run, created: Option<Address>) -> Result<(), Failure> {
    match created {
        Some(address) if address != run.target => Err(Failure::Judge(format!(
            "the creation made {}, not the case's target {}",
            address.to_hex(),
            run.target.to_hex()
        ))),
        _ => Ok(()),
    }
}
