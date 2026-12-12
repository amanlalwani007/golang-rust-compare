#!/usr/bin/env bash
# Build and run every exercise that is safe to run non-interactively.
# The deliberate deadlock/panic modes are available through each exercise's
# README and are not part of this smoke test.
set -u

# Ensure a rustup-installed toolchain is visible even in non-login shells.
export PATH="$HOME/.cargo/bin:$PATH"

cd "$(dirname "$0")/.." || exit 1
tmp="${TMPDIR:-/tmp}/golang-rust-compare"
mkdir -p "$tmp"
fail=0

run_go() {
    echo "== go: $1"
    if ! go run "$1"; then
        echo "FAILED: $1"
        fail=1
    fi
    echo
}

run_rust() {
    local src=$1 name=$2
    echo "== rust: $src"
    if rustc --edition 2021 -O "$src" -o "$tmp/$name" && "$tmp/$name"; then
        :
    else
        echo "FAILED: $src"
        fail=1
    fi
    echo
}

run_go ./07-exercises/exercise01-channel-buffers/go
run_rust 07-exercises/exercise01-channel-buffers/rust/main.rs ex01

go run ./07-exercises/exercise02-deadlock-patterns/go safe
rustc --edition 2021 -O 07-exercises/exercise02-deadlock-patterns/rust/main.rs -o "$tmp/ex02" \
    && "$tmp/ex02" safe

run_go ./07-exercises/exercise03-performance-comparison/go
run_rust 07-exercises/exercise03-performance-comparison/rust/main.rs ex03

go run ./07-exercises/exercise04-error-propagation/go safe
rustc --edition 2021 -O 07-exercises/exercise04-error-propagation/rust/main.rs -o "$tmp/ex04" \
    && "$tmp/ex04" safe

run_go ./07-exercises/exercise05-lightweight/go
run_rust 07-exercises/exercise05-lightweight/rust/main.rs ex05

run_go ./07-exercises/exercise06-rwlock-patterns/go
run_rust 07-exercises/exercise06-rwlock-patterns/rust/main.rs ex06

run_go ./07-exercises/exercise07-fire-and-forget/go
run_rust 07-exercises/exercise07-fire-and-forget/rust/main.rs ex07

if [ "$fail" -ne 0 ]; then
    echo "some examples failed"
    exit 1
fi
echo "all examples completed"
