#!/bin/sh
# Builds the release CLI for one target, the same way everywhere: the Release
# workflow and the reproducibility check both call this, so a hash that
# matches between two runners is the hash that gets published (S9).
#
#   sh packaging/build-cli.sh <target> [zig]
#
# With "zig", builds with cargo-zigbuild (static musl). Output:
# target/<target>/release/lockpick[.exe].
#
# What makes the build reproducible:
# - the compiler comes from rust-toolchain.toml (a fixed version);
# - Cargo.lock is used as is (--locked);
# - SOURCE_DATE_EPOCH is the commit time, not the clock;
# - absolute paths of the checkout and of the Cargo home are rewritten
#   (--remap-path-prefix), so building in another folder gives the same bytes;
# - the release profile is lto = "thin", codegen-units = 1, strip = true.
set -eu

target="${1:?usage: build-cli.sh <target> [zig]}"
mode="${2:-}"

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

SOURCE_DATE_EPOCH="$(git log -1 --format=%ct)"
export SOURCE_DATE_EPOCH
export CARGO_INCREMENTAL=0

# rustc sees native paths: under Git Bash on Windows that is D:\a\..., not
# the /d/a/... form of this shell.
native() { if command -v cygpath >/dev/null 2>&1; then cygpath -w "$1"; else printf '%s' "$1"; fi; }
src="$(native "$root")"
cargo_home="$(native "${CARGO_HOME:-$HOME/.cargo}")"
RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$src=/lockpick --remap-path-prefix=$cargo_home=/cargo"
export RUSTFLAGS

# The shipped CLI leaves out the PDF engine (feature `pdf`, Typst): it takes
# the binary from under 21 MiB to about 52 MiB. `--format html` prints to PDF
# from any browser; `cargo install lockpick-cli` and the desktop app have PDF.
features="--no-default-features"

if [ "$mode" = "zig" ]; then
    cargo zigbuild --release --locked -p lockpick-cli $features --target "$target"
else
    cargo build --release --locked -p lockpick-cli $features --target "$target"
fi
