#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
# Publishes the workspace crates to crates.io, safe to run again.
#
#   sh packaging/publish-crates.sh            publish what is missing
#   sh packaging/publish-crates.sh --check    only report, publish nothing
#
# 1. Lists every publishable workspace crate and its version (cargo metadata).
# 2. Asks the crates.io sparse index which of them already have that version:
#    those are skipped (a re-run of the release never fails on them).
# 3. A crate that does not exist on crates.io yet cannot be published with
#    trusted publishing (crates.io needs the crate before it accepts a trusted
#    publisher). Then nothing at all is published and the job fails, naming
#    the crates and the one-time commands, so the release never ships half a
#    dependency tree.
# 4. Publishes the rest with one `cargo publish --workspace`, which orders
#    them by dependency and waits for each one to reach the index.
#
# Needs: cargo, curl, jq. CARGO_REGISTRY_TOKEN comes from the trusted
# publishing step of release.yml.
set -eu

check_only=false
[ "${1:-}" = "--check" ] && check_only=true

index_path() { # crates.io sparse index path of a crate name (all ours are 4+ chars)
    n="$(printf '%s' "$1" | tr '[:upper:]' '[:lower:]')"
    case ${#n} in
        1) echo "1/$n" ;;
        2) echo "2/$n" ;;
        3) echo "3/$(printf '%s' "$n" | cut -c1)/$n" ;;
        *) echo "$(printf '%s' "$n" | cut -c1-2)/$(printf '%s' "$n" | cut -c3-4)/$n" ;;
    esac
}

crates="$(cargo metadata --no-deps --format-version 1 --locked |
    jq -r '.packages[] | select(.publish != []) | "\(.name) \(.version)"')"
[ -n "$crates" ] || { echo "no publishable crates found" >&2; exit 1; }

published="" missing_crates="" todo=""
tmp="$(mktemp)"
trap 'rm -f "$tmp"' EXIT
while read -r name version; do
    # Retries and a time limit: a hung or flaky index request must neither
    # hang the release nor pass for "not published".
    code="$(curl -sS --retry 3 --retry-delay 2 --connect-timeout 10 --max-time 30 \
        -o "$tmp" -w '%{http_code}' -A 'lockpick-release (github.com/lockpickhq/lockpick)' \
        "https://index.crates.io/$(index_path "$name")")"
    case "$code" in
        200)
            # The index is one JSON object per line, one line per version.
            if [ -n "$(jq -c --arg v "$version" 'select(.vers == $v)' "$tmp")" ]; then
                echo "skip    $name@$version (already on crates.io)"
                published="$published $name"
            else
                echo "publish $name@$version"
                todo="$todo $name"
            fi ;;
        404)
            echo "NEW     $name@$version (not on crates.io yet)"
            missing_crates="$missing_crates $name" ;;
        *)
            echo "::error::crates.io index answered HTTP $code for $name" >&2
            exit 1 ;;
    esac
done <<EOF
$crates
EOF

if [ -n "$missing_crates" ]; then
    echo "::error::these crates are not on crates.io yet, so trusted publishing cannot publish them:$missing_crates"
    echo "One-time fix, by an owner: create a crates.io token that expires in a day"
    echo "(scopes publish-new + publish-update), then, from a checkout of the tag:"
    exclude=""
    for c in $published; do exclude="$exclude --exclude $c"; done
    echo "  CARGO_REGISTRY_TOKEN=<token> cargo publish --workspace --locked$exclude"
    echo "(cargo orders the crates by dependency; --exclude skips the crates"
    echo "already on crates.io at this version), revoke the token, and add the"
    echo "trusted publisher on every crate (docs/RELEASING.md, one-time setup)."
    exit 1
fi

if [ -z "$todo" ]; then
    echo "every crate is already published; nothing to do"
    exit 0
fi

if $check_only; then
    echo "check only: would publish$todo"
    exit 0
fi

set -- --workspace --locked
for c in $published; do set -- "$@" --exclude "$c"; done
echo "cargo publish $*"
cargo publish "$@"
