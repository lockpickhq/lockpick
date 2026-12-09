#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# The CLA check (see .github/workflows/cla.yml and CLA.md).
#
#   cla.sh check <pr-number> <head-sha>   set the "CLA" status on <head-sha>
#   cla.sh sign  <pr-number>              record the comment author's signature, then check
#
# Signatures live in signatures/cla.json on the cla-signatures branch, in the
# format CLA Assistant used, so the old file keeps working.
#
# This script only ever runs from the default branch (workflow_run and
# issue_comment), never from a pull request: it reads the pull request
# through the API and never checks out or runs its code.
#
# Env: GH_TOKEN, GITHUB_REPOSITORY; for `sign`: COMMENTER_LOGIN, COMMENTER_ID,
# COMMENT_ID.
set -euo pipefail

repo="${GITHUB_REPOSITORY:?}"
branch="cla-signatures"
file="signatures/cla.json"
doc="https://github.com/$repo/blob/main/CLA.md"
phrase="I have read the CLA Document and I hereby sign the CLA"
marker="<!-- lockpick-cla -->"
# Maintainers and bots never need to sign.
allowlist=" EduardoxDev dependabot[bot] renovate[bot] github-actions[bot] "

signatures() { # the signatures file as JSON, or an empty list
    gh api "repos/$repo/contents/$file?ref=$branch" --jq .content 2>/dev/null | base64 -d 2>/dev/null ||
        echo '{"signedContributors":[]}'
}

# Logins of everyone who authored a commit of the PR; "email:<address>" for a
# commit whose email is linked to no GitHub account (they cannot sign as is).
authors() {
    gh api --paginate "repos/$repo/pulls/$1/commits" \
        --jq '.[] | (.author.login // ("email:" + .commit.author.email))' | sort -u
}

comment() { # comment <pr> <body>: one comment per PR, updated in place
    local id
    id="$(gh api --paginate "repos/$repo/issues/$1/comments" \
        --jq ".[] | select(.user.login == \"github-actions[bot]\" and (.body | contains(\"$marker\"))) | .id" | head -1)"
    if [ -n "$id" ]; then
        gh api -X PATCH "repos/$repo/issues/comments/$id" -f body="$2" >/dev/null
    else
        gh api -X POST "repos/$repo/issues/$1/comments" -f body="$2" >/dev/null
    fi
}

check() { # check <pr> <sha>
    local pr="$1" sha="$2" signed missing="" a
    signed="$(signatures | jq -r '.signedContributors[].name')"
    while read -r a; do
        [ -n "$a" ] || continue
        case "$allowlist" in *" $a "*) continue ;; esac
        if ! grep -qxF "$a" <<<"$signed"; then missing="$missing $a"; fi
    done < <(authors "$pr")

    if [ -z "$missing" ]; then
        gh api -X POST "repos/$repo/statuses/$sha" -f state=success -f context=CLA \
            -f description="Every commit author has signed the CLA" -f target_url="$doc" >/dev/null
        echo "CLA: all signed"
        return 0
    fi
    gh api -X POST "repos/$repo/statuses/$sha" -f state=failure -f context=CLA \
        -f description="Not signed yet:$missing" -f target_url="$doc" >/dev/null
    local list="" m
    for m in $missing; do
        case "$m" in
            email:*) list="$list
- a commit by \`${m#email:}\`, an email linked to no GitHub account: add it to your GitHub account, or amend the commit with an email that is" ;;
            *) list="$list
- @$m" ;;
        esac
    done
    comment "$pr" "$marker
Thank you for the pull request! Before we can merge it, every author needs to sign our [Contributor License Agreement]($doc) once:
$list

To sign, read the CLA and post this exact comment here:

> $phrase

Post \`recheck\` to check again."
    echo "CLA: not signed:$missing"
}

sign() { # sign <pr>: add the commenter, retrying if someone else wrote meanwhile
    local pr="$1" try body sha new
    for try in 1 2 3 4 5; do
        body="$(gh api "repos/$repo/contents/$file?ref=$branch" 2>/dev/null || echo '{}')"
        sha="$(jq -r '.sha // empty' <<<"$body")"
        current="$(jq -r '.content // empty' <<<"$body" | base64 -d 2>/dev/null || echo '{"signedContributors":[]}')"
        if jq -e --arg n "$COMMENTER_LOGIN" '.signedContributors[] | select(.name == $n)' <<<"$current" >/dev/null; then
            echo "$COMMENTER_LOGIN has already signed"
            return 0
        fi
        new="$(jq --arg n "$COMMENTER_LOGIN" --argjson id "$COMMENTER_ID" --argjson c "$COMMENT_ID" \
            --argjson pr "$pr" --arg at "$(date -u +%Y-%m-%dT%H:%M:%SZ)" --argjson repoId "${REPO_ID:-0}" \
            '.signedContributors += [{name: $n, id: $id, comment_id: $c, created_at: $at, repoId: $repoId, pullRequestNo: $pr}]' \
            <<<"$current" | base64 -w0)"
        if gh api -X PUT "repos/$repo/contents/$file" -f branch="$branch" \
            -f message="CLA signed by $COMMENTER_LOGIN in #$pr" -f content="$new" \
            ${sha:+-f sha="$sha"} >/dev/null; then
            echo "recorded the signature of $COMMENTER_LOGIN"
            return 0
        fi
        sleep $((try * 2))
    done
    echo "::error::could not record the signature" >&2
    return 1
}

case "${1:-}" in
    check) check "${2:?pr}" "${3:?sha}" ;;
    sign)
        sign "${2:?pr}"
        check "$2" "$(gh api "repos/$repo/pulls/$2" --jq .head.sha)" ;;
    recheck) check "${2:?pr}" "$(gh api "repos/$repo/pulls/$2" --jq .head.sha)" ;;
    *) echo "usage: cla.sh check <pr> <sha> | sign <pr> | recheck <pr>" >&2; exit 2 ;;
esac
