#!/usr/bin/env sh
# SPDX-License-Identifier: AGPL-3.0-only
# Fetches the pinned public repositories of the private real-case set, read
# only: one shallow fetch of the exact commit, no hooks, no submodules, no LFS,
# nothing built or installed, and nothing ever pushed back.
#
#   bench/scripts/fetch-real.sh <cases-dir> <sources-dir>
#
# <cases-dir> holds one folder per case with its case.json (kept outside this
# repository, see bench/README.md). Each repository lands in <sources-dir>/<id>.
set -eu

cases=${1:?usage: fetch-real.sh <cases-dir> <sources-dir>}
sources=${2:?usage: fetch-real.sh <cases-dir> <sources-dir>}
mkdir -p "$sources"

for case in "$cases"/*/case.json; do
  [ -f "$case" ] || continue
  id=$(basename "$(dirname "$case")")
  repo=$(sed -n 's/.*"repo"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' "$case" | head -n1)
  commit=$(sed -n 's/.*"commit"[[:space:]]*:[[:space:]]*"\([0-9a-fA-F]\{40\}\)".*/\1/p' "$case" | head -n1)
  case "$repo" in
    */*) ;;
    *) echo "skip $id: no source.repo" >&2; continue ;;
  esac
  if ! printf '%s' "$repo" | grep -Eq '^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$'; then
    echo "skip $id: odd repository name" >&2
    continue
  fi
  [ -n "$commit" ] || { echo "skip $id: source.commit is not a full hash" >&2; continue; }

  dest="$sources/$id"
  if [ "$(git -C "$dest" rev-parse HEAD 2>/dev/null || true)" = "$commit" ]; then
    echo "ok   $id (already pinned)"
    continue
  fi
  rm -rf "$dest"
  mkdir -p "$dest"
  # Hooks off and no checkout filters: the repository is data, never code to run.
  git -C "$dest" -c init.defaultBranch=bench init -q
  git -C "$dest" config core.hooksPath /dev/null
  git -C "$dest" config core.symlinks false
  git -C "$dest" -c protocol.allow=never -c protocol.https.allow=always \
    fetch -q --depth 1 --no-tags "https://github.com/$repo.git" "$commit"
  GIT_LFS_SKIP_SMUDGE=1 git -C "$dest" -c core.longpaths=true checkout -q --detach FETCH_HEAD
  echo "ok   $id"
done
