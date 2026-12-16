# homns

Single-server private information retrieval demo using LWE (SimplePIR). The server holds a database of text records and answers queries without learning which record was requested. The browser client, compiled to WebAssembly, downloads a hint once, sends one fixed-size query, and decrypts the fixed-size answer locally.

## Parameters

`n = 1024`, `q = 2^32`, plaintext modulus `p = 256`, error = centered binomial with `eta = 82` (sigma 6.403). Reference table: `https://raw.githubusercontent.com/ahenzinger/simplepir/main/pir/params.csv` lists `log n = 10, log q = 32, sigma = 6.4` with `p = 991` at `2^13` samples; this implementation uses at most `2^12` samples per secret.

## Usage

```
just run
just test
```

`just run` builds the wasm client and starts `homns-server` on `127.0.0.1:3210` with `RECORDS_DIR=server/tests/fixtures/records`. `just test` runs `cargo test --workspace` and clippy.

## HTTP

| Method | Path | Success | Failure |
| --- | --- | --- | --- |
| GET | `/pir` | 308 to `/pir/` | |
| GET | `/pir/` | 200 `text/html` index page | |
| GET | `/pir/healthz` | 200 `ok` | |
| GET | `/pir/meta` | 200 JSON `Meta`, `Cache-Control: no-cache` | |
| GET | `/pir/hint/{digest}` | 200 `application/octet-stream`, `Cache-Control: public, max-age=31536000, immutable` | 404 unknown digest |
| POST | `/pir/query/{digest}` | 200 `application/octet-stream`, `Cache-Control: no-store` | 409 digest mismatch, 400 body length not `query_len_bytes`, 413 body above `query_len_bytes` |
| GET | `/pir/static/*` | files under `STATIC_DIR` | 404 |

## Scope

- Anonymity set equals the record count.
- The origin and any intermediary see client IP and timing.
- Not audited.
