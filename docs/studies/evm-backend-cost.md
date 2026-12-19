# Cost study: from Rattle's words language to EVM bytecode

Evidence: E0. This is a paper study. Nothing in it was compiled or run. Every byte and gas figure is counted by hand
from the sources below, and the backend's first build replaces each of them with a measurement.

## Sources

- **Rattle** at `3237c1496bb7566637d2bacf51c67d8c984d4e56`, under `rattle/`:
  `bootstrap/backend/src/` (the words language in `Words.antt`, and the step from MIR to it),
  `bootstrap/proof/src/Machine/Meaning.antt` (what words and commands mean), `bootstrap/proof/src/Machine/Scene.antt`
  (`Fits`), `compiler/backend/x86/assembler/specs/Machine.antt` (`wrap`, `load`, `stored`),
  `logic/semantics/language/src/Target.antt`, `logic/generated/tests/src/WordSize.antt` (`big32`).
- **ethereum/execution-specs** at `10b6ce9c664e44099bca63387faf88504fa68e1f`, fork `osaka`, under
  `src/ethereum/forks/osaka/vm/`: `gas.py` (prices, lines 36 to 190; memory cost, lines 253 to 274),
  `instructions/*.py`, `interpreter.py` (`MAX_CODE_SIZE`, line 64), `stack.py` (line 55), `runtime.py`
  (`get_valid_jump_destinations`); and `forks/amsterdam/vm/interpreter.py` (line 80).
- **bnb-chain/bsc** at tag `v1.8.3` (`51bc0a1158d93e30c02113d188dab676c4dd1c7f`): `params/config.go`
  (`BSCChainConfig` from line 214, `ChapelChainConfig` from line 269), `core/vm/jump_table.go` (line 105),
  `params/protocol_params.go` (line 142).
- **paradigmxyz/solidus** at `32c7cdbc0b466bdb13ce6eeabe5add8c49f356e2`, read for its layout of frames and calls;
  nothing copied: `EvmCompiler/Assembly/Syntax.lean`, `EvmCompiler/Assembly/Compact.lean`,
  `EvmCompiler/Functions/AllocationLayout.lean`, `PRODUCTION_ASSUMPTIONS.md`.

## 1. The words language

`Words.antt` defines four types. A `Width` is 8, 16, 32 or 64 bits, written n = 1, 2, 4 or 8 bytes below.

| Type | Constructors |
|---|---|
| `Word` | `number`, `below`, `above`, `address_of`, `thread_pointer`, `load`, `unary`, `binary`, `choose`, `long_quotient`, `long_remainder`, `compare_bytes` |
| `Unary` | `zero_extend w`, `sign_extend_from w`, `leading_zeros`, `trailing_zeros`, `count_ones` |
| `Binary` | `add`, `subtract`, `multiply`, `multiply_high`, `divide`, `remainder`, `and`, `or`, `xor`, `shift_left`, `shift_right`, `shift_right_signed`, `is_equal`, `is_below`, `is_less` |
| `Command` | `skip`, `then`, `branch`, `store w`, `store_long`, `copy`, `move_bytes`, `fill_bytes`, `spread` |

What they mean (`Meaning.antt`): every value is a natural number below 2^64. Adding, subtracting, multiplying and
shifting left wrap modulo 2^64 (`wrap`, `Machine.antt` line 41); a shift takes its amount modulo 64; `multiply_high`
is a·b / 2^64; `divide` and `remainder` require a nonzero divisor (`CanApply`); `is_less` compares after flipping
the sign bit. Memory is a map from addresses to bytes, and **`load` is little-endian** (`Machine.antt`, lines 78 to
80): the byte at the lowest address is the least significant. `stored` writes a value's low bytes the same way (lines
83 to 86). `below k` is the frame pointer minus k and `above k` the frame pointer plus k. `choose` computes only the
side it gives. `copy` asks its two ranges to be apart or the same; `move_bytes` takes any two.

Words can't call, abort or write; commands only change memory. Calls, returns, aborts and the jumps between
statements are made by the backend's own code below the words (`Control.antt`, `Statements/Calls.antt`). So an EVM
backend owes two things: a sequence of EVM instructions for each constructor above, and its own frames and calls.

## 2. Finding: the step from MIR to words serves a 64-bit little-endian target only

| Where, in `bootstrap/backend/src/` | What it fixes |
|---|---|
| `Index.antt`, line 37 | `target = x86_64` |
| `Operands.antt`, lines 50, 53 and 110 | A table's word and a descriptor's word are loaded as `Bits64`; a function pointer is its descriptor's address plus 8 |
| `Data.antt`, line 179 | A data word is 8 bytes |
| `Code.antt`, line 55 | Data bytes are written little-endian |
| `Objects.antt`, line 81 | A 128-bit value is two `Bits64` loads, at +0 (low) and +8 (high) |

