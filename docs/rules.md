# Rules a machine enforces

Each rule below is one a program can decide, and the table names the check that decides it. Every one is to be shown
by tests, at evidence level E1. IDs are permanent: never renumbered and never handed to another rule, and a rule that
stops applying keeps its ID with text that starts "Withdrawn:". Checks are written as the code they inspect appears
([decision 002](decisions/002-checks-arrive-with-their-subjects.md)). The rules a reviewer judges instead are listed
at the end of [CONTRIBUTING.md](../CONTRIBUTING.md).

| ID | Rule | Enforced by |
|---|---|---|
| RX-01 | Whatever rule of `CONTRIBUTING.md` a machine can decide is decided by a check, and `CONTRIBUTING.md` names every rule it leaves to a reviewer. | Tests of the checks, and review |
| RX-02 | A tracked file is refused when its folder has no row in the table of `docs/design.md` that says who may use what. | Structure check |
| RX-03 | A Rust package is refused when it depends on, lists as a workspace member, or patches in a package from a folder its row does not allow. | Structure check |
| RX-04 | An AnTT file is judged by its project's mounts and a Rattle file by its crate's dependencies; a file whose dependencies cannot be read is refused. | Structure check |
| RX-05 | A project file may not name a path outside the repository, and a folder may mount the pinned Rattle only where its row names the part of Rattle involved. | Structure check |
| RX-06 | A browser script is refused outside `web/`, and `web/` may hold one at most. A shell script is refused outside `toolchain/` and `compiler/export/`, when a shebang runs anything but Bash, and when it lacks the line `set -euo pipefail`. | Structure check |
| RX-07 | `docs/records/trace.md` must equal what the trace check builds from the rules, the files of `docs/records/`, the citations in tests and proofs, and commit trailers. | Trace check |
| RX-08 | A record row in the wrong form, an ID used twice, and a citation of an ID that no record holds are refused. | Trace check |
| RX-09 | A citation inside a test counts only if that test is built and not skipped. | Trace check |
| RX-10 | From the commit after the one that adds `tools/check-all/src/commits.rs` on, a message outside the form in `CONTRIBUTING.md`, a merge commit, and a `wip:`, `fixup!` or `squash!` commit are refused, apart from the subject length of the published commits the check lists by ID, and a commit changing more than 200 lines draws a warning. | Commits check |
| RX-11 | A comment may not hold a marker `CONTRIBUTING.md` bans, a date, a local path, commented-out code, a rule ID outside tests and proofs, or more than three lines; no tracked text file may hold a ticket ID. | Comments check and tickets check |
| RX-12 | No entry of the list that `RATELIX_PRIVATE_WORDS` names may appear in a tracked file's path or text, a commit message, or a commit's author or committer, and no file ending `.local.md` is tracked; when the list cannot be read, the check reports itself skipped. | Private check |
| RX-13 | An entry is found even when other characters or line breaks fall between its letters and digits, and the check never prints the entry it found. | Private check |
| RX-14 | `tools/check-all` runs every check, reports each one as passed, failed or skipped, and succeeds only when all of them ran and passed. | `tools/check-all` |
| RX-15 | Each git command inside a check is shielded from outside influence: no replace refs, no grafts, no system or user configuration, and no git environment variables inherited from whoever called it. | Every check |
| RX-16 | Each Rust workspace commits the lint levels `CONTRIBUTING.md` sets, and clippy's limits of 60 lines and four parameters per function. | The Rust compiler and clippy, and review |
| RX-17 | Our AnTT files and project files contain no axiom, unfinished proof or enabled native extension unless a list in `tools/` permits it for that file. | Proofs check |
| RX-18 | Every tracked file of `spec/` is named in `docs/records/trusted.md`, by its own path or by a folder that contains it. | Trusted check |
| RX-19 | A contract's built init code or runtime code contains no `DELEGATECALL`, `CALLCODE`, `SELFDESTRUCT` or `CREATE`, and no opcode missing from the call table, as an instruction outside push data. | Opcodes check |
| RX-20 | Each contract package records the size of its init code and runtime code and the gas of each test case, and that record matches its latest build. | Measures check |
