#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# The CLA check (see .github/workflows/cla.yml and CLA.md).
#
#   cla.sh check <pr-number> <head-sha>   set the "CLA" status on <head-sha>
#   cla.sh sign  <pr-number>              record the comment author's signature, then check
#   cla.sh recheck <pr-number>            check the pull request's head again
#
# Signatures live in signatures/cla.json on the cla-signatures branch, in the
# format CLA Assistant used, so the old file keeps working.
#
# This script only ever runs from the default branch (workflow_run and
# issue_comment), never from a pull request: it reads the pull request
# through the API and never checks out or runs its code.
#
# It fails closed: when GitHub cannot be read (an API error, a missing
# signatures branch, a pull request too large to list) the status is "error"
# or "failure", never "success".
#
# Who has to sign: the pull request's owner (a GitHub account, so it cannot
# be faked), plus the GitHub account of every commit's author. A commit's
# author account comes from the commit's email, which anyone can type, so
# only a verified (signed) commit or one by the owner can claim a maintainer
# or bot from the allow-list; any other commit still needs a signature.
#
# Env: GH_TOKEN, GITHUB_REPOSITORY; for `sign`: COMMENTER_LOGIN, COMMENTER_ID,
# COMMENT_ID (REPO_ID optional).
set -euo pipefail

repo="${GITHUB_REPOSITORY:?}"
branch="cla-signatures"
file="signatures/cla.json"
doc="https://github.com/$repo/blob/main/CLA.md"
phrase="I have read the CLA Document and I hereby sign the CLA"
marker="<!-- lockpick-cla -->"
# Maintainers and bots never need to sign.
allowlist=" EduardoxDev dependabot[bot] renovate[bot] github-actions[bot] "
# GET /pulls/N/commits lists at most this many commits.
max_commits=250
empty='{"signedContributors":[]}'

allowed() { case "$allowlist" in *" $1 "*) return 0 ;; esac; return 1; }

status() { # status <sha> <state> <description>; GitHub keeps 140 characters
    gh api -X POST "repos/$repo/statuses/$1" -f state="$2" -f context=CLA \
        -f description="${3:0:140}" -f target_url="$doc" >/dev/null
}

die() { # die <sha> <message>: mark the status "error" (best effort) and stop
    echo "::error::CLA: $2" >&2
    [ -z "$1" ] || status "$1" error "CLA check could not run: $2" || true
    exit 1
}

# signatures: the signatures file as JSON. A missing file (HTTP 404) is an
# empty list; any other error fails, so a GitHub hiccup never looks like
# "nobody signed" or, worse, lets `sign` overwrite the file.
signatures() {
    local out err
    err="$(mktemp)"
    if out="$(gh api "repos/$repo/contents/$file?ref=$branch" --jq .content 2>"$err")"; then
        rm -f "$err"
        out="$(printf '%s' "$out" | base64 -d)" || return 1
        jq -e '.signedContributors | type == "array"' <<<"$out" >/dev/null || return 1
        printf '%s\n' "$out"
        return 0
    fi
    if grep -q 'HTTP 404' "$err"; then rm -f "$err"; echo "$empty"; return 0; fi
    cat "$err" >&2; rm -f "$err"
    return 1
}

# commits <pr>: one line per commit, tab-separated: author login ("-" when
# the email is linked to no account; tabs are whitespace to `read`, so an
# empty first field would shift the others), verified (true/false), email.
commits() {
    gh api --paginate "repos/$repo/pulls/$1/commits?per_page=100" \
        --jq '.[] | [(.author.login // "-"), (.commit.verification.verified // false | tostring), (.commit.author.email // "")] | @tsv'
}

comment() { # comment <pr> <body>: one comment per PR, updated in place
    local id
    id="$(gh api --paginate "repos/$repo/issues/$1/comments" \
        --jq ".[] | select(.user.login == \"github-actions[bot]\" and (.body | contains(\"$marker\"))) | .id")"
    id="${id%%$'\n'*}"
    if [ -n "$id" ]; then
        gh api -X PATCH "repos/$repo/issues/comments/$id" -f body="$2" >/dev/null
    else
        gh api -X POST "repos/$repo/issues/$1/comments" -f body="$2" >/dev/null
    fi
}

# Markdown-safe text for an email: no backticks, angle brackets or line
# breaks, so it cannot break out of the code span or mention anyone.
safe_email() { printf '%s' "$1" | tr -d '`<>\r\n' | tr -s ' ' | cut -c1-100; }

