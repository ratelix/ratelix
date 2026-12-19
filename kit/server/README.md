# server

The launchpad's server. It follows the launch factory and every curve it made through a node's JSON-RPC, keeps
launches and trades in memory, answers the web app's API from them, and serves `web/` and `brand/`.

```
server kit/server/config.example.json
```

Run it from the repository's root: static files come from `web/` and `brand/`, and promises from
`programs/{launchpad,curve,token}/promises.json`, all relative to the working directory.

## Configuration

| Key | What it is |
|---|---|
| `listen` | the address to serve on, as `127.0.0.1:8080` |
| `rpc` | the node, `http://host[:port][/path]`; there is no TLS, so use a local node or proxy |
| `chainId` | 97 for Chapel, 56 for mainnet |
| `factory`, `wbnb` | the launch factory's and WBNB's addresses |
| `startBlock` | the block the factory was deployed in |
| `explorer` | the block explorer's base URL, for the web app's links |

The curve terms every launch shares are read once at start-up from the factory's `terms()`, so the node must answer
before the server starts.

## API

| Request | Answer |
|---|---|
| `GET /api/config` | `chainId`, `factory`, `wbnb`, `explorer` |
| `GET /api/launches?offset=0&limit=50` | `total` and up to 100 `items`, newest first |
| `GET /api/token/{token}` | the item, with `supply`, `reservesWei`, `reservesTokens`, `pair`, the last 100 `trades` and `promises` |
| `GET /api/quote/{curve}?buyWei=` or `?sellTokens=` | `tokens` or `wei`, from the curve's `quoteBuy` or `quoteSell` |
| `GET /…`, `GET /brand/…` | a file of `web/` or `brand/` |

Amounts are decimal strings in wei or token base units, and addresses are `0x` and 40 lowercase hex digits. A price is
wei per whole token (10^18 base units), rounded down, and saturates at 2^128 - 1. An error is `{ "error": "…" }` with a 4xx or 5xx status.

## How it works

- **Indexing.** One thread asks for logs in ranges of up to 2,000 blocks, up to 3 blocks behind the head: first the
  factory's `Launched`, then every `Bought`, `Sold` and `Graduated`, keeping those from known curves. A range the node
  refuses is halved; a range is applied whole or retried whole. A launch's supply is read once with `totalSupply()`.
  Raised BNB and tokens sold follow the curve's own bookkeeping, so reserves and price come from memory.
- **Serving.** One thread accepts connections and answers one request on each. A request's head is at most 8 KiB and
  must arrive within 10 s. Only `GET` is served. Arguments are checked as the request is routed, so handlers take
  typed values.
- **Files.** A path segment may hold only letters, digits, `.`, `_` and `-`, and may not start with `.`; a link is not
  followed; a file is at most 8 MiB.
- **Quotes.** Only a curve the index knows is called, so the server never relays a call to another contract.
