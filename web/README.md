# Treadmill Web Controller

Web-based BLE treadmill controller using Web Bluetooth API.

## Browser Support

Web Bluetooth requires:
- **Chrome/Edge** (desktop or Android)
- **Opera**
- **NOT supported**: Firefox, Safari

## Local Development

```bash
# Build WASM (from this directory)
./build.sh

# Or manually:
cd ../crates/tread-wasm
RUSTFLAGS="--cfg=web_sys_unstable_apis" wasm-pack build --target web --out-dir ../../web/pkg

# Serve locally
python -m http.server 8080
# Open http://localhost:8080
```

## Deployment

### GitHub Pages

1. Enable Pages in repo settings (Settings → Pages → Source: GitHub Actions)
2. Push to main branch - the workflow builds and deploys automatically

### Cloudflare Pages

1. Connect your repo to Cloudflare Pages
2. Build settings:
   - **Build command**: `cd crates/tread-wasm && curl https://rustwasm.github.io/wasm-pack/installer/init.sh -sSf | sh && RUSTFLAGS="--cfg=web_sys_unstable_apis" wasm-pack build --target web --out-dir ../../web/pkg`
   - **Build output directory**: `web`
   - **Root directory**: `/`
3. Environment variables:
   - `RUSTUP_TOOLCHAIN`: `stable`

### Manual Hosting

Just build locally and upload the `web/` folder (including `pkg/`) to any static host.

## Usage

1. Click **Connect** to open the browser's Bluetooth device picker
2. Select your treadmill (filtered by service UUID)
3. Use the controls to start/stop and adjust speed
