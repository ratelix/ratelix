# BSC's EVM at the Hooke fork

This document says what a contract on BNB Smart Chain sees at Hooke, the fork that adds post-quantum signature
checks. Every row names its source as a file and line at a pinned commit. The BSC model is written from these rows,
never from memory. A row marked **open** says what would answer it.

## Pins

| Name | Repository | Pinned at | Why this pin |
|---|---|---|---|
| G | `bnb-chain/bsc` (BSC Geth) | tag `v1.8.3`, commit `51bc0a1158d93e30c02113d188dab676c4dd1c7f` | The latest release (GitHub releases/latest). Its tip is PR 3927, which adds `0x71` and `0x72`. |
| R | `bnb-chain/reth-bsc` | `main` at `287abd0dab34405869de8159277fe3038e5013d5` | Its tip is PR 687, which adds `0x71` and `0x72`. Uses revm `43.0.3`, revm-interpreter `43.0.2` (`Cargo.toml:123`, `Cargo.lock:11350`). |
| V | `bluealloy/revm` | tag `v120`, commit `6b2e655b91f21c3a21770bed78def5b379ed1d17` | The tag whose `crates/interpreter/Cargo.toml` says `43.0.2`, the version R locks. |
| E | `ethereum/execution-specs` | `master` at `10b6ce9c664e44099bca63387faf88504fa68e1f` | `master` on the day of writing. Paths below are under `src/ethereum/forks/osaka/`. |
| B | `bnb-chain/BEPs` | `be0d859d041aa05cbb94d803bd1f0fcfa753598f` | `master` on the day of writing. Paths are under `BEPs/`. |

PR 3927 landed in G: it is G's tip commit. PR 687 landed in R: it is R's tip commit.

## Forks

The EVM a contract sees is chosen by block time. G's switch `isMerge` is always false on BSC (G
`params/config.go:2203`), so every shared Ethereum fork is turned on by `IsInBSC` instead (G `params/config.go:2225`,
`:2228`, `:2232`, `:2236`). Hooke changes only the precompile table: `IsHooke` is read nowhere else in G's EVM
(G `core/vm/contracts.go:581`, `:640`).

| Fork | Mainnet (chain 56) | Chapel (chain 97) | What a contract sees | Source |
|---|---|---|---|---|
| Shanghai, Kepler | 1705996800 | 1702972800 | `PUSH0`; init code limit | G `params/config.go:240-241`, `:295-296` |
| Cancun, Haber | 1718863500 | 1713330442 / 1716962820 | `TLOAD`, `TSTORE`, `MCOPY`, `BLOBHASH`, `BLOBBASEFEE`; EIP-6780 `SELFDESTRUCT`; P256 at `0x100` from Haber | G `params/config.go:244-245`, `:299-300` |
| Pascal, Prague | 1742436600 | 1740452880 | EIP-7702 set-code transactions; BLS12-381 at `0x0b`-`0x11`; EIP-7623 calldata floor; EIP-2935 block-hash contract | G `params/config.go:248-249`, `:303-304` |
| Lorentz, Maxwell, Fermi | 1745903100, 1751250600, 1768357800 | 1744097580, 1748243100, 1762741500 | Block interval 1,500, then 750, then 450 ms | G `params/config.go:250-252`, `:305-307` |
| Osaka, Mendel | 1777343400 | 1774319400 | `CLZ`; MODEXP bounds and price (EIP-7823, 7883); P256 at 6,900 gas; transaction gas cap 2^24 | G `params/config.go:253-254`, `:308-309` |
| Pasteur | 1787625000 | 1784601000 | Light-client precompiles `0x64`, `0x65` disabled | G `params/config.go:255`, `:310` |
| Jenner | 1796697000 | 1793241000 | `0x70` millisecond timestamp; CAS20 native tokens | G `params/config.go:256`, `:311` |
| **Hooke** | **not scheduled** | **1797834600** (2026-12-21 06:30 UTC) | `0x71` ML-DSA-65, `0x72` SLH-DSA-SHA2-128s | G `params/config.go:312`; R `src/hardforks/bsc.rs:198` |
| Amsterdam | not scheduled | not scheduled | (would add `DUPN`, `SWAPN`, `EXCHANGE`, `SLOTNUM`, 32 KiB code) | G `params/config.go:259`, `:315` |

R agrees on every time above (R `src/hardforks/bsc.rs:84-145` mainnet, `:149-199` Chapel). R's mainnet list ends at
Jenner (`:144`): neither client schedules Hooke on mainnet.

## Opcodes

