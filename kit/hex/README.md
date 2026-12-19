# hex

Bytes as `0x` and hex digits, the way JSON-RPC, block explorers and the ABI's tools write them.

| Function | What it does |
|---|---|
| `encode(&[u8]) -> String` | `0x`, then two lowercase digits per byte |
| `encode_quantity(u128) -> String` | A JSON-RPC quantity: no leading zero, so 0 is `0x0` |
| `decode(&str) -> Result<Vec<u8>, HexError>` | `0x` and an even number of digits in either case, so an EIP-55 checksummed address reads too |

`decode` refuses text without `0x`, an odd number of digits, and any other character, naming its position.
