# Design

The folders of Ratelix and what each one is allowed to use, the interfaces that are written down before
the code on either side of them, and the habits the code follows. This page has the same force as
[CONTRIBUTING.md](../CONTRIBUTING.md) and is amended the same way: by an accepted decision in
[decisions/](decisions/README.md). Folders appear only once work on them begins, but every planned folder is already
listed here.

## The shape of the system

Ratelix teaches Rattle a new place to run. Linux reaches Rattle by supplying four things, and BNB Smart Chain supplies
the same four: a target, its limits, a loader, and the table of its system calls ([decision 001](decisions/001-bsc-as-a-rattle-platform.md)).
Neither half knows about the other. The compiler is a series of pure passes with no further knowledge of BSC, and the
BSC model has no knowledge of the compiler.

```
Rattle source -> MIR -> Rattle's MIR optimizer -> words -> EVM instructions -> init code + runtime code
                  ^
                  proofs are about MIR, checked by AnTT
```

Most of that chain is borrowed. Rattle proves its optimizer correct for any target (the theorem `optimizing_composes`;
see the README in `rattle/compiler/backend/passes/optimize/`, pinned commit), and lowering MIR to words is Rattle's code
as well. Ratelix writes what comes after the words. Frames are kept in EVM memory. An internal call pushes a return
label and jumps. No jump may land anywhere but a `JUMPDEST` byte that is outside push data.

That last part exists twice, behind a single interface. The reference backend is written in AnTT and carries the
proof; the fast backend is written in Rattle, and every build compares it with the reference.
[Decision 003](decisions/003-first-backend-below-rattle-words.md) fixes how the reference backend is built.

Everything off chain is Rattle too and lives in `kit/`. Its command line, `rbsc`, prepares unsigned transactions and
reads state and logs. Its server hands out `web/` and indexes the launchpad's logs. Signing is left to a wallet in the
browser.

## What each folder holds

**On chain, and the proof of it**

- `spec/` is the trusted base, in AnTT: what we accept without proof, and nothing beyond it.
  - `spec/bsc/`: the target, the loader, the events a trace records, the call table, forks and precompiles.
  - `spec/evm/`: the opcode table as data, decoding, and a single step of execution.
- `theory/` is proved, in AnTT: lemmas about `spec/`, witnesses, and rules that hold from one transaction to the next.
  - `theory/conformance/` runs the model on every conformance case and compares the result.
  - `theory/fits/` proves that each system call stays within its row of the call table.
- `compiler/` is Rattle, apart from the reference backend and its proof, which are AnTT.
  - `compiler/words/`: MIR to words, which is Rattle's own step.
  - `compiler/isa/`: encoding and printing, generated from the opcode table in `spec/evm/`.
  - `compiler/select/`: words to EVM instructions.
  - `compiler/runtime/`: the entry point, dispatch on the selector, frames, revert, and calls to other contracts.
  - `compiler/link/`: labels and jump targets, and the init code wrapped around the runtime code.
  - `compiler/fast/`: the optimizing backend, compared with the reference.
  - `compiler/proof/`: the theorem for the reference backend. Proved.
- `library/abi/` (Rattle): ABI encoding and selectors, shared by contracts and the kit.
- `library/bsc/` (Rattle): the crate a contract is written against. Only its `src/raw/` may contain `unsafe`.
- `programs/<name>/`: one contract each, with `src/`, `specs/`, `proofs/`, `tests/`, and a record of its size and gas.

**Off chain**

- `kit/` (Rattle): hex, text (addresses and decimal numbers), JSON, promises, keccak, RLP, RPC, the `rbsc` command line and the launchpad's server.
- `web/`: the launchpad's static files and its one script, which connects the wallet.

**Checking, building and the rest**

- `verify/` (Rust): the judges, BSC Geth's EVM and reth-bsc's, both reached through one `Runner` interface.
- `toolchain/`: the pinned Rattle, its patches, the container and the build
  ([decision 005](decisions/005-rattle-toolchain-and-patched-copy.md)).
