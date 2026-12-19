# Commands

This page is to list every command the project depends on, both ours and those of the pinned Rattle, with what each
does, where to run it, what it costs, and where it is documented (for Rattle's, the document at the pinned commit that
gives it). A branch that adds or alters a command updates this page in that branch, and every
build, test run, check and proof runs under a time limit.

Every `bazel` command runs at the repository's root, whose `MODULE.bazel` takes Rattle from a checkout at the pinned
commit linked at `toolchain/rattle`.

| Command | What it does | Run from | Time and resources | Documented in |
|---|---|---|---|---|
| `rbsc help` | Prints the usage of every command | Anywhere | Instant; no network | `kit/cli/README.md` |
| `rbsc selector <signature>` | Prints the 4-byte selector of the canonical signature | Anywhere | Instant; no network | `kit/cli/README.md` |
| `rbsc keccak <0x-hex \| text>` | Prints the Keccak-256 digest of the bytes, or of the text | Anywhere | Instant; no network | `kit/cli/README.md` |
| `rbsc abi encode <signature> <value>...` | Prints a call's input, or a bare tuple for `(types)`, in hex | Anywhere | Instant; no network | `kit/cli/README.md` |
| `rbsc abi decode <signature> <0x-data>` | Prints each value of call input or return data, one per line | Anywhere | Instant; no network | `kit/cli/README.md` |
| `rbsc predict <factory> <creator> <salt> --token-code <file> --curve-code <file>` | Prints the CREATE2 addresses a launch's token and curve will get | Anywhere | Instant; reads two code files | `kit/cli/README.md` |
| `rbsc tx deploy <code-file> --chain <56\|97> --nonce <n> --gas-price <wei> --gas <g> [--value <wei>]` | Prints an unsigned EIP-155 legacy deployment as RLP in hex, for an outside signer | Anywhere | Instant; reads one code file | `kit/cli/README.md` |
| `rbsc tx call <to> <0x-data> --chain <56\|97> --nonce <n> --gas-price <wei> --gas <g> [--value <wei>]` | Prints an unsigned EIP-155 legacy call as RLP in hex, for an outside signer | Anywhere | Instant; no network | `kit/cli/README.md` |
| `rbsc send <0x-signed-transaction> --rpc <url>` | Checks the signed transaction is RLP, broadcasts it and prints its hash | Anywhere | One JSON-RPC request; spends the sender's BNB | `kit/cli/README.md` |
| `rbsc call <to> <0x-data> --rpc <url>` | Prints what a call returns in the latest block, with no transaction | Anywhere | One JSON-RPC request | `kit/cli/README.md` |
| `rbsc logs <address> --from <block> --rpc <url>` | Prints each log the address emitted since that block, one JSON object per line | Anywhere | Two JSON-RPC requests; a wide range can be slow on a public node | `kit/cli/README.md` |
| `rbsc card <program>` | Prints each promise in `programs/<program>/promises.json`: status, name and sentence | The repository's root | Instant; no network | `kit/cli/README.md` |
| `bazel build //kit/server`, then `bazel-bin/kit/server/server kit/server/config.json` | Builds the launchpad's server, then runs it: it indexes the launch factory and its curves from a node over HTTP JSON-RPC and serves the API, `web/` and `brand/` | The repository's root, on x86-64 Linux, with a config made from `kit/server/config.example.json` | The build is one heavy job; the server runs until stopped, with one thread indexing and one serving, and its memory grows with launches (100 trades kept for each) | `kit/server/README.md` |
| `bazel build //compiler/driver/ratelixc` | Builds the driver, `ratelixc`, without proofs | The repository's root, in the `linux/amd64` container | Minutes; one Bazel build | Rattle's `rattle/README.md`, Getting started |
| `ratelixc WORDS FOLDER NAME` | Links a words file into `NAME.runtime.hex`, `NAME.init.hex` (lowercase hex, no prefix) and `NAME.sizes.json` in FOLDER; refuses recursion, an unknown key or system call, and code past BSC's limits | Anywhere the binary runs | Seconds | [words-format.md](words-format.md) |
| `compiler/export/export.sh RATTLE OUTPUT CRATE...` | Runs Rattle's stage0 front end and words step on a contract, writing its words file to OUTPUT; RATTLE is Rattle's bootstrapped `rattle/` folder, each CRATE a line of stage0's list, among them Rattle's `alloc` and `bump`, the contract last; `WORK` keeps the steps for a rerun | The repository's root, in the `linux/amd64` container | Hours; `JOBS` AnTT processes of up to 4 GiB each | [words-format.md](words-format.md); Rattle's `rattle/reference/stage0/README.md` |
| `bazel build --action_env=RATTLE_ROOT=RATTLE //programs/NAME:bytecode` | Both steps above for one contract (`counter`, `token`, `curve`, `launchpad`); the targets are manual | The repository's root, in the `linux/amd64` container | Hours, as the export | `compiler/rules.bzl` |
| `bazel test //compiler/driver:driver_test` | Runs the driver's tests: the smallest contract links; recursion, a foreign format, a missing entry, an entry without its input and trailing numbers are refused | The repository's root, in the `linux/amd64` container | Minutes; one Bazel test | Rattle's `rattle/README.md`, Testing |
| `timeout 600 cargo run --manifest-path tools/Cargo.toml --release -p check-all -- .` | Runs every check and reports each as passed, failed or skipped; fails unless all ran and passed. Set `RATELIX_PRIVATE_WORDS` to the private list, or the private check is skipped | The repository's root | Not yet measured | [CONTRIBUTING.md](../CONTRIBUTING.md), [rules.md](rules.md) |
| `timeout 600 cargo test --manifest-path tools/Cargo.toml` | Runs the checks' unit tests | The repository's root | Not yet measured | `tools/check-all/src/` |
| `timeout 600 cargo clippy --manifest-path tools/Cargo.toml --all-targets` | Lints the checks at the levels `tools/Cargo.toml` and `tools/clippy.toml` commit | The repository's root | Not yet measured | `tools/Cargo.toml` |
| `timeout 1800 toolchain/fetch-rattle DESTINATION` | Fetches Rattle at the pin into a folder outside the repository and checks its tree hash | Anywhere | Not yet measured; network | [toolchain/README.md](../toolchain/README.md) |
| `timeout 3600 toolchain/build-antt RATTLE OUTPUT` | Builds AnTT in the `linux/amd64` container | Anywhere | About 15 minutes and 9 GiB on x86-64, plus the image's first build | [toolchain/README.md](../toolchain/README.md); `antt/README.md` at the pin |
| `timeout 8h toolchain/build-rattle RATTLE OUTPUT` | Bootstraps the Rattle compiler in the `linux/amd64` container | Anywhere | Four to six hours on 12 cores, 32 GiB | [toolchain/README.md](../toolchain/README.md); `rattle/README.md`, Building from source, at the pin |
| `timeout 3600 toolchain/run-antt RATTLE ANTT_BIN PROJECT OUTPUT` | Checks one AnTT project of this repository in the `linux/amd64` container | Anywhere | Depends on the project; minutes with a warm cache | [toolchain/README.md](../toolchain/README.md); `antt/docs/layout.md` at the pin |
| `timeout 3600 toolchain/build-contract BUILT_RATTLE PROGRAM OUTPUT` | Builds one contract package with Bazel in the container; needs `compiler/rules.bzl` | Anywhere | Not yet measured | [toolchain/README.md](../toolchain/README.md); `rattle/README.md`, Getting started, at the pin |
| `go build -o <file> ./cmd/evm` in BSC Geth at `51bc0a1158d93e30c02113d188dab676c4dd1c7f` | Builds BSC Geth's `evm`, the second judge, outside this repository | A clone of `bnb-chain/bsc` | Heavy: a Go build with cgo; Go 1.25 or later | `verify/README.md` |
| `cargo build --locked --release -p judge` | Builds the `judge` command, with reth-bsc's EVM inside | `verify/` | Heavy: the first build compiles reth-bsc's whole lock, C and C++ included | `verify/README.md` |
| `cargo test --locked` | Runs `verify/`'s unit tests: the trace writer, the case reader, and the readers of Geth's output | `verify/` | Heavy: compiles reth-bsc | `verify/README.md` |
| `judge run <case.json>` | Runs a case in both judges and prints both traces and the first line where they differ; exits 0 if they agree, 1 if not, 2 if it could not run | Anywhere, with `RATELIX_BSC_EVM` naming BSC Geth's `evm` | Seconds a run | `verify/README.md` |
| `judge compare <folder>` | Runs every `*.json` case in the folder in both judges and prints `same`, `differ` or `failed` for each; exits non-zero on any disagreement or failure | Anywhere, with `RATELIX_BSC_EVM` set | Seconds a case | `verify/README.md` |
| `./bootstrap.sh` (Rattle's) | Builds AnTT, then the compiler in five stages; the last two must match byte for byte | `rattle/` of a Rattle checkout, in the `linux/amd64` container | Four to six hours on 12 cores, 32 GiB | `rattle/README.md`, Building from source, at the pin |
| `cargo build --release -p antt -p antt-core` (Rattle's) | Builds AnTT and its slow core checker | `antt/` of a Rattle checkout, in the `linux/amd64` container | About 15 minutes, 9 GiB | `antt/README.md`, Getting started, at the pin |
| `antt check DIR` (Rattle's) | Checks every module of the AnTT project in DIR and all it mounts | Anywhere, with the project's mounts present | Depends on the project | `antt/docs/layout.md` at the pin |
