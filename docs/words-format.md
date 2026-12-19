# Words format

Status: Proposed. `compiler/export` writes it and `ratelixc` reads it. It carries one contract's program, as Rattle's
step from MIR leaves it, to our backend: each function's frame and statements over Rattle's language of 64-bit words
(`RattleMini.Words`), and each item of data with its bytes and pointers.

## Lines

ASCII text. The first line is `ratelix-words 1`. Every other line is one record: decimal numbers separated by single
spaces, the first number saying which record it is. Blank lines are allowed and mean nothing.

| Record | Fields |
|---|---|
| `0` function | key, frame size, parameter count, a home per parameter, the body |
| `1` datum | item, alignment, writable (0 or 1), chunk count, the chunks |
| `2` entry | the key of the runtime entry, the key of the constructor's entry |

A key is Rattle's hash of the item (`RattleMini.Linker.Directory.hash`), below 2^60. A file has exactly one entry
record. An entry takes the input as `&[u8]` and never returns: it ends the run through `output` and `exit`.

## Values

Each value is written as a tag and then its fields, in the order given; nested values follow in place.

| Value | Tag and fields |
|---|---|
| item | kind (0 function, 1 descriptor, 2 table, 3 static, 4 thread local), key |
| width | 0 8 bits, 1 16 bits, 2 32 bits, 3 64 bits |
| half | 0 low, 1 high |
| unary | 0 zero-extend width, 1 sign-extend from width, 2 leading zeros, 3 trailing zeros, 4 count ones |
| binary | 0 add, 1 subtract, 2 multiply, 3 multiply high, 4 divide, 5 remainder, 6 and, 7 or, 8 xor, 9 shift left, 10 shift right, 11 shift right signed, 12 is equal, 13 is below, 14 is less |
| word | 0 number n; 1 below offset; 2 above offset; 3 address of item; 4 thread pointer; 5 load width word; 6 unary op word; 7 binary op word word; 8 choose test if-nonzero if-zero; 9 long quotient half a-low a-high b-low b-high; 10 long remainder, the same; 11 compare bytes left right count |
| command | 0 skip; 1 then command command; 2 branch word command command; 3 store width to value; 4 store long to low high; 5 copy size to from; 6 move bytes to from count; 7 fill bytes to byte count; 8 spread to size count |
| passed | 0 the word at depth; 1 the address of depth; 2 number n |
| home | depth, size, word (1 if passed and returned as itself, else 0) |
| step | 1 run command; 2 if word body body; 3 block body; 4 loop body; 5 exit depth; 6 call word count passed… home; 7 system name-length name-bytes… count passed… home; 8 grow passed home; 9 return 0, or 1 word; 10 abort |
| body | steps, then 0 |
| chunk | 0 literal n bytes…; 1 zeros n; 2 pointer item addend |

Numbers in words are below 2^64. Depths count bytes below the frame pointer, as in Rattle's `RattleMini.Frames`.
A step `call` names its target by a word: `address of` a function item for a direct call, any other word for a call
through a pointer. A step `system` names its row of the call table by the bytes of its name. A pointer chunk is 8 bytes
in the datum: the words address of the item plus the addend, or for a function item its code offset.

A function that Rattle's step can't take, because it uses something this target lacks (threads, floats, atomics,
witnesses at run time), is written with frame size 0, no parameters and the body `10 0`: it aborts if it is called.
