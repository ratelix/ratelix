# rpc

A JSON-RPC client for a BNB Smart Chain node, over plain HTTP/1.1 and `std::net`. There is no TLS: point it at a local
node or a local proxy, as `http://127.0.0.1:8545/`.

| Call | Method | Gives |
|---|---|---|
| `Client::new(url)` | | a client for `http://host[:port][/path]`, IPv6 hosts in brackets |
| `request(method, params)` | any | the reply's `result`, or the node's error |
| `eth_call(to, data_hex, block)` | `eth_call` | the return data's bytes |
| `get_logs(address, topics, from, to)` | `eth_getLogs` | each log with its address, topics, data, block, index and transaction |
| `block_number()` | `eth_blockNumber` | the latest block's number |
| `get_code(address, block)` | `eth_getCode` | the code at the address, empty where there is none |
| `transaction_count(address, block)` | `eth_getTransactionCount` | how many transactions the address has sent, its next nonce |
| `send_raw(signed_hex)` | `eth_sendRawTransaction` | the transaction's hash |

Each request opens one connection and closes it. A connection must open within 5 s, each read and write must progress
within 20 s, and the whole request must finish within 60 s. A reply over 16 MiB, or a head over 16 KiB, is refused.
Replies may be framed by `Content-Length`, by chunks, or by closing the connection.

Every failure is an `RpcError`: a bad URL, an unreachable host, a timeout, a reply too large, bad HTTP, a non-2xx
status, bad JSON, the node's own error (with revert data, for `eth_call`), or a reply of the wrong shape.
