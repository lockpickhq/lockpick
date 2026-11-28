#!/bin/sh
# Builds a fake release (one archive per target + SHA256SUMS) laid out like
# GitHub Releases, so the installers can be tested against a local server:
#   <out>/download/v0.1.0/<asset>   and   <out>/latest/download/<asset>
# Usage: make-fake-release.sh <out-dir>
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
out="$1"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

rustc -O -o "$work/lockpick" "$here/fake-lockpick.rs"
[ -f "$work/lockpick.exe" ] && mv "$work/lockpick.exe" "$work/lockpick"

rel="$out/download/v0.1.0"
mkdir -p "$rel" "$out/latest"
for t in x86_64-unknown-linux-musl aarch64-unknown-linux-musl x86_64-apple-darwin aarch64-apple-darwin; do
    tar -czf "$rel/lockpick-$t.tar.gz" -C "$work" lockpick
done
cp "$work/lockpick" "$work/lockpick.exe"
for t in x86_64-pc-windows-msvc aarch64-pc-windows-msvc; do
    (cd "$work" && python3 -c "import sys,zipfile; z=zipfile.ZipFile(sys.argv[1],'w'); z.write('lockpick.exe'); z.close()" "$rel/lockpick-$t.zip")
done
(cd "$rel" && for f in lockpick-*; do
    if command -v sha256sum >/dev/null 2>&1; then sha256sum "$f"; else shasum -a 256 "$f"; fi
done > SHA256SUMS)
rm -rf "$out/latest/download"
cp -R "$rel" "$out/latest/download"