Rattle's logic accepts a 32-bit big-endian target (`big32` in `WordSize.antt`), but this step does not produce
words for one: pointers would still be 8 bytes, and nothing in the words language loads big-endian. So reusing the
step unchanged means a target with x86_64's pointer size and byte order: 64-bit pointers, little-endian. This
contradicts a 32-bit big-endian target; the choice belongs to the target's own decision, and this study costs the
64-bit little-endian one. Its costs on EVM are small: a 64-bit mask is a `PUSH8` (10 bytes with its `AND`) where a
32-bit one would be a `PUSH4` (6 bytes), and pointers take 8 bytes in memory layouts. The stack costs nothing more,
since EVM words are 256 bits.

## 3. Conventions used in every table

**Memory is mirrored.** The words address a lives at EVM memory offset B − a, with B = 2^24 − 1. A little-endian
n-byte value at a then occupies offsets B − a − n + 1 to B − a, most significant byte first, which is exactly the
order in which `MLOAD` and `MSTORE` read and write (`instructions/memory.py`: `mstore` writes `to_be_bytes32`, line
39; `mload` reads `from_be_bytes`, line 109). Three consequences:

- An n-byte load is `MLOAD` at B − a − n + 1 followed by `SHR` of 256 − 8n bits. No byte is swapped.
- A 256-bit number laid out as 32 little-endian bytes (for example four 64-bit limbs, lowest first) is one EVM word
  at B − a − 31. Storage values, calldata words, log data and returned words move with one `MLOAD` or `MSTORE`.
- Byte strings are reversed: a `[u8]` that a contract hashes, receives as ABI `bytes` or returns as a string needs a
  reversal where it crosses into EVM (section 9).

B = 2^24 − 1 puts every words address the program can pay for far from 0 (16 MiB of memory costs
3 · 2^19 + 2^38 / 512 ≈ 5.4 · 10^8 gas), so no item a reference can name sits at address 0, and every address is far
below `Fits`'s bounds of 2^31 for a place and 2^47 for an address (`Scene.antt`, lines 16 and 20).

The other mapping, offset = a, keeps byte strings in order but turns every scalar access into a byte reversal: three
rounds of `DUP1 PUSH8 AND PUSH1 SHL SWAP1 PUSH1 SHR PUSH8 AND OR`, 29 bytes each, about 87 bytes and 100 gas per
8-byte load. Scalar accesses outnumber byte strings in every contract considered here, so the tables use the mirror.

**Values are canonical.** The reference backend keeps every words value below 2^64 on the EVM stack, so each wrapping
operation ends with `M64` = `PUSH8 0xffffffffffffffff AND` (10 bytes, 6 gas). Section 5 gives cheaper forms.

**The frame base lives in memory word 0x00.** It holds E, the EVM offset that corresponds to the frame pointer:
the frame pointer is the words address B − E. Then `below k`, read with width n, is at EVM offset E + k − n + 1, and
the frame access **FA** = `PUSH0 MLOAD PUSH1 c ADD` costs 5 bytes and 11 gas (`PUSH2` for frames over 255 bytes).
Words' frames grow toward lower addresses, so EVM frames grow toward higher offsets, which is the direction in which
memory expansion is paid as it is used. Section 7 compares this with static frames, where FA is `PUSH2 c`.

**Operand order is free.** Computing a word has no effect, so operands are computed in the order EVM wants them
and no `SWAP` is counted. EVM takes the top of the stack as the first operand: `SUB` is top − second
(`arithmetic.py`, lines 63 to 70), `LT` is top < second (`comparison.py`, lines 33 to 40), `SHL` and `SHR` take the
shift from the top (`bitwise.py`, lines 168 and 169), `SIGNEXTEND` the byte index (`arithmetic.py`, lines 340 and
341), `MCOPY` the destination (`memory.py`, lines 152 to 154).

**Prices** are Osaka's (`gas.py`): `PUSH0` 2; `PUSH1` to `PUSH32`, `DUP`, `SWAP`, `ADD`, `SUB`, `LT`, `GT`, `SLT`,
`EQ`, `ISZERO`, `AND`, `OR`, `XOR`, `NOT`, `BYTE`, `SHL`, `SHR`, `SAR` 3; `MUL`, `DIV`, `MOD`, `SIGNEXTEND`, `CLZ` 5;
`JUMP` 8; `JUMPI` 10; `JUMPDEST` 1; `MLOAD`, `MSTORE`, `MSTORE8` 3; `MCOPY`, `CALLDATACOPY`, `CODECOPY` 3 plus 3 a
word; `KECCAK256` 30 plus 6 a word; `LOG` 375 plus 375 a topic plus 8 a byte; `SLOAD` 2,100 cold and 100 warm;
`SSTORE` 20,000 from zero and 2,900 (5,000 − 2,100) on a warm nonzero slot. Memory of w 32-byte words costs
3w + w²/512 (`gas.py`, lines 270 to 273). Figures leave out memory expansion and the code of the operands.

**Bytes:** `PUSHk` is 1 + k bytes; every other instruction is 1.

## 4. Each operation of the words language

### Words

