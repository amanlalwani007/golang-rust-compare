#!/usr/bin/env bash
# Run the performance-comparison exercise in both languages, back to back.
set -u

# Ensure a rustup-installed toolchain is visible even in non-login shells.
export PATH="$HOME/.cargo/bin:$PATH"

cd "$(dirname "$0")/.." || exit 1
tmp="${TMPDIR:-/tmp}/golang-rust-compare"
mkdir -p "$tmp"

echo "########## Go ##########"
go run ./07-exercises/exercise03-performance-comparison/go

echo
echo "########## Rust ##########"
rustc --edition 2021 -O \
    07-exercises/exercise03-performance-comparison/rust/main.rs \
    -o "$tmp/ex03-bench"
"$tmp/ex03-bench"
