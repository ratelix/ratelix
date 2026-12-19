# Contributing to Ratelix

Ratelix exists so that a BNB Smart Chain contract can be written in Rattle, have its promises proved, and then be
deployed and used: through a BSC model in AnTT, a Rattle-to-EVM compiler, contract libraries, and an off-chain kit. This
guide covers every change, by a person or a tool; read it before your first. Only a decision in `docs/decisions/` that
the owner has accepted can change it, and the same holds for `docs/design.md`. Words are defined in `docs/terms.md`,
machine-checked rules are numbered `RX-NN` in `docs/rules.md`, commands live in `docs/commands.md`, and contributions
come under the licence in `LICENSE`.

When aims conflict, the earlier wins: honest claims that stop where their evidence stops; a small, listed, readable set
of things taken on trust; files a capable newcomer understands in one pass; compact, gas-cheap bytecode; and only then
speed.

## Evidence levels

Whenever we say publicly what the compiler, a proof or a contract guarantees, we give the level:

| Level | What backs the claim |
|---|---|
| E0, not run | Nothing has executed yet |
| E1, tested | It ran, and a separately written implementation matched it on recorded inputs |
| E2, proved on the model | AnTT accepts the proof against our BSC model; the compiler is still only tested |
| E3, proved to the bytecode | The proof reaches the deployed bytes, trusting only what `docs/records/trusted.md` lists |

Gas is outside every proof. A run that exhausts it reverts with no effect, so "this never happens" survives. But "this
can always happen" is true only **given enough gas**, and the promise must say that in so many words.

## Where things go

BSC becomes a Rattle platform just as Linux is one ([decision 001](docs/decisions/001-bsc-as-a-rattle-platform.md)):
Rattle's guarantee takes a target, limits, a call table and a loader, and we supply BSC's. Past that port the compiler
knows nothing of BSC, and the model nothing of the compiler. `docs/design.md` says which folders each folder may use
(RX-02 to RX-05) and which interfaces are written, with examples, before the code on either side. Nothing of ours is
imported by `verify/` or `tools/`: the judges run contracts in BSC Geth's EVM and in reth-bsc's and decode bytecode with
those projects' code, never our opcode table, since a judge sharing code with its subject can only agree with it.

Contracts, `library/`, `kit/` and the compiler are Rattle (`.rt`), every promise stated in `requires`, `ensures` and
invariants rather than prose, and Rattle's `unsafe` confined to `library/bsc/src/raw`. The BSC model, specifications and
proofs are AnTT. Rust is only for the judges and checks in `verify/` and `tools/`, with `unsafe` forbidden, warnings and
`clippy::pedantic` denied, public items documented, and toolchain and lint levels committed (RX-16). Scripts are kept
minimal because nothing proves them: one browser script, the wallet glue in `web/`, and the Bash in `toolchain/` and
`compiler/export/` that fetches, builds and runs Rattle, which sets `set -euo pipefail` ([decision
005](docs/decisions/005-rattle-toolchain-and-patched-copy.md), RX-06). Hand-written MIR is allowed only for code
Rattle's compiler cannot yet build, with the reason beside it. Formatters own layout.

## Reuse and dependencies

Search Ratelix and the pinned Rattle before adding code, lemmas or test helpers, and explain any near-duplicate in your
hand-in. Prefer a standard library (Rattle's or Rust's), then code we have, then a little new code; adding a dependency
comes last and needs a decision naming its purpose, maintainers, licence, size and the alternative. A piece with one
user sits next to it; a second user means a separate commit moves it to the lowest layer both may use (beneath both
backends in `compiler/`, `library/bsc` for contracts, `library/abi` for what contracts share with the kit, one `kit/`
module, `theory/`, or one crate in `verify/` or `tools/`) and names it for its job. It then does one job, has its own
tests and no option nobody uses. Judges share nothing with the rest. Never copy and edit: duplicated logic is a bug
unless it straddles a trust boundary on purpose, as our encoder and the EVMs running its output do, and says so in its
first line. Each fact (opcode, precompile address, selector, storage slot, limit) lives once, as data with its source.

Rattle is used by import at one pinned commit and changed only by a few numbered patches, each with one concern and a
reason; copying a Rattle file needs a decision and keeps its licence header. Pin every tool, container image, crate and
dataset to an exact version and hash, commit lock files, and track the newest stable release (the newest main-branch
commit where there are no releases; pre-releases never count). A pin held back says why beside it and moves once the
reason lapses. Two clean builds yield the same bytes. Never copy anything whose licence is missing or forbids it, read
other projects' contracts for behaviour only, fetch test vectors at a pinned commit without committing them, and credit
Rattle wherever we use its work.

## Writing code

