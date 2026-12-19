use revm::state::EvmState;
use runner::{Account, State};

use crate::convert::{amount, from_address, word};

/// The pre-state with every account revm loaded laid over it.
pub fn final_state(pre: &State, loaded: &EvmState) -> State {
    let mut state = pre.clone();
    for (address, account) in loaded {
        let entry = state.entry(from_address(*address)).or_default();
        if account.is_selfdestructed() {
            *entry = Account::default();
            continue;
        }
        entry.wei = amount(account.info.balance);
        entry.nonce = account.info.nonce;
        if let Some(code) = &account.info.code {
            entry.code = code.original_bytes().to_vec();
        }
        for (key, slot) in &account.storage {
            entry.set_slot(word(*key), word(slot.present_value));
        }
    }
    state
}
