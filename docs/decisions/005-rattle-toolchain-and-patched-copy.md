# 005: Rattle is built from one pinned commit, on a copy, by Bash scripts in `toolchain/` and `compiler/export/`

## Context

Every contract goes through Rattle's compiler and every proof through AnTT, so how Rattle is fetched, changed and built
decides what our evidence rests on (RK-04, RK-07). Rattle builds only on x86-64 Linux (`rattle/README.md`,
Limitations, at the pin), and its build is shell: `rattle/bootstrap.sh` builds AnTT and the compiler in five stages,
`rattle/reference/stage0/stage0.sh` runs the front end, and `rattle/bootstrap/modules.sh` holds the shell functions
that evaluate AnTT terms. A step of ours that runs Rattle's step from MIR to words has to call those scripts and source
that file.

Two folders already hold shell scripts. `toolchain/` has `fetch-rattle`, `build-antt`, `build-rattle`, `run-antt` and
`build-contract`, with `lib.sh` for what they share. `compiler/export/` has `export.sh`, which runs stage0 and the words
step over a contract, and `front-only.sh`, which stands in for `antt` so that stage0 stops once the MIR is made. RX-06
refuses a shell script anywhere but `web/`, so the structure check fails on all of them.

## Decision

Options weighed:

| Option | What it costs, and the risk |
|---|---|
| Keep RX-06 and rewrite the scripts in Rust under `tools/` | `tools/` is for checks and uses nothing of ours. Rust cannot source `modules.sh`, so its functions would be copied from Rattle and drift from the pin |
| Write the scripts in Rattle | Rattle's compiler is what they build, so it does not exist yet when they run |
| Allow Bash in exactly the two folders that drive Rattle | Shell that nothing proves; kept small, strict and checked |

**Chosen:** shell scripts are allowed in `toolchain/` and `compiler/export/`, and nowhere else. Each is Bash and sets
`set -euo pipefail`, so an unset variable, a failed command or a failed stage of a pipe stops it. A script takes its
paths as arguments, writes its outputs outside the repository, and runs every git command without system or user
configuration, replace refs or grafts.

How Rattle is held:

- `toolchain/rattle.rev` names Rattle's repository, the commit, and the SHA-256 of that commit's `git archive` tar,
  since a commit ID alone rests on SHA-1. Every script checks the checkout it is given against the pin.
- The fetched checkout is never written to. `build-rattle` clones it to a copy outside the repository and bootstraps
  there, because the bootstrap writes into its own tree.
- Rattle is changed only by numbered patches in `toolchain/patches/`, each with one concern and its reason, applied in
  order to that copy and never to the fetched checkout. There are none yet.
- Every step runs in a `linux/amd64` container built from `toolchain/Dockerfile`: Debian 13 slim pinned by digest,
  packages from one day of `snapshot.debian.org`, and rustup and Bazel at exact versions checked by SHA-256.

## Consequences

- The scripts are outside every proof and test of ours; the build they produce is judged by its output, in both EVMs.
- Moving the pin means a new tree hash, a full bootstrap of four to six hours, and every patch applied again or
  dropped.
- The structure check refuses a shell script outside the two folders, a shebang that does not run Bash, and a script
  without `set -euo pipefail`.

What would reopen the choice:

- Rattle shipping its compiler as a release that runs without its shell bootstrap.
- A script in either folder growing past what a reader follows in one pass, or needing a second language.
- A patch that cannot be applied to a new pin.

## Status

Proposed.
