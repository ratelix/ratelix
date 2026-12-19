# Trace format

Status: Proposed. Every program that writes a trace and every program that reads one follows this page. After the
lead freezes it, it changes only through an accepted [decision](decisions/README.md).

A trace describes one execution of EVM bytecode: where it started, what it did along the way, and the state it ended
in. Both judges in `verify/` write traces, BSC Geth and reth-bsc's EVM
([decision 004](decisions/004-two-bsc-evms-as-judges.md)), and a model of a contract may write them as well. Every
value has exactly one way to be written, so two runs behaved the same exactly when their trace files match in every
byte.

## What a run is

**One message, one frame.** The sender, an externally owned account, sends one message, either to an address or to
create a contract, with a given amount of gas for the frame it opens. The runner is handed a complete starting state
(the pre-state) together with a BSC fork, chain ID, block number and timestamp, and the trace records all of them.

**Not a transaction.** The bookkeeping of a transaction stays outside the run: intrinsic gas, checking and raising the
sender's nonce, the fee, the refund cap, the calldata floor price and the receipt. The two judges handle that
bookkeeping in different ways (decision 004), and the bytecode causes none of it. A case built from several
transactions, for example a deployment followed by calls, is several runs; each starts from the state the one before
it left, and their traces are written one after another.

**The same block for every judge.** The coinbase is the zero address. Base fee and gas price are 0, and opcode `0x44`
reads 0. The block gas limit is the run's `gas`. Every BSC fork up to and including the named one is on, and no fork
after it.

**Runs that are refused.** BSC Geth requires Hooke to begin strictly after Jenner, so a `hooke` run whose `time` is 0
is refused. A run is also refused if the sender has code or less wei than it sends, if `gas` exceeds 16,777,216, or
if the init code is longer than 49,152 bytes, since no real transaction could carry any of those. A runner that cannot
start a run at all, for example because it does not know the fork, writes no trace, explains why, and exits with a
nonzero status.

**Which judge wrote it** is kept in a separate record next to each stored trace, never in the trace: the judge's
name, version and source commit. If a stored trace changes after one of the judges is upgraded, that record shows the
cause.

## Inputs

A case is what the judges are given: a starting state and one or more runs. It is a JSON file named `*.json`, and
`verify/`'s `judge` command reads it. It uses the same values, written the same way, as the trace: amounts and counts
are decimal strings, and addresses, words and bytes are lowercase hex strings with `0x`.

The file is one object with exactly three members, in any order:

- `version`: `"1"`, the edition of this page.
- `state`: the pre-state, a list of accounts. Each account has exactly the members of a `before` line except `event`:
  `address`, `wei`, `nonce`, `code` and `slots`. No address is listed twice, no slot is listed twice, and no slot holds
  zero. The sender of every run is in it.
- `runs`: a list of at least one run. Each has exactly the members of the `run` line except `event` and `version`:
  `fork`, `chain`, `block`, `time`, `sender`, `op`, `target`, `wei`, `input` and `gas`. For a creation, `target` is the
  address the sender's nonce gives the new contract; a judge that finds another address there stops.

A member the list does not name, or one that is missing, makes the whole file invalid.

The first run starts from `state`. Each later run starts from the state the run before it left, as its judge left it,
with two adjustments that keep the judges comparable: accounts left empty are dropped, and the sender's nonce is the
one it started the run with, plus one after a creation. A case whose runs all agree is written as their traces, one
after another, in the order of `runs`.

This case calls a counter twice; its code adds one to slot 0:

