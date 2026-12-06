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

# Build the link for wasm32, as a browser client links it, and without its
# native parts on this machine too.
check-wasm:
    cargo clippy --locked -p adroit-link --no-default-features --target wasm32-unknown-unknown -- -D warnings
    cargo clippy --locked -p adroit-link --no-default-features --all-targets -- -D warnings

# Everything CI runs, on every OS.
ci: fmt-check lint test check-wasm
