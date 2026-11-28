#!/bin/sh
# Renders the Homebrew formula and the winget manifests for a release from
# the templates next to this script and the release's SHA256SUMS.
# Usage: render.sh <version> <SHA256SUMS> <out-dir>
#   out/homebrew/lockpick.rb
#   out/winget/manifests/l/LockpickHQ/Lockpick/<version>/*.yaml
# RELEASES_REPO (default lockpickhq/lockpick-releases) sets the download host.
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
version="$1"; sums="$2"; out="$3"
base_url="https://github.com/${RELEASES_REPO:-lockpickhq/lockpick-releases}/releases/download/v${version}"

script="s|@VERSION@|${version}|g; s|@BASE_URL@|${base_url}|g; s|@DATE@|$(date -u +%Y-%m-%d)|g;"
while read -r sha file; do
    file="${file#\*}"
    target="${file#lockpick-}"; target="${target%.tar.gz}"; target="${target%.zip}"
    script="${script} s|@SHA_${target}@|${sha}|g;"
done < "$sums"

render() {
    mkdir -p "$(dirname "$2")"
    sed "$script" "$1" > "$2"
    if grep -n '@[A-Za-z_0-9-]*@' "$2"; then
        echo "render.sh: $2 has unfilled placeholders (missing from $sums?)" >&2
        exit 1
    fi
}

render "$here/homebrew/lockpick.rb.in" "$out/homebrew/lockpick.rb"
w="$out/winget/manifests/l/LockpickHQ/Lockpick/$version"
for f in "$here"/winget/*.yaml.in; do
    name="$(basename "$f" .in)"
    render "$f" "$w/$name"
done
echo "rendered $out/homebrew/lockpick.rb and $w"