```json
{
  "version": "1",
  "state": [
    {
      "address": "0x000000000000000000000000000000000000c0de",
      "wei": "0",
      "nonce": "1",
      "code": "0x5f546001015f5500",
      "slots": [
        {
          "key": "0x0000000000000000000000000000000000000000000000000000000000000000",
          "word": "0x0000000000000000000000000000000000000000000000000000000000000001"
        }
      ]
    },
    {
      "address": "0x00000000000000000000000000000000000a11ce",
      "wei": "1000000000000000000",
      "nonce": "0",
      "code": "0x",
      "slots": []
    }
  ],
  "runs": [
    {
      "fork": "hooke",
      "chain": "97",
      "block": "1",
      "time": "1800000000",
      "sender": "0x00000000000000000000000000000000000a11ce",
      "op": "call",
      "target": "0x000000000000000000000000000000000000c0de",
      "wei": "0",
      "input": "0x",
      "gas": "100000"
    },
    {
      "fork": "hooke",
      "chain": "97",
      "block": "2",
      "time": "1800000001",
      "sender": "0x00000000000000000000000000000000000a11ce",
      "op": "call",
      "target": "0x000000000000000000000000000000000000c0de",
      "wei": "0",
      "input": "0x",
      "gas": "100000"
    }
  ]
}
```

## Program cases

A contract's own test cases are a file `programs/<name>/tests/cases.json`, which `judge program` reads. Each case
deploys the contract fresh and sends its calls in order; the judges turn every deployment and call into one run, and
the case passes when both judges' traces match each other and every call does what its `expect` says. Gas is never
checked: every run gets 16,777,216 gas, on `hooke` at chain 56, so BSC mainnet's addresses keep their meaning.

