# Commands

This page is to list every command the project depends on, both ours and those of the pinned Rattle, with what each
does, where to run it, what it costs, and where it is documented (for Rattle's, the document at the pinned commit that
gives it). A branch that adds or alters a command updates this page in that branch, and every
build, test run, check and proof runs under a time limit.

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
| `bazel build //compiler/driver:ratelixc` | Builds the driver, `ratelixc`, without proofs | Repository root, in the `linux/amd64` container | Minutes; one Bazel build | Rattle's `rattle/README.md`, Getting started |
| `bazel build //compiler/driver/ratelixc` | Builds the driver, `ratelixc`, without proofs | Repository root, in the `linux/amd64` container | Minutes; one Bazel build | Rattle's `rattle/README.md`, Getting started |
| `ratelixc WORDS FOLDER NAME` | Links a words file into `NAME.runtime.hex`, `NAME.init.hex` (lowercase hex, no prefix) and `NAME.sizes.json` in FOLDER; refuses recursion, an unknown key or system call, and code past BSC's limits | Anywhere the binary runs | Seconds | [words-format.md](words-format.md) |
| `compiler/export/export.sh RATTLE OUTPUT CRATE...` | Runs Rattle's stage0 front end and words step on a contract, writing its words file to OUTPUT; RATTLE is Rattle's bootstrapped `rattle/` folder, each CRATE a line of stage0's list, the contract last; `WORK` keeps the steps for a rerun | Repository root, in the container | Hours; `JOBS` AnTT processes of up to 4 GiB each | [words-format.md](words-format.md); Rattle's `rattle/reference/stage0/README.md` |
| `bazel build --action_env=RATTLE_ROOT=RATTLE //programs/NAME:bytecode` | Both steps above for one contract (`counter`, `token`, `curve`); the targets are manual | Repository root, in the container | Hours, as the export | `compiler/rules.bzl` |
| `bazel test //compiler/driver:driver_test` | Runs the driver's tests: the smallest contract links; recursion, a foreign format, a missing entry, an entry without its input and trailing numbers are refused | Repository root, in the container | Minutes; one Bazel test | Rattle's `rattle/README.md`, Testing |
