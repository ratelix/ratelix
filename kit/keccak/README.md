# keccak

Keccak-256 in software, as Ethereum and BNB Smart Chain hash: KECCAK[512] of FIPS 202 Section 5.2 with the pad10*1
rule of Section 5.1 and none of SHA-3's domain bits, so its digests differ from SHA3-256's. It makes no system call,
so it builds for any target.

| Item | What it is |
|---|---|
| `keccak256(&[u8]) -> [u8; 32]` | The digest of a message |
| `keccak_f(&mut [u64; 25])` | The permutation Keccak-f[1600] of FIPS 202 Sections 3.2 to 3.4, lane (x, y) at x + 5y |

`tests/vectors.json` holds known digests with their sources: the Keccak team's known-answer tests and the two event
topics every BEP-20 tool matches.
