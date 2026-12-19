# token

A fixed-supply BEP-20 for one launch, on `library/bsc`'s `bep20` core. `init` mints 10^9 tokens of 10^18 units to the
curve, and nothing mints again. The pool is the PancakeSwap V2 pair of this token and WBNB, computed in `init` by the
`CREATE2` rule. Until the curve calls `openPool()`, a transfer to the pool is refused, so nobody can seed the pair and
set its first price; once open, the pool never shuts and nothing is refused that a plain BEP-20 accepts.

| Selector | Function | Notes |
|---|---|---|
| `0xa9059cbb` | `transfer(address,uint256)` | refuses the pool while shut: `PoolNotOpen()` |
| `0x23b872dd` | `transferFrom(address,address,uint256)` | the same; an allowance of 2^256 - 1 is not spent down |
| `0x095ea7b3` | `approve(address,uint256)` | |
| `0xeb5797a4` | `openPool()` | the curve only (`NotCurve()`); a second call changes nothing |
| `0x70a08231`, `0xdd62ed3e`, `0x18160ddd` | `balanceOf`, `allowance`, `totalSupply` | |
| `0x06fdde03`, `0x95d89b41`, `0x313ce567` | `name`, `symbol`, `decimals` | a name up to 32 bytes, given to `init` as a word, left-aligned; it ends at its first zero byte |
| `0x16f0115b`, `0x6c1fc9c5` | `pool()`, `poolOpen()` | |

A transfer or approval that `bep20` refuses reverts with `Error(string)` and its reason, such as "insufficient
allowance". Malformed arguments revert with `BadInput()`, and an unknown selector with `UnknownSelector()`.

`init(curve, factory, wbnb, pairCodeHash, name, symbol)` takes three addresses and three 32-byte words. With no init
input, the token asks its deployer's `constructorArguments()` for them, which is how the launch factory
(`programs/launchpad`) deploys it: the init code is then the same for every launch, so the token's address depends
only on the salt, and the curve's address can be in its arguments while the token's is in the curve's.

## Promises

Evidence level E0: nothing here has run or been checked. The model is `specs/Model.antt`: the books, the steps a call
can take, and the books that calls can reach from `init`.

| Promise | Plain sentence |
|---|---|
| `FixedSupply` | After any calls, the balances add up to exactly 10^9 tokens, summed over any list of distinct addresses that includes every holder. |
| `NoHoneypot` | Given enough gas, a holder can always send up to their balance to any address, except to the pool before graduation. |
| `NoHoneypotFrom` | The same through an allowance: what both the balance and the allowance cover can always be moved. |
| `PoolShut` | While the pool is shut, every transfer to it is refused. |
| `OpensOnce` | Only the curve opens the pool, and once open it never shuts. |

In the code, `src/gate.rt` states the pool rule as `ensures` clauses on `may_receive` and `may_open`.

Balances and allowances live in `bep20`'s maps, at Keccak of the key and the slot. Once tied to storage, every
promise assumes `NoCollision`: Keccak gives distinct slots to the distinct keys a run hashes.

Witnesses, `specs/Witness.antt`: the curve sends 5 units to another address and the supply is kept over the two
holders; the same transfer to the pool is refused; the curve opens the pool and a stranger cannot.

## Open goals

None is checked; none is assumed. `proofs/README.md` lists the proofs written and what is still open.

- `proofs/Goals.antt` states each as a type to inhabit, for every set of terms: `fixed-supply`, `no-honeypot`,
  `no-honeypot-from`, `pool-shut`, `opens-once`.
- The goals Rattle generates for the `ensures` of `may_receive` and `may_open`.
- The refinement: each entry in `src/lib.rt` performs `step` on the books that `bep20` keeps in storage. It needs
  `bep20`'s model of its storage, which is not yet written.
- Every function that reaches the library's storage, event or call functions is `#[unconfined]`, as they are, with a
  `limited_to` naming the system calls it may make. The goals of each limit are open, and an unconfined `main` adds
  nothing to Rattle's theorem about a program: the promises rest on the clauses and specs above.
- Each promise has a twin in `twins/` that must fail, such as one that mints in `transfer`; the innocent edits
  beside them, which must still prove, are not written yet.

## Tests

`tests/cases.json`: the supply at `init`, transfers, allowances, the pool refused and then opened, refusals.
They expect `bep20::init` to log a `Transfer` from the zero address, as BEP-20 tokens do.