| Word | EVM, operands first | Bytes | Gas | Note |
|---|---|---|---|---|
| `number 0` | `PUSH0` | 1 | 2 | |
| `number n`, n < 2^(8k) | `PUSHk n` | 1 + k, at most 9 | 3 | |
| `below k`, as a value | `PUSH0 MLOAD PUSH3 (B−k) SUB` | 7 | 11 | Only when an address escapes; a load or store folds it into FA |
| `above k`, as a value | `PUSH0 MLOAD PUSH3 (B+k) SUB` | 7 | 11 | As above |
| `address_of item` | `PUSH3 (image + place)` | 4 | 3 | A link-time constant |
| `thread_pointer` | refused | | | No threads and no thread locals on this target |
| `load w`, frame address | FA, `MLOAD PUSH1 (256−8n) SHR` | 9 | 20 | Any n |
| `load w a`, computed address | a, `PUSH3 (B−n+1) SUB MLOAD PUSH1 (256−8n) SHR` | 9 | 15 | Any n, any alignment |
| `choose t x y` | t `PUSH2 L JUMPI` y `PUSH2 E JUMP` L: `JUMPDEST` x E: `JUMPDEST` | 10 | 15 if t ≠ 0, 25 if not | Computes one side only |
| `long_quotient low` | joined b, joined a, `DIV`, `M64` | 19 | 29 | joined = high `PUSH1 0x40 SHL` low `OR`, 4 bytes, 9 gas |
| `long_quotient high` | joined b, joined a, `DIV PUSH1 0x40 SHR` | 12 | 29 | One 256-bit `DIV` divides 128-bit numbers |
| `long_remainder low` / `high` | as above with `MOD` | 19 / 12 | 29 / 29 | |
| `compare_bytes l r count` | a shared routine: per 32 bytes, `XOR` the two words, find the lowest differing byte by x AND −x and `CLZ`, compare it | about 90 once, 8 a call | about 25, plus 70 per 32 bytes | Sketch. The mirror puts lower addresses at lower significance, hence the lowest bit |

### Unary operations

| Unary | EVM | Bytes | Gas | Note |
|---|---|---|---|---|
| `zero_extend` 8, 16, 32 | `PUSH1 0xff AND`, `PUSH2 0xffff AND`, `PUSH4 0xffffffff AND` | 3, 4, 6 | 6 | |
| `zero_extend` 64 | nothing | 0 | 0 | Values are canonical |
| `sign_extend_from` 8, 16, 32 | `PUSH1 (n−1) SIGNEXTEND` `M64` | 13 | 14 | |
| `sign_extend_from` 64 | nothing | 0 | 0 | |
| `leading_zeros` | `PUSH1 0xc0` x `CLZ SUB` | 4 | 11 | `CLZ` counts 256 bits and gives 256 for 0 (`bitwise.py`, lines 248 to 271); minus 192 is the 64-bit count, 64 for 0 |
| `trailing_zeros` | x `PUSH9 2^64 OR DUP1 PUSH0 SUB AND CLZ PUSH1 0xff SUB` | 19 | 28 | Lowest set bit of x OR 2^64, so 0 gives 64 |
| `count_ones` | a shared routine, the usual halving popcount with four 64-bit masks | about 60 once, 8 a call | about 75, plus 23 a call | Sketch |

Without `CLZ`, both counts become a binary search of about 60 bytes and 90 gas (sketch).

### Binary operations

| Binary | EVM | Bytes | Gas | Note |
|---|---|---|---|---|
| `add`, `subtract` | `ADD` or `SUB`, `M64` | 11 | 9 | Reducing modulo 2^256, then 2^64, is reducing modulo 2^64 |
| `multiply` | `MUL M64` | 11 | 11 | |
| `multiply_high` | `MUL PUSH1 0x40 SHR` | 4 | 11 | The product is below 2^128, so it fits a word |
| `divide`, `remainder` | `DIV`, `MOD` | 1 | 5 | A zero divisor is excluded by the precondition |
| `and`, `or`, `xor` | `AND`, `OR`, `XOR` | 1 | 3 | |
| `shift_left` | a, b `PUSH1 0x3f AND SHL M64` | 14 | 15 | |
| `shift_right` | a, b `PUSH1 0x3f AND SHR` | 4 | 9 | |
| `shift_right_signed` | a `PUSH1 7 SIGNEXTEND`, b `PUSH1 0x3f AND SAR M64` | 17 | 23 | |
| `is_equal` | `EQ` | 1 | 3 | |
| `is_below` | `LT` | 1 | 3 | |
| `is_less` | b `PUSH1 7 SIGNEXTEND`, a `PUSH1 7 SIGNEXTEND`, `SLT` | 7 | 19 | Flipping both signs with `PUSH8 XOR` costs 21 bytes, 15 gas |

### Commands

