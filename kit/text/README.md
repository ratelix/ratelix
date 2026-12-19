# text

Addresses and whole numbers as people, JSON and JSON-RPC write them. The command line and the server read and write
them through this crate alone.

| Function | What it does |
|---|---|
| `address::parse(&str) -> Result<Address, HexError>` | `0x` and 40 hex digits in either case |
| `address::show(Address) -> String` | `0x` and 40 lowercase hex digits |
| `decimal::parse::<T>(&str) -> Option<T>` | Decimal digits only, if the number fits `T` |
| `decimal::parse_u256(&str) -> Option<U256>` | Decimal digits only, below 2^256 |
| `decimal::format_u256(U256) -> String` | Decimal digits with no leading zero |
