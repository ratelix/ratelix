# 003: The first backend starts from Rattle's words language, mirrors memory, and keeps frames in memory

## Context

Rattle's bootstrap backend (`rattle/bootstrap/backend/`) works in two steps: MIR to a language of 64-bit words
(15 files, 1,819 lines), then words to x86-64 Linux (20 files, 2,829 lines). Words are loaded little-endian, and the
step from MIR is hard-wired to `x86_64`, meaning 8-byte pointers and little-endian data (`backend/src/Index.antt`
line 37, `Operands.antt` lines 50 and 110, `Data.antt` line 179).

The EVM is different on every one of those points. Its stack items are 256 bits wide, and only the top 16 of up to
1,024 can be reached. `MLOAD` and `MSTORE` are big-endian. Memory of w words costs 3w + w²/512 gas. There is no call
instruction, only `JUMP` to a `JUMPDEST`. BSC caps deployed code at 24,576 bytes.

The reference backend will be judged on size and gas, with a go or stop verdict.
[The cost study](../studies/evm-backend-cost.md) prices each operation and estimates a counter and a BEP-20 token.

Sources:

- Rattle at `3237c1496bb7566637d2bacf51c67d8c984d4e56`: `rattle/bootstrap/backend/src/`, `rattle/bootstrap/proof/src/`,
  `rattle/compiler/backend/x86/assembler/specs/Machine.antt`, `rattle/logic/generated/tests/src/WordSize.antt`.
- ethereum/execution-specs at `10b6ce9c664e44099bca63387faf88504fa68e1f`: `src/ethereum/forks/osaka/vm/`.
- bnb-chain/bsc `v1.8.3` (`51bc0a1158d93e30c02113d188dab676c4dd1c7f`): `params/`, `core/vm/jump_table.go`.
- paradigmxyz/solidus at `32c7cdbc0b466bdb13ce6eeabe5add8c49f356e2`: `EvmCompiler/`, `PRODUCTION_ASSUMPTIONS.md`.
- The cost study, for every table, count and estimate.

## Decision

Options weighed:

- **A. Keep Rattle's step to words and write our own backend below it, with memory mirrored and frames in memory.**
  A words address a sits at EVM offset B − a, so a little-endian value reads as a big-endian EVM word. An 8-byte load
  is 9 bytes and 15 to 20 gas; a 256-bit value is a single `MLOAD`. The frame base lives in memory word 0, and a call
  is 20 bytes and 47 gas. Cost: our own code and proof in place of the 20 x86 and platform files (2,829 lines), while
  Rattle's 1,819 lines and the proof about words are reused, provided the target adopts x86_64's layout fields. Medium
  risk. Rules out a 32-bit or big-endian target, and byte strings reach the EVM reversed, which costs about 140 gas per
  32 bytes to undo.
- **B. Like A, but EVM offset equals the words address.** Byte strings keep their order, but every 8-byte
  little-endian load or store pays for a byte reversal, roughly 87 bytes and 100 gas. Rules out competitive size and
  gas.
- **C. Patch Rattle's step for a 32-bit big-endian target.** Saves 4 bytes on every mask and every pointer. Cost: a
  patch to Rattle's backend and to its `x86_64` proofs at every new pin; and since words only load little-endian,
  either the step swaps bytes on every access or the words language changes. High risk.
- **D. A backend straight from MIR that keeps locals on the operand stack, as Solidus does for Yul.** The best gas. Cost:
  an allocator confined to the top 16 items and its proof, reusing nothing of Rattle's; Solidus's compiler was 314,600
  lines of Lean at the commit we read. High risk.
- **E. No EVM backend.** Nothing to write, and no Rattle contract on BSC.

**Chosen: A, as proposed.** It is the one option that leaves Rattle's step and its proof untouched, and its counted
costs fit: a counter at 159 to 318 bytes, and a BEP-20 at 2.1 to 3.9 KB with 256-bit arithmetic in the call table or
5.4 to 10.6 KB through 64-bit limbs (E0).

How A is built:

- B = 2^24 − 1.
- Values stay below 2^64, with a mask after each operation that can wrap.
- The frame base is in memory word 0, and the caller moves it.
- Return labels and saved bases go on the operand stack, two items per call.
- Every label is a `PUSH2`.
- Function items sit in a window after the image; a call through a pointer subtracts a constant fixed at link time.
- An abort is `REVERT` with no data.
- Thread locals, floats and read-modify-write atomics are refused.

We also recommend, to whichever decision settles the call table, that `U256` operations be platform calls of one
EVM instruction each. The fast backend's first savings, in order: static frames, one mask per chain of operations,
and 32-byte homes.

## Consequences

- The target A needs, 64-bit and little-endian, is not the 32-bit big-endian target planned in decision 001; that
  choice is the owner's.
- Below the words the proof is ours: the mirror, frames, calls, and that every jump lands on a genuine `JUMPDEST`.
- In the reference backend, each 64-bit wrap costs a 10-byte mask.
- Hashing byte strings, ABI `bytes`, and strings assembled at run time all pay a reversal at the boundary.

**When to stop after the reference backend.** Measure the reference backend's counter and a BEP-20 transfer path
compiled as a probe, at BSC Geth's pinned version. Any one of these halts the plan, or redirects it to option D:

1. The counter's runtime code exceeds 1,000 bytes, three times the study's upper estimate.
2. The transfer path's code exceeds 3,600 bytes, putting a BEP-20 above half of 24,576 and leaving no room for a
   launchpad.
3. The transfer's execution gas, minus the 11,840 every implementation pays, exceeds 6,000.
4. Rattle's proof at the level of words cannot be reused for the 64-bit little-endian target without changing
   Rattle's backend.

If 1 to 3 fail only because `U256` goes through limbs, move `U256` into the call table before stopping.

**What would reopen the choice:**

- MIR measured at more than three times the study's counts.
- Contracts whose cost is dominated by hashing byte strings, where the mirror loses to option B.
- A Rattle words language with big-endian loads, or a step that serves `big32`, which would make option C cheap.
- A higher code limit on BSC (Ethereum's Amsterdam rules allow 65,536 bytes), which relaxes criteria 1 and 2.

## Status

Proposed.