| Command | EVM | Bytes | Gas | Note |
|---|---|---|---|---|
| `skip`, `then` | nothing | 0 | 0 | |
| `branch t c d` | t `PUSH2 L JUMPI` d `PUSH2 E JUMP` L: `JUMPDEST` c E: `JUMPDEST` | 10 | 15 or 25 | |
| `branch t c skip` | t `ISZERO PUSH2 E JUMPI` c E: `JUMPDEST` | 6 | 17 | |
| `store w` with n = 1 | v, FA, `MSTORE8`; or v, a, `PUSH3 B SUB MSTORE8` | 6 | 14; 9 | `MSTORE8` writes the low byte |
| `store w` with n = 2, 4, 8 | FA of the 32-byte window ending at the value, `DUP1 MLOAD PUSH1 8n SHR PUSH1 8n SHL`, v (masked if n < 8), `OR SWAP1 MSTORE` | 16, plus 4 or 6 if n < 8 | 38, plus 6 | Computed address: `PUSH3 (B−31) SUB` for FA, 33 gas |
| `store_long to low high` | as `store` with n = 16, the value joined | 20 | 47 | |
| `copy size to from` | `PUSHk size`, source, destination, `MCOPY` | 2 + k, plus offsets | 6 + 3 a word | A range stays one range under the mirror; offsets fold into FA or `PUSH3 SUB` |
| `move_bytes to from count` | count, then each offset as `DUP` count, address, `ADD PUSH3 (B+1) SUB`, `MCOPY` | 15, plus operands | 27 + 3 a word | `MCOPY` reads, then writes (`memory.py`, lines 170 and 171), so ranges may overlap |
| `fill_bytes to 0 count` | count, `CALLDATASIZE`, destination, `CALLDATACOPY` | 9, plus operands | 17 + 3 a word | Copying from past calldata's end gives zeros (`memory.py` `buffer_read`; `environment.py`, lines 238 and 239) |
| `fill_bytes to b count`, other b | a shared routine: the byte times 0x0101…01, one `MSTORE` per 32 bytes, read-modify-write at the ends | about 70 once, 10 a call | about 25 per 32 bytes | Sketch |
| `spread to size count` | doubling: ⌈log2 count⌉ `MCOPY`s, unrolled when size and count are constants | about 12 per doubling | 15 + 3 a word per doubling | |

## 5. 64- and 128-bit arithmetic on 256-bit words

| Form of the 64-bit mask | Bytes | Gas | When |
|---|---|---|---|
| `PUSH8 0xffffffffffffffff AND` | 10 | 6 | The reference backend: no state, simplest proof |
| `PUSH1 0xc0 SHL PUSH1 0xc0 SHR` | 6 | 12 | When size binds and the mask is rare |
| `PUSH1 0x20 MLOAD AND`, with the mask written once at entry | 4 | 9 | When size binds; needs a memory word kept constant |

**Masks can wait.** Since 2^64 divides 2^256, a chain of `add`, `subtract`, `multiply` and `shift_left` can run on
unreduced words and be masked once, before anything that sees the high bits: `divide`, `remainder`, either right
shift, `is_*`, `multiply_high`, `CLZ`, the long operations, a test in `choose` or `branch`, a store, an address. This
saves 10 bytes and 6 gas per wrapping operation inside a chain. It is the fast backend's to take, with one lemma
about `wrap`; a shift amount needs only its low 6 bits, which reduction keeps.

**Signs.** Signed comparisons and `SAR` see a 64-bit value as a 256-bit one only after `PUSH1 7 SIGNEXTEND` (3
bytes, 8 gas); the result of `SAR` is masked back.

**128 bits.** The step makes a 128-bit number from two words, low and high (`Objects.antt`, line 81), and builds
128-bit sums and products from the words above with carries and `multiply_high` (`Arithmetic/Terms.antt`, lines 79
and 124 to 126); each costs its rows. The step's own 128-bit division, `long_quotient` and `long_remainder`, is one
EVM `DIV` or `MOD` on the joined numbers: 12 to 19 bytes and 29 gas, where a 64-bit machine loops over the bits. A
fast backend could fuse the step's 128-bit sum into one `ADD` on joined values (an idea, not costed).

**256 bits.** Rattle's integers stop at 128 bits. A `U256` is a library type. Two ways to build it, which section 11
costs side by side:

- **A, in the call table:** `U256` is 32 little-endian bytes, and its operations are calls of the platform whose
  meaning is a function of those bytes. The backend gives each one EVM instruction: a checked addition of two values
  in frame homes is `MLOAD`, `MLOAD`, `DUP2 DUP2 ADD`, the overflow test `DUP2 DUP2 LT PUSH2 abort JUMPI`, `MSTORE`,
  `POP POP`: 30 bytes, 77 gas.
- **B, through the words:** four 64-bit limbs added with carries, as five MIR statements a limb with every local in
  memory: about 900 bytes for the function and about 2,100 gas a call (section 11).

## 6. Loads and stores of 1, 2, 4, 8 and 16 bytes, at any address

EVM memory needs no alignment, so one form serves every address. Bytes and gas, the address's own code excluded.

| n | Load, frame | Load, computed | Store, frame | Store, computed | Store, static frame |
|---|---|---|---|---|---|
| 1 | 9 B, 20 g | 9 B, 15 g | 6 B, 14 g (`MSTORE8`) | 6 B, 9 g | 4 B, 6 g |
| 2 | 9 B, 20 g | 9 B, 15 g | 20 B, 44 g | 20 B, 39 g | 18 B, 36 g |
| 4 | 9 B, 20 g | 9 B, 15 g | 22 B, 44 g | 22 B, 39 g | 20 B, 36 g |
| 8 | 9 B, 20 g | 9 B, 15 g | 16 B, 38 g | 16 B, 33 g | 14 B, 30 g |
| 16 | 18 B, 40 g (two 8-byte loads, as the step makes them) | 18 B, 30 g | 20 B, 47 g (`store_long`) | 20 B, 42 g | 18 B, 39 g |
| 32, for calls of the platform only | 6 B, 14 g | 6 B, 9 g | 6 B, 14 g | 6 B, 9 g | 4 B, 6 g |

