#!/bin/sh
# Writes the CycloneDX SBOMs of everything a release ships into <out> (S7):
#
#   lockpick-cli.cdx.json               the CLI and the engine (Rust crates)
#   lockpick-desktop.cdx.json           the desktop app's Rust side (Tauri)
#   lockpick-desktop-frontend.cdx.json  the desktop app's web front end (npm,
#                                       production dependencies only)
#
#   sh packaging/sbom.sh <out>
#
# Needs cargo-cyclonedx (packaging/ci/install-tool.sh cargo-cyclonedx) and
# npm. Reads only the lockfiles: nothing is built or installed.
set -eu

out="${1:?usage: sbom.sh <out>}"
root="$(cd "$(dirname "$0")/.." && pwd)"
mkdir -p "$out"
out="$(cd "$out" && pwd)"
cd "$root"

# All targets we ship, not only the host's; build-only crates left out.
cdx() { # cdx <manifest> <crate dir> <name>
    cargo cyclonedx --manifest-path "$1" --format json --spec-version 1.5 \
        --target all --no-build-deps --override-filename "$3" -q
    mv "$2/$3.json" "$out/$3.json"
    # cargo-cyclonedx writes one per workspace member; keep only the one above.
    find crates apps/desktop/src-tauri -maxdepth 2 -name "$3.json" -exec rm -f {} +
}

cdx crates/cli/Cargo.toml crates/cli lockpick-cli.cdx
cdx apps/desktop/src-tauri/Cargo.toml apps/desktop/src-tauri lockpick-desktop.cdx

(cd apps/desktop && npm sbom --sbom-format cyclonedx --omit dev --package-lock-only) \
    > "$out/lockpick-desktop-frontend.cdx.json"

for f in "$out"/*.cdx.json; do
    grep -q '"bomFormat": *"CycloneDX"' "$f" || { echo "not a CycloneDX SBOM: $f" >&2; exit 1; }
done