check() { # check <pr> <sha>
    local pr="$1" sha="$2" info owner count list signed need missing="" login verified email m
    info="$(gh api "repos/$repo/pulls/$pr" --jq '[.user.login, (.commits | tostring)] | @tsv')" ||
        die "$sha" "could not read pull request #$pr"
    IFS=$'\t' read -r owner count <<<"$info"
    [ -n "$owner" ] || die "$sha" "pull request #$pr has no owner"
    if [ "${count:-0}" -ge "$max_commits" ]; then
        status "$sha" failure "Too many commits ($count) to check: please split the pull request or squash it"
        comment "$pr" "$marker
This pull request has $count commits, more than the $max_commits GitHub lets the CLA check list. Please squash it or split it into smaller pull requests, then post \`recheck\`."
        echo "CLA: too many commits ($count)"
        return 0
    fi
    list="$(commits "$pr")" || die "$sha" "could not list the commits of #$pr"
    signed="$(signatures)" || die "$sha" "could not read the signatures"
    signed="$(jq -r '.signedContributors[].name' <<<"$signed")"

    # Everyone who has to sign, one per line: "@login" or "email:<address>".
    need="@$owner"
    while IFS=$'\t' read -r login verified email; do
        [ -n "$login" ] || continue
        if [ "$login" = - ]; then
            need="$need"$'\n'"email:$(safe_email "$email")"
        elif [ "$login" = "$owner" ] || [ "$verified" = true ] || ! allowed "$login"; then
            need="$need"$'\n'"@$login"
        else
            # An unverified commit by someone else that names a maintainer or
            # bot: the name is not trusted, so it does not skip the check.
            need="$need"$'\n'"@$login (unverified commit)"
        fi
    done <<<"$list"

    while IFS= read -r m; do
        case "$m" in
            email:*) missing="$missing"$'\n'"$m" ;;
            *" (unverified commit)")
                login="${m#@}"; login="${login% (unverified commit)}"
                grep -qxF "$login" <<<"$signed" || missing="$missing"$'\n'"$m" ;;
            *)
                login="${m#@}"
                allowed "$login" || grep -qxF "$login" <<<"$signed" || missing="$missing"$'\n'"$m" ;;
        esac
    done < <(sort -u <<<"$need")
    missing="${missing#$'\n'}"

    if [ -z "$missing" ]; then
        status "$sha" success "Every author has signed the CLA"
        echo "CLA: all signed"
        return 0
    fi
    local names="" body=""
    while IFS= read -r m; do
        case "$m" in
            email:*)
                names="$names ${m#email:}"
                body="$body
- a commit by \`${m#email:}\`, an email linked to no GitHub account: add it to your GitHub account, or amend the commit with an email that is" ;;
            *" (unverified commit)")
                names="$names ${m% (unverified commit)}"
                body="$body
- ${m% (unverified commit)}: named as a commit author, but the commit is not verified" ;;
            *)
                names="$names $m"
                body="$body
- $m" ;;
        esac
    done <<<"$missing"
    status "$sha" failure "Not signed yet:$names"
    comment "$pr" "$marker
Thank you for the pull request! Before we can merge it, every author needs to sign our [Contributor License Agreement]($doc) once:
$body

To sign, read the CLA and post this exact comment here:

> $phrase

Post \`recheck\` to check again."
    echo "CLA: not signed:$names"
}

sign() { # sign <pr>: add the commenter, retrying if someone else wrote meanwhile
    local pr="$1" try out err sha current new
    gh api "repos/$repo/branches/$branch" --jq .name >/dev/null ||
        { echo "::error::the $branch branch does not exist: create it before anyone signs" >&2; return 1; }
    for try in 1 2 3 4 5; do
        err="$(mktemp)"
        if out="$(gh api "repos/$repo/contents/$file?ref=$branch" 2>"$err")"; then
            sha="$(jq -r '.sha // empty' <<<"$out")"
            current="$(jq -r '.content // empty' <<<"$out" | base64 -d)" || current=""
            if ! jq -e '.signedContributors | type == "array"' <<<"$current" >/dev/null 2>&1; then
                echo "::error::$file on $branch is not a valid signatures file; not overwriting it" >&2
                rm -f "$err"; return 1
            fi
        elif grep -q 'HTTP 404' "$err"; then
            sha="" current="$empty" # the first signature creates the file
        else
            cat "$err" >&2; rm -f "$err"
            sleep $((try * 2)); continue
        fi
        rm -f "$err"
        if jq -e --arg n "$COMMENTER_LOGIN" '.signedContributors[] | select(.name == $n)' <<<"$current" >/dev/null; then
            echo "$COMMENTER_LOGIN has already signed"
            return 0
        fi
        new="$(jq --arg n "$COMMENTER_LOGIN" --argjson id "$COMMENTER_ID" --argjson c "$COMMENT_ID" \
            --argjson pr "$pr" --arg at "$(date -u +%Y-%m-%dT%H:%M:%SZ)" --argjson repoId "${REPO_ID:-0}" \
            '.signedContributors += [{name: $n, id: $id, comment_id: $c, created_at: $at, repoId: $repoId, pullRequestNo: $pr}]' \
            <<<"$current")"
        # Never write anything but a longer, valid list.
        if ! jq -e --argjson before "$(jq '.signedContributors | length' <<<"$current")" \
            '.signedContributors | type == "array" and length == $before + 1' <<<"$new" >/dev/null; then
            echo "::error::the new signatures file is not valid; not writing it" >&2
            return 1
        fi
        if gh api -X PUT "repos/$repo/contents/$file" -f branch="$branch" \
            -f message="CLA signed by $COMMENTER_LOGIN in #$pr" -f content="$(printf '%s\n' "$new" | base64 -w0)" \
            ${sha:+-f sha="$sha"} >/dev/null; then
            echo "recorded the signature of $COMMENTER_LOGIN"
            return 0
        fi
        sleep $((try * 2))
    done
    echo "::error::could not record the signature" >&2
    return 1
}

head_sha() { gh api "repos/$repo/pulls/$1" --jq .head.sha; }

case "${1:-}" in
    check) check "${2:?pr}" "${3:?sha}" ;;
    sign)
        sha="$(head_sha "${2:?pr}")" || die "" "could not read pull request #$2"
        sign "$2" || die "$sha" "could not record the signature of $COMMENTER_LOGIN"
        check "$2" "$sha" ;;
    recheck)
        sha="$(head_sha "${2:?pr}")" || die "" "could not read pull request #$2"
        check "$2" "$sha" ;;
    *) echo "usage: cla.sh check <pr> <sha> | sign <pr> | recheck <pr>" >&2; exit 2 ;;
esac
