#!/usr/bin/env bash
# Build script for the treadmill web controller
# Run from the web directory

set -e

cd "$(dirname "$0")"

echo "Building WASM..."
cd ../crates/tread-wasm
RUSTFLAGS="--cfg=web_sys_unstable_apis" wasm-pack build --target web --out-dir ../../web/pkg

echo "Build complete! Files in web/pkg/"
echo ""
echo "To test locally, run a web server:"
echo "  cd web && python -m http.server 8080"
echo ""
echo "Then open http://localhost:8080 in Chrome/Edge"
