# Proofs of the token

Evidence level E0: AnTT has not checked any file here. Each proof is about the model, `specs/Model.antt`.

| Promise | Goal | Proof | Twin, which must fail |
|---|---|---|---|
| `FixedSupply` | `fixed-supply` | `Supply.antt`, `fixed_supply` | `../twins/FixedSupply.patch`: a transfer mints one unit |
| `NoHoneypot` | `no-honeypot` | `Honeypot.antt`, `no_honeypot` | `../twins/NoHoneypot.patch`: the whole balance can't be sent |

`FixedSupply` goes by induction on `Reachable`. A transfer keeps the sum over a list of distinct addresses that holds
both of its ends (`sum_moved`), and a list that covers the books after a transfer, widened to hold both ends
(`widen`), covers the books before (`covers_before`). `NoHoneypot` needs no induction: the two assumptions make the
transfer's test true.

## Open

- `NoHoneypotFrom`, `PoolShut` and `OpensOnce` are not attempted yet. None needs a lemma that is missing.
- The refinement from `src/lib.rt` to `step`, which needs a model of `bep20`'s storage.
- The innocent edits beside each twin, which must still prove.

Steps the checker may refuse, each one line to fix: `omega` reading `with_value` and `sum_over` as the same unknowns
in the goal and in its facts (`sum_without`, `sum_with`, `sum_moved`), and unification through `step` in `took`.
