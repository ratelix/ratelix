# 001: BNB Smart Chain is supplied to Rattle as a platform, the way Linux is

## Context

A Rattle proof is always relative to a description of the machine the program will run on. The guarantee is the
predicate `IsVerified`, defined in `Verified.antt` under `rattle/logic/guarantees/src/`. Next to the crates, the main
function and the claim, it takes four arguments that describe that machine:

- `target`, from `Target.antt` (folder `rattle/logic/semantics/language/src/`): pointer width (`PointerSize`, either
  `bits32` or `bits64`), byte order (`Endianness`, either `little_endian` or `big_endian`), alignment, atomics, page
  size, and whether system calls, mapping, threads and thread-local storage are available;
- `limits`, from `Limits.antt` in that same folder;
- `system_calls`: one `SystemCall` row per call, giving the memory it may read and write and the answers it may give
  (`Platform.antt`, folder `rattle/logic/semantics/denotation/src/`);
- `loader`, which hands the program its input as statics. The claim has to hold for any input the loader can produce
  (`IsCorrectForAllInputs`, also in `Verified.antt`).

Rattle fills in all four for Linux in `rattle/logic/linux/`, and `Bare.antt` (under
`rattle/logic/statements/src/Linking/`) describes a platform that has no system calls. A BSC contract needs the same
four arguments.

Two risks from CONTRIBUTING.md are at stake: RK-02, a guarantee our model confirms but the real chain breaks, and
RK-06, a reader who believes a guarantee promises more than it does.

Sources: `anthropics/rattle` at `3237c1496bb7566637d2bacf51c67d8c984d4e56`, every file named on this page.

## Decision

Three options were weighed.

1. **BSC gets its own target, limits, system calls and loader.** `spec/` supplies the four arguments, and all of
   Rattle above them stays as it is: the semantics, the program logic, the MIR optimizer together with its proof,
   and the lowering from MIR to words. What it costs: the model itself, plus a backend from words to EVM bytecode.
   Its risks are listed under Consequences.
2. **BSC's operations become foreign functions on a bare platform.** Storage, logs and calls would each be a foreign
   function with a promise we assume. Each assumed promise is an axiom, and one wrong axiom voids every guarantee
   (see the section on foreign code in Rattle's `rattle/docs/THREAT_MODEL.md`). Nothing could be said about the order
   of the calls a contract makes.
3. **A semantics of EVM bytecode of our own.** Contracts would be proved on bytecode directly. Rattle's program
   logic, its promises and its optimizer would all need rebuilding, and Rattle would be reduced to a syntax.

**Chosen: option 1.** `spec/` defines BSC's four arguments as follows.

- Target: 32-bit pointers, big-endian byte order, and system calls; no threads and no mapping.
- Loader: the contract receives its calldata, and the context it was called in, as statics.
- System calls: storage, logs, calls to other contracts, `CREATE2`, Keccak, and BSC's precompiles for each fork.
  There is no row for `DELEGATECALL`, `CALLCODE`, `SELFDESTRUCT` or `CREATE`, so no contract can reach them.

When a contract succeeds, its entire effect is three things: the logs it emitted, the calls it made, and the storage
it leaves behind. When it reverts, it has no effect at all. Promises are made about that trace, which lets one clause
limit every route by which BNB can leave a contract. Code is lowered from Rattle to MIR, passes through Rattle's
optimizer and Rattle's lowering to words, and then through our backend to bytecode. Frames sit in memory, and
internal calls are jumps.

## Consequences

- The EVM facts this rests on must be checked against `bnb-chain/bsc`, `bnb-chain/reth-bsc` or
  `ethereum/execution-specs` at a pinned commit before any code relies on them. Among them: the byte order of memory
  reads and writes, the stack and call-depth limits, how gas is passed on to a call, the code-size limits, and that
  BSC has no EOF.
- Calling another contract may re-enter the caller, so our code can run while one of our own system calls has not
  finished. How the call table expresses that is still open.
- A failed call returns to its caller, which keeps going unless it looks at the result. The call's row has to allow
  that answer.
- Gas is not part of the proofs. Running out reverts, so safety still holds, but every "can always" carries the
  condition "given enough gas".
- MIR has no integer wider than 128 bits (`IntTy`, in `Syntax.antt` under `rattle/logic/semantics/language/src/`),
  and an EVM word is 256 bits, so ABI values at the boundary need a checked type of their own.

Reopen this if re-entry, or a failed call that returns, cannot be expressed without changing Rattle's semantics; if
supporting the loader means patching Rattle by more than the size of the whole platform; or if a BSC fork adds something the target has
no way to express.

## Status

Accepted by the owner.
