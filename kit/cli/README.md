# cli

`rbsc`, the command line for Ratelix contracts on BNB Smart Chain. It hashes, encodes and decodes ABI data, predicts
a launch's addresses, writes unsigned transactions, plans a whole deployment and checks it against the chain, talks to
a node over plain HTTP JSON-RPC, and prints a program's promises. It never holds a private key: a transaction it
writes leaves unsigned, for a signer outside it, and one it sends arrives signed.

| Command | What it prints |
|---|---|
| `rbsc help` | The usage of every command |
| `rbsc selector <signature>` | The 4-byte selector of the canonical signature |
| `rbsc keccak <0x-hex \| text>` | The Keccak-256 digest of the bytes, or of the text when it does not start with `0x` |
| `rbsc abi encode <signature> <value>...` | A call's input when the signature has a name, the bare tuple for `(types)` |
| `rbsc abi decode <signature> <0x-data>` | One value per line; with a name, the data has to start with its selector |
| `rbsc predict <factory> <creator> <salt> --token-code <file> --curve-code <file>` | The CREATE2 addresses of the token and the curve |
| `rbsc tx deploy <code-file> --chain <56\|97> --nonce <n> --gas-price <wei> --gas <g> [--value <wei>]` | The unsigned EIP-155 legacy transaction, as RLP in hex |
| `rbsc tx call <to> <0x-data> --chain <56\|97> --nonce <n> --gas-price <wei> --gas <g> [--value <wei>]` | The same, for a call |
| `rbsc send <0x-signed-transaction> --rpc <url>` | The transaction's hash, once the node accepts it |
| `rbsc call <to> <0x-data> --rpc <url>` | What the call returns in the latest block, with no transaction |
| `rbsc logs <address> --from <block> --rpc <url>` | Each log the address emitted since that block, one JSON object per line |
| `rbsc card <program>` | Each promise in `programs/<program>/promises.json`: status, name and sentence |
| `rbsc plan <deploy.json> --bytecode <dir> --nonce <n> --out <dir>` | Each step of the deployment and each address it creates; writes `transactions.json`, `addresses.json` and `server.json` in the output folder |
| `rbsc plan check <out-dir> --rpc <url>` | Each step that is done, the next one, and any mismatch between the chain and the plan |

The ABI types are `address`, `bool`, `uint8` to `uint256` (`uint` is `uint256`), `bytes32`, `bytes` and `string`.
Numbers are decimal; addresses, words and bytes are `0x` and hex, in either case. A code file holds either `0x` and
hex or the raw bytes. `--rpc` takes `http://host[:port][/path]`: a local node or proxy, with no TLS. `card` reads
from the repository's root.

`predict` hashes the salt as the factory does, `keccak(creator's ABI word ++ salt)`, and each code file is the init
code the factory deploys. `send` checks that its input is one RLP list, or an EIP-2718 type byte and then one, before
the node sees it.

`plan` reads a deployment file laid out as `deploy/chapel.example.json`, and from `--bytecode` each of `launchpad`,
`token` and `curve` as `<name>.init.hex` and `<name>.runtime.hex`, side by side or under `<name>/` as Bazel writes them.
The factory is planned at the `CREATE` address of the deployer and `--nonce`, the first launch, if the file has
`firstLaunch`, at the next nonce. Each step in `transactions.json` holds its unsigned EIP-155 transaction, the contracts
it creates with the Keccak hash of the runtime code each will hold, and the views that must then answer as planned.
`plan check` compares those hashes with `eth_getCode`, calls the views, and compares the sender's nonce with the next
step's; any mismatch makes it fail.

A command that fails prints `rbsc:` and the reason to standard error, and exits with 1.