A store of fewer than 32 bytes reads the 32-byte window that ends at the value's last byte and keeps its other
bytes; the window lies toward higher words addresses, memory that is already paid for. A load of n bytes reads 32 − n
bytes toward lower words addresses, which can cross into one unpaid word; a frame plan that leaves 32 bytes of slack
at that end avoids it.

A fast backend can give each scalar home its own 32-byte slot. Then storing a whole scalar is `PUSH2 off MSTORE` (4
bytes, 6 gas) and loading an 8-byte one is `PUSH2 off MLOAD` (4 bytes, 6 gas), at the price of a proof that a slot's
padding is never read. The frame plan is the backend's own, so this holds by construction (E0).

## 7. Frames and calls

### Memory map, in EVM offsets

| Offsets | What |
|---|---|
| 0x00 to 0x1f | E, the current frame's base |
| 0x20 to 0x5f | Scratch: two words for `KECCAK256`, one word for a return |
| from 0x60 | The image: constants, descriptors and method tables, and writable statics, copied from code at entry with `CODECOPY`; stored reversed in the code so that it lands mirrored |
| then | Frames, growing up; a heap, if the program has one, after the frame region |

Each call of a contract starts with zeroed memory, so writable statics start from their image every time, which is
one run.

### Where the frame base lives

| Option | Frame access | Call and return | What the proof carries |
|---|---|---|---|
| Memory word 0x00 (the reference) | `PUSH0 MLOAD PUSH1 c ADD`: 5 B, 11 g | 20 B, 47 g | State is memory; the operand stack holds only return labels and saved bases between statements |
| On the operand stack, under the temporaries | `DUPd PUSH1 c ADD`: 4 B, 9 g | about the same | The stack depth at every access, which must stay within 16 |
| Nowhere: static frames | `PUSH2 c`: 3 B, 3 g | 9 B, 23 g | That no two activations of a function are live at once |

Static frames fit every function that is not on a cycle of the call graph, where a call through a pointer counts as
a call to every function whose pointer is taken. A contract without recursion needs no frame base at all, and the
largest stack it can use is known at link time, so a heap can start right after it. This is the fast backend's
first saving: 4 bytes and 8 gas per frame access, 11 bytes and 24 gas per call.

### Calls, in the reference

The caller knows its own frame size, so it moves E:

```
PUSH0 MLOAD DUP1 PUSH2 size ADD PUSH0 MSTORE    E_old stays on the stack; E = E_old + size
PUSH2 ret PUSH2 callee JUMP
ret: JUMPDEST PUSH0 MSTORE                       E = E_old
```

The callee ends with `JUMP`, its return label the only item it leaves. Arguments go in memory: the caller writes
them at the start of the callee's frame, and the callee writes its result where the caller's pointer says. Per call:
19 bytes at the site and 1 in the callee; 19 + 14 + 8 + 6 = 47 gas.

Each active call holds two items of the operand stack, so calls nest at most 512 deep under the 1,024-item limit
(`stack.py`, line 55); memory gas ends recursion long before that. A program with recursion checks, at each call,
that the new frame stays inside the frame region (`DUP1 PUSH3 limit LT PUSH2 abort JUMPI`, 10 bytes, 22 gas), and aborts if not.

**Labels** are `PUSH2`: code is below 65,536 bytes, since BSC's limit is 24,576 (`protocol_params.go`, line 142;
`MAX_CODE_SIZE = 0x6000` in Osaka's `interpreter.py`). One width for every label, fixed before layout, makes layout
one pass.

### Calls through a pointer

The step makes a function pointer the address just past its descriptor (`Operands.antt`, line 110) and finds the
code by loading the descriptor's word (`code_behind`, line 53). EVM code is not in memory, so a function item gets a
place in an unused window after the image's data, in the order of the code, and its descriptor's word is
image + window + pc. The call subtracts that link-time constant:

```
PUSH0 MLOAD DUP1 PUSH2 size ADD PUSH0 MSTORE
PUSH3 shift   (pointer) PUSH3 (B+1) SUB MLOAD PUSH1 0xc0 SHR   SUB
PUSH2 ret SWAP1 JUMP
ret: JUMPDEST PUSH0 MSTORE
```

That is 31 bytes at the site, 1 in the callee, and about 68 gas. A `JUMP` whose target is not a `JUMPDEST` outside `PUSH` data halts the frame
exceptionally (`instructions/control_flow.py`, lines 63 and 64; `runtime.py`, `get_valid_jump_destinations`). A
descriptor's word only ever holds a function's entry, so this cannot happen to a program the proof accepts; a forged
word would end the frame with no effect and all its gas spent.

### Aborts, switches and entry

