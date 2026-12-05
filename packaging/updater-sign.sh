#!/bin/sh
# Signs a release with the Lockpick minisign key and writes the desktop
# updater's latest.json (D23) and the CLI's SHA256SUMS.minisig (C9).
#
#   sh packaging/updater-sign.sh <signer> <dist> <version> <download base URL>
#
# <signer> is packaging/ci/minisign-sign built. The secret key and its
# password come only from TAURI_SIGNING_PRIVATE_KEY and
# TAURI_SIGNING_PRIVATE_KEY_PASSWORD; nothing here prints them. Every
# signature is verified against the public key in tauri.conf.json (or
# LOCKPICK_PUBKEY, for a dry run with a throwaway key) before it is used.
set -eu

signer="${1:?signer}"
dist="${2:?dist}"
version="${3:?version}"
base="${4:?download base URL}"

[ -n "${TAURI_SIGNING_PRIVATE_KEY:-}" ] || { echo "::error::TAURI_SIGNING_PRIVATE_KEY is not set"; exit 1; }
pubkey="${LOCKPICK_PUBKEY:-$(jq -r '.plugins.updater.pubkey' apps/desktop/src-tauri/tauri.conf.json)}"

# sign <file> <trusted comment>: <file>.minisig, checked before it is used.
sign() {
    "$signer" sign "$1" "$2"
    got="$("$signer" verify "$1" "$pubkey")"
    [ "$got" = "$2" ] || { echo "::error::$1: signed comment is '$got'"; exit 1; }
}

# The CLI (lockpick update) requires exactly this signed comment.
sign "$dist/SHA256SUMS" "lockpick v$version SHA256SUMS"

# Updater packages: the signed comment carries the version, which the app
# requires (requireSignedVersion), so a signed old package cannot be
# announced as a new one.
now="$(date -u +%s)"
platforms='{}'
add() { # add <file> <platform key>...
    file="$1"
    shift
    [ -f "$dist/$file" ] || { echo "::error::missing updater package $file"; exit 1; }
    if [ ! -f "$dist/$file.minisig" ]; then
        sign "$dist/$file" "$(printf 'timestamp:%s\tfile:%s\tversion:%s' "$now" "$file" "$version")"
    fi
    sig="$(base64 < "$dist/$file.minisig" | tr -d '\n')"
    for key in "$@"; do
        platforms="$(printf '%s' "$platforms" | jq --arg k "$key" --arg u "$base/$file" --arg s "$sig" '.[$k] = { url: $u, signature: $s }')"
    done
}
add lockpick-desktop-windows-x64-setup.exe windows-x86_64 windows-x86_64-nsis
add lockpick-desktop-windows-x64.msi windows-x86_64-msi
add lockpick-desktop-macos-universal.app.tar.gz darwin-x86_64 darwin-aarch64 darwin-x86_64-app darwin-aarch64-app
add lockpick-desktop-linux-x86_64.AppImage linux-x86_64 linux-x86_64-appimage
add lockpick-desktop-linux-amd64.deb linux-x86_64-deb
add lockpick-desktop-linux-x86_64.rpm linux-x86_64-rpm
# Only SHA256SUMS.minisig is published; the package signatures live in latest.json.
for f in "$dist"/lockpick-desktop-*.minisig; do rm -f "$f"; done

jq -n --arg v "$version" --arg d "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
    --arg n "Lockpick $version" \
    --argjson p "$platforms" \
    '{ version: $v, notes: $n, pub_date: $d, platforms: $p }' > "$dist/latest.json"
jq -r '.platforms | keys[]' "$dist/latest.json"
