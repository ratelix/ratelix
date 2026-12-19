# bsc

The crate a BNB Smart Chain contract is written against. Its only `unsafe` code is in `src/raw/`: the call table's
declarations, one safe wrapper for each call the crate makes, and `Heap`, the allocator. A call that answers -1 and fills nothing is never
taken for success: the wrapper reverts, and `call` and `static_call` count it as failure.

Each wrapper in `raw`, and `Slot::get` and `set`, `event::emit`, the lock, `call` and `static_call`, says in
`ensures io` which system calls it added to the trace, and in `always io` that every call it makes is the next of
those. A contract's promises about its trace are proved from these.

| Module | What it gives a contract |
|---|---|
| `env` | The caller, this contract's address, the call's value, balances, the block's time, number and chain ID |
| `u256` | 256-bit arithmetic through the EVM's own instructions, each saying when it would overflow |
| `storage` | `Slot`, `Map` and `PairMap`, laid out as Solidity lays out storage, and `StorageValue`; reading a stored word too wide for its type reverts |
| `transient` | `Lock`, held for every outgoing call, so a callback into an entry is refused; `TransientSlot`, a value kept until the transaction ends |
| `event` | `emit`, and BEP-20's `Transfer` and `Approval` |
| `call` | `call` and `static_call`, which give the callee's return or revert data; `create2`, which deploys a contract, and the address it will have; `constructor_arguments`, a constructor's input or else its deployer's answer |
| `entry` | `answer` and `answer_init`, which end a call with the return or revert data of `main` or `init` |
| `bep20` | A fixed-supply token core: no mint after `init`, no owner, no pause, no blacklist |
| `token_calls` | `transfer`, `transfer_from` and `balance_of` on a BEP-20 at another address, accepting tokens that return nothing |
| `pancake` | PancakeSwap V2's factory and pair calls, and a pair's address by CREATE2 |
| `wbnb` | WBNB's `deposit` and `withdraw`, and its address on mainnet and Chapel |

`abi` is re-exported, with `Address`, `U256` and `Word`, and so is `keccak`. Keccak is a parameter of the model, so a promise that tells
hashed storage keys apart holds only when no two of them collide.

`Heap` is every contract's global allocator. Each block is fresh memory at the backend's heap end, grown by just the
block and its alignment, so a call pays only for the memory it uses. It never frees, since a call's memory ends with
the call. Past the heap's limit it gives null, and so `AllocError`, rather than wrapping or reverting.
