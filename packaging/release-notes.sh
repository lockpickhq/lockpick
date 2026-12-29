#!/bin/sh
# Prints the release notes for a version: its CHANGELOG.md section plus the
# install and verification instructions.
# Usage: release-notes.sh <version>
set -eu
version="$1"
root="$(cd "$(dirname "$0")/.." && pwd)"
awk -v v="$version" '
    /^## \[/ { if (found) exit; if (index($0, "## [" v "]") == 1) { found = 1; next } }
    found { print }
' "$root/CHANGELOG.md"
cat <<'NOTES'

## Desktop app

| System | File |
|---|---|
| Windows 10/11 x64 | `lockpick-desktop-windows-x64-setup.exe` (per user, no admin, English and Portuguese). For IT: `lockpick-desktop-windows-x64.msi` (or `-pt-BR.msi`) |
| macOS 11+ (Apple silicon and Intel) | `lockpick-desktop-macos-universal.dmg` |
| Linux x86_64 | `lockpick-desktop-linux-x86_64.AppImage`, `lockpick-desktop-linux-amd64.deb`, `lockpick-desktop-linux-x86_64.rpm` |

Or pick it for your system at https://getlockpick.com/download. The
installers are not code-signed yet, so Windows SmartScreen ("More info" >
"Run anyway") and macOS Gatekeeper (System Settings > Privacy & Security >
"Open Anyway") warn on first launch. Check the SHA-256 against `SHA256SUMS`.

## Install the CLI

```sh
# Linux, macOS
curl -fsSL https://getlockpick.com/install | sh
# Windows (PowerShell)
irm https://getlockpick.com/install.ps1 | iex
# Node.js
npx @lockpickhq/cli scan
```

## Verify

`SHA256SUMS` lists the SHA-256 of every archive and is signed keylessly with
Sigstore by the release workflow (`SHA256SUMS.sigstore.json`):

```sh
cosign verify-blob --bundle SHA256SUMS.sigstore.json \
  --certificate-identity-regexp '^https://github\.com/lockpickhq/lockpick/\.github/workflows/release\.yml@refs/tags/v' \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com SHA256SUMS
sha256sum --ignore-missing -c SHA256SUMS
```
NOTES
