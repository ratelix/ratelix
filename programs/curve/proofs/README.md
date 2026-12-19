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

- The promises of `specs/Trace.antt`, `PaysOnly`, `LockedAtCalls` and `WholeAtCalls`, are not attempted yet.
- The refinement from `src/` to `step`.

Steps the checker may refuse: `omega` over products of two unknowns, which these proofs give it as facts and expect
it to read as atoms (`div_up_covers`, `bought_kept`, `sold_kept`, `covers_buy_back`). If it does not, each such step
becomes a chain of `mul-le-mul_left` and `≤` facts; no lemma is missing for it.
