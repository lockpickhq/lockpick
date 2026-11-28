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

## Install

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
