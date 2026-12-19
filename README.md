<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/ratelix-lockup-white.svg">
    <img src="brand/ratelix-lockup.svg" alt="Ratelix" width="380">
  </picture>
</p>

<p align="center"><b>Proved, not promised.</b></p>

Ratelix is an open-source toolkit for writing BNB Smart Chain contracts in [Rattle](https://github.com/anthropics/rattle)
and proving what they promise. A guarantee such as "the supply never changes", "any holder can sell" or "the curve can
always pay its buyers back" is written next to the code, checked by a proof assistant, and the contract is compiled to
EVM bytecode for BSC.

The first product on top of it will be a token launchpad where every token's promises are proved, and shown on a short
card beside the token.

## Status

Written, but not yet built, tested or proved. Every part below exists as source; none has been compiled or run, no
contract has been deployed, and no promise is proved: evidence level E0, as [CONTRIBUTING.md](CONTRIBUTING.md)
defines it. Don't use anything here with real funds.

| Part | Folder | What is written |
|---|---|---|
| BSC model | `spec/` | BSC's EVM in AnTT, Rattle's proof assistant: the target, the loader, the call table and the trace |
| Compiler backend | `compiler/` | Rattle's words to EVM bytecode: opcodes, instruction selection, linking, and the `ratelixc` driver |
| Contract library | `library/` | ABI encoding, and storage, logs, calls, BEP-20 and PancakeSwap V2, in Rattle |
| Contracts | `programs/` | `counter`, `token`, `curve` and `launchpad`, each with its promises stated and its proofs open |
| Kit | `kit/` | The `rbsc` command line and the launchpad's server, in Rattle |
| Web app | `web/` | The launchpad's pages and its one wallet script |
| Judges | `verify/` | BSC Geth's EVM and reth-bsc's behind one runner, in Rust |
| Toolchain | `toolchain/` | The pinned Rattle and the container it builds in |
| Checks | `tools/` | The repository's own checks, in Rust |

## Quick look

- [`programs/launchpad`](programs/launchpad/README.md): the launch factory. One call deploys a token and its bonding
  curve on terms fixed when the factory is deployed. Its promises are stated, not proved.
- [`docs/deploy.md`](docs/deploy.md): the path from a clean machine to the launchpad on BSC testnet, with every input
  named. None of its steps has been run yet.

## Roadmap

1. **Foundations**: the design, BSC's EVM facts with sources, the two judges, test vectors. *Written; the judges not
   yet built.*
2. **The model**: BSC as a Rattle platform in AnTT, checked against Ethereum's state tests. *Written; not checked.*
3. **First contract**: a counter compiled from Rattle, running on BSC testnet. *Written; not compiled.*
4. **Tokens**: the contract library and a BEP-20 that behaves like the usual reference implementation. *Written; not
   tested.*
5. **Proved launchpad token**: fixed supply, not a honeypot, fee fixed forever, a solvent curve, a graduation nobody can
   capture. *Promises stated; none proved.*
6. **Size and gas**, measured and published against Solidity.
7. **The launchpad**, on testnet first. *Contracts, kit, web app and deployment guide written; not deployed.*

## Read more

- [`docs/design.md`](docs/design.md): how the repository fits together.
- [`docs/bsc-evm.md`](docs/bsc-evm.md): BSC's EVM at the Hooke fork, each fact with its source.
- [`docs/decisions/`](docs/decisions/): the decisions taken so far, and why.
- [`CONTRIBUTING.md`](CONTRIBUTING.md): how to work in this repository.
- [`brand/BRAND.md`](brand/BRAND.md): the logo and how to use it.

## Caveats

Rattle is a research preview and is not audited; neither is Ratelix. Built for BNB Smart Chain; not affiliated with
BNB Chain or Binance.

## License

[Apache License 2.0](LICENSE).
