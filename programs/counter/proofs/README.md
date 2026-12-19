# Proofs of the counter

Evidence level E0: AnTT has not checked any file here.

| File | What it holds |
|---|---|
| `Steps.antt` | How one more call keeps `CountsByOne`: a call that writes no slot and reads no count, a store of one more than the one value read, and any call while nothing is written |
| `Increment.antt` | The same steps from what `library/bsc` says each call was: the load of the count, the store of one more than the value it decoded to, and a log |

## CountsByOne

`always io` on `increment`, `read` and `main` asks that the calls so far meet `CountsByOne` after each system call.
`increment` and `read` require that no call came before them, which `main` meets: nothing before either makes a call.

- After `Slot::get`'s load: `counts_after_load`, from the request its `ensures io` names.
- After `Slot::set`'s store: `counts_after_store`. The value read is the stored word as a number below 2^128, since
  `Slot<u128>::get` reverts on a wider word; `next` gives one more; the word stored reads back as that number
  (`word_of_bytes-word_of`), and the word loaded as the number decoded (`word_of_bytes-number_of`).
- After `event::emit`'s log: `counts_after_log`.

The three are in the default tactic's rule set. Whether `auto` applies them to each generated goal, with the
`Appends` facts of the library's io clauses as premises, is unchecked; a goal it leaves takes one of them by hand.
Missing if the checker asks for it: that the own calls at each step are the calls `increment` made so far, which
follows from `requires io` and each callee's `is_next` by `append_assoc`.

## Twins

Each is applied with `git apply` from the repository's root and must fail. The innocent edit must still prove.

| Twin | Change | Innocent edit |
|---|---|---|
| `../twins/CountsByOne.patch` | stores the count twice: fails at the second store | `../twins/CountsByOne.innocent.patch`: renames `later` |
| `../twins/OtherSlot.patch` | also writes slot 1: fails there | the same |
| `../twins/WideCount.patch` | `Slot<u128>::get` keeps the low 128 bits again, so a stored 2^128 + 5 reads as 5 and 6 is stored: fails at the store | the same |
