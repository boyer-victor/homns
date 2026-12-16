build-wasm:
    cargo build -p homns-web --profile wasm-release --target wasm32-unknown-unknown
    wasm-bindgen target/wasm32-unknown-unknown/wasm-release/homns_web.wasm --out-dir static/web --target web --no-typescript

run records="server/tests/fixtures/records": build-wasm
    RECORDS_DIR={{records}} cargo run -p homns-server

test:
    cargo test --workspace
    cargo clippy --workspace --all-targets -- -D warnings
