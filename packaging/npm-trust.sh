#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
# One-time setup, run by an owner of the @lockpickhq npm scope on their own
# machine (needs `npm login` with 2FA and npm 11.10+): makes release.yml in
# the `release` environment the trusted publisher of every Lockpick npm
# package. Safe to run again: it lists what is there first.
#
#   sh packaging/npm-trust.sh            list, then add what is missing
#   sh packaging/npm-trust.sh --list     only list
set -eu

repo="lockpickhq/lockpick"
packages="@lockpickhq/cli
@lockpickhq/cli-win32-x64
@lockpickhq/cli-win32-arm64
@lockpickhq/cli-darwin-x64
@lockpickhq/cli-darwin-arm64
@lockpickhq/cli-linux-x64
@lockpickhq/cli-linux-arm64"

npm whoami >/dev/null 2>&1 || { echo "run 'npm login' first (an owner of @lockpickhq)" >&2; exit 1; }

err="$(mktemp)"
trap 'rm -f "$err"' EXIT
for p in $packages; do
    echo "== $p"
    # A package not on npm yet has nothing to list (E404); any other error
    # stops here instead of passing for "no trusted publisher".
    if ! current="$(npm trust list "$p" --json 2>"$err")"; then
        if grep -q 'E404' "$err"; then
            current='[]'
        else
            cat "$err" >&2
            echo "could not list the trusted publishers of $p" >&2
            exit 1
        fi
    fi
    echo "$current"
    [ "${1:-}" = "--list" ] && continue
    # The exact values, quoted: not any text that merely contains release.yml.
    if printf '%s' "$current" | grep -q '"release\.yml"' &&
        printf '%s' "$current" | grep -q "\"$repo\""; then
        echo "already trusts release.yml; check above that the environment is 'release' and publishing is allowed"
        continue
    fi
    npm trust github "$p" --repo "$repo" --file release.yml --env release --allow-publish --yes
done
echo
echo "Then, on npmjs.com, each package > Settings > Publishing access:"
echo "'Require two-factor authentication and disallow tokens'."
