# Terms

Each word here means one thing everywhere in the repository; put a word on this page before you first use it. Everyday
names of formats, standards and bodies (JSON, RLP, SHA-256, POSIX) are left out. Where BSC's behaviour depends on the
fork, the model gives the fork and its source; this page fixes only what the words mean. Sources are at the end.

- **ABI.** The encoding of values that cross a call: a contract's calldata, return data and logs, as `library/abi`
  implements it, and a runtime routine's arguments and results, as its interface sets out.
- **Adapter.** Code that fits something from outside behind a port, for example an EVM behind `Runner`.
- **Address.** The location of an account on BSC, contracts included. It has its own type and is checked on entry.
- **AnTT.** Rattle's logic and proof checker, kept in Rattle's repository. Rattle's semantics and all proofs, ours
  included, are written in it.
- **Backend.** The compiler stage from MIR down to EVM bytecode. We have two, a reference one and a fast one.
- **BEP.** A numbered proposal for a change to BNB Smart Chain.
- **BNB.** The chain's native token, which pays for gas; its smallest unit is the wei.
- **Bootstrap backend.** Rattle's own small backend, written and proved in AnTT, that compiles Rattle's compiler for the
  first time (`rattle/bootstrap/`).
- **BSC.** BNB Smart Chain: an EVM chain, and the platform we target.
- **BSC Geth.** The Go node of BSC (`bnb-chain/bsc`); its EVM is one of our two judges.
- **Bytecode.** EVM instructions as bytes, as held by init code or runtime code.
- **Call table.** The platform's list of system calls, giving for each the memory it touches and the answers it may
  give.
- **Call to another contract.** A contract having the EVM run a second one with `CALL` or `STATICCALL`. The call may
  fail and return, and the callee may re-enter the caller before it does.
- **Calldata.** The input bytes a transaction or a call hands to a contract.
- **Chapel.** BSC's public test network.
- **Claim.** Anything we publicly assert about the compiler, a proof or a contract. It always comes with its evidence
  level.
- **Conformance case.** A single recorded EVM test written as data for AnTT, with statements about our model on it. Its
  format is an interface of its own.
- **Contract.** A program deployed on BSC: runtime code at an address, with its own storage. What a function guarantees
  is its promise, never its contract.
- **Contract package.** The folder `programs/<name>/` of one contract, holding its source, specifications, proofs, tests
  and the record of its size and gas. Its layout is an interface.
- **`CREATE2`.** The instruction that deploys a contract at an address computed from the deployer, a salt and the init
  code; the only way one of our contracts may create another.
- **Decision.** A record in `docs/decisions/`, named by a three-digit number, of a choice and its reasons.
- **Differential test.** Feeding identical inputs to two separately built implementations and checking that their
  results agree.
- **EIP.** A numbered Ethereum Improvement Proposal; BSC takes up many of them.
- **`ensures`.** The part of a promise that holds when a function returns.
- **Event.** One step in a run's trace. Rattle logs each system call as a request event followed by a reply event; the
  interface for events and the call table fixes which events a contract has.
- **Evidence level.** How strongly a claim is supported: E0 not run, E1 tested, E2 proved on the model, E3 proved to the
  bytecode. `CONTRIBUTING.md` defines each.
- **EVM.** The Ethereum Virtual Machine, which executes bytecode. BSC runs its own, with its own forks and precompiles.
- **Exception.** A recorded departure from a rule of `CONTRIBUTING.md`, giving the reason, who approved it and when it
  ends; numbered `EX-NNN`.
- **Fast backend.** The backend that optimizes. It is written in Rattle, and every build compares its output with the
  reference backend's.
- **Fault.** A defect that was found and recorded with its cause and the guard added; numbered `F-NNN`.
- **Fork.** A named change to BSC's rules, taking effect at a given block or time, that may add or alter instructions
  and precompiles.
- **Frame.** The memory a single function call uses for its locals; ours is in EVM memory.
- **Gas.** The EVM's unit of work, paid for in BNB. A run that runs out of it reverts. We measure gas and never prove
  anything about it.
- **Golden file.** A saved copy of an expected output, bytecode or a trace for instance, that a test must match exactly.
- **Guarantee.** A promise of a contract that has been proved, together with the assumptions it relies on.
- **Init code.** Bytecode that runs once, at deployment, and returns the runtime code.
- **Interface.** A written agreement, with examples, between two parts that are built at the same time.
- **Judge.** An EVM in `verify/`, BSC Geth's or reth-bsc's, that runs built contracts behind `Runner`.
- **`JUMPDEST`.** The instruction marking a place where a jump may land. A byte inside push data is never one.
- **Keccak.** The Keccak-256 hash as the EVM computes it.
- **Kit.** `kit/`, the off-chain Rattle that users run, including the `rbsc` command line and the launchpad's server.
- **Launchpad.** Our first product: contracts that launch a token, sell it along a bonding curve and then move it into a
  pool, plus a server and web files.
