#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
# Publishes the npm packages made by packaging/npm/build.mjs, safe to run again.
#
#   sh packaging/npm-publish.sh <npm-out> <version>
#
# 1. Versions already on npm are skipped (a re-run never fails on them).
# 2. Preflight, before anything is published: for every package still to
#    publish, trade this job's GitHub OIDC token at npm, exactly as `npm
#    publish` does with trusted publishing. npm answers 404 when the package
#    has no trusted publisher for this repository, workflow and environment
#    (that was the E404 of the 0.3.0 release). Then the job fails naming every
#    such package, and nothing is published: no half release where the
#    platform packages are out and the launcher is not.
# 3. Publishes the platform packages first, @lockpickhq/cli last (it depends
#    on them), with provenance.
#
# Needs: node, npm 11.5.1+, curl, jq, and `id-token: write` in the job.
set -eu

out="${1:?usage: npm-publish.sh <npm-out> <version>}"
version="${2:?usage: npm-publish.sh <npm-out> <version>}"
registry="https://registry.npmjs.org"

todo=""
for dir in "$out"/cli-*/ "$out"/cli/; do
    [ -f "$dir/package.json" ] || { echo "::error::$dir has no package.json" >&2; exit 1; }
    name="$(node -p "require(process.argv[1]).name" "$(cd "$dir" && pwd)/package.json")"
    if npm view "$name@$version" version >/dev/null 2>&1; then
        echo "skip    $name@$version (already on npm)"
    else
        echo "publish $name@$version"
        todo="$todo $dir"
    fi
done

if [ -z "$todo" ]; then
    echo "every package is already published; nothing to do"
    exit 0
fi

# Preflight: the same OIDC exchange npm does (npm/cli lib/utils/oidc.js).
if [ -z "${ACTIONS_ID_TOKEN_REQUEST_URL:-}" ] || [ -z "${ACTIONS_ID_TOKEN_REQUEST_TOKEN:-}" ]; then
    echo "::error::no GitHub OIDC token: the job needs 'permissions: id-token: write'" >&2
    exit 1
fi
# Two steps, not a pipe: sh has no pipefail, so a failed curl piped into jq
# would leave an empty token and every package would look "not trusted".
oidc="$(curl -fsS --retry 3 -H "Authorization: bearer $ACTIONS_ID_TOKEN_REQUEST_TOKEN" \
    "$ACTIONS_ID_TOKEN_REQUEST_URL&audience=npm:registry.npmjs.org")" ||
    { echo "::error::could not get a GitHub OIDC token" >&2; exit 1; }
id_token="$(printf '%s' "$oidc" | jq -r '.value // empty')"
[ -n "$id_token" ] || { echo "::error::GitHub answered without an OIDC token" >&2; exit 1; }
echo "::add-mask::$id_token"
not_trusted=""
for dir in $todo; do
    name="$(node -p "require(process.argv[1]).name" "$(cd "$dir" && pwd)/package.json")"
    escaped="$(printf '%s' "$name" | sed 's|/|%2f|')"
    code="$(curl -sS -o /dev/null -w '%{http_code}' -X POST \
        -H "Authorization: Bearer $id_token" -H 'Content-Type: application/json' \
        "$registry/-/npm/v1/oidc/token/exchange/package/$escaped")"
    case "$code" in
        2??) echo "trusted $name" ;;
        401|403|404) echo "NOT TRUSTED $name (HTTP $code)"; not_trusted="$not_trusted $name" ;;
        *) echo "::warning::npm answered HTTP $code for the trusted publishing check of $name; publishing anyway" ;;
    esac
done
if [ -n "$not_trusted" ]; then
    echo "::error::npm does not trust this workflow to publish:$not_trusted"
    echo "Each package needs a trusted publisher: repository ${GITHUB_REPOSITORY:-lockpickhq/lockpick},"
    echo "workflow release.yml, environment release, with publishing allowed."
    echo "An owner sets them all at once with: sh packaging/npm-trust.sh (see docs/RELEASING.md)."
    echo "Nothing was published."
    exit 1
fi

for dir in $todo; do
    name="$(node -p "require(process.argv[1]).name" "$(cd "$dir" && pwd)/package.json")"
    echo "::group::$name@$version"
    (cd "$dir" && npm publish --access public --provenance)
    echo "::endgroup::"
done
