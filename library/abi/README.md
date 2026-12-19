# abi

The Ethereum ABI as Ratelix contracts and the kit use it: the selectors of the calls they make or answer, a `Reader`
that checks a call's arguments where they enter, and a `Writer` that lays out return data and call input. It makes no
system call, so it builds for any target.

| File | What it holds |
|---|---|
| `src/selectors.rt` | Each selector and event topic, with the signature it hashes |
| `src/word.rt` | `Word`, `Address` and `U256` as the ABI lays them out |
| `src/reader.rt` | `Reader` and `DecodeError` |
| `src/writer.rt` | `Writer` |
| `specs/Lib.antt` | What the contracts above say, in AnTT |

A value is refused as Solidity's decoder refuses it: an address word with a non-zero byte among its first 12, a bool
other than 0 or 1, and an offset or length that leaves the input.
