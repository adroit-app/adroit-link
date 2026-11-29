# Run `nix develop` (or use direnv) first so every tool is on PATH.

set shell := ["bash", "-euo", "pipefail", "-c"]

# List the recipes.
default:
    @just --list

# Format every source.
fmt:
    cargo fmt --all
    nix fmt flake.nix

# Check formatting without changing files.
fmt-check:
    cargo fmt --all --check

# Lint with every warning as an error.
lint:
    cargo clippy --workspace --all-targets --locked -- -D warnings

# Run the tests.
test:
    cargo test --workspace --locked

# Build what a browser client links for wasm32, as Adroit Web does, and the
# link without its native parts on this machine too.
check-wasm:
    cargo clippy --locked -p adroit-link -p adroit-protocol -p adroit-model --no-default-features --target wasm32-unknown-unknown -- -D warnings
    cargo clippy --locked -p adroit-link --no-default-features --all-targets -- -D warnings

# Write the Swift bindings Adroit for iOS builds on into target/swift.
[macos]
swift:
    cargo build --locked -p adroit-link-ffi
    cargo run --locked -p adroit-link-ffi --bin uniffi-bindgen -- generate --library target/debug/libadroit_link_ffi.dylib --language swift --out-dir target/swift

# Everything CI runs, on every OS.
ci: fmt-check lint test check-wasm