Each thing has one name everywhere; add new terms to `docs/terms.md` first. Functions are verbs, types and values nouns,
booleans questions, and units sit in the name or type (`wei`, `gas`, `bytes`, `block`). No vague names (`tmp`, `data`,
`misc`, `info`, `util`, `value2`, `helper`, `handler`, `manager`), no unlisted abbreviations, and short names only in
short scopes. A function orchestrates or computes one thing, takes at most four parameters (then a named struct), and
never takes a flag that changes its behaviour; it returns values rather than writing through arguments, exits early, and
nests three deep at most. Effects show in names or types: getters do not allocate, log or call out, and checks change
nothing. Quantities and identifiers get their own types (`Wei`, `Gas`, `Address`, `Offset`) instead of bare integers,
tuples, maps or strings across module boundaries; closed sets are enums matched without a catch-all; a type with an
invariant checks it when built and keeps its fields private; mutation stays local and visible; constants are named, with
unit and source. Each module boundary has one error type whose cases name what failed, on what input, and what the
caller can do; no error is swallowed or only logged. The pipeline passes data in one direction only. A trait, callback
or generic needs two implementations unless `docs/design.md` names it as a port or strategy, and the compiler and tools
stay single-threaded until a measurement says otherwise. A module owns one noun, lists public items first, and has a
public surface that fits a screen; tests sit beside the code, outside its length limit; a folder past twelve files is
split. Avoid mutable global state, singletons, service locators, deep trait trees, macros hiding control flow, `utils`
or `common` folders, switches for choices we can make once, single-user abstractions, and code kept just in case.

Comment only to give a reason the code cannot show (a limit, an ordering that matters, odd EVM behaviour, with a public
source), to argue that an `unsafe` block is sound, or as one doc line on a public item plus what callers must know.
Three lines at most; more goes in `docs/`. The one longer comment is the plain sentence beside an AnTT statement in
`spec/` or a `specs/` folder. Never restate the code, and never include ticket, milestone, review or fault
numbers, rule IDs, pointers to this repository's own documents or decisions, names of people or agents, dates, history,
`HACK`, `XXX`, `FIXME` or `TODO` (log a fault instead), disabled code, local paths, private notes, jokes or apologies.
Citing a BEP or EIP, a numbered section of a public specification or paper, or Rattle's source at the pinned commit is
fine when it is the reason. The comments check covers what a machine can see, and the tickets check refuses a ticket
ID in any tracked text file and in every commit message, since history cannot be cleaned (RX-11); reviewers read for
the rest.

## On-chain code

Several of these come from "The Power of Ten" by Gerard J. Holzmann (JPL, 2006); the rest are ours.

- No recursion on chain; AnTT recursion is structural or decreases a measure. Every loop has a bound in the source or
  the proof. No heap on chain except one named allocator a contract opts into; tools may allocate but turn oversized
  input away.
- A function stays within 60 lines and cyclomatic complexity 10 (15 by recorded exception), a file within 400 lines
  beside tables and proofs. Nothing is public without a user outside its module.
- Every assumption is explicit: `requires`, `ensures` and invariants in Rattle, a type or checked error in Rust. Each
  result is handled and each input validated where it enters. Rust outside tests has no `unwrap`, `expect`, `panic!` or
  `todo!`; on chain every way to stop has a name and the promise allows it.
- Only tables are generated, by a generator kept here and checked for staleness. Every language compiles warning-free at
  its strictest level.
- Arithmetic is exact: no silent overflow, no floating point near money, and the rounding direction is part of the name
  and the promise. Output never depends on time, paths, locale, hash order or thread order.
- **Forbidden opcodes:** `DELEGATECALL`, `CALLCODE`, `SELFDESTRUCT`, `CREATE`, and anything absent from the call table.
  The table has no rows for them, `library/bsc` offers none, and the opcodes check rejects built code that contains one
  (RX-19). A contract creates another only through `CREATE2`.
- Every outgoing call is hostile: it can fail and return, and it can re-enter first.

## Tests and proofs

Tests use the public surface, check one behaviour each, read as sentences (`rejects_a_transfer_above_the_balance`), take
a recorded seed, and never touch the clock or the network or depend on order. Pure transformations get property tests,
with arithmetic checked against a big-integer library. Bytecode, traces and other byte outputs are compared with golden
files that change only in a commit explaining why. A suite that lets a planted bug through is unfinished. Unit tests
take seconds; slow ones are marked and run at landing. Test code follows this guide but may panic.

Every built contract runs on the same recorded and generated inputs in both EVMs ([decision
004](docs/decisions/004-two-bsc-evms-as-judges.md)), and fails if either disagrees with the other or with the reference
run on success or revert, logs, storage writes or return data. From the first backend on, each contract package records
its init and runtime code sizes and every test case's gas, compared on each build (RX-20); a regression is a finding.
Optimize only once correct, with numbers before and after in the commit, and state the cost of anything that scales with
input.

