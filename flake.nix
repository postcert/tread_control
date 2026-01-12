{
  description = "Development shell for tread_control - BLE treadmill controller";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
  };

  outputs = { self, nixpkgs, flake-utils }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        pkgs = import nixpkgs { inherit system; };
      in
      {
        devShells.default = pkgs.mkShell {
          buildInputs = with pkgs; [
            python3
            uv
            git

            # BLE dependencies
            bluez
            dbus

            # Rust toolchain
            rustc
            cargo
            pkg-config
            dbus.dev

            # WASM toolchain
            wasm-pack
            wasm-bindgen-cli
            lld
          ];

          shellHook = ''
            echo "tread_control dev shell"
            echo "Python version: $(python --version)"
            echo "uv version: $(uv --version)"

            # Create virtual environment if it doesn't exist (in python/ subfolder)
            if [ ! -d python/.venv ]; then
              echo "Creating virtual environment with uv..."
              ${pkgs.uv}/bin/uv venv python/.venv
            fi

            # Activate the virtual environment
            source python/.venv/bin/activate

            # Sync dependencies if uv.lock exists
            if [ -f python/uv.lock ]; then
              cd python && uv sync && cd ..
            fi
          '';
        };
      });
}
