# hex

Bytes as `0x` and hex digits, the way JSON-RPC, block explorers and the ABI's tools write them.

| Function | What it does |
|---|---|
| `encode(&[u8]) -> String` | `0x`, then two lowercase digits per byte |
| `encode_quantity(u128) -> String` | A JSON-RPC quantity: no leading zero, so 0 is `0x0` |
| `decode(&str) -> Result<Vec<u8>, HexError>` | `0x` and an even number of digits in either case, so an EIP-55 checksummed address reads too |
| `decode_array::<N>(&str) -> Result<[u8; N], HexError>` | As `decode`, for exactly `N` bytes: an address or a word |
| `decode_quantity(&str) -> Result<u128, HexError>` | A JSON-RPC quantity: `0x` and 1 to 32 digits |

Each refuses text without `0x` and any character that is not a hex digit, naming its position; `decode` also refuses
an odd number of digits, and `decode_array` any other length.