- `tools/` (Rust): this repository's own checks ([decision 002](decisions/002-checks-arrive-with-their-subjects.md)).
- `docs/`: this page, [terms](terms.md), [commands](commands.md), [rules](rules.md), [decisions/](decisions/README.md),
  [studies/](studies/evm-backend-cost.md), the [trace format](trace-format.md), [BSC's EVM](bsc-evm.md) and
  `records/`. The contribution guide is [CONTRIBUTING.md](../CONTRIBUTING.md) at the root.
- `brand/`: the mark, the wordmark, lockups, social images and the brand guide.
- `.github/`: the workflow that runs the checks on GitHub for every push and pull request, and Dependabot's
  settings.
- `deploy/`: the values a deployment to one network takes, as data.

## Who may use what

To find the rule for a file, take the longest folder in the table that contains it. The file may use files in that
same folder and in the folders its row names, and nothing else. Root files like `README.md` fall outside the
table.

| Folder | May use, of ours | May use, from Rattle's repository |
|---|---|---|
| `spec/`, `spec/bsc/`, `spec/evm/` | the other two of these | `rattle/logic/`, `antt/lib/`, `antt/port/seplogic/` |
| `theory/` | `spec/`, `spec/bsc/`, `spec/evm/` | `rattle/logic/` |
| `compiler/` | `spec/`, `spec/bsc/`, `spec/evm/` | `rattle/logic/semantics/`, `rattle/compiler/mir/`, `rattle/bootstrap/backend/`, `rattle/bootstrap/imports`, `rattle/bootstrap/modules.sh`, `rattle/reference/stage0/`, `rattle/library/std/`, `antt/lib/` |
| `compiler/proof/` | `spec/`, `spec/bsc/`, `spec/evm/`, `theory/`, `compiler/` | `rattle/bootstrap/proof/`, `rattle/logic/`, `antt/lib/` |
| `library/abi/` | nothing | `rattle/library/core/`, `rattle/library/alloc/` |
| `library/bsc/` | `library/abi/`, `spec/`, `spec/bsc/` | `rattle/library/core/`, `rattle/library/alloc/` |
| `programs/` | `library/abi/`, `library/bsc/`, `spec/`, `spec/bsc/`, `theory/` | `rattle/library/core/`, `rattle/library/alloc/`, `rattle/logic/`, `antt/lib/` |
| `kit/` | `library/abi/` | `rattle/library/core/`, `rattle/library/std/` |
| `toolchain/` | nothing | `antt/lib/` |
| `web/`, `verify/`, `tools/`, `docs/`, `brand/`, `.github/` | nothing | nothing |
| `web/`, `verify/`, `tools/`, `docs/`, `brand/` | nothing | nothing |
| `deploy/` | nothing | nothing |

Rattle's paths are read at the pinned commit. Some consequences of the table:

- `compiler/words/` belongs to the `compiler/` row, which does not name `compiler/proof/`, so the compiler can never
  lean on its own proof.
- The three `spec/` folders name one another because together they are a single model.
- The model mounts AnTT's own library (`antt/lib/`) and its separation logic (`antt/port/seplogic/`), as Rattle's
  `rattle/logic/sep/` does.
- `library/bsc/` and `programs/` take `spec/` for its target `//spec:logic`, which joins Rattle's logic with the two
  halves of the model for their specs and proofs.
- `library/` and `programs/` may use Rattle's `core`, and `alloc` for `Vec`, but never `std`: a contract has no files,
  threads or processes. `compiler/` and `kit/` run as programs on a machine, so they use `std`.
- `compiler/export/` runs Rattle's stage0 and words step, so the compiler's row names `rattle/reference/stage0/` and
  the two files of `rattle/bootstrap/` that the step reads.
- `verify/`, `tools/` and `web/` use nothing of ours. A judge or a check must not share code with the thing it judges,
  and the web files talk to the server only through the launchpad API.

This is the layer table that the structure check enforces (RX-02 to RX-05). The same check refuses a browser script
outside `web/` and a shell script outside `toolchain/` and `compiler/export/` (RX-06).

## Interfaces written first

When two parts are built side by side, the contract between them is written before either: a page in `docs/`, with
examples. The lead freezes it. From then on it changes only through an accepted decision, and everyone who relies on
it hears of the change before it happens.

| Interface | Parties | Where it stands |
|---|---|---|
| Words | `compiler/words` and `compiler/select` | Rattle's `RattleMini.Words`; no page yet (decision 003) |
| Opcode table | `spec/evm`, `compiler/isa`, `compiler/link`, `compiler/select` | no page yet |
| Events and call table | `spec/bsc`, `library/bsc`, `programs`, `verify` | no page yet |
| Runtime routines | `compiler/select` and `compiler/runtime` | no page yet |
| Trace | built contracts, the judges, the reference run | [trace-format.md](trace-format.md), proposed (decision 004) |
| Contract package | each `programs/*` folder and the tools that read it | no page yet |
| Conformance case | `verify/` and `theory/conformance` | no page yet |
| Launchpad API | `kit/` and `web/` | no page yet |

## Habits of the code

| Habit | Where it shows |
|---|---|
| Plug in behind an interface | BSC behind Rattle's platform interface; the two EVMs behind `Runner` |
| Pure passes in a row | The compiler: every pass maps one typed form to the next |
| Effects only at the outside | Every tool, `rbsc` and the server keep files, sockets and clocks in their outer shell |
| A table read by many | The opcode table, the call table, and each fork's precompiles |
| Check input once, where it arrives | Calldata, ABI values, RLP and JSON-RPC replies become checked types on entry |
| Make bad states unwritable | `Wei` and token amounts never mix; an `Address` is checked once |
| Hand the whole state to a call | A call to another contract takes the contract's state mutably, so no stale read survives re-entry |
| Search freely, check small | Frame layout and jump placement are found by any means, then checked by proof |
| Build it twice and compare | Reference backend against fast backend; BSC Geth's EVM against reth-bsc's |
| Choose a strategy in one place | Which of the two backends runs is decided at a single switch |
