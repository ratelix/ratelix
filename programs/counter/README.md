# counter

The smallest contract: `increment()` adds one to a stored count and logs `Incremented(uint256)`, and `count()` returns
it. It is the first contract the backend compiles, and its witness.

| Selector | Function | Effect |
|---|---|---|
| `0xd09de08a` | `increment()` | count + 1 in slot 0; reverts `Overflow()` at 2^128 - 1 |
| `0x06661abd` | `count()` | returns the count as `uint256` |

Any other calldata reverts with `UnknownSelector()` (`0xdc66f673`).

## Promises

Evidence level E0: nothing here has run or been checked.

| Promise | Plain sentence | Where |
|---|---|---|
| `CountsByOne` | In one call, the count is either not written, or written once to one more than the one value read from it. | `specs/Trace.antt`, claimed by `always io` on `main`, `increment`, `read` |
| `next` | Below 2^128 - 1 the next count is the count plus one; at 2^128 - 1 there is none. | `ensures` of `next` in `src/lib.rt` |

Witness: `specs/Witness.antt` gives a run that reads 41 and writes 42 and meets `CountsByOne`.

## Open goals

All are open; none is assumed. `proofs/README.md` says what stops `CountsByOne`, and shows a run of `increment`
that breaks it.

- The goals Rattle generates for `next` (its `ensures`), and for `always io` on `increment`, `read` and `main`.
  They rest on the `io` clauses of `library/bsc`'s `Slot::get`, `Slot::set` and `event::emit`, which are not yet
  written.
- Across transactions: given that `sload` returns what the last `sstore` wrote (the model in `spec/bsc`), the count
  after n successful increments is n. Stated once the model's storage lands.
- Every function that reaches the library's storage, event or call functions is `#[unconfined]`, as they are, with a
  `limited_to` naming the system calls it may make. The goals of each limit are open, and an unconfined `main` adds
  nothing to Rattle's theorem about a program: the promises rest on the clauses and specs above.
- One twin, in `twins/`, stores the count twice. A twin that writes another slot would still prove, since the
  statement says nothing of other slots.

## Tests

`tests/cases.json`: call sequences with their expected return data, logs and storage, for the judges.
