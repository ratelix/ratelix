# json

A strict JSON parser and writer for the kit's off-chain tools.

- `parse(text) -> Result<Value, ParseError>` takes exactly RFC 8259: no comments, no trailing commas, no single quotes,
  no lone surrogates, no control characters inside strings, nothing after the value.
- A number stays as its decimal text in `Value::Number`, so a 256-bit amount is never rounded through a float.
- Input is refused above 16 MiB and nesting above 64 levels, so a hostile reply cannot exhaust memory or the stack.
- `Value::write` appends compact JSON, and `write_lines` puts each top-level item or member on its own line; `object`
  and `text` build values; `get` finds an object's first member of a name; `as_text` reads a string.

An object keeps its members in order and duplicates are kept; `get` sees the first.