At Hooke, G runs `osakaInstructionSet` (G `core/vm/evm.go:191-194`), which is Prague's set plus `CLZ`
(G `core/vm/jump_table.go:103-106`). R maps Hooke to revm's `SpecId::OSAKA` (R `src/hardforks/bsc.rs:309-314`).
Ethereum's Osaka defines 149 opcodes (E `vm/instructions/__init__.py`, the `Ops` enum).

**BSC's opcode set at Hooke is Ethereum Osaka's, byte for byte. One opcode means something else: `0x44`.**

| Opcode | BSC at Hooke | Ethereum Osaka | Source |
|---|---|---|---|
| `0x44` | `DIFFICULTY`: pushes the header's difficulty, 2 in turn or 1 out of turn. Never randomness. | `PREVRANDAO` | G `core/vm/jump_table.go:541-543`, `core/vm/instructions.go:467-478`, `core/evm.go:76-78`, `consensus/parlia/parlia.go:93-94`; R `src/node/evm/config.rs:462-465`; V `block_info.rs:46-59`; E `vm/instructions/__init__.py:95` |
| `0x1e` `CLZ` | present, 5 gas | present, 5 gas | G `core/vm/eips.go:311-319`, `core/vm/gas.go:28`; V `bitwise.rs:24-25`; E `vm/instructions/__init__.py:67`, `vm/gas.py:141` |
| `0x5f` `PUSH0` | present | present | G `core/vm/jump_table.go:127`; E `vm/instructions/__init__.py:121` |
| `0x5e` `MCOPY` | present | present | G `core/vm/jump_table.go:120`; E `vm/instructions/__init__.py:196` |
| `0x5c`, `0x5d` `TLOAD`, `TSTORE` | present, 100 gas each | present, 100 gas each | G `core/vm/jump_table.go:119`, `core/vm/eips.go:184-195`; E `vm/gas.py:173-174` |
| `0x49` `BLOBHASH` | the transaction's blob hashes, else 0, as on Ethereum. BSC carries blob transactions. | same | G `core/vm/eips.go:277-286`, `core/vm/jump_table.go:117`; E `vm/instructions/__init__.py:100` |
| `0x4a` `BLOBBASEFEE` | from the header's excess blob gas | same | G `core/vm/eips.go:289-291`, `core/evm.go:73-75` |
| `0xff` `SELFDESTRUCT` | EIP-6780: deletes only in the creating transaction; always moves the balance | same | G `core/vm/jump_table.go:121`, `core/vm/instructions.go:916-932` |
| EOF (`0xd0`... and the rest) | absent: named, but no instruction set enables them | absent | G `core/vm/opcodes.go:216-219`, `core/vm/jump_table.go:103-129` |
| `DUPN`, `SWAPN`, `EXCHANGE`, `SLOTNUM` | absent until Amsterdam, which is not scheduled | absent | G `core/vm/jump_table.go:96-100`; V `stack.rs:62-63`, `block_info.rs:84-85` |

## Precompiles at Hooke

G's table is `precompiledContractsHooke`: Jenner's table plus `0x71` and `0x72` (G `core/vm/contracts.go:432-469`,
selected at `:581`). R's is `build_hooke_precompiles` (R `src/evm/precompiles/mod.rs:475-479`, selected at `:560`).

