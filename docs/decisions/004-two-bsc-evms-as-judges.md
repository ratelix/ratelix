# 004: The judges are reth-bsc's `BscEvm` and BSC Geth's `evm run`, both behind one runner interface

## Context

`verify/` has to run EVM bytecode against a given state and calldata inside BSC's own EVMs, and print a trace in the
[trace format](../trace-format.md). The judges must be BSC's code rather than ours: when our model and BSC disagree,
the model is the one that is wrong. BSC has two clients, BSC Geth in Go and reth-bsc in Rust on revm 43. They verify
ML-DSA-65 at `0x71` with different libraries (cloudflare/circl and RustCrypto's `ml-dsa`), so when they agree, that
agreement counts as evidence. `verify/` is written in Rust and uses nothing of ours. No rule IDs apply yet.

Nothing below was built or run. Every path is read at the pin given here; sizes come from the sources, the lock file
and GitHub's repository API.

### Pins

| Source | Version | Commit |
|---|---|---|
| `github.com/bnb-chain/bsc` | v1.8.3, the latest release | `51bc0a1158d93e30c02113d188dab676c4dd1c7f` |
| `github.com/bnb-chain/reth-bsc` | v1.0.1, identical to `main`'s tip | `287abd0dab34405869de8159277fe3038e5013d5` |
| `github.com/bnb-chain/reth`, as reth-bsc's lock resolves tag v1.0.0 | v1.0.0 | `9956dbbd33009080bca3c994440afd5f7ac1faf6` |
| `revm-inspector` from crates.io, SHA-256 `825cf946c1bf3178f6a93aae4e8064a0ebd505bc764a7fe3d49411e7242e4091` | 43.0.3 | `6b2e655b91f21c3a21770bed78def5b379ed1d17` |

### What we found in BSC Geth

- Hooke adds `0x71` and `0x72`: `core/vm/contracts.go:464-467`, chosen at `:581-582`. `0x71` verifies through
  `cloudflare/circl`'s `mldsa65`: `core/vm/contracts_pq.go:23-35`, `go.mod:17`.
- Chapel turns Hooke on at timestamp 1797834600 (`params/config.go:312`); mainnet's config goes as far as Jenner and
  has no Hooke (`:255-256`). Neither client schedules Hooke on mainnet.
- `IsJenner` needs a Parlia config (`params/config.go:1387-1389`, `:1487-1489`). `IsHooke` needs Jenner and a Hooke
  time strictly after it (`:1501-1503`), and `CheckConfigForkOrder` rejects any other order (`:1594-1595`). For a
  Parlia config without the merge, `Rules` enables Shanghai and every later fork (`:2225-2245`).
- `evm t8n` looks up `--state.fork` through `tests.GetChainConfig` (`cmd/evm/internal/t8ntool/transition.go:144`,
  `tests/state_test_util.go:165-173`) in the `tests.Forks` table (`tests/init.go:30`), which contains no Parlia
  config. Since BSC only enables Jenner and Hooke under Parlia, `t8n` can never reach them.
- `evm run --prestate` reads a genesis and runs under its config (`cmd/evm/runner.go:215-235`). If the genesis sets a
  gas limit, that becomes the run's gas (`:217-221`), and the run's gas is also the block gas limit
  (`core/vm/runtime/env.go:39`). `--dump` prints the final state (`cmd/evm/runner.go:341-353`). So a genesis with
  `parlia`, Jenner at 0 and Hooke at 1 gets to Hooke.
- `runtime.Call` and `runtime.Create` execute a single frame, without intrinsic gas, fee or refund cap, and `Call`
  leaves the sender's nonce as it was (`core/vm/runtime/runtime.go:161-215`).
- `--trace --trace.format=json` installs `logger.NewJSONLogger` (`cmd/evm/main.go:286-315`). It hooks steps, faults
  and frame exits, but not frame entries (`eth/tracers/logger/logger_json.go:66-79`). Each frame exit prints
  `output`, `gasUsed` and `error` (`:155-166`). Each step prints `pc`, `op`, `gas`, `gasCost`, `memory`, `memSize`,
  `stack`, `returnData`, `depth`, `refund` and `error` (`eth/tracers/logger/gen_structlog.go:20-33`). Logs are not
  printed at all.
- The runtime puts no millisecond time into the block context (`core/vm/runtime/env.go:31-43`), and that is what
  `0x70` reads (`core/vm/evm.go:103-107`).

### What we found in reth-bsc

- It is a single package, `reth_bsc`, holding a library and a binary (`Cargo.toml:61-74`). Its dependencies take in
  the whole node: `reth` (a fork at tag v1.0.0), the database, networking, RPC and engine crates, none of them optional
  (`Cargo.toml:75-122`). Its build script compiles a protobuf file with a vendored `protoc` (`build.rs:4-13`). The only
  default feature is `jemalloc` (`Cargo.toml`, `[features]`).
- `reth_bsc::evm` and `reth_bsc::hardforks` are public (`src/lib.rs:3,5`). `BscEvm::new(env, db, inspector, inspect,
  trace)` constructs the EVM from an `EvmEnv<BscHardfork, BscBlockEnv>` (`src/evm/api/mod.rs:52-100`) and implements
  revm's `ExecuteEvm` and `InspectEvm` (`src/evm/api/exec.rs:20`, `:81`).
- Precompiles depend on the fork: `BscPrecompiles::new` (`src/evm/precompiles/mod.rs:685-688`), with Hooke's set at
  `:475-478` and `:558-561`. `0x71` costs 9,000 gas and `0x72` 30,000 (`src/evm/precompiles/pq.rs:9-23`); they
  verify with `ml-dsa` =0.1.3 and `slh-dsa` =0.2.0 (`Cargo.toml:214-215`). Jenner's `0x70` is added per block from
  `BscBlockEnv::milli_remainder` (`src/evm/api/mod.rs:60-70`).
- `BscHardfork::Hooke` (`src/hardforks/bsc.rs:77-78`) maps onto revm's `OSAKA` rules (`:313-314`), and its Chapel
  time equals BSC Geth's (`:198`).
- Fees are paid to the system address rather than the coinbase (`src/evm/handler.rs:229-255`); with a gas price of
  0 there are no fees.

In revm, at its pin, `Inspector` offers the hooks `log` (`src/inspector.rs:55`), `call` (`:96`), `call_end`
(`:108`), `create` (`:120`) and `create_end` (`:130`).

## Decision

Options weighed:

| Option | What it gives | What it costs, and the risk |
|---|---|---|
| reth-bsc as a git dependency, `BscEvm` driven by our inspector | The precompiles, fork table and handler BSC's Rust client really runs; pinned at v1.0.1, which is `main`'s tip | An adapter of roughly 300 lines, and a build of 1,213 locked packages, 117 of them from git, with C and C++ compiled from source (RocksDB, MDBX, aws-lc). reth-bsc promises no stable API, and how long the first build takes is unmeasured |
| revm 43 alone, with BSC's precompile tables rebuilt by us | A smaller build; it is our fallback without reth-bsc | Each fork's precompile set would be our own code, judging our own code |
| A reth-bsc or BSC Geth node, queried with `debug_traceCall` | Native call trees, logs and state diffs over a whole transaction | A long-running node, a Parlia genesis it accepts with nothing to sync, a port, and the same build. It rules nothing out, but adds a process whose failures are not runs |
| BSC Geth's `evm run` at v1.8.3 | The tool as shipped | An adapter of roughly 400 lines that reconstructs `enter`, `emit`, `leave` and created addresses from step lines, their stacks and memory, and the frame-exit lines; it sees only the frame, which the trace format allows for. That reconstruction is our code inside a judge |
| BSC Geth's `evm t8n` | Whole transactions and native tracers | No Jenner and no Hooke, so it cannot run `0x71`. Rejected |
| A Go program of ours on top of BSC Geth's packages | Whole transactions and native tracers at any fork, in roughly 150 lines | Breaks the rule that `verify/` is Rust only |

**Chosen:** reth-bsc's `BscEvm` and BSC Geth's `evm run`, each with its own adapter onto one runner interface. The
two adapters share no code and read different evidence, so a mistake in reconstructing Geth's trace shows up as a
disagreement rather than a pass.

- reth-bsc comes from git at `287abd0dab34405869de8159277fe3038e5013d5` with `default-features = false`, and revm 43
  and alloy at whatever versions its lock resolves; `verify/Cargo.lock` is committed. The fork is chosen through the
  spec in `CfgEnv`.
- BSC Geth's `evm` is built from v1.8.3, commit `51bc0a1158d93e30c02113d188dab676c4dd1c7f`, outside the repository,
  as a heavy job. It is run as a separate program, never linked in or shipped, and its version is stored next to
  every trace it produced.

How each judge is set to a chosen fork:

- **reth-bsc:** put `BscHardfork::Jenner` or `BscHardfork::Hooke` in `CfgEnv<BscHardfork>`'s spec, along with the
  chain ID and a `BscBlockEnv` holding the run's number and time; load the pre-state into revm's in-memory database;
  run the message as a transaction under an inspector that records frames and logs.
- **BSC Geth:** write a genesis whose `config` has `chainId`, every block fork at 0, `parlia: {}`, every time fork
  through Jenner at 0 and, for Hooke, `hookeTime` 1; whose `alloc` is the pre-state; and whose `timestamp`, `number`
  and `gasLimit` are the run's. Then run `evm run --trace --trace.format=json --trace.nomemory=false
  --trace.noreturndata=true --dump --prestate <genesis> --sender <sender> --value <wei> --gas <gas> --receiver
  <target> --inputfile <calldata file>`, with `--create --codefile <init code file>` in place of the last two for a
  creation. The trace and dump flags belong to `run`, so they follow it. Steps and frame exits are written to standard
  error and the dump to standard output.

## Consequences

- The first reth-bsc build is by far the largest dependency here and may need a longer heavy-job limit; `evm` needs
  Go 1.25.
- Upgrading either judge may change stored traces. Such a commit says which judge moved and why.
- `evm run` leaves the block's millisecond time at zero, so the judges cannot agree on `0x70`, and it stays untested.

What we take on:

| Dependency | What it does for us | Maintainer | Licence | Size | Without it |
|---|---|---|---|---|---|
| reth-bsc, git | BSC's Rust EVM: fork table, precompiles, handler | BNB Chain (`bnb-chain` on GitHub) | MIT (`LICENSE`) | 105,872 lines of Rust in `src/`; a lock of 1,213 packages, 117 from git: reth 104, reth-core 5, greenfield-cometbft-rs 6, tendermint-rs-parlia 2 | revm alone, with BSC's precompile tables written by us |
| serde_json | Reads cases and Geth's step lines and dump, and writes genesis files | serde-rs (`Cargo.toml`'s repository) | MIT or Apache-2.0 (`Cargo.toml`'s `license`) | one crate, at 1.0.157 as reth-bsc's lock already resolves it, so the lock gains no package | a JSON reader and writer of our own in each judge |
| revm 43, through reth-bsc | The EVM interpreter and the inspector hooks | bluealloy (`Cargo.toml`'s repository) | MIT (`revm-inspector`'s `Cargo.toml:33`) | locked at 43.0.3 | none: reth-bsc is built on it |
| C and C++ built from source, through reth-bsc | RocksDB, MDBX, aws-lc, secp256k1, blst, c-kzg | their own projects | not yet read | `librocksdb-sys`, `reth-mdbx-sys`, `aws-lc-sys`, `secp256k1-sys`, `blst`, `c-kzg` in the lock | none while reth-bsc requires them |
| BSC Geth's `evm`, a separate program | BSC's Go EVM at any fork through a genesis | BNB Chain | GPL-3.0 for `cmd/`, LGPL-3.0 for the library (`README.md:297-305`) | 3,972 lines of Go in `cmd/evm`; `go.sum` of 1,781 lines; cgo for `blst` and `c-kzg` (`go.mod:30`, `:72`) | a single judge, or a Go program of our own |
| The Go toolchain | builds `evm` | the Go project | not yet read | version 1.25.0 or later (`go.mod:3`) | a released `evm` binary, which v1.8.3 does not ship: its assets are `geth` builds and network configs |

Licences marked "not yet read" are read from the lock's packages before the first build. Because `evm` is only run
as a separate program, and never linked, copied or shipped, none of its terms reach this repository's code.

What would reopen the choice:

- reth-bsc releasing its EVM as a package on its own: depend on that alone.
- BSC Geth adding its forks to `t8n`, or frame entries and logs to `evm run`'s tracer: less to reconstruct.
- The reth-bsc build failing on our build machine or within the heavy-job limits, as its first build will show.
- The reconstructed Geth trace disagreeing with a native call tracer on the same case.
- The owner allowing Go inside `verify/`.

## Status

Proposed.
