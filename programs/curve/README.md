# curve

A bonding curve for one launch token. It sells along a constant product on virtual reserves, charges 1% on every trade,
and graduates into the PancakeSwap V2 pair of the token and WBNB in the buy that brings the BNB raised to the threshold.

| Selector | Function | Effect |
|---|---|---|
| `0xd96a094a` | `buy(uint256 minTokens)`, payable | buys with the BNB attached; graduates if the threshold is reached |
| `0xd79875eb` | `sell(uint256 tokens, uint256 minWei)` | takes the tokens by `transferFrom`, pays the seller |
| `0xd294f093` | `claimFees()` | pays every fee owed to the fee address; anyone may call it |
| `0x4beb394c`, `0xa64190c4` | `quoteBuy(uint256)`, `quoteSell(uint256)` | what a buy or sale would give now |
| `0x75172a8b`, `0xe7c2b772`, `0x326e7a85` | `reserves()`, `graduated()`, `feesOwed()` | |

`init(token, feeTo, factory, wbnb, pairCodeHash, virtualWei, virtualTokens, saleTokens, thresholdWei)`. With no init
input, the curve asks its deployer's `constructorArguments()` for them, as the launch factory has it do. The pair's
address is computed here by the `CREATE2` rule and never changes.

## Prices and rounding

With reserves `x = virtualWei + raised` and `y = virtualTokens - sold`, and `⌈a/b⌉` rounding up:

- buy of `p` wei: fee `⌊p/100⌋`; tokens out `y - ⌈x·y / (x + p - fee)⌉`;
- sale of `t` tokens: gross `x - ⌈x·y / (y + t)⌉`; fee `⌊gross/100⌋`; the seller gets `gross - fee`.

Each new reserve is rounded up, so the trader gets the rounding down and `x·y` never falls. That is why buying back
every token sold never pays more than `raised`. A buy past `saleTokens` is refused, not part-filled: a refund would
send BNB to a buyer. `init` refuses terms whose tokens for sale cannot reach the threshold.

## Graduation

In the buy that reaches the threshold, the curve stores a closed book before any outgoing call, then: finds or creates
the pair (it must be the address from `init`), opens the token's pool, moves all its tokens to the pair, wraps the BNB
raised as WBNB and moves it to the pair, and calls `mint` with the dead address as the LP holder. Fees owed stay
claimable.

## Promises

Evidence level E0: nothing here has run or been checked. `specs/Model.antt` holds the curve as a state machine;
`specs/Trace.antt` holds what the system calls of a run promise.

| Promise | Plain sentence |
|---|---|
| `FeeExact` | Each buy and sale adds exactly 1% of the BNB it trades, rounded down, to what the fee address is owed; a claim pays exactly that, to the fee address only. No call changes the rate or the fee address. |
| `Solvent` | While trading, the BNB kept for buy-backs is at least what buying back every token sold would pay. |
| `KeepsBooks` | On every call, BNB kept plus BNB paid in equals BNB kept after plus BNB sent out. |
| `PaysOnlyAllowed` | BNB leaves only to a seller, to the fee address, or at graduation into WBNB that goes to the pair. |
| `BelowThreshold` | A curve still trading is below its threshold, so it graduates in the very buy that reaches it. |
| `GraduatesWhole` | That buy moves every wei raised to the pair, the LP tokens to the dead address, and closes the curve. |
| `ClosedForever` | After graduation every trade is refused. |
| `PaysOnly` (trace) | Every call carrying BNB goes to one of the addresses the entry names. |
| `LockedAtCalls` (trace) | Every outgoing call is made with the re-entry lock set. |
| `WholeAtCalls` (trace) | From a reachable book, the book in storage at each outgoing call is reachable too, so `Solvent` and `KeepsBooks` hold there. |

Not a honeypot is the token's promise (`programs/token`). The curve keeps no maps, so no promise here assumes anything
about Keccak.

Witnesses, `specs/Witness.antt`: a buy, a sale back that stays solvent, a buy that graduates, and a refused buy after.

## Open goals

None is checked; none is assumed. `proofs/README.md` lists the proofs written and what is still open.

- `proofs/Goals.antt`: `fee-exact`, `solvent`, `keeps-books`, `pays-only-allowed`, `below-threshold`,
  `graduates-whole`, `closed-forever`, `whole-at-calls`.
- The goals Rattle generates for the `ensures` of `fee_of`, `product_over_up`, `tokens_out`, `wei_out`, `reserves`,
  `quote_buy`, `quote_sell`, `is_due`, `closed`, `is_sound`, and for `always io` on `buy`, `sell`, `claim_fees` and
  `graduate`.
- The refinement: each entry performs `step` on the book in storage. It needs `library/bsc`'s storage model.
- Every function that reaches the library's storage, event or call functions is `#[unconfined]`, as they are, with a
  `limited_to` naming the system calls it may make. The goals of each limit are open, and an unconfined `main` adds
  nothing to Rattle's theorem about a program: the promises rest on the clauses and specs above.
- Each promise with a written proof has a twin in `twins/` that must fail; the innocent edits beside them, which
  must still prove, are not written yet.

## Tests

`tests/cases.json`: buys, a refused minimum, a refused buy past the sale, a sale back, fee claims, BNB refused on a
non-payable call, refused terms, and a graduation with the pair's balances after.
