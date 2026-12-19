# rlp

Recursive Length Prefix, the serialization of the Ethereum Yellow Paper's Appendix B, which BNB Smart Chain's
transactions use. An item is a byte string or a list of items.

| Function | What it does |
|---|---|
| `encode_bytes(&[u8]) -> Vec<u8>` | A byte string; one byte below `0x80` is its own encoding |
| `encode_integer(u128) -> Vec<u8>` | A number as its big-endian bytes with no leading zero, so 0 is the empty string |
| `encode_list(&[Vec<u8>]) -> Vec<u8>` | A list of items that are each already encoded |
| `decode(&[u8]) -> Result<Item, RlpError>` | The one item that is all of the data |
| `decode_item(&[u8]) -> Result<(Item, &[u8]), RlpError>` | The first item and what follows it |
| `decode_list(&[u8]) -> Result<Vec<Item>, RlpError>` | The items of a list's payload |
| `decode_integer(Item) -> Result<u128, RlpError>` | The number a byte string holds |

Decoding accepts only the one shortest form of each item: a single byte below `0x80` with a prefix, a long length that
would have fit the short form, and a length or integer with a leading zero are refused, as is a length past the data.
