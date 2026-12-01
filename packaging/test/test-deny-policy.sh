#!/bin/sh
# Proves the cargo-deny policy (deny.toml) actually blocks: a throwaway crate
# that depends on a version with a known RUSTSEC advisory must fail
# `cargo deny check advisories`, and the same crate on the fixed version must
# pass. Nothing vulnerable is committed: the crate is created in a temporary
# folder. Needs cargo and cargo-deny on PATH, and network access.
#
#   sh packaging/test/test-deny-policy.sh
set -eu

root="$(cd "$(dirname "$0")/../.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

canary() { # canary <smallvec version>: a one-dependency crate in $work/<version>
    dir="$work/$1"
    mkdir -p "$dir/src"
    : > "$dir/src/lib.rs"
    cat > "$dir/Cargo.toml" <<TOML
[package]
name = "deny-canary"
version = "0.0.0"
edition = "2021"
license = "MIT"
publish = false

[dependencies]
smallvec = "=$1"

[workspace]
TOML
    (cd "$dir" && cargo generate-lockfile --quiet)
}

# RUSTSEC-2021-0003: smallvec 1.6.0 buffer overflow in insert_many, fixed in 1.6.1.
canary 1.6.0
canary 1.6.1

if cargo deny --manifest-path "$work/1.6.0/Cargo.toml" --config "$root/deny.toml" check advisories >"$work/bad.log" 2>&1; then
    cat "$work/bad.log"
    echo "FAIL: cargo deny accepted a crate with RUSTSEC-2021-0003" >&2
    exit 1
fi
grep -q "RUSTSEC-2021-0003" "$work/bad.log" || {
    cat "$work/bad.log"
    echo "FAIL: cargo deny failed, but not because of RUSTSEC-2021-0003" >&2
    exit 1
}
echo "ok: a known advisory fails the check"

cargo deny --manifest-path "$work/1.6.1/Cargo.toml" --config "$root/deny.toml" check advisories >"$work/good.log" 2>&1 || {
    cat "$work/good.log"
    echo "FAIL: cargo deny rejected the fixed version" >&2
    exit 1
}
echo "ok: the fixed version passes"
