# Treadmill Control - Build Tasks

set dotenv-load := false

# Default task - show available commands
default:
    @just --list

# Build all native binaries
build:
    cargo build --release

# Build WASM package for web
build-wasm:
    #!/usr/bin/env bash
    set -euo pipefail
    cd crates/tread-wasm
    RUSTFLAGS="--cfg=web_sys_unstable_apis" wasm-pack build --target web --out-dir ../../web/pkg

# Run local web server (port 8080)
serve port="8080": build-wasm
    python3 -m http.server {{port}} --directory web

# Run local web server without rebuilding
serve-only port="8080":
    python3 -m http.server {{port}} --directory web

# Scan for BLE devices
scan:
    cargo run --release --bin tread-scan

# Connect to treadmill (interactive mode)
connect device:
    cargo run --release --bin tread-control -- --device {{device}} interactive

# Connect with speed unlocked
connect-unlocked device:
    cargo run --release --bin tread-control -- --device {{device}} --unlock-speed interactive

# Run tests
test:
    cargo test --workspace

# Check all targets compile
check:
    cargo check --workspace
    cd crates/tread-wasm && cargo check --target wasm32-unknown-unknown

# Format code
fmt:
    cargo fmt --all

# Lint code
lint:
    cargo clippy --workspace -- -D warnings

# Clean build artifacts
clean:
    cargo clean
    rm -rf web/pkg

# Watch and rebuild WASM on changes
watch-wasm:
    cargo watch -w crates/tread-wasm -w crates/tread-protocol -s "just build-wasm"

# Full CI check
ci: fmt lint test check
