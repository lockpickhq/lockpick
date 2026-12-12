#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
# After a release: installs Lockpick the ways users do and checks that each
# one gives exactly the new version. Fails (and so fails the release) if any
# channel is missing it or lags behind.
#
#   sh packaging/verify-release.sh <version> <channel>...
#
# Channels:
#   npm     npm's `latest` tag is <version>, and `npx @lockpickhq/cli@<version>` runs it
#   script  the getlockpick.com installer (sh, or install.ps1 on Windows), with the signature required
#   brew    brew install lockpickhq/tap/lockpick
#   cargo   cargo install lockpick-cli --version <version>
#
# Registries and CDNs take a few minutes to catch up, so each channel is
# retried for up to VERIFY_TIMEOUT seconds (default 900) before it fails.
# The installer must verify the Sigstore signature (needs cosign on PATH);
# VERIFY_REQUIRE_SIGNATURE=0 skips that, for a local run without cosign.
set -u

version="${1:?usage: verify-release.sh <version> <channel>...}"
shift
[ $# -gt 0 ] || { echo "usage: verify-release.sh <version> <channel>..." >&2; exit 2; }
timeout="${VERIFY_TIMEOUT:-900}"
want="lockpick $version"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
case "$(uname -s)" in MINGW*|MSYS*|CYGWIN*) windows=true ;; *) windows=false ;; esac

check_version() { # check_version <binary>
    got="$("$1" --version 2>&1 | tr -d '\r')"
    echo "  $1 --version: $got"
    [ "$got" = "$want" ]
}

ch_npm() {
    latest="$(npm view @lockpickhq/cli dist-tags.latest 2>/dev/null)"
    case "$version" in
        *-*) ;; # a pre-release does not move `latest`
        *) [ "$latest" = "$version" ] || { echo "  npm latest is '$latest'"; return 1; } ;;
    esac
    got="$(cd "$work" && npx --yes "@lockpickhq/cli@$version" --version 2>&1 | tr -d '\r' | tail -1)"
    echo "  npx @lockpickhq/cli@$version --version: $got"
    [ "$got" = "$want" ]
}

# The installers read the version from LOCKPICK_VERSION, so this checks this
# release and not whatever `latest` is (a pre-release never becomes latest).
ch_script() {
    dir="$work/script"
    rm -rf "$dir"
    if $windows; then
        LOCKPICK_VERSION="$version" LOCKPICK_INSTALL_DIR="$(cygpath -w "$dir")" LOCKPICK_NO_MODIFY_PATH=1 \
            LOCKPICK_REQUIRE_SIGNATURE="${VERIFY_REQUIRE_SIGNATURE:-1}" \
            powershell -NoProfile -ExecutionPolicy Bypass -Command \
            'irm https://getlockpick.com/install.ps1 | iex' || return 1
        check_version "$dir/lockpick.exe"
    else
        curl -fsSL --proto '=https' --tlsv1.2 https://getlockpick.com/install |
            LOCKPICK_VERSION="$version" LOCKPICK_INSTALL_DIR="$dir" LOCKPICK_NO_MODIFY_PATH=1 \
            LOCKPICK_REQUIRE_SIGNATURE="${VERIFY_REQUIRE_SIGNATURE:-1}" sh || return 1
        check_version "$dir/lockpick"
    fi
}

ch_brew() {
    command -v brew >/dev/null 2>&1 || { echo "  brew is not installed here"; return 1; }
    export HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_INSTALL_CLEANUP=1 HOMEBREW_NO_ENV_HINTS=1
    # Uninstall first: brew refuses to untap while a formula from the tap is installed.
    if brew list --formula lockpick >/dev/null 2>&1; then
        brew uninstall --formula lockpick >/dev/null 2>&1 || true
    fi
    brew untap lockpickhq/tap >/dev/null 2>&1 || true # a fresh copy of the tap each try
    # Tap it again before asking: after the untap, `brew info` knows no
    # lockpickhq/tap/lockpick and prints nothing (0.3.1: the channel failed
    # for 900 s on a tap that held the release).
    brew tap lockpickhq/tap || { echo "  brew tap lockpickhq/tap failed"; return 1; }
    # A tap holds one version of a formula and cannot be pinned to another,
    # so the tap must already hold exactly this release (the homebrew job
    # pushes it before this runs).
    tap="$(brew info --json=v2 lockpickhq/tap/lockpick 2>/dev/null |
        sed -n 's/.*"stable": *"\([^"]*\)".*/\1/p' | head -1)"
    [ "$tap" = "$version" ] || { echo "  the tap's formula is at '$tap'"; return 1; }
    brew install lockpickhq/tap/lockpick || return 1
    check_version "$(brew --prefix)/bin/lockpick"
}

ch_cargo() {
    cargo install lockpick-cli --version "=$version" --locked --root "$work/cargo" || return 1
    if $windows; then check_version "$work/cargo/bin/lockpick.exe"; else check_version "$work/cargo/bin/lockpick"; fi
}

failed=""
for ch in "$@"; do
    case "$ch" in npm|script|brew|cargo) ;; *) echo "unknown channel: $ch" >&2; exit 2 ;; esac
    echo "== $ch"
    start="$(date +%s)" wait=30 ok=false
    while :; do
        if "ch_$ch"; then ok=true; break; fi
        [ $(( $(date +%s) - start + wait )) -le "$timeout" ] || break
        echo "  not yet; trying again in ${wait}s"
        sleep "$wait"
        wait=$(( wait * 2 > 240 ? 240 : wait * 2 ))
    done
    if $ok; then
        echo "ok: $ch gives $want" | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"
    else
        echo "::error::$ch does not give $want after ${timeout}s"
        echo "FAILED: $ch does not give $want" >> "${GITHUB_STEP_SUMMARY:-/dev/null}"
        failed="$failed $ch"
    fi
done

[ -z "$failed" ] || { echo "release $version is not installable through:$failed"; exit 1; }
