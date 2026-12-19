<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/ratelix-lockup-white.svg">
    <img src="brand/ratelix-lockup.svg" alt="Ratelix" width="380">
  </picture>
</p>

<p align="center"><b>Proved, not promised.</b></p>

<p align="center">
  <a href="https://github.com/ratelix/ratelix/actions/workflows/checks.yml"><img src="https://github.com/ratelix/ratelix/actions/workflows/checks.yml/badge.svg?branch=master" alt="Checks"></a>
</p>

Ratelix is an open-source toolkit for writing BNB Smart Chain contracts in [Rattle](https://github.com/anthropics/rattle)
and proving what they promise. A guarantee such as "the supply never changes", "any holder can sell" or "the curve can
always pay its buyers back" is written next to the code, checked by a proof assistant, and the contract is compiled to
EVM bytecode for BSC.

The first product on top of it will be a token launchpad where every token's promises are proved, and shown on a short
card beside the token.

## Status

Early. Nothing is built yet. Today the repository holds the design, the facts about BSC's EVM that the model will be
written from, the format both test EVMs will print, a cost study for the compiler's backend, and the brand. No part is
tested or proved until a command in this repository shows it. Don't use anything here with real funds.

## The parts, as planned

| Part | Folder | What it is |
|---|---|---|
| BSC model | `spec/` | BSC's EVM described in AnTT, Rattle's proof assistant: the target, a transaction's input, and every outside effect a contract can have |
| Compiler backend | `compiler/` | Rattle's intermediate code to EVM bytecode, with a reference backend that carries the proof |
| Contract library | `library/` | Storage, logs, calls, ABI encoding and BEP-20 tokens, in Rattle |
| Contracts | `programs/` | Each with its specification, its proofs, one run that meets its assumptions, and edited copies that must fail to prove |
| Kit | `kit/` | Off-chain tools in Rattle: the `rbsc` command line and the launchpad's server |
| Judges | `verify/` | Every compiled contract runs in both of BSC's clients, BSC Geth and reth-bsc, and the two must agree |

## Roadmap

1. **Foundations**: the design, BSC's EVM facts with sources, the two judges, test vectors.
2. **The model**: BSC as a Rattle platform in AnTT, checked against Ethereum's state tests.
3. **First contract**: a counter compiled from Rattle, running on BSC testnet.
4. **Tokens**: the contract library and a BEP-20 that behaves like the usual reference implementation.
5. **Proved launchpad token**: fixed supply, not a honeypot, fee fixed forever, a solvent curve, a graduation nobody can
   capture.
6. **Size and gas**, measured and published against Solidity.
7. **The launchpad**, on testnet first.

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
