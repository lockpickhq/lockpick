#!/bin/sh
# Installs a pinned CI tool from its official release, after checking the
# archive against the SHA-256 written here (not one downloaded next to it).
# Linux x86_64 only (the CI and release jobs that need these run there).
#
#   sh packaging/ci/install-tool.sh cargo-deny|cargo-cyclonedx
#
# To update a tool: change the version, download the archive, compare
# `sha256sum` with the .sha256 file of the release, and change the hash.
set -eu

tool="${1:?usage: install-tool.sh cargo-deny|cargo-cyclonedx}"

case "$tool" in
    cargo-deny)
        version=0.20.2
        file="cargo-deny-$version-x86_64-unknown-linux-musl.tar.gz"
        url="https://github.com/EmbarkStudios/cargo-deny/releases/download/$version/$file"
        sha256=9f12ed4c49936e09b48bf862b595cde2fe64fcbd9d74dfacac6131ca824c8d5f
        ;;
    cargo-cyclonedx)
        version=0.5.10
        file="cargo-cyclonedx-x86_64-unknown-linux-musl.tar.xz"
        url="https://github.com/CycloneDX/cyclonedx-rust-cargo/releases/download/cargo-cyclonedx-$version/$file"
        sha256=528be9dd99ae522c3ee14fb881fd0cbf51767e8f12b74248f437e6a66b1a3c1b
        ;;
    *)
        echo "unknown tool: $tool" >&2
        exit 2
        ;;
esac

bin="${CARGO_HOME:-$HOME/.cargo}/bin"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

curl --proto '=https' --proto-redir '=https' --tlsv1.2 -fsSL --retry 3 -o "$work/$file" "$url"
echo "$sha256  $work/$file" | sha256sum -c --quiet -

mkdir -p "$work/x" "$bin"
tar -xf "$work/$file" -C "$work/x"
found="$(find "$work/x" -type f -name "$tool" | head -1)"
[ -n "$found" ] || { echo "$tool not found in $file" >&2; exit 1; }
install -m 0755 "$found" "$bin/$tool"
cargo "${tool#cargo-}" --version
