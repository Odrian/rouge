set shell := ["bash", "-euo", "pipefail", "-c"]
set windows-shell := ["pwsh", "-NoLogo", "-NoProfile", "-NonInteractive", "-Command"]

check:
    cargo fmt --all
    cargo check --workspace --all-targets --quiet
    cargo clippy --workspace --all-targets --quiet -- -D warnings

ci:
    cargo fmt --all
    cargo check --workspace --all-targets --quiet
    cargo clippy --workspace --all-targets --quiet
    cargo build --workspace --quiet
    cargo test --workspace --all-targets --quiet --no-fail-fast
    cargo clippy --package tree_viewer --lib --no-default-features --target wasm32-unknown-unknown --quiet
    trunk build --locked --quiet

run-desktop:
    cargo run -p tree_viewer

run-web:
    trunk serve --locked

web-build:
    trunk build --release --locked

stats:
    nix run nixpkgs#cloc -- . --include-ext=rs --by-file --not-match-f='_test\.rs$'