- **Lead.** The maintainer who writes up the work, freezes interfaces and lands branches.
- **Linked program.** Rattle's `Program`: a build's crates linked with a `main`, the thing `IsVerified` judges.
- **Loader.** What hands a linked program its input as statics (Rattle's `Loader`). Ours supplies a contract's calldata
  and call context.
- **Log.** The topics and data a contract emits with `LOG0` to `LOG4`, kept in the transaction's receipt.
- **MIR.** Rattle's intermediate form: source is lowered to it, proofs speak about it, and backends compile it.
- **Model.** Our account of BSC in AnTT, under `spec/`. Being trusted, it is tested against BSC's own EVMs.
- **Mutant.** A deliberately broken copy of a contract whose proof must fail, for a reason particular to that copy; it
  shows the guarantee really rests on the code.
- **Opcode table.** The EVM's instructions as data (byte, operands, gas, meaning) read by the encoder, the printer and
  the model. Its format is an interface.
- **Owner.** The person who decides what gets published, what gets spent, and when a milestone opens or passes.
- **Platform.** Everything Rattle needs about a program's surroundings: its target, its limits, its call table and its
  loader. Rattle comes with Linux; we add BSC.
- **Port.** An interface that belongs to the core of a design, where adapters plug in outside things.
- **Precompile.** A contract at a fixed address whose behaviour is built into the node, such as a hash. Some BSC forks
  add their own.
- **Promise.** What a function or contract undertakes to do, stated through `requires`, `ensures` and invariants and
  then proved. Rattle's own documents call this a contract.
- **`rbsc`.** The command line in `kit/`.
- **Reference backend.** The backend that carries the proof: written in AnTT, starting from Rattle's bootstrap backend.
- **Reference run.** Running a contract's MIR in Rattle's interpreter; the bytecode's run has to produce the same
  events.
- **`requires`.** The part of a promise that has to hold when a function is called.
- **reth-bsc.** The BSC node built on reth (`bnb-chain/reth-bsc`); its EVM is the other judge.
- **Revert.** Ending a run so that none of its effects remain, logs and calls included, while passing data back to the
  caller.
- **Risk.** A way our work could hurt a user, with its cause and the control against it; numbered `RK-NN`.
- **Rule.** A single requirement that a test, proof, analysis or review can settle; numbered `RX-NN`. The ones a machine
  enforces are listed in `docs/rules.md`.
- **`Runner`.** The port through which `verify/` runs a built contract.
- **Runtime code.** The bytecode stored at a contract's address, which runs on every call to it.
- **Runtime routine.** A routine that compiled code calls for work a single instruction cannot do. How it is called is
  an interface.
- **Selector.** The part of calldata naming the function being called, derived from its signature with Keccak;
  `library/abi` gives its exact form and source.
- **Static.** A piece of memory in Rattle's MIR, with an id, a type, a starting value and a flag saying whether it may
  be written.
- **Storage.** A contract's own map from 256-bit keys to 256-bit values, kept from one transaction to the next.
- **System call.** A named request that a program makes of its platform; Rattle records it as a request event and a
  reply event.
- **Target.** What Rattle's semantics assumes about the machine: byte order, pointer width, alignment, page size,
  atomics, and which of system calls, memory mapping, threads and thread-local storage it offers.
- **Trace.** The ordered list of events a run produces; `docs/trace-format.md` sets out its format.
- **Trusted base.** Everything believed without proof, each part listed with its reason.
- **Wei.** The smallest unit of BNB. Any amount of BNB on chain is a whole number of wei.
- **Witness.** A concrete run that satisfies every assumption of a guarantee, showing those assumptions can be met.
- **Words.** The small language of machine words between MIR and instructions, taken from Rattle's bootstrap backend.
  Its format is an interface.

## Sources

Words taken from Rattle (AnTT, bootstrap backend, call table, event, linked program, loader, MIR, platform, static,
system call, target, words) are read in `anthropics/rattle` at commit `3237c1496bb7566637d2bacf51c67d8c984d4e56`.
AnTT is described in `antt/README.md`. Under `rattle/logic/`, see `semantics/README.md`, the guarantee and `Loader` in
`guarantees/src/Verified.antt`, system calls in `semantics/denotation/src/Platform.antt`, and targets and MIR in
`semantics/language/src/` (`Target.antt`, `Syntax.antt`). The words language is in
`rattle/bootstrap/backend/src/Words.antt`.

Words about the EVM (call, calldata, `CREATE2`, gas, init code, `JUMPDEST`, Keccak, log, precompile, revert, runtime
code, storage) are read in `ethereum/execution-specs` at commit `10b6ce9c664e44099bca63387faf88504fa68e1f`, in
`src/ethereum/forks/cancun/vm/`: `interpreter.py`, `precompiled_contracts/`, and under `instructions/` the files
`control_flow.py`, `system.py`, `storage.py`, `log.py` and `keccak.py`. That source fixes what the words mean, not
which fork BSC runs.