- **Abort**: one shared `abort: JUMPDEST PUSH0 PUSH0 REVERT` (4 bytes). A conditional abort is `PUSH2 abort JUMPI`
  (4 bytes, 13 gas). `REVERT`, not `INVALID`, so unspent gas returns.
- **Switch**: the tested value stays on the operand stack; each case is `DUP1 PUSHk key EQ PUSH2 L JUMPI` (6 + k
  bytes, 22 gas) and each target starts with `POP`.
- **Entry**: `PUSH1 0x60 PUSH0 MSTORE` sets E (4 bytes, 8 gas); `PUSH2 len PUSH2 from PUSH1 0x60 CODECOPY` copies the
  image (9 bytes, 9 gas plus 3 a word plus memory); then the dispatcher, which is library code.

## 8. What Solidus does

Solidus compiles Yul to EVM with a Lean proof. Read at the commit above; nothing copied.

- It keeps locals on the operand stack: a layout of names, moved within the reachable top
  (`Functions/AllocationLayout.lean`), and its lowering uses no memory and reserves no scratch
  (`PRODUCTION_ASSUMPTIONS.md`, near line 129). A call pushes a return label and jumps; its instructions include
  `pushLabel` and `jumpDynamic` (`Assembly/Syntax.lean`, lines 398 to 405).
- Its proof works on an assembly where every push is 33 bytes and every jump 34 (lines 414 to 425). A separate pass
  then gives constants their shortest push and all jump targets one width, chosen from an upper bound of the code's
  length, so layout takes one pass (`Assembly/Compact.lean`, its opening comment). The same idea is taken here:
  `PUSH2` for every label.
- Programs with real recursion, whose stack use depends on their input, fail its stack-headroom check
  (`PRODUCTION_ASSUMPTIONS.md`, lines 325 to 336). With two stack items per call, frames in memory don't have that
  limit.
- Its compiler is 278 Lean files, 314,600 lines, at this commit (`find EvmCompiler -name '*.lean'`, then `wc -l`).

What it teaches: locals on the stack save the most gas, but need an allocator and its proof, which is most of that
size. Rattle's bootstrap keeps every local in memory, and so does the reference backend here.

## 9. Rattle's bootstrap backend: what an EVM backend reuses

`rattle/bootstrap/backend/src` holds 37 files and 4,684 lines (`find . -name '*.antt' | wc -l`; `cat` of them all,
`wc -l`). Grouped by what each file is about, with `wc -l` for each:

| Group | Files | Lines | For EVM |
|---|---|---|---|
| MIR to words | `Words` 54, `Item` 23, `Numbers` 19, `Symbols` 22, `Settled` 74, `Chunks` 112, `Layouts` 135, `Objects` 215, `Operands` 127, `Data` 239, `Simple` 135, `Arithmetic` 308, `Arithmetic/Terms` 126, `Statements/Scalars` 112, `Statements/Vectors` 118 | 1,819 | Reused as they are, for a 64-bit little-endian target (section 2) |
| x86 code and frames | `X64` 323, `Code` 309, `Control` 313, `Statements/Calls` 196, `Commands` 154, `Streams` 58, `Frames` 45, `Statements/Atomics` 65, `Statements/Floats` 75 | 1,538 | Rewritten: the tables of sections 4 to 7. Atomic loads and stores are plain ones on one thread; read-modify-write atomics and floats are refused |
| x86-64 Linux, ELF, the target | `Runtime` 132, `Runtime/Drafts` 46, `Linker` 147, `Linker/Slots` 163, `Linker/Directory` 239, `Linker/Header` 57, `Linker/Quick` 73, `Program` 158, `Survey` 202, `Source` 27, `Index` 47 | 1,291 | Rewritten: entry and abort, a linker for code, labels, the reversed image and the window, init code, and the BSC target in place of `x86_64` |
| Module lists | `Lib` 28, `Statements` 8 | 36 | Ours list ours |

The reused files take from the x86 assembler only its operand widths (`grep -E '^(pub )?(from|use) Rattle\.'` on
them prints only `Rattle.assembler.specs.Instructions use` of `Width` and `Bits8` to `Bits64`). Three of them
(`Operands`, `Simple`, `Statements/Vectors`) import the record `Plan` from `Frames.antt`, whose other definitions are
x86's frame constants; reuse brings that file along, or lifts `Plan`.

Inside the rewritten files, some definitions are about words, not x86: in `Control.antt`, `round_up`, `in_groups`
and `in_group` (lines 50, 53 and 57), and the tests a switch makes, `has_key` and `is_one_of` (lines 137 and 149). An EVM
backend imports them if the module can be imported without its x86 code, or else writes its own.

On the proof's side (`rattle/bootstrap/proof/src`, 156 files), 43 files name `on_x86`, `is_for_x86` or `x86_64`
(counted with `grep -rlE 'on_x86|is_for_x86|x86_64' . | wc -l`). Those that state the words' layouts for
`target ≡ x86_64` hold for the BSC target only if it takes x86_64's layout fields, which is one more reason for the
64-bit little-endian target. Below the words, the proof is new.

## 10. Figures that depend on BSC

