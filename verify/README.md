# verify: the judges

`verify/` runs EVM bytecode in BNB Smart Chain's two EVMs and prints what happened in the
[trace format](../docs/trace-format.md). When a contract's trace from both judges is the same, byte for byte, that
behaviour is BSC's; when it differs from a model of ours, the model is wrong. Why these two judges, and what each
costs, is [decision 004](../docs/decisions/004-two-bsc-evms-as-judges.md).

Nothing here has been built or run yet. The first build, `Cargo.lock` and the first runs are still to come.

## Layout

| Crate | Folder | What it holds |
|---|---|---|
| `runner` | `runner/` | The port: the trace's types, the writer, the case file reader, the `Runner` trait, and the rules that turn what a judge saw into a trace; the reader of a program's cases, and the player that deploys it and checks each call in both judges |
| `reth-judge` | `reth/` | reth-bsc's `BscEvm`, run as one transaction under an inspector that records frames, logs and the frame's gas |
| `geth-judge` | `geth/` | BSC Geth's `evm run`, run as a separate program; its step lines, frame exits and state dump are read back |
| `judge` | `cli/` | The command |

The two judges' crates share no code: each reads its own evidence, so a mistake in one shows up as a disagreement.
Both use `runner`, which decides nothing about either EVM.

## Pins

| What | Version | Commit |
|---|---|---|
| reth-bsc, a git dependency | v1.0.1 | `287abd0dab34405869de8159277fe3038e5013d5` |
| reth-core, patched in as reth-bsc's own manifest does | `develop` as reth-bsc's lock resolves it | `0f56d4ee395c4e86dd0d18f3d72324ec9d4ed3fb` |
| revm | 43.0.3, with `optional_block_gas_limit` | from crates.io |
| alloy-evm | 0.39.0 | from crates.io |
| serde_json | 1.0.157, as reth-bsc's lock has it | from crates.io |
| BSC Geth's `evm`, built outside this repository | v1.8.3 | `51bc0a1158d93e30c02113d188dab676c4dd1c7f` |

## Running

Build BSC Geth's `evm` at its commit with Go 1.25 or later, outside the repository, and name it:

```
git clone https://github.com/bnb-chain/bsc && cd bsc && git checkout 51bc0a1158d93e30c02113d188dab676c4dd1c7f
go build -o "$HOME/.local/bin/bsc-evm" ./cmd/evm
export RATELIX_BSC_EVM="$HOME/.local/bin/bsc-evm"
```

Then, from `verify/`:

```
cargo build --locked --release -p judge
target/release/judge run cases/counter-twice.json
target/release/judge compare cases
```

`judge run <case.json>` prints each judge's name, version and commit, then its trace, then the first line where the
two traces differ, or `none`. `judge compare <folder>` runs every `*.json` case in the folder and prints `same`,
`differ` or `failed` for each. Both exit with 0 when the judges agree, 1 when they disagree and 2 when a case could
not run.

A contract's own cases run against its built bytecode:

```
target/release/judge program ../programs/curve --bytecode ../bazel-bin/programs
target/release/judge program ../programs/curve --bytecode ../bazel-bin/programs --state mainnet.json
```

`judge program` reads `tests/cases.json` in the contract's folder, in the format of the trace format's section
[Program cases](../docs/trace-format.md#program-cases), and each `<name>.init.hex` it deploys from the `--bytecode`
folder or its `<name>/` subfolder. Each case prints one line: `pass`; `fail`, the step and what differed, then the
expected value and each judge's, or the two judges' first differing trace lines; `skip`, when the case needs BSC
mainnet's code at an account that `--state` did not give; or `failed`, when it could not run. `--state` names a list
of accounts written as a case's `state`, fetched from a BSC node and never committed. It exits with 0 when every
case that ran passed, 1 on any mismatch and 2 when a case could not run.

## How each judge is driven

reth-bsc: the run is one transaction with gas price 0, whose gas limit is the run's gas plus revm's intrinsic gas, so
the run's own frame starts with exactly the run's gas. The block's gas limit is the run's gas, as for Geth, so revm's
check that a transaction fits its block and the per-transaction cap are switched off. The inspector's `call`,
`create`, `log`, `call_end` and `create_end` hooks give the frames and logs; revm's final state, laid over the
pre-state, gives the accounts.

BSC Geth: a genesis with Parlia, every fork from 0, and for Hooke a `hookeTime` of 1, holding the pre-state; then
`evm run --trace --trace.format=json --trace.nomemory=false --dump`. A call or create is rebuilt from the step of its
opcode, its stack and memory, and dropped when the next line is a fault of the same step; a log likewise; each frame
closes with the line Geth prints as it exits; a created contract's address is read from its parent's next step. The
state comes from `--dump`.

## Open

- `Cargo.lock`, the first build and the first runs, all heavy; the first reth-bsc build may need a longer heavy-job
  limit.
- A log inside a creation that later fails is named by the zero address in Geth's rebuilt trace, since the address
  never reaches the stack; revm names the address it would have had.
- `0x70` stays untested: `evm run` puts no milliseconds in its block.
- The judges are not yet run on an ERC-20, on `0x71` and `0x72`, or 100 times for identical bytes.
- `judge program` has not run: no contract is built yet. A constructor run as the code of its address sees its own
  code size where a creation sees 0, and pays no code deposit; a constructor that reads either would see a difference.
