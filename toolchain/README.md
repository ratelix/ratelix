# toolchain

How Ratelix gets AnTT and the Rattle compiler: Rattle at one pinned commit, built in a container of our own. Evidence:
E0, nothing here has been run yet.

## What the machine needs

Rattle builds only on x86-64 Linux (Rattle's `rattle/README.md`, Limitations, at the pin), so every step below runs in a
`linux/amd64` container. Rattle asks for:

- AnTT: about 15 minutes and 9 GiB of memory (`antt/README.md`, Getting started).
- The compiler: four to six hours on 12 cores with 32 GiB of memory, and about 10 GB of disk
  (`rattle/README.md`, Building from source).
- Network access, for the image, the Rust toolchain, Cargo's crates and Bazel's modules.

On another architecture Docker emulates x86-64, which works but takes far longer. Docker, git and a SHA-256 tool
(`sha256sum` or `shasum`) are the only things needed outside the container. Containers get 6 CPUs and 32 GiB unless
`RATELIX_CPUS` and `RATELIX_MEMORY` say otherwise.

## The pin

`rattle.rev` holds Rattle's repository, the commit we build, and the SHA-256 of that commit's `git archive` tar. A
commit ID alone rests on SHA-1; the tree hash does not. Until a hash is recorded the line reads `pending`.

## The container

`Dockerfile` starts from Debian 13 slim, pinned by its `linux/amd64` digest, and installs packages from one day of
`snapshot.debian.org`, so two builds install the same versions. It adds rustup and Bazel at exact versions, each checked
against its SHA-256, and the Rust nightly that AnTT's `rust-toolchain.toml` names, with the musl target. The image is
tagged with the hash of the Dockerfile and built by the first script that needs it.

## The scripts

Each takes its paths as arguments, refuses an output folder inside this repository, and checks that the Rattle
checkout it is given is at the pin.

| Script | What it does |
|---|---|
| `fetch-rattle DESTINATION` | Clones Rattle into DESTINATION, checks out the pinned commit and compares its tree hash with `rattle.rev`. With the hash pending it prints the hash to record and fails. |
| `build-antt RATTLE OUTPUT` | Builds `antt` and `antt-core` with Cargo from the checkout, read only, into `OUTPUT/bin`. |
| `build-rattle RATTLE OUTPUT` | Clones the checkout to `OUTPUT/rattle` and runs Rattle's `bootstrap.sh` there; the compiler ends in `OUTPUT/rattle/rattle/build/rattle`. |
| `run-antt RATTLE ANTT_BIN PROJECT OUTPUT` | Runs `antt check` on an AnTT project folder of this repository. The container works on a copy with Rattle linked at `toolchain/rattle`, where project files mount it, and keeps AnTT's cache in `OUTPUT/antt-cache`. |
| `build-contract BUILT_RATTLE PROGRAM OUTPUT` | Builds a contract package with Bazel through `compiler/rules.bzl`, against the Rattle that `build-rattle` built, and copies the result to `OUTPUT/built`. It stops while `compiler/rules.bzl` does not exist. |

`lib.sh` holds what the scripts share. Every git command in it runs without system or user configuration, replace
refs or grafts.

On a developer's machine, a link from `toolchain/rattle` to a fetched checkout lets AnTT run outside the container too;
git ignores that link.
