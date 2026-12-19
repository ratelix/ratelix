# 002: The repository's checks are written here, in Rust, each one as soon as the thing it checks exists

## Context

[CONTRIBUTING.md](../../CONTRIBUTING.md) lists twenty rules, RX-01 to RX-20 (detailed in [rules.md](../rules.md)),
that machine checks are meant to enforce, and `tools/check-all` is meant to run every one of them. None of these
checks has been written.

The rules are not all equally urgent. Some protect against damage that can never be repaired: pushed history is
never rewritten, so a private word or a ticket ID that lands in a commit is public for good (risk RK-08 in
CONTRIBUTING.md). Others have nothing to look at yet: no `spec/`,
no AnTT file, no record under `docs/records/`, no built contract.

Two constraints from CONTRIBUTING.md shape the answer. Rust is allowed only in `verify/` and `tools/`, and neither
may use anything of ours (see [design.md](../design.md)). Scripts are the one browser script in `web/` and
the Bash that builds Rattle ([decision 005](005-rattle-toolchain-and-patched-copy.md)), so checks are not scripts.

Sources: the sections Architecture in brief, Languages, Dependencies and licences, Commits and Enforcement of
CONTRIBUTING.md, and [rules.md](../rules.md), both in this repository.

## Decision

Options weighed:

1. **All checks at once.** The nine checks (layers, trace, commits, comments, private, proofs, trusted, opcodes,
   measures) and `check-all`, all in Rust in `tools/`, before anything else proceeds. It is the biggest single job of
   this milestone, and much of it targets rules whose subject is missing, so the tests would run on invented trees and
   the designs would be guesses. The trace, opcode and measure checks would be written against formats that are not
   frozen yet (the trace format, the contract package, the records) and rewritten once those settle.
2. **Each check when its subject appears.** Write now `check-all` and the four checks whose subjects exist already and
   whose mistakes are permanent or become expensive: private (RX-12, RX-13), comments (RX-11), commits (RX-10) and
   layers (RX-02 to RX-06), along with the common git rule (RX-15) and lint levels (RX-16). Write each of the rest
   in the branch that first brings its subject into being: the trace check with the first record, proofs with the
   first AnTT file, trusted with `spec/`, opcodes and measures with the first built contract. Four checks and
   `check-all` now, the others spread over the work that calls for them. The danger is that a later branch forgets
   its check; CONTRIBUTING.md names every rule a reviewer still reads by hand, and the reviewer turns such a branch
   away.
3. **No checks before a later milestone.** Reviewers read every rule by hand in the meantime. Free today, but a private
   word or ticket ID pushed before the checks arrive stays public forever, and folder-rule breaches pile up in code
   that later has to move.
4. **Existing third-party tools.** Generic commit-message linters and secret scanners are available. Each one is a new
   dependency and needs its own decision. None of them understands our folder table, our records or EVM bytecode, so
   our own checks would be needed anyway, and tools on other runtimes bring scripts that are not allowed outside
   `web/`.

**Recommended: option 2**, starting now with `check-all` and the private, comments, commits and layers checks. The
guards go first where an error cannot be taken back, and every other check is written against something real instead
of a guess. The choice is the owner's, and no Rust is written here before it is made.

## Consequences

- `check-all` will pass while some rules still have no check behind them. CONTRIBUTING.md has to keep naming the rules
  a reviewer reads, and every later branch that brings a subject into being carries that subject's check.
- RX-07 to RX-09 and RX-17 to RX-20 stay at evidence level E0 until their checks land.

Reopen this if the first four checks take longer than one milestone, or if a rule left to reviewers is broken in a
commit that lands, which would argue for writing that rule's check immediately.

## Status

Proposed.