The file is one object with `version` (`"1"`), `program` (the contract's name), `accounts`, `deploy` and `cases`, and
may have `about`, free text that every object here may carry and that nothing reads.

- `accounts` names addresses: `{"alice": "0x…"}`. Everything else refers to an account by its name. Every sender
  starts with 2^96 wei.
- `deploy` lists the contracts to put in place, in order. Each has `program`, whose built `<program>.init.hex` is the
  init code, `at`, the name of the account it lands at, `from`, and optionally `input`, appended to the init code,
  and `expect`. A creation cannot choose its address, so the init code and input run as the code of `at`, called by
  `from`, and the code it returns replaces them; when it does not return, the account is removed. Calls without `to`
  go to the last contract deployed.
- Each case has `name` and `calls`, and may have `deploy`, which replaces the file's list for this case; `storage`,
  slots set after deployment, as `{"<account>": {"<key>": "<word>"}}`; and `mainnet`, the names of accounts whose
  BSC mainnet code the case needs. A case whose `mainnet` accounts have no code in the accounts given to `judge
  program --state` is skipped.
- A call has `from` and `input`, and may have `to`, `wei` (decimal), `names` and `expect`. `names` names accounts by
  the words the call returns, in order, the low 20 bytes of each: a call to `predict` can name the contracts a launch
  is about to create.

Bytes (`input`, `output`, a log's `data` and each of its topics) are hex, or a list of parts joined in order. A part
is hex, `{"word": "<account>"}` (its address as a word), `{"uint": "<decimal>"}` (a word), `{"init": "<program>"}`
(its built init code) or `{"abi": [...]}`, an ABI tuple whose fields are parts of 32 bytes, or `{"bytes": <bytes>}`
for a dynamic `bytes`. Storage keys and words may be shorter than 32 bytes; they widen at the low end.

`expect` has `outcome`, `"returned"`, `"reverted"` or `"halted"`, and may have:

- `output`: the return or revert data;
- `logs`: every log of the called account that took effect, in order, each with `topics` and `data`;
- `storage`: every slot of the called account that changed, with its new word, zero when cleared;
- `balances`: every account whose wei changed, as `"+<decimal>"` or `"-<decimal>"`.

A member left out is not checked; a step with no `expect` must return. A member the lists above do not name, or a
required one missing, makes the file invalid. This file deploys the counter, and checks that it counts from 5 to 6:

```json
{
  "version": "1",
  "program": "counter",
  "accounts": {
    "counter": "0x000000000000000000000000000000000000c0de",
    "alice": "0x00000000000000000000000000000000000a11ce",
    "deployer": "0x000000000000000000000000000000000000de01"
  },
  "deploy": [{ "program": "counter", "at": "counter", "from": "deployer" }],
  "cases": [
    {
      "name": "starts_at_zero",
      "calls": [
        {
          "from": "alice",
          "input": "0x06661abd",
          "expect": { "outcome": "returned", "output": { "uint": "0" } }
        }
      ]
    },
    {
      "name": "counts_on_from_its_storage",
      "storage": { "counter": { "0x00": "0x05" } },
      "calls": [
        {
          "from": "alice",
          "input": "0xd09de08a",
          "expect": {
            "outcome": "returned",
            "logs": [
              {
                "topics": ["0x20d8a6f5a693f9d1d627a598e8820f7a55ee74c183aa8f1a30e8d4e8dd9a8d84"],
                "data": [{ "uint": "6" }]
              }
            ],
            "storage": { "0x00": "0x06" }
          }
        }
      ]
    }
  ]
}
```

## Line kinds

Each line of a trace holds one event, and the lines come in the order of this table.

| Event | How many | What it records |
|---|---|---|
| `run` | 1 | Fork, chain, block, sender, target or creation, wei sent, input and gas |
| `before` | 1 per account of the pre-state | An account as the run found it |
| `enter` | 0 or more | A frame opened by `CALL`, `CALLCODE`, `DELEGATECALL`, `STATICCALL`, `CREATE` or `CREATE2` |
| `emit` | 0 or more | A `LOG0` to `LOG4` that executed |
| `leave` | 1 per `enter` | How that frame closed, and its output |
| `end` | 1 | How the run's own frame closed, and its output |
| `after` | 1 per changed account, only when the run returned | An account as the run left it |
| `spent` | 1 | Gas used by the run's own frame, and its refund counter |

Ordering:

- `enter`, `emit` and `leave` appear in the order things executed. Frames nest: all that a frame at depth n+1 does
  falls between its `enter` and its `leave`, and a `leave` at some depth closes the most recent `enter` at that depth.
- `before` and `after` lines are sorted by address, lowest first.
- `spent` is always the final line. If the last line is anything else, the trace was cut short.
- If the run's frame did not return, there are no `after` lines: nothing changed.

## Members of each line

Every line is a single JSON object. It holds precisely the members listed for its event, in the listed order, and
`event` always comes first.

### `run`

Members: `event`, `version`, `fork`, `chain`, `block`, `time`, `sender`, `op`, `target`, `wei`, `input`, `gas`.

- `version` identifies this edition of the format and is `"1"`. A reader that finds any other version stops.
- `fork` is the BSC fork, spelled in lowercase as BSC Geth's `params/forks` names it: `"jenner"` or `"hooke"`. Any
  other value is refused.
- `chain`, `block` and `time` are what `CHAINID`, `NUMBER` and `TIMESTAMP` return; `time` is in seconds.
- `op` is `"call"` when the message goes to `target`, and `"create"` when it creates a contract. For a creation,
  `target` is the address the sender's nonce assigns to the new contract and `input` is the init code. Otherwise
  `input` is the calldata.
- `wei` is the value the message carries, and `gas` the gas the run's frame begins with.

### `before` and `after`

Members: `event`, `address`, `wei`, `nonce`, `code`, `slots`.

- `wei` is the balance, and `code` is always written in full, however long it is.
- `slots` lists every storage slot whose value is not zero, sorted by key, lowest first. Each is an object with the
  members `key` then `word`. A zero slot is omitted, because the EVM cannot distinguish it from a slot never used.
- An account that does not exist, or that the run deleted, is written with `wei` `"0"`, `nonce` `"0"`, `code` `"0x"`
  and `slots` `[]`.
- The `before` lines cover the entire pre-state, and the pre-state always contains the sender.
- The `after` lines cover every account other than the sender that the run left in a different condition from the
  one it found; a missing account counts as the empty account just described. The sender is excluded because it would
  show the transaction's nonce and fee, which the judges treat differently. Anything the run sent to the sender is
  visible in an `enter` line.

### `enter`

Members: `event`, `depth`, `op`, `caller`, `callee`, `wei`, `input`.

- `depth` is the depth of the frame being opened. The run's own frame has depth 1, so `enter` is always at depth 2 or
  more.
- `op` is the opening opcode in lowercase: `"call"`, `"callcode"`, `"delegatecall"`, `"staticcall"`, `"create"` or
  `"create2"`.
- `caller` is the account whose storage the calling frame works on. `callee` is the address whose code the new frame
  executes; for a creation, it is the new contract's address if the creation returned, and the zero address if not.
- `wei` is the value the call transfers, and is `"0"` for `delegatecall` and `staticcall`. `input` is the calldata,
  or the init code for a creation.
- A call to a precompile, or to an address without code, still opens a frame and gets its own `enter` and `leave`.

### `emit`

Members: `event`, `depth`, `address`, `topics`, `data`.

- `depth` is the depth of the frame that executed the `LOG`, and `address` is the account that owns the log.
- `topics` lists its 0 to 4 topics in order, and `data` is the log's data.
- Every `LOG` that executed is present, including one inside a frame that reverts later; that frame's `leave` shows
  the revert. A `LOG` that failed, from lack of gas or because it ran under `STATICCALL`, is absent.

### `leave` and `end`

Members of `leave`: `event`, `depth`, `outcome`, `output`, `gas`. Members of `end`: `event`, `outcome`, `output`.

- `outcome` is `"returned"` if the frame stopped or returned, `"reverted"` if it executed `REVERT`, and `"halted"` on
  any other failure: out of gas, an invalid opcode or jump destination, a stack fault, a state change under
  `STATICCALL`, the depth limit, or not enough balance for the value sent.
- `output` is the return data when the frame returned (for a creation, the deployed code), the revert data when it
  reverted, and `"0x"` when it halted.
- The `gas` of a `leave` line is the gas that frame used, refunds not subtracted. `end` has no gas member; `spent`
  holds it instead.
- A run returned exactly when the `outcome` of `end` is `"returned"`.

### `spent`

Members: `event`, `gas`, `refund`.

- `gas` is the gas the run's own frame used, with no refunds subtracted and no intrinsic gas included.
- `refund` is the refund counter at the moment the run's frame closes, before any cap is applied, or `"0"` if the run
  did not return.

## How values are written

| Value | Written as | Example |
|---|---|---|
| Amount or count: `wei`, `nonce`, `gas`, `refund`, `chain`, `block`, `time`, `depth` | JSON string of decimal digits; no sign, no leading zero | `"0"`, `"1000000000000000000"` |
| Address | JSON string: `0x` then 40 lowercase hex digits | `"0x0000000000000000000000000000000000000071"` |
| Word: slot key, slot word, topic | JSON string: `0x` then 64 lowercase hex digits | `"0x000000000000000000000000000000000000000000000000000000000000000a"` |
| Byte string: `code`, `input`, `data`, `output` | JSON string: `0x` then two lowercase hex digits per byte; `"0x"` if empty | `"0xa9059cbb"` |
| Event names, ops, outcomes, forks | JSON string | `"returned"` |

Why these choices:

- **Strings, never JSON numbers.** Many JSON parsers store a number as a 64-bit float, and RFC 8259 (section 6) only
  guarantees that integers survive exactly when they lie between -(2^53)+1 and 2^53-1, while EVM amounts reach
  2^256-1. Amounts are therefore decimal strings, and a trace never contains a number, `null`, or any form missing
  from the table.
- **A 256-bit value is written according to its role.** Amounts and counts, such as a balance or the wei a call
  transfers, are decimal, because they are quantities. What the EVM stores in a slot or puts into a log is a
  fixed-width hex word, because it is the bytes `SLOAD` and `LOG` deal in. A balance kept in storage is still a word:
  the EVM has no idea what a slot means.
- **Hex is lowercase with a `0x` prefix,** the way Ethereum's JSON-RPC writes data. EIP-55 checksums are not used,
  since mixed case would give one address two spellings. Addresses and words keep their leading zeros, so each kind
  has a fixed length and sorting the strings sorts the values.

On the byte level: each object is written compactly, with no whitespace outside strings. After every object, the
last one too, comes a single U+000A line feed; there are no carriage returns, empty lines or byte-order mark. Files are
plain ASCII and named `*.jsonl`. Strings contain only letters, digits and `_`, so escaping is never needed.

## Deliberately absent

- Any clock reading, file paths, machine and user names, and the identity of the judge that wrote the trace.
- Steps: program counter, stack, memory, per-opcode gas. Both judges expose them and both adapters read them, but two
  programs that achieve the same effect with different instructions must produce equal traces.
- The transaction: hash, signature, intrinsic gas, nonce check and increment, fee, refund cap, receipt, bloom filter,
  state root.
- Why a frame halted. BSC Geth and revm name these failures differently, and `"halted"` is the only thing they share.
- Whether accounts and slots were warm or cold, and access lists; these are visible only through gas.
- Transient storage, which disappears when the transaction ends.
- Accounts that were only read, and slots that hold zero.
- Any ordering that a hash map would produce. Each list follows the order stated on this page.

## Two judges, one format

Each judge describes a run in its own way. Each judge's adapter converts that into this format, and the two adapters
share no code. Decision 004 lists the commands and types.

| Item | reth-bsc's `BscEvm` | BSC Geth's `evm run` |
|---|---|---|
| Scope | A full transaction | The frame alone |
| `spent` | The top frame's gas when it closes, from the inspector, not the transaction's gas used | The top frame's closing line (`gasUsed`) and its last step (`refund`) |
| Starting gas | Transaction gas limit set to the run's `gas` plus revm's intrinsic gas | `--gas` set to the run's `gas` |
| Depth | Journal depth 0 is depth 1 | Steps already count from depth 1 |
| `enter` | Inspector hooks `call` and `create` | The step of a call or create opcode: its stack and memory |
| `leave` | Inspector hooks `call_end` and `create_end` | The closing line each frame prints |
| `emit` | Inspector hook `log` | The step of a `LOG` opcode, dropped when the following line reports that it failed |
| `outcome` | revm's result: success, `Revert`, anything else | The closing line's error: empty, `execution reverted`, anything else |
| Created address | The address in the create outcome | The top of the parent's stack at its next step |
| `after` | revm's final state laid over the pre-state | The state printed by `--dump` |
| Sender's nonce | Raised by the transaction | Unchanged by a call, raised by a creation |

The sender has no `after` line because of that final row.

## Comparing with a smaller model

Identical files mean identical runs. When a model omits something, both traces drop the same lines first and are then
compared. Each line starts with `{"event":"<name>"`, so a line's kind can be told from its first bytes.

- For a model without gas: remove `spent`, and the `gas` member of every `leave`.
- For a model of the run's own frame only, such as the model of a single contract: keep `enter` and `leave` at depth
  2 and `emit` at depth 1, and remove all other `enter`, `leave` and `emit` lines.

## Examples

The addresses, numbers and bytes here are made up to show the shape of each event; the traces stored in `verify/` are
the evidence. First, a token moves 10 units from the sender to another account:

```
{"event":"run","version":"1","fork":"hooke","chain":"97","block":"1","time":"1800000000","sender":"0x00000000000000000000000000000000000a11ce","op":"call","target":"0x000000000000000000000000000000000000c0de","wei":"0","input":"0xa9059cbb0000000000000000000000000000000000000000000000000000000000000b0b000000000000000000000000000000000000000000000000000000000000000a","gas":"100000"}
{"event":"before","address":"0x000000000000000000000000000000000000c0de","wei":"0","nonce":"1","code":"0x6080604052348015600e575f5ffd5b50","slots":[{"key":"0x1f4c1e6b1d3b2f0a9e8c7d6b5a4938271605f4e3d2c1b0a99887766554433221","word":"0x00000000000000000000000000000000000000000000000000000000000003e8"}]}
{"event":"before","address":"0x00000000000000000000000000000000000a11ce","wei":"1000000000000000000","nonce":"0","code":"0x","slots":[]}
{"event":"emit","depth":"1","address":"0x000000000000000000000000000000000000c0de","topics":["0xddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef","0x00000000000000000000000000000000000000000000000000000000000a11ce","0x0000000000000000000000000000000000000000000000000000000000000b0b"],"data":"0x000000000000000000000000000000000000000000000000000000000000000a"}
{"event":"end","outcome":"returned","output":"0x0000000000000000000000000000000000000000000000000000000000000001"}
{"event":"after","address":"0x000000000000000000000000000000000000c0de","wei":"0","nonce":"1","code":"0x6080604052348015600e575f5ffd5b50","slots":[{"key":"0x1f4c1e6b1d3b2f0a9e8c7d6b5a4938271605f4e3d2c1b0a99887766554433221","word":"0x00000000000000000000000000000000000000000000000000000000000003de"},{"key":"0x7a2d4e9c0b1f3e5d7c9a8b6f4e2d0c1b3a5f7e9d8c6b4a2f0e1d3c5b7a9f8e6d","word":"0x000000000000000000000000000000000000000000000000000000000000000a"}]}
{"event":"spent","gas":"29563","refund":"0"}
```

Next, a contract sends bytes through the identity precompile, pays 5 wei, creates a contract, and finally reverts with
an error of its own, so there are no `after` lines:

```
{"event":"enter","depth":"2","op":"staticcall","caller":"0x000000000000000000000000000000000000c0de","callee":"0x0000000000000000000000000000000000000004","wei":"0","input":"0x68656c6c6f"}
{"event":"leave","depth":"2","outcome":"returned","output":"0x68656c6c6f","gas":"18"}
{"event":"enter","depth":"2","op":"call","caller":"0x000000000000000000000000000000000000c0de","callee":"0x0000000000000000000000000000000000000b0b","wei":"5","input":"0x"}
{"event":"leave","depth":"2","outcome":"returned","output":"0x","gas":"0"}
{"event":"enter","depth":"2","op":"create2","caller":"0x000000000000000000000000000000000000c0de","callee":"0x5b2f8d3e1a7c9046b8e2d1f3a5c7e9b0d2f4a6c8","wei":"0","input":"0x6001600c60003960016000f300"}
{"event":"leave","depth":"2","outcome":"returned","output":"0x00","gas":"32051"}
{"event":"end","outcome":"reverted","output":"0x82b42900"}
{"event":"spent","gas":"36172","refund":"0"}
```

Last, separate fragments: a run that halts, an `emit` with no topics, and an account the run deleted:

```
{"event":"end","outcome":"halted","output":"0x"}
{"event":"spent","gas":"100000","refund":"0"}
{"event":"emit","depth":"2","address":"0x5b2f8d3e1a7c9046b8e2d1f3a5c7e9b0d2f4a6c8","topics":[],"data":"0x"}
{"event":"after","address":"0x5b2f8d3e1a7c9046b8e2d1f3a5c7e9b0d2f4a6c8","wei":"0","nonce":"0","code":"0x","slots":[]}
```

## Sources

- [Decision 004](decisions/004-two-bsc-evms-as-judges.md): the judges, and how each is driven.
- BSC Geth v1.8.3, `github.com/bnb-chain/bsc` at `51bc0a1158d93e30c02113d188dab676c4dd1c7f`: `params/config.go`
  (`CheckConfigForkOrder`: Hooke strictly after Jenner; `IsJenner`, `IsHooke` and `Rules`: BSC's forks need a Parlia
  config); `params/forks/forks.go` (fork names); `core/vm/runtime/runtime.go` (`Call` and `Create` run one frame and
  no transaction); `cmd/evm/runner.go` (`--prestate`, `--gas`, `--dump`, the block gas limit);
  `eth/tracers/logger/logger_json.go` and `gen_structlog.go` (step lines, and the line each frame prints as it closes).
- reth-bsc v1.0.1, `github.com/bnb-chain/reth-bsc` at `287abd0dab34405869de8159277fe3038e5013d5`:
  `src/evm/api/mod.rs` and `src/evm/api/exec.rs` (`BscEvm`); `src/evm/handler.rs` (fee, gas limit check).
- `revm-inspector` 43.0.3 from crates.io, git `6b2e655b91f21c3a21770bed78def5b379ed1d17`: `src/inspector.rs` (hooks
  `call`, `call_end`, `create`, `create_end` and `log`).
- Ethereum JSON-RPC specification, `github.com/ethereum/execution-apis`, `src/schemas/base-types.yaml` (hex data with
  `0x`); EIP-55 (checksum, left out); EIP-161 (an empty account does not exist); EIP-3860 (49,152 bytes of init code);
  EIP-7825 (16,777,216 gas per transaction).
- RFC 8259, section 6: the JSON standard's limits on numbers.