State a theorem first, beside one plain sentence meaning the same, and have it reviewed before proving; if they
disagree, fix the formal statement. No claim rests on an axiom or an unfinished proof, which stays on branches marked
open (RX-17). Never weaken a statement or tighten a `requires` to get a proof through; report the open goal. Each
guarantee has a witness, a concrete run meeting every assumption, and mutants: edited contracts that must each fail for
a distinct reason, beside an innocent change at the same spot that must still prove. No proof assumes an external call
succeeds or does not re-enter. The model must permit anything BSC Geth or reth-bsc does, and a mismatch is a model
fault. All of `spec/`, and anything else trusted without proof, is listed with a reason in `docs/records/trusted.md`
(RX-18). Release verdicts come from a cache-free build, checked again by AnTT alone.

## Records and risks

`docs/records/` keeps `trusted.md`; `claims.md` (public claims with level and evidence); `exceptions.md` (rules set
aside: why, approved by whom, until when); `faults.md` (cause, the stage that ought to have caught it, the guard now in
place); `risks.md` (cause and control); and `trace.md`, which nobody edits: it is generated from these, `docs/rules.md`,
commit trailers, and citations in tests and proofs. A rule is shown by proof, test, analysis or review. IDs are `RX-01`
for a rule, `RK-01` for a risk, `EX-001` for an exception, `F-001` for a fault and three digits for a decision; none is
reused or renumbered, and a retired rule keeps its ID and opens with "Withdrawn:". The starting risks change only by
accepted decision, and `risks.md` quotes them exactly:

| ID | Risk |
|---|---|
| RK-01 | The bytecode behaves in a way its source does not, and value moves |
| RK-02 | A guarantee proved on our model fails on the real chain |
| RK-03 | A guarantee holds vacuously: no situation meets all its assumptions |
| RK-04 | What is deployed is not the bytecode that was proved |
| RK-05 | AnTT accepts a proof of a false statement |
| RK-06 | A reader believes a guarantee says more than it does |
| RK-07 | A dependency or build step is changed by someone outside the project |
| RK-08 | Private material gets into the repository or its history |

## Commits

The history should tell how the system came to be. A commit holds one idea (a subject needing "and" is two), builds,
passes its layer's checks so bisection works anywhere, and stays under 200 changed lines unless it holds only generated
output, lock files or a long proof. Moves, renames, reformatting and regeneration never share a commit with a change in
behaviour. Work goes in the order decision, rule, interface or statement, code with tests, proof, documents; a bug fix
carries its failing test and quotes the failure. History is linear: rebase and fast-forward, no merges, nothing
rewritten after landing, review fixes folded in first, and no `wip:`, `fixup!` or `squash!` commit ever lands. From the
commit after the one that adds the commits check on, that check enforces this shape and warns above 200 lines (RX-10).
Published history is never rewritten, so the two later commits whose subjects run long are listed in the check by ID.
A message looks like this:

    fix(abi): refuse calldata shorter than a selector

    Under four bytes of calldata hold no selector, and the decoder read past
    the end. Zero-filling was rejected: it calls a function nobody named.

    Rule: RX-31
    Evidence: verify/cases/short-calldata.jsonl

The subject is `type(scope): summary`: imperative, 72 characters at most, no final full stop. The type is one of
`build`, `chore`, `docs`, `feat`, `fix`, `perf`, `proof`, `refactor`, `spec`, `test` or `theory`; the scope uses
lowercase letters, digits and `-`, and names a folder or file (minus extension) the commit touches. The body, after a
blank line, is required: why, what else was weighed, what is still open; never a tour of the diff. Optional trailers
form the last paragraph, one per key, from `Rule`, `Risk`, `Evidence`, `Decision` and `Exception` only; values are IDs
separated by `, `, except `Evidence`, which lists paths present in the commit. Branches are named for their work
(`docs/foundation`), and an annotated tag such as `b1` closes each milestone with a summary of its review.

## Finishing a change

A change is done when its rule and records exist; it follows this guide or holds an accepted exception; its test was
watched failing before and passing after; every check passes from a clean tree without warnings; someone other than its
author approved it; the documents about it are accurate again on the same branch; and its evidence level is stated and
respected.

Write plain English in short sentences with the words of `docs/terms.md`. Documents describe the present, not how it
came about; numbers carry sources; evidence, not praise, speaks for our work. Everything here is public: private notes,
anyone's personal details, keys, tokens, machine names and local paths stay out of every file and commit message, and
`*.local.md` files are never tracked (RX-12, RX-13).

`tools/check-all` runs each check and reports it as passed, failed or skipped; a skip means the run did not pass
(RX-14). Checks arrive along with what they inspect ([decision
002](docs/decisions/002-checks-arrive-with-their-subjects.md)), and until one exists a reviewer reads for its rule.
`docs/rules.md` pairs each machine rule with its check, and the differential tests in `verify/` cover the two EVMs'
agreement. Reviewers judge the rest against this guide: pins at the latest stable release or saying why not, and each
trusted part's pin still at the listed version; what comments say and cite; and file and folder size, function limits
clippy cannot measure, layout, the exact wording of the risks, and where Rattle's `unsafe` appears, until a check takes
these over.
