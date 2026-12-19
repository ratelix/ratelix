# Proofs of the counter

Evidence level E0: AnTT has not checked any file here.

| File | What it holds |
|---|---|
| `Steps.antt` | How one more call keeps `CountsByOne`: a call that touches no count, a store of one more than the one value read, and any call while nothing is written |
| `WideCount.antt` | A run that reads 2^128 + 5 from the count and stores 6, which `increment` can make, and which breaks `CountsByOne` |

## CountsByOne: open, and false of the code as it stands

`always io` on `increment`, `read` and `main` asks that the calls so far meet `CountsByOne` after each system call.
Three things stand in the way.

1. `Slot<u128>::get` keeps the low 128 bits of the word it reads, and the model leaves storage from before a call
   unknown, so `WideCount.antt` is a run of `increment` that breaks the promise. Either the count is read as a full
   word and a value above `LARGEST` refused, or the promise rests on an invariant across transactions that slot 0
   stays below 2^128. That choice changes the contract or the promise, so it is not made here.
2. `Slot::get`, `Slot::set` and `event::emit` in `library/bsc` have `ensures` clauses but no `always io` and no
   `ensures io`. A callee without `always io` may make any call, so each of the goals they raise in `increment` knows
   nothing of the exchange the call added. Missing, on each: `always io` saying its own calls are the one exchange its
   `ensures` names, and `ensures io` saying `io.new ≡ io.old ++ [ that exchange ]`. Each answer is then one lemma of
   `Steps.antt`: `counts_unwritten` after the load, `counts_past_store` after the store, `counts_past_other` after
   the log.
3. Two lemmas on words: `word_of_bytes (word_of n) ≡ n` for `n < 2 ^ 256`, which reads the stored value back from
   `Stored`'s word, and `word_of_bytes bytes ≡ number_of bytes`, which says that `spec/evm`'s big-endian reader
   and Rattle's `of_big_endian`, which `library/abi` uses, agree.

The statement is also weaker than its sentence: it says nothing of slots other than 0, though the sentence says every
other slot is left alone. A twin that writes slot 1 as well would still prove.

## Twins

`../twins/CountsByOne.patch` stores the count twice and must fail at the second store. Applied with `git apply` from
the repository's root. The innocent edit beside it, which must still prove, is not written yet.
