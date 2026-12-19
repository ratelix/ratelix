# Deploying the launchpad to Chapel

From a clean machine to a launch factory on Chapel, BSC's test network, with the launchpad's server and web app in
front of it. Evidence: E0. No step on this page has been run: nothing has been built, deployed or sent this way, and no
promise is proved. Don't use it with real funds.

Every value the steps use is in [`deploy/chapel.example.json`](../deploy/chapel.example.json). Copy it outside the
repository and replace each placeholder, the strings in angle brackets, as the steps reach it. The commands are Bash,
run from the repository's root.

## What comes from outside

- Docker, git and a SHA-256 tool, for the toolchain ([toolchain/README.md](../toolchain/README.md)).
- `curl` and `jq`. `rbsc` has no command for a nonce, a gas price, a gas estimate or a receipt, so `curl` asks the node.
- A signer of your choice. Ratelix never holds a key: `rbsc` writes transactions unsigned and sends them signed.
- A node or a local proxy. `rbsc` and the server speak HTTP without TLS; Chapel's public endpoints are HTTPS.
- Test BNB for the deployer, from [BNB Chain's testnet faucet](https://www.bnbchain.org/en/testnet-faucet).

## 1. Set up the shell

```sh
git clone https://github.com/ratelix/ratelix.git && cd ratelix
export WORK="$HOME/ratelix-chapel"
mkdir -p "$WORK" && cp deploy/chapel.example.json "$WORK/chapel.json"
value_of() { jq -r "$1" "$WORK/chapel.json"; }
```

`WORK` must lie outside the repository: it will hold built code, transactions and your filled-in values.

## 2. Build the toolchain

```sh
timeout 1800 toolchain/fetch-rattle "$WORK/rattle"
timeout 8h toolchain/build-rattle "$WORK/rattle" "$WORK/built"
```

`build-rattle` bootstraps Rattle in the `linux/amd64` container: four to six hours on 12 cores and 32 GiB, far longer
under emulation on another architecture. The compiler ends in `$WORK/built/rattle/rattle/build/rattle`.

## 3. Build the contracts, `rbsc` and the server

| Target | What it writes under Bazel's `bazel-bin/` |
|---|---|
| `//programs/token:bytecode` | `programs/token/token.init.hex`, `token.runtime.hex`, `token.sizes.json` |
| `//programs/curve:bytecode` | `programs/curve/curve.init.hex`, `curve.runtime.hex`, `curve.sizes.json` |
| `//programs/launchpad:bytecode` | `programs/launchpad/launchpad.init.hex`, `launchpad.runtime.hex`, `launchpad.sizes.json` |
| `//kit/cli:rbsc` | `kit/cli/rbsc` |
| `//kit/server:server` | `kit/server/server` |

They build with Bazel in the container, in the copy of the repository that `toolchain/build-contract` prepares, with
the built Rattle mounted at `/rattle`:

```sh
bazel build --override_module=rattle=/rattle/rattle --action_env=RATTLE_ROOT=/rattle/rattle \
  //programs/token:bytecode //programs/curve:bytecode //programs/launchpad:bytecode \
  //kit/cli:rbsc //kit/server:server
```

Each `bytecode` target runs Rattle's front end and words step, which takes hours ([commands.md](commands.md)). The
`ratelixc` step refuses code past BSC's limits. Copy the outputs into `WORK`, with `BUILT` naming that `bazel-bin`.
`ratelixc` writes hex with no prefix, and `rbsc` reads a code file without `0x` as raw bytes, so the copy adds it:

```sh
export BUILT=<the bazel-bin folder of that build>
for program in token curve launchpad; do
  printf '0x%s' "$(cat "$BUILT/programs/$program/$program.init.hex")" > "$WORK/$program.code"
done
rbsc() { "$BUILT/kit/cli/rbsc" "$@"; }
```

`rbsc` and the server are built for x86-64 Linux. On another machine, run them in the
container.

## 4. Reach Chapel over plain HTTP

Use either a Chapel node of your own, serving JSON-RPC over HTTP at `127.0.0.1:8545`, or a local proxy to a public
endpoint. BNB Chain lists `https://bsc-testnet-dataseed.bnbchain.org` among
[Chapel's public endpoints](https://docs.bnbchain.org/bnb-smart-chain/developers/json_rpc/json-rpc-endpoint/). A proxy
must end TLS and send the upstream's own `Host`. With [Caddy](https://caddyserver.com/docs/command-line), for one,
though not tried:

```sh
caddy reverse-proxy --from http://127.0.0.1:8545 --to "$(value_of .network.publicRpc)" --change-host-header
```

Then, in the shell of the steps:

```sh
export RPC=$(value_of .network.localRpc)
rpc() {
  curl -s -H 'content-type: application/json' \
    --data "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"$1\",\"params\":$2}" "$RPC" | jq -r .result
}
rpc eth_chainId '[]'
```

It should print `0x61`, which is 97. A `null` from `rpc` means the node refused; drop `| jq -r .result` to see why.

## Not yet in place

- `toolchain/rattle.rev` records the tree's SHA-256 as `pending`, so `fetch-rattle` prints the hash and stops. Record
  it and run again.
- The repository has no `MODULE.bazel`. `toolchain/build-contract` writes one into its copy, but builds a package's
  default target: a contract's crate rather than its `bytecode`, and no target at all for `kit/cli`. No script yet
  runs the Bazel line of step 3.
- `programs/launchpad/BUILD.bazel` has no `bytecode` target.