| Figure | Needs | On BSC, `v1.8.3`'s `params/config.go` |
|---|---|---|
| `leading_zeros` 4 bytes, `trailing_zeros` 19 | `CLZ`, enabled with Osaka's instruction set (`core/vm/jump_table.go`, line 105) | Mainnet `OsakaTime` 2026-04-28 (line 253); Chapel 2026-03-24 (line 308) |
| `copy`, `move_bytes`, `spread` by `MCOPY` | Cancun | Mainnet `CancunTime` 2024-06-20 (line 244); Chapel 2024-04-17 (line 299) |
| `PUSH0` | Shanghai | Mainnet `ShanghaiTime` 2024-01-23 (line 240) |
| 24,576 bytes of code | `MaxCodeSize` (`protocol_params.go`, line 142) | Ethereum's Amsterdam raises it to 0x10000 (`amsterdam/vm/interpreter.py`, line 80); BSC's `AmsterdamTime` is unset (line 259) |
| Every price in section 3 | That BSC charges Osaka's prices | Not checked here: the facts document's job |

## 11. Estimates: a counter and a BEP-20 transfer

Unit costs, reference backend: L32 and S32, a 32-byte load or store of a frame home, 6 bytes and 14 gas each; L64,
9 bytes and 20 gas; S64, 16 bytes and 38 gas; `ADD` with `M64`, 11 bytes and 9 gas; a call, 20 bytes and 47 gas; a
conditional abort, 4 bytes and 13 gas.

The counts list what each source-level step needs. MIR adds temporaries, moves, enum tags and checks they don't
list, so each total is also given times 1.5 and times 3, a judgement (E0) that the first build replaces.

### Counter: a 64-bit count in storage slot 0, `increment()` and `get()`

| Part | Code | Bytes |
|---|---|---|
| Entry and abort | set E 4, abort 4 | 8 |
| Dispatcher | `CALLVALUE PUSH2 abort JUMPI` 5; selector `PUSH0 CALLDATALOAD PUSH1 0xe0 SHR` 5; 2 cases × `DUP1 PUSH4 s EQ PUSH2 L JUMPI` 11; fall through to abort 4 | 36 |
| `increment` | `JUMPDEST` 1; `PUSH0 SLOAD` S32 8; L64 of the low limb 9; `PUSH1 1` `ADD` `M64` 13; wrapped to 0: `DUP1 ISZERO PUSH2 abort JUMPI` 6; S32 6; L32 `PUSH0 SSTORE` 8; `STOP` 1 | 52 |
| `get` | `JUMPDEST PUSH0 SLOAD PUSH1 0x20 MSTORE PUSH1 0x20 DUP1 RETURN` | 10 |
| **Total** | 8 + 36 + 52 + 10 | **106; 159 to 318 with MIR** |

With a 256-bit count through limbs (way B), the `+1` and its check (19 bytes) become a call (89 bytes) and a body of
about 900: 106 − 19 + 89 + 900 = 1,076 bytes, 1,614 to 3,228 with MIR.

Gas of `increment`, way A: storage 2,100 + 2,900 = 5,000 (2,100 + 20,000 = 22,100 the first time); code about 190
(dispatch 70, body 100, entry and memory 20); 5,285 to 5,570 with MIR (22,385 to 22,670 the first time).

### BEP-20 `transfer(to, amount)`, way A: `U256` in the call table

| Step | Code | Bytes |
|---|---|---|
| Shared: entry, image, abort | 4 + 9 + 4 | 17 |
| Shared: dispatcher | value check 5; size check `PUSH1 4 CALLDATASIZE LT PUSH2 abort JUMPI` 8; selector 5; 10 cases × 11; fall through 4 | 132 |
| T1 decode | `JUMPDEST` 1; size ≥ 68 check 8; `to` by `PUSH1 4 CALLDATALOAD DUP1 PUSH1 0xa0 SHR PUSH2 abort JUMPI` 11 and S32 6; `amount` by `PUSH1 0x24 CALLDATALOAD` 3 and S32 6 | 35 |
| T2 call `_transfer(from, to, amount)` | `CALLER` S32 7; `to`, `amount` as L32 S32, 24; call 20 | 51 |
| T3 `to` is not zero | L32 `ISZERO PUSH2 abort JUMPI` | 11 |
| T4 slot of `balances[from]` | L32; `PUSH1 0x20 MSTORE` 3; `PUSH1 i PUSH1 0x40 MSTORE` 5; `PUSH1 0x40 PUSH1 0x20 KECCAK256` 5; S32 | 25 |
| T5 read it | L32 `SLOAD` S32 | 13 |
| T6 checked subtraction | L32 L32; `DUP2 DUP2 LT PUSH2 abort JUMPI` 7; `SUB` 1; S32 | 26 |
| T7 write it | L32 L32 `SSTORE` | 13 |
| T8 slot of `balances[to]`, read it | 25 + 13 | 38 |
| T9 checked addition | section 5 | 30 |
| T10 write it | | 13 |
| T11 `Transfer` event | L32 L32; topic from the image `PUSH2 off MLOAD` 4; `PUSH1 0x20` 2; FA 5; `LOG3` 1 | 24 |
| T12 return `true` | `PUSH1 1 PUSH1 0x20 MSTORE PUSH1 0x20 PUSH1 0x20 RETURN` | 10 |
| **Total** | 17 + 132 + 35 + 51 + 11 + 25 + 13 + 26 + 13 + 38 + 30 + 13 + 24 + 10 | **438; 657 to 1,314 with MIR** |

