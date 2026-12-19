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

## 5. Check the factory's init arguments

`init` takes ten arguments, in this order ([programs/launchpad](../programs/launchpad/README.md)). None can change
after deployment: the factory has no owner.

| Argument | Chapel value | Source |
|---|---|---|
| `feeTo` | placeholder | Yours to choose: every curve pays its 1% fees there, forever |
| `wbnb` | `0xae13d989dac2f0debff460ac112a837c89baa7cd` | `pancakeswap/pancake-swap-sdk` at `38b00a59d8ff04bac61d0d12fa9b94af80808392`, `src/entities/token.ts` |
| `factory` | `0x6725f303b657a9451d8ba641348b6761a6cc7a17` | PancakeSwap V2's factory; the same SDK commit, `src/constants.ts` line 27 |
| `pairCodeHash` | `0xd0d4c4cd0848c93cb4fd1f498d7013ee6bfb25783ea21593d5834f5d250ece66` | The pair's init code hash; `src/constants.ts` line 34 |
| `virtualWei` | 8 BNB | Example, not settled |
| `virtualTokens` | 1,073,000,000 tokens | Example, not settled |
| `saleTokens` | 805,000,000 tokens | Example, not settled |
| `thresholdWei` | 24 BNB | Example, not settled |
| `tokenCode` | `$WORK/token.code` | Built in step 3 |
| `curveCode` | `$WORK/curve.code` | Built in step 3 |

The factory does not check the curve terms, but every curve's `init` does, so terms it refuses make every launch
revert. It wants `virtualWei` and `thresholdWei` above 0, `saleTokens` below `virtualTokens`, and the tokens sold by the
threshold, `virtualTokens - ⌈virtualWei · virtualTokens / (virtualWei + thresholdWei)⌉`, at most `saleTokens`. With
the examples that is 1,073,000,000 - 268,250,000 = 804,750,000 tokens, worked by hand, not run. The token mints
10^9 tokens of 10^18 units, so the pair gets at least 195,000,000.

Read the PancakeSwap values back from the chain before trusting them:

```sh
rbsc call "$(value_of .launchpad.pancakeFactory)" "$(rbsc abi encode 'INIT_CODE_PAIR_HASH()')" --rpc "$RPC"
rbsc abi decode '(string)' "$(rbsc call "$(value_of .launchpad.wbnb)" "$(rbsc abi encode 'symbol()')" --rpc "$RPC")"
```

The first should print `pairCodeHash`, the second `WBNB`.

## 6. Predict the addresses

The factory lands at the `CREATE` address of the deployer and its nonce: the last 20 bytes of the Keccak hash of
`rlp([deployer, nonce])`. For a nonce from 0 to 127 that list is `0xd6 0x94`, the address, and one byte for the nonce:

```sh
DEPLOYER=$(value_of .deployer)
NONCE=$(printf '%d' "$(rpc eth_getTransactionCount "[\"$DEPLOYER\",\"pending\"]")")
nonce_byte=$([ "$NONCE" -eq 0 ] && echo 80 || printf '%02x' "$NONCE")
digest=$(rbsc keccak "0xd694${DEPLOYER#0x}$nonce_byte")
PREDICTED_FACTORY="0x${digest: -40}"
```

A launch's token and curve follow from the factory, the creator and a salt. This needs no node:

```sh
rbsc predict "$PREDICTED_FACTORY" "$DEPLOYER" "$(value_of .firstLaunch.salt)" \
  --token-code "$WORK/token.code" --curve-code "$WORK/curve.code"
```

## 7. Write the deployment

The factory's init code reads its arguments from the bytes after it, ABI-encoded as one tuple:

```sh
arguments=$(rbsc abi encode '(address,address,address,bytes32,uint256,uint256,uint256,uint256,bytes,bytes)' \
  "$(value_of .launchpad.feeTo)" "$(value_of .launchpad.wbnb)" "$(value_of .launchpad.pancakeFactory)" \
  "$(value_of .launchpad.pairCodeHash)" "$(value_of .launchpad.virtualWei)" "$(value_of .launchpad.virtualTokens)" \
  "$(value_of .launchpad.saleTokens)" "$(value_of .launchpad.thresholdWei)" \
  "$(cat "$WORK/token.code")" "$(cat "$WORK/curve.code")")
printf '0x%s%s' "$(cat "$BUILT/programs/launchpad/launchpad.init.hex")" "${arguments#0x}" > "$WORK/factory.deploy"
echo "bytes: $(( ($(wc -c < "$WORK/factory.deploy") - 2) / 2 ))"
rpc eth_gasPrice '[]'
rpc eth_estimateGas "[{\"from\":\"$DEPLOYER\",\"data\":\"$(cat "$WORK/factory.deploy")\"}]"
```

Two limits apply. The deployment's data may hold at most 49,152 bytes (EIP-3860), and its gas may be at most
16,777,216 (EIP-7825, on Chapel and mainnet since Mendel; [bsc-evm.md](bsc-evm.md)). `init` stores the two codes at
about 22,100 gas per 32 bytes, so together they must stay near 20 KB. Put the gas price and the estimate, in decimal,
into `gasPriceWei` and `factoryGas`, then write the transaction:

```sh
rbsc tx deploy "$WORK/factory.deploy" --chain 97 --nonce "$NONCE" \
  --gas-price "$(value_of .gasPriceWei)" --gas "$(value_of .factoryGas)" > "$WORK/factory.unsigned"
```

## 8. Sign outside

