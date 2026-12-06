#!/bin/sh
# Regenerates src/parser.c from the published tree-sitter-sequel crate
# (compact.py), or with --check fails if the committed file is not exactly
# what the script produces from it. The upstream crate is downloaded from
# crates.io and checked against the checksum below, the same one Cargo.lock
# had for it.
#
#   sh vendor/tree-sitter-sequel/regen.sh [--check]
#
# To update the grammar: bump VERSION and SHA256 (and the version in
# Cargo.toml), copy src/scanner.c and src/tree_sitter/parser.h from the new
# crate, run this script, and compare trees with the upstream parser.
set -eu

VERSION=0.3.13
SHA256=711e236e1ae0708f911d8413c3b5656f522416cba683ea91589aebc49eda1b5a

here="$(cd "$(dirname "$0")" && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

curl -fsSL --proto '=https' -o "$tmp/crate.tar.gz" \
    "https://static.crates.io/crates/tree-sitter-sequel/tree-sitter-sequel-$VERSION.crate"
echo "$SHA256  $tmp/crate.tar.gz" | sha256sum -c - >/dev/null
tar -xzf "$tmp/crate.tar.gz" -C "$tmp"
upstream="$tmp/tree-sitter-sequel-$VERSION"

python3 "$here/compact.py" "$upstream/src/parser.c" "$tmp/parser.c"
for f in src/scanner.c src/tree_sitter/parser.h LICENSE; do
    cmp -s "$upstream/$f" "$here/$f" || { echo "$f differs from tree-sitter-sequel $VERSION" >&2; exit 1; }
done

if [ "${1:-}" = "--check" ]; then
    if ! cmp -s "$tmp/parser.c" "$here/src/parser.c"; then
        echo "src/parser.c is not what compact.py makes from tree-sitter-sequel $VERSION; run regen.sh" >&2
        exit 1
    fi
    echo "src/parser.c matches tree-sitter-sequel $VERSION"
else
    cp "$tmp/parser.c" "$here/src/parser.c"
    echo "wrote src/parser.c from tree-sitter-sequel $VERSION"
fi
