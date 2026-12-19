# compiler

The backend from Rattle's language of 64-bit words to EVM bytecode for BNB Smart Chain. Rattle's own step
turns MIR into words; everything below that is here. Evidence: E0, nothing here has been built or run.

| Part | What it does |
|---|---|
| `isa/` | The EVM's opcodes as one table (byte, name, stack effect, push data, whether built code may hold it), and the encoder that writes bytes from it. DELEGATECALL, CALLCODE, SELFDESTRUCT, CREATE and PREVRANDAO are forbidden, so the encoder refuses them. |
| `select/` | Words, commands and statements to EVM instructions. Memory is mirrored (words address `a` at EVM offset `2^24 - 1 - a`), so a little-endian load is one `MLOAD` and a shift. Values stay below 2^64 by masks; 128-bit division is one `DIV`. Frames live in memory with their base in word 0; a call pushes a return label and jumps. Each call-table row becomes its opcode, with 32-byte words, addresses and byte strings byte-reversed as they cross into the EVM, and `u256` as one instruction per operation. |
| `link/` | Labels to offsets (every label push is `PUSH2`), a check that each label is a `JUMPDEST` outside push data, the image placed after the code, runtime code that copies calldata in and calls the entry, init code that runs the constructor once and returns the runtime code, and the 24,576-byte and 49,152-byte limits. |

Memory, in EVM offsets: `0x00` the frame base E, `0x20` the heap's end H, `0x40` the frame region's end, `0x60` what
`output` recorded, then the image from `0x80`, the frames, and the heap. Byte strings leave through scratch memory at H.
