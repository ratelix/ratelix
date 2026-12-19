# Proofs of the curve

Evidence level E0: AnTT has not checked any file here. Each proof is about the model, `specs/Model.antt`.

| Promise | Goal | Proof | Twin, which must fail |
|---|---|---|---|
| `FeeExact` | `fee-exact` | `Fees.antt`, `fee_exact` | `../twins/FeeExact.patch`: a sale's fee is on what the seller gets |
| `Solvent` | `solvent` | `Solvency.antt`, `curve_is_solvent` | `../twins/Solvent.patch`: a buy rounds the reserve it leaves down |
| `ClosedForever` | `closed-forever` | `Closed.antt`, `closed_forever` | `../twins/ClosedForever.patch`: a buy ignores closing |
| `BelowThreshold` | `below-threshold` | `Threshold.antt`, `below_threshold` | `../twins/BelowThreshold.patch`: graduation only above the threshold |
| `KeepsBooks` | `keeps-books` | `Books.antt`, `keeps_books` | `../twins/KeepsBooks.patch`: a sale's fee is kept twice |
| `GraduatesWhole` | `graduates-whole` | `Graduation.antt`, `graduates_whole` | `../twins/GraduatesWhole.patch`: LP tokens go to the fee address |
| `PaysOnlyAllowed` | `pays-only-allowed` | `Payments.antt`, `pays_only_allowed` | `../twins/PaysOnlyAllowed.patch`: graduation pays the pair directly |

Beside each twin, `../twins/NAME.innocent.patch` renames a local or reorders a record's fields in the same
definition, and must still prove.

`Outcomes.antt` gives the outcome of each accepted call and `accepted_as`, which the proofs share. `Rounding.antt`
holds the facts about `div_up` they rest on, and `div_up_by_remainder`: rounded up, a quotient is the floor plus one
exactly when something remains, which is how `product_over_up` computes it. Its generated `returns` goal needs that
lemma and the `ensures` of `library/bsc`'s `checked_mul`, `checked_div_floor`, `checked_rem` and `checked_add`.

`Solvent` rests on an invariant of every reachable book: it is closed, or no more is sold than is for sale and the
product of the reserves is at least `virtual_wei * virtual_tokens`. A buy keeps the product because the token reserve
it leaves is rounded up (`div_up_covers`), and a sale because the BNB reserve it leaves is rounded up and at most the
reserve before (`div_up_within`). Buying back all that was sold then pays at most what was raised
(`covers_buy_back`).

## Open

- The promises of `specs/Trace.antt`: see Trace promises below.
- The refinement from `src/` to `step`.

Steps the checker may refuse: `omega` over products of two unknowns, which these proofs give it as facts and expect
it to read as atoms (`div_up_covers`, `bought_kept`, `sold_kept`, `covers_buy_back`). If it does not, each such step
becomes a chain of `mul-le-mul_left` and `≤` facts; no lemma is missing for it.

## Trace promises

`Trace.antt` proves what an outgoing call adds to the trace, from `bsc::call`'s io clauses: at each of its system
calls and once it is done, the calls still pay only allowed addresses (`pays_calling`, `pays_called`) when its request
does, and they meet the lock, which it leaves clear (`locked_calling`, `settled_called`; `Settled` is the lock met and
clear). `pays_nothing` and `pays_its_target` discharge the request's side for a call with no BNB and for one to the
single allowed address. The `With` forms take the library's calls whose input is unnamed.

Not yet proved, each a missing piece rather than a hard one:

- `PaysOnly` on `buy`, `sell`, `claim_fees` and `graduate`. Their `always io` is about all calls so far, so each needs
  `requires io { specs.PaysOnly allowed io.old }`, or `main` an `always io` from which they start; then, at each
  step, `pays_past` with `pays_one` for a call that is no `call`, and the `With` lemmas for each outgoing one. Missing:
  io clauses on `env::caller`, `env::value`, `env::this`, `Terms::load`, `Book::load`, `Book::store`, the `u256` calls
  the book's arithmetic makes, `emit_trade`, `find_pair` and `calls::balance_of`; each says which calls it adds.
- `LockedAtCalls`: stated, but on no function's `always io` yet. It is `Settled` at the end of every function that
  finishes its calls, so `main`'s `always io { specs.Own specs.LockedAtCalls io.log }` with `Settled` in each
  callee's `ensures io` follows from `settled_quiet`, `settled_called_with` and `locked_calling_with`, once the io
  clauses above exist.
- `WholeAtCalls`: needs, beyond those, the refinement from `src/` to `step`, and a lemma that `stored_book` of the
  calls up to each outgoing call is the book `step` gives, since each entry stores its final book before its first
  outgoing call. Missing: `stored_book_after_store`, that `Book::store`'s four stores move `stored_book` to the book
  stored.

