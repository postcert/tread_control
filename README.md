# tread-control

Controller for EsangLinker/GoPlus treadmill.
Phone app requires location + login so I've lazily llm'ed up a quick solution.
Will be adding tracking, timeouts, etc and at least a simple iOS application next.

**Web App:** https://postcert.github.io/tread_control/

## Safety

**Use at your own risk.**
**The treadmill will continue to run on connnection loss**

There is a minimal safety limit to avoid going over the suggested "walking speeds":

- CLI: Use the `--unlock-speed` flag or press `u` in interactive mode
- Web: Check the "Unlock full speed range" checkbox (requires confirmation)

**I have not looked into kilometer settings in the manufacturer app and how that affects sent speeds**

## Project Structure

```
tread_control/
├── crates/              # Rust crates
│   ├── tread-protocol/  # Protocol encoding/decoding (no_std)
│   ├── tread-ble-trait/ # BLE abstraction traits
│   ├── tread-native/    # Desktop BLE (btleplug)
│   ├── tread-wasm/      # Web Bluetooth (WASM)
│   └── tread-cli/       # CLI binaries
├── web/                 # Web interface
└── reference/           # Protocol documentation
```

## CLI Usage

```bash
# Build CLI tools
cargo build --release

# Scan for BLE devices
cargo run --bin tread-scan

# Connect and control (speed limited to 2.5 mph)
cargo run --bin tread-control -- --device <device-address> start
cargo run --bin tread-control -- --device <device-address> speed 2.0
cargo run --bin tread-control -- --device <device-address> interactive

# Unlock full speed range (0.6-7.5 mph)
cargo run --bin tread-control -- --device <device-address> --unlock-speed speed 5.0
```

## Web Interface

See [web/README.md](web/README.md) for deployment options.

```bash
# Build WASM
cd crates/tread-wasm
RUSTFLAGS="--cfg=web_sys_unstable_apis" wasm-pack build --target web --out-dir ../../web/pkg

# Serve locally
cd web && python -m http.server 8080
```

## Development

Uses Nix flakes for reproducible development:

```bash
nix develop
```