| Address | Name | Gas | Since | Source |
|---|---|---|---|---|
| `0x01`-`0x09` | ecrecover, SHA-256, RIPEMD-160, identity, MODEXP (EIP-2565, 7823, 7883), BN254 add, mul, pairing, BLAKE2F | as Ethereum Osaka | before Hooke | G `core/vm/contracts.go:433-441`; E `vm/precompiled_contracts/__init__.py:38-46` |
| `0x0a` | KZG point evaluation | 50,000 | Cancun | G `core/vm/contracts.go:442`, `params/protocol_params.go:200` |
| `0x0b`-`0x11` | BLS12-381 (EIP-2537) | as Ethereum | Pascal | G `core/vm/contracts.go:443-449`; E `vm/precompiled_contracts/__init__.py:48-54` |
| `0x64`, `0x65` | Tendermint header, IAVL proof | always fail | disabled at Pasteur | G `core/vm/contracts.go:451-452`; R `src/evm/precompiles/mod.rs:451-464` |
| `0x66` | BLS signature verify (BSC's own) | BSC's | Luban | G `core/vm/contracts.go:453` |
| `0x67` | CometBFT light block | per input byte | Luban, repriced Pasteur | G `core/vm/contracts.go:454` |
| `0x68` | double-sign evidence | per input byte | Feynman, repriced Jenner | G `core/vm/contracts.go:455` |
| `0x69` | Tendermint secp256k1 recover | BSC's | Feynman | G `core/vm/contracts.go:456` |
| `0x70` | millisecond block timestamp (BEP-706): ignores input, returns a 32-byte big-endian count of ms | 20 | Jenner | G `core/vm/contracts.go:459`, `core/vm/contract_milli_timestamp.go:48-54`, `params/protocol_params.go:186`; R `src/evm/precompiles/milli_timestamp.rs:20`; B `BEP-706.md:49`, `:84` |
| `0x71` | ML-DSA-65 verify (BEP-736) | 9,000 | **Hooke** | G `core/vm/contracts.go:466`, `params/protocol_params.go:188`; R `src/evm/precompiles/pq.rs:9-15`; B `BEP-736.md:46`, `:79` |
| `0x72` | SLH-DSA-SHA2-128s verify (BEP-736) | 30,000 | **Hooke** | G `core/vm/contracts.go:467`, `params/protocol_params.go:189`; R `src/evm/precompiles/pq.rs:17-23`; B `BEP-736.md:47`, `:80` |
| `0x100` | P256 verify (EIP-7951) | 6,900 | Haber, repriced Mendel | G `core/vm/contracts.go:461`, `params/protocol_params.go:184`; E `vm/precompiled_contracts/__init__.py:55`, `vm/gas.py:74` |
| `0xCA5F00…00` | CAS20 factory (BEP-702) | metered | Jenner | G `core/vm/cas20.go:21`, `core/vm/evm.go:53-67`; R `src/evm/precompiles/cas20/mod.rs:62`, `:165`; B `BEP-702.md:85` |
| `0xCA52` + 8 zero bytes + variant + … | CAS20 tokens, an ERC-20 surface in native code | metered | Jenner | G `core/vm/cas20.go:12`, `:33-59`; B `BEP-702.md:136`, `:286` |
| `0x7020…0001`, `0x7020…0002` | CAS20 activation and policy registries | metered | Jenner | G `core/vm/cas20.go:22`, `core/vm/cas20_policy.go:13` |

**`0x71` and `0x72` in detail.** Input is `publicKey ‖ message ‖ signature` with a 32-byte message and no selector:
1,952 + 32 + 3,309 = 5,293 bytes for ML-DSA-65, 32 + 32 + 7,856 = 7,920 bytes for SLH-DSA. Both verify the pure
scheme with an empty context. The output is one 32-byte word, 1 or 0. A wrong length, a key that does not decode or a
bad signature returns 0 and never reverts; too little gas is an ordinary out-of-gas. (G `core/vm/contracts_pq.go:9-62`;
R `src/evm/precompiles/pq.rs:25-84`; B `BEP-736.md:57-73`.)

**CAS20, for a launchpad.** Since Jenner, any address `0xCA52 0000 0000 0000 0000 …` is dispatched to native code, not
to its bytecode. A CAS20 token refuses `DELEGATECALL` and any call with value, and applies the 2,300-gas stipend check
before writing state (G `core/vm/cas20.go:89-100`; B `BEP-702.md:818`). Its code hash is that of the one byte `0xEF`
(G `core/vm/cas20_factory.go:35`, `core/vm/cas20.go:62`).

## Limits

| Limit | Value | Source |
|---|---|---|
| Word | 256 bits; `MLOAD` and `MSTORE` are big-endian with no alignment | G `core/vm/instructions.go:495-504` |
| Stack | 1,024 items; `DUP16`, `SWAP16` reach the deepest | G `params/protocol_params.go:89`, `core/vm/stack_table.go:38`, `core/vm/jump_table.go:913`, `:1009` |
| Call depth | 1,024: a call made from depth 1,024 fails (the transaction's frame is depth 0) | G `params/protocol_params.go:85`, `core/vm/evm.go:308-309`; E `vm/interpreter.py:63`, `:237` |
| Deployed code | 24,576 bytes | G `params/protocol_params.go:142`, `core/vm/common.go:44-50`; E `vm/interpreter.py:64` |
| Init code | 49,152 bytes | G `params/protocol_params.go:143`, `core/vm/common.go:29-41`; E `vm/interpreter.py:65` |
| Gas of one transaction | at most 16,777,216 (EIP-7825) | G `params/protocol_params.go:31`, `core/state_transition.go:457`; R `src/node/evm/config.rs:447-449`; E `vm/gas.py:110` |
| Gas forwarded by a call | all but 1/64 of what remains | G `core/vm/gas.go:38-41` |
| Memory gas | 3 a word plus words² / 512 | G `core/vm/gas_table.go:29-47`; E `vm/gas.py:65`, `:271` |
| Block gas limit | moves by at most parent / 1,024 a block | G `params/protocol_params.go:26`, `consensus/parlia/parlia.go:789-796` |
| `BLOCKHASH` | the last 256 blocks, else 0 | G `core/vm/instructions.go:422-449` |

## Gas

Shared with Ethereum Osaka: G's constants are go-ethereum's and match E's.

| Item | Gas | Source |
|---|---|---|
| Cold account access, warm access | 2,600, 100 | G `params/protocol_params.go:71`, `:73`; E `vm/gas.py:43-44` |
| Cold `SLOAD` | 2,100 | G `params/protocol_params.go:72`; E `vm/gas.py:45` |
| `SSTORE` zero to non-zero | 20,000 | G `params/protocol_params.go:67`; E `vm/gas.py:48` |
| Call with value; stipend; new account | 9,000; 2,300; 25,000 | G `params/protocol_params.go:37-38`, `:46`; E `vm/gas.py:52-54` |
| `KECCAK256` | 30 + 6 a word | G `params/protocol_params.go:48-49`; E `vm/gas.py:189-190` |
| `LOG` | 375 + 375 a topic + 8 a byte | G `params/protocol_params.go:45`, `:87`, `:91`; E `vm/gas.py:191-193` |
| `CREATE2` | 32,000 + 2 a word of init code (+ 6 a word to hash) | G `params/protocol_params.go:50`, `:93` |
| Copy | 3 a word | G `params/protocol_params.go:88` |
| Transaction | 21,000; calldata floor 10 a token (EIP-7623) | G `params/protocol_params.go:39`, `:101`, `core/state_transition.go:586-592` |

## Block fields as a contract sees them

| Opcode | Value on BSC | Source |
|---|---|---|
| `TIMESTAMP` | the header's time in **seconds**. Blocks come every 450 ms, so several blocks in a row share one value. | G `core/vm/instructions.go:457-460`, `core/evm.go:89`, `consensus/parlia/parlia.go:61-64`, `consensus/parlia/ramanujanfork.go:45`; R `src/node/evm/config.rs:461` |
| `0x70` precompile | the time in milliseconds: seconds × 1,000 + the remainder kept in the header's mix digest | G `core/types/block.go:167-173`, `core/vm/contract_milli_timestamp.go:48-54`; R `src/evm/block_env.rs:49-55` |
| `DIFFICULTY` (`0x44`) | 2 or 1 | as in Opcodes above |
| `COINBASE` | the validator that sealed the block. Fees are **not** paid to it during the block: they go to `0xffff…fffe`. | G `consensus/parlia/parlia.go:345-347`, `core/state_transition.go:700-709`, `consensus/consensus.go:32` |
| `BASEFEE` | always 0 | G `consensus/misc/eip1559/eip1559.go:62-65`, `params/protocol_params.go:140` |
| `GASLIMIT` | the header's gas limit | G `core/evm.go:93`, `core/vm/instructions.go:485-488` |
| `CHAINID` | 56 on mainnet, 97 on Chapel | G `params/config.go:215`, `:270`, `core/vm/eips.go:111` |

## System contracts a launchpad may meet

| Address | Contract | Source |
|---|---|---|
| `0x…1000` to `0x…1008` | validator set, slash, system reward, light client, token hub, relayer incentive, relayer hub, gov hub, token manager | G `core/systemcontracts/const.go:5-13` |
| `0x…2000` to `0x…2007` | cross chain, staking, stake hub, stake credit, governor, gov token, timelock, payment lane | G `core/systemcontracts/const.go:14-21` |
| `0x…3000` | token recover portal | G `core/systemcontracts/const.go:22` |
| `0x0000F90827F1C53a10cb7A02335B175320002935` | EIP-2935 block-hash history, written each block since Prague | G `params/protocol_params.go:248`, `core/state_processor.go:122-123` |
| `0xffff…fffe` | where fees collect before the system transaction shares them out | G `consensus/consensus.go:32` |

## What makes BSC differ from Ethereum for a plain contract

1. `0x44` is never random: it is 1 or 2. Randomness has no source on chain.
2. `TIMESTAMP` repeats across consecutive blocks. Milliseconds come only from `0x70`.
3. `BASEFEE` is 0, and fees do not reach `COINBASE` during the block.
4. Extra precompiles: `0x64`-`0x72` and the CAS20 family. A call to one of their addresses never runs bytecode.
5. EIP-7702 is live since Pascal (G `core/vm/jump_table.go:111`): an account with a key can carry delegation code, so
   `tx.origin == msg.sender` does not prove the caller has no code, and a call to such an account runs code.
6. Hooke exists on Chapel only, at both pins.

## Where the two clients differ

Both clients give the same Osaka opcode set and the same precompile addresses at Hooke. These are the places where a
contract could still see a difference.

| # | Where | G | R | Status |
|---|---|---|---|---|
| 1 | `0x44` | pushes `Difficulty` because `Random` is nil when difficulty is non-zero (G `core/vm/instructions.go:472-476`) | sets `prevrandao` to the header's difficulty, which revm pushes at Osaka (R `src/node/evm/config.rs:462-465`; V `block_info.rs:46-54`) | Same value on a canonical block. RPC overrides take different paths (R `src/evm/block_env.rs:27-30`). |
| 2 | `0x71`, `0x72` | Cloudflare circl `v1.6.5` (G `go.mod:17`) | RustCrypto `ml-dsa 0.1.3`, `slh-dsa 0.2.0` (R `Cargo.lock:6360`, `:12516`) | **Open.** Two libraries must agree on every malformed encoding (B `BEP-736.md:106`). Answered by running the same vectors, valid and malformed, through both. |
| 3 | `0x70` | falls back to seconds × 1,000 if the block context has no milliseconds (G `core/vm/contract_milli_timestamp.go:49-51`) | always seconds × 1,000 + remainder (R `src/evm/block_env.rs:49-55`) | Same on a canonical block. |
| 4 | `0x70` warm at transaction start | in G's precompile list, so warmed with the others (G `core/state_transition.go:623`, `core/vm/contracts.go:471`, `:640-641`) | registered after the static table (R `src/evm/api/mod.rs:65-70`) | **Open.** If R does not warm it, the first call costs 2,500 more gas. Answered by a differential test that calls `0x70` cold. |
| 5 | CAS20 | Go, `core/vm/cas20*.go` | Rust, `src/evm/precompiles/cas20/` | **Open.** Two implementations of a large stateful surface. Answered by BEP-702's vectors run in both. |
| 6 | Interpreter | go-ethereum's | revm `43.0.2` | Both claim Ethereum's tests. Not BSC-specific; covered by our differential judges in `verify/`. |

## Common misconceptions, checked

Claims often made about the EVM by someone writing a compiler for it, each tested against the pins above.

| Fact | Verdict | Source |
|---|---|---|
| Words are 256 bits; `MLOAD`, `MSTORE` big-endian, no alignment; memory grows in 32-byte words, superlinear gas | confirmed | G `core/vm/instructions.go:495-504`, `core/vm/gas_table.go:29-47` |
| Only the top 16 stack items can be reached; stack 1,024; calls nest 1,024 deep | confirmed. Precisely: the transaction's frame is depth 0 and a call from depth 1,024 fails. `DUPN`/`SWAPN` would lift the 16 at Amsterdam, unscheduled. | G `params/protocol_params.go:85`, `:89`, `core/vm/evm.go:308-309`, `core/vm/jump_table.go:96-100` |
| A jump lands on a `JUMPDEST` byte not inside `PUSH` data | confirmed | G `core/vm/contract.go:75-86`, `core/vm/analysis_legacy.go:64-82` |
| No instruction to call or return from an internal function; BSC has no EOF | confirmed | G `core/vm/opcodes.go:216-219`, `core/vm/jump_table.go:103-129` |
| A failed `CALL` pushes 0 and the caller goes on | confirmed | G `core/vm/instructions.go:756-760` |
| Any outgoing call may re-enter the caller | confirmed: `Call` runs the callee's code with no lock | G `core/vm/evm.go:363-364` |
| A call forwards at most 63/64; out of gas reverts the frame | confirmed. Any error but `REVERT` also burns the frame's gas. | G `core/vm/gas.go:38-41`, `core/vm/evm.go:372-377` |
| BNB can arrive without running code | confirmed: `SELFDESTRUCT` credits its beneficiary without a call | G `core/vm/instructions.go:930` |
| Code 24,576, init code twice that, until a fork raises them | confirmed. Amsterdam would raise them to 32,768 and 65,536; it is unscheduled. | G `params/protocol_params.go:142-145` |
| Chain ID 56, Chapel 97; from Hooke `0x71` ML-DSA-65, `0x72` SLH-DSA-SHA2-128s | confirmed, with one correction: Hooke is scheduled on Chapel only. | G `params/config.go:215`, `:270`, `:312`, `core/vm/contracts.go:466-467` |

## Open

- Clients rows 2, 4 and 5 above.
- The gas of `0x66`-`0x69`: not tabulated, since no launchpad contract calls them. Read from G
  `core/vm/contracts.go` and `contracts_lightclient.go` if one ever does.
- Hooke's mainnet time: set in neither client at these pins.
