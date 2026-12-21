#!/bin/sh -e
# Every check a change has to pass. The licence check needs: cargo install cargo-deny
cd "$(dirname "$0")"
# The folders that earlier test runs worked in.
find target/tmp -maxdepth 1 \( -name 'studio-*' -o -name 'display-*' \) -exec rm -rf {} + 2>/dev/null || true
cargo fmt --all -- --check
# Includes the list of what real-time code may not use (clippy.toml in the real-time crates).
cargo clippy --workspace --all-targets -- -D warnings
# The debug run has the trap for allocation on the audio thread.
cargo test --workspace
cargo test --workspace --release
cargo deny check licenses