The `SLOAD`, `SSTORE`, `CALLDATALOAD` and `LOG3` data move as single words because a `U256` of 32 little-endian
bytes is one big-endian EVM word under the mirror (section 3).

### The same path, way B: `U256` as four 64-bit limbs through the words

| Change | Arithmetic | Bytes |
|---|---|---|
| T3 over four limbs | 4 × L64 + 3 `OR` + 5 = 44, was 11 | +33 |
| T6, T9 become calls with three pointer arguments | each argument a frame address (7) stored as a pointer (S64, 16): 3 × 23 + call 20 = 89, was 26 and 30 | +63, +59 |
| Bodies of checked add and checked sub | per limb: sum 45 (L64 + L64 + `ADD M64` + S64), carry 35, sum with carry 45, carry 35, carry out 35: 195; × 4 = 780; operands and result through pointers, 8 × 9 + 4 × 9 = 108; final carry check 13; return 1: 902 each | +1,804 |
| **Total** | 438 + 33 + 63 + 59 + 1,804 | **2,397; 3,596 to 7,191 with MIR** |

A checked addition through limbs costs about 2,100 gas a call (per limb 87 + 81 + 87 + 81 + 81 = 417, × 4 = 1,668;
12 pointer loads × 20 = 240; the check 33; the call 47 and three arguments 3 × 49 = 147), against 77 in way A.

### Gas of the transfer

Every implementation pays the same 11,840 gas for the work itself: two cold `SLOAD`s 4,200, two `SSTORE`s on warm
nonzero slots 5,800, two `KECCAK256` of 64 bytes 2 × (30 + 2 × 6) = 84, and `LOG3` with 32 bytes
375 + 3 × 375 + 8 × 32 = 1,756. A recipient whose balance was zero adds 17,100. On top of that:

| Way | Our code, counted | With MIR, × 1.5 to × 3 | Execution total |
|---|---|---|---|
| A | about 890 gas (dispatch 157, decode 84, call 119, slots and reads 184, arithmetic 144, writes 56, event 48, return 15, entry and memory 83) | 1,335 to 2,670 | 13,175 to 14,510 |
| B | 890 + 60 for T3 + 2 × 2,063 for the arithmetic: 5,076 | 7,614 to 15,228 | 19,454 to 27,068 |

Transaction gas (21,000 plus calldata) is the same for every implementation and left out.

### The whole BEP-20, against 24,576 bytes

| Function | Bytes, way A |
|---|---|
| Shared | 149 |
| `transfer` | 289 |
| `transferFrom`: `transfer`'s 289, a third argument 17, the allowance's nested slot 45, its read 13, a test for the unlimited allowance 13, its checked subtraction 26 and write 13 | 416 |
| `approve`: decode 35, nested slot 45, write 13, event 24, return 10, call 20 | 147 |
| `allowance` 97, `balanceOf` 66, `totalSupply` 12, `decimals` 10, `getOwner` 12 | 197 |
| `name`, `symbol`: each a 96-byte ABI answer kept in code and returned by `CODECOPY` (13 bytes of code) | 218 |
| The image: the event's topic and slack | 64 |
| **Total** | **1,480**, of which 256 are data |

Way A: code 1,224 × 1.5 to × 3, plus 256 of data: **2,092 to 3,928 bytes**, 8 to 16 % of the limit.
Way B: code 1,224 + 1,804 (the bodies) + 155 (`transfer`'s changes) + 249 (`transferFrom`'s: the same 155, its
second subtraction 63, the unlimited test over limbs 31) = 3,432, × 1.5 to × 3, plus 256: **5,404 to 10,552 bytes**,
22 to 43 % of the limit.

Both fit. What would not: a launchpad's curve needs a 256-bit multiply-then-divide. Through limbs (way B) that is 16
limb products with carries and a 512-by-256 division, about 5 to 7 KB before MIR and 7.5 to 21 KB after (sketch),
enough with the token beside it to pass 24,576. In way A it is a handful of `MUL`, `MULMOD` and `DIV` on whole words.

## 12. What this study leaves open

- Every number is E0. The factor for MIR is a judgement; the first build measures it.
- Way A for `U256` needs calls of the platform whose meaning is pure; that is for the call table's decision.
- The target: section 2 gives 64-bit pointers and little-endian bytes; the alignment of a 128-bit integer is not
  decided here.
- The routines for `count_ones`, `compare_bytes` and a nonzero `fill_bytes` are sketches.
- Byte strings at the boundary (hashing a byte string, ABI `bytes` arguments, strings built at run time) need a
  reversal: with masks kept in the image, about 80 bytes once and about 140 gas per 32 bytes (sketch). A BEP-20's
  hot paths need none.
- That BSC's prices equal Osaka's is not checked here.