`$WORK/factory.unsigned` holds an EIP-155 legacy transaction, the RLP list `[nonce, gasPrice, gas, to, value, data,
97, 0, 0]`, in hex. The signer signs the Keccak hash of exactly those bytes with the deployer's key, and returns the
list `[nonce, gasPrice, gas, to, value, data, v, r, s]` with `v` = 229 or 230, as `0x` and hex. Any wallet or offline
tool that signs a raw legacy transaction will do; none is part of this repository, and none has been tried with it.
Save its output as `$WORK/factory.signed`. The key stays in the signer: never in this repository, `WORK` or a shell
variable.

## 9. Send and confirm

```sh
HASH=$(rbsc send "$(cat "$WORK/factory.signed")" --rpc "$RPC")
rpc eth_getTransactionReceipt "[\"$HASH\"]" | jq '{status, contractAddress, blockNumber}'
```

Chapel makes a block every 450 ms, so the receipt follows within seconds. `status` must be `0x1` and
`contractAddress` equal to `$PREDICTED_FACTORY`. Put that address in `deployed.factory` and the block, in decimal
(`printf '%d' <blockNumber>`), in `deployed.startBlock`. Then:

```sh
FACTORY=$(value_of .deployed.factory)
rbsc call "$FACTORY" "$(rbsc abi encode 'launchCount()')" --rpc "$RPC"
```

prints a word of zeros: no launches yet.

## 10. A first launch from the command line

```sh
SALT=$(value_of .firstLaunch.salt)
launch=$(rbsc abi encode 'launch(string,string,bytes32,uint256)' \
  "$(value_of .firstLaunch.name)" "$(value_of .firstLaunch.symbol)" "$SALT" "$(value_of .firstLaunch.minTokens)")
NONCE=$(printf '%d' "$(rpc eth_getTransactionCount "[\"$DEPLOYER\",\"pending\"]")")
rpc eth_estimateGas "[{\"from\":\"$DEPLOYER\",\"to\":\"$FACTORY\",\"data\":\"$launch\"}]"
rbsc tx call "$FACTORY" "$launch" --chain 97 --nonce "$NONCE" \
  --gas-price "$(value_of .gasPriceWei)" --gas "$(value_of .firstLaunch.gas)" > "$WORK/launch.unsigned"
```

Put the estimate in `firstLaunch.gas` before the last line. A name may hold 32 bytes and a symbol 12. Sign
`$WORK/launch.unsigned` as in step 8, into `$WORK/launch.signed`, then:

```sh
rbsc send "$(cat "$WORK/launch.signed")" --rpc "$RPC"
rbsc logs "$FACTORY" --from "$(value_of .deployed.startBlock)" --rpc "$RPC"
rbsc abi decode '(address,address)' \
  "$(rbsc call "$FACTORY" "$(rbsc abi encode 'predict(address,bytes32)' "$DEPLOYER" "$SALT")" --rpc "$RPC")"
```

The log is `Launched`; its topics 1 and 2 are the token and the curve, which must match both `rbsc predict`
in step 6 and the factory's own `predict` on the last line. With `--value` the creator would also make the first buy.

## 11. Write the server's config

The keys are those of [kit/server](../kit/server/README.md). The terms must be exactly the ones the factory holds:
the server prices every curve from them.

```sh
jq '{listen: .server.listen, rpc: .network.localRpc, chainId: .network.chainId,
     factory: .deployed.factory, wbnb: .launchpad.wbnb, startBlock: (.deployed.startBlock | tonumber),
     explorer: .network.explorer,
     terms: {virtualWei: .launchpad.virtualWei, virtualTokens: .launchpad.virtualTokens,
             thresholdWei: .launchpad.thresholdWei}}' "$WORK/chapel.json" > "$WORK/server.json"
```

## 12. Run the server and open the web app

```sh
"$BUILT/kit/server/server" "$WORK/server.json"
```

Run it from the repository's root, where it finds `web/`, `brand/` and each program's `promises.json`. Open
`http://127.0.0.1:8080/` in a browser with a wallet. The app asks the wallet to switch to chain 97, and to add it if the
wallet lacks it. A launch, buy or sale on the page is signed and sent by that wallet. In the container, `rpc` must name
the proxy as the container sees the host, and `listen` must be reachable through a published port; neither is tried.

## Not yet in place

- `toolchain/rattle.rev` records the tree's SHA-256 as `pending`, so `fetch-rattle` prints the hash and stops. Record
  it and run again.
- The repository has no `MODULE.bazel`. `toolchain/build-contract` writes one into its copy, but builds a package's
  default target: a contract's crate rather than its `bytecode`, and no target at all for `kit/cli`. No script yet
  runs the Bazel line of step 3.
- `programs/launchpad/BUILD.bazel` has no `bytecode` target.
- The fee address and the curve terms are not settled.

## Where mainnet differs

| | Chapel | Mainnet |
|---|---|---|
| `--chain` and `chainId` | 97 | 56 |
| WBNB | `0xae13d989dac2f0debff460ac112a837c89baa7cd` | `0xbb4cdb9cbd36b01bd1cbaebf2de08d9173bc095c` |
| PancakeSwap V2 factory | `0x6725f303b657a9451d8ba641348b6761a6cc7a17` | `0xca143ce32fe78f1f7019d7d551a6402fc5350c73` |
| Pair code hash | `0xd0d4c4cd…250ece66` | `0x00fb7f630766e6a796048ea87d01acd3068e8ff67d078148a3fa3f4a84f69bd5` |
| Public endpoint | `https://bsc-testnet-dataseed.bnbchain.org` | `https://bsc-dataseed.bnbchain.org` |
| Explorer | `https://testnet.bscscan.com` | `https://bscscan.com` |
| Forks | Hooke from 2026-12-21, adding two precompiles | Hooke not scheduled |
| BNB | Test BNB from a faucet | Real money |

The mainnet values come from the same SDK commit and files as Chapel's. This page stops at Chapel: no part of
Ratelix is tested or proved, and none of it should hold real BNB.
