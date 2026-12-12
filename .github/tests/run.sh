#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# Simulations of the CI scripts that talk to GitHub, against a fake `gh`
# (fake-gh): no network, no token. Run: bash .github/tests/run.sh
#
#   cla.sh            fails closed, PR-owner and verified-commit rules,
#                     safe signing, large PRs, odd emails
#   cla.yml           no workflow-level concurrency that cancels signing
#   should-retry.sh   only "failure" jobs that never got going are retried
#   verify-release.sh the installer gets LOCKPICK_VERSION; brew taps before brew info
# shellcheck disable=SC2016,SC2028,SC2329 # single quotes and eval are on purpose in the checks
set -uo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
cla="$root/.github/cla/cla.sh"
pass=0 fail=0

ok() { pass=$((pass + 1)); echo "ok   $1"; }
no() { fail=$((fail + 1)); echo "FAIL $1"; [ -z "${2:-}" ] || printf '%s\n' "$2" | sed 's/^/     /'; }
check() { # check <name> <command...>: the command must succeed
    local name="$1"; shift
    if "$@"; then ok "$name"; else no "$name" "$(cat "$FAKE_GH/calls" 2>/dev/null; cat "$FAKE_GH/out" 2>/dev/null)"; fi
}

# --- the fake GitHub ---------------------------------------------------------
fresh() {
    FAKE_GH="$(mktemp -d)"; export FAKE_GH
    mkdir "$FAKE_GH/bin"
    cp "$here/fake-gh" "$FAKE_GH/bin/gh"; chmod +x "$FAKE_GH/bin/gh"
    if [ -n "$JQ_EXE" ]; then # jq.exe on Windows writes CRLF; the scripts target Linux
        { echo '#!/usr/bin/env bash'; echo 'set -o pipefail'
          echo "\"$JQ_EXE\" \"\$@\" | tr -d '\\r'"; } >"$FAKE_GH/bin/jq"
        chmod +x "$FAKE_GH/bin/jq"
    fi
    : >"$FAKE_GH/calls"
    export PATH="$FAKE_GH/bin:$ORIG_PATH" GITHUB_REPOSITORY=o/r GH_TOKEN=fake
    respond GET "repos/o/r/branches/cla-signatures" '{"name":"cla-signatures"}'
    respond GET "repos/o/r/issues/1/comments" '[]'
}
ORIG_PATH="$PATH"
JQ_EXE=""
case "$(uname -s)" in MINGW*|MSYS*|CYGWIN*) JQ_EXE="$(command -v jq)" ;; esac
key() { printf '%s %s' "$1" "$2" | sed 's/[^A-Za-z0-9]/_/g'; }
respond() { printf '%s' "$3" >"$FAKE_GH/$(key "$1" "$2")"; }
broken() { printf '%s' "$3" >"$FAKE_GH/$(key "$1" "$2").err"; }
pr() { # pr <owner> [commit count]
    respond GET "repos/o/r/pulls/1" "{\"user\":{\"login\":\"$1\"},\"commits\":${2:-1},\"head\":{\"sha\":\"abc\"}}"
}
commits() { # commits <login>:<verified>:<email> ...
    local c out="" l v e
    for c in "$@"; do
        IFS=: read -r l v e <<<"$c"
        out="$out,{\"author\":$([ -n "$l" ] && echo "{\"login\":\"$l\"}" || echo null),\"commit\":{\"author\":{\"email\":$(jq -Rn --arg e "$e" '$e')},\"verification\":{\"verified\":$v}}}"
    done
    respond GET "repos/o/r/pulls/1/commits?per_page=100" "[${out#,}]"
}
signed() { # signed <login>...: the signatures file holds these
    local json
    json="$(jq -cn '{signedContributors: [$ARGS.positional[] | {name: .}]}' --args "$@")"
    respond GET "repos/o/r/contents/signatures/cla.json?ref=cla-signatures" \
        "{\"sha\":\"s1\",\"content\":\"$(printf '%s' "$json" | base64 -w0)\"}"
}
cla() { bash "$cla" "$@" >"$FAKE_GH/out" 2>&1; }
status_is() { grep -q "^POST repos/o/r/statuses/abc state=$1 " "$FAKE_GH/calls"; }
never_success() { ! grep -q "statuses/.* state=success" "$FAKE_GH/calls"; }
no_put() { ! grep -q '^PUT ' "$FAKE_GH/calls"; }
comment_has() { grep -qF -- "$1" "$FAKE_GH/calls"; }

# --- 1. fails closed -----------------------------------------------------------
fresh; pr alice; signed alice; broken GET "repos/o/r/pulls/1/commits?per_page=100" "HTTP 502"
cla check 1 abc; rc=$?
check "cla: listing commits fails -> exit 1" test "$rc" -ne 0
check "cla: listing commits fails -> status error" status_is error
check "cla: listing commits fails -> never success" never_success

fresh; pr alice; commits alice:false:a@x; broken GET "repos/o/r/contents/signatures/cla.json?ref=cla-signatures" "HTTP 500"
cla check 1 abc; rc=$?
check "cla: reading signatures fails -> exit 1, status error" test "$rc" -ne 0
check "cla: reading signatures fails -> never success (not an empty list)" never_success
check "cla: reading signatures fails -> status error" status_is error

fresh; broken GET "repos/o/r/pulls/1" "HTTP 502"
cla check 1 abc; rc=$?
check "cla: reading the PR fails -> exit 1, no success" eval "[ $rc -ne 0 ] && never_success"

# --- 2. who must sign ----------------------------------------------------------
fresh; pr alice; commits alice:false:a@x; signed alice
cla check 1 abc
check "cla: owner signed, own commit -> success" status_is success

fresh; pr mallory; commits EduardoxDev:false:maintainer@x
cla check 1 abc
check "cla: unverified commit naming a maintainer does not pass" status_is failure
check "cla: ... the PR owner must sign" comment_has "- @mallory"
check "cla: ... the claimed maintainer is flagged as unverified" comment_has "@EduardoxDev: named as a commit author, but the commit is not verified"

fresh; pr mallory; commits EduardoxDev:false:maintainer@x; signed mallory
cla check 1 abc
check "cla: owner signed, unverified maintainer commit -> still failure" status_is failure

fresh; pr mallory; commits EduardoxDev:true:maintainer@x; signed mallory
cla check 1 abc
check "cla: verified maintainer commit + signed owner -> success" status_is success

fresh; pr "dependabot[bot]"; commits "dependabot[bot]:false:49699333+dependabot[bot]@users.noreply.github.com"
cla check 1 abc
check "cla: dependabot's own PR -> success" status_is success

fresh; pr EduardoxDev; commits EduardoxDev:false:m@x
cla check 1 abc
check "cla: maintainer's own PR -> success" status_is success

fresh; pr alice; commits alice:false:a@x bob:false:b@x; signed alice
cla check 1 abc
check "cla: co-author who has not signed -> failure" status_is failure
check "cla: ... and is listed" comment_has "- @bob"

# --- 8. odd emails -------------------------------------------------------------
fresh; pr alice; commits 'alice:false:a@x' ':false:evil`@x <@everyone> me'; signed alice
cla check 1 abc
check "cla: email with backticks/angle brackets is defused" comment_has '- a commit by `evil@x @everyone me`'
check "cla: ... and the status still fails" status_is failure

# --- 9. too many commits -------------------------------------------------------
fresh; pr alice 250; commits alice:false:a@x; signed alice
cla check 1 abc
check "cla: 250 commits -> failure, asks for a smaller PR" eval 'status_is failure && comment_has "split it into smaller"'

# --- 3. signing ----------------------------------------------------------------
export COMMENTER_LOGIN=bob COMMENTER_ID=2 COMMENT_ID=99 REPO_ID=7
fresh; pr bob; commits bob:false:b@x; rm "$FAKE_GH/$(key GET repos/o/r/branches/cla-signatures)"
cla sign 1; rc=$?
check "cla sign: missing branch -> exit 1" test "$rc" -ne 0
check "cla sign: missing branch -> no PUT" no_put
check "cla sign: missing branch -> status error, never success" eval 'status_is error && never_success'
check "cla sign: missing branch -> does not claim it recorded" eval '! grep -q recorded "$FAKE_GH/out"'

fresh; pr bob; commits bob:false:b@x
respond GET "repos/o/r/contents/signatures/cla.json?ref=cla-signatures" "{\"sha\":\"s1\",\"content\":\"$(printf 'not json' | base64 -w0)\"}"
cla sign 1; rc=$?
check "cla sign: corrupt signatures file -> exit 1, not overwritten" eval "[ $rc -ne 0 ] && no_put"

fresh; pr bob; commits bob:false:b@x  # branch exists, no file yet (404)
cla sign 1; rc=$?
check "cla sign: first signature creates a valid file" eval "[ $rc -eq 0 ] && jq -e '.signedContributors == [{name:\"bob\",id:2,comment_id:99,created_at:.signedContributors[0].created_at,repoId:7,pullRequestNo:1}]' \"\$FAKE_GH/put.json\" >/dev/null"

fresh; pr bob; commits bob:false:b@x; signed alice
cla sign 1; rc=$?
check "cla sign: appends and keeps earlier signatures" eval "[ $rc -eq 0 ] && jq -e '[.signedContributors[].name] == [\"alice\",\"bob\"]' \"\$FAKE_GH/put.json\" >/dev/null"
check "cla sign: PUT sends the file's sha" grep -q "^PUT .* sha=s1" "$FAKE_GH/calls"

fresh; pr bob; commits bob:false:b@x; broken GET "repos/o/r/contents/signatures/cla.json?ref=cla-signatures" "HTTP 502"
sleep() { :; }; export -f sleep
cla sign 1; rc=$?
unset -f sleep
check "cla sign: signatures unreadable -> exit 1, no PUT (not an empty file)" eval "[ $rc -ne 0 ] && no_put"

# --- 4. cla.yml concurrency ----------------------------------------------------
wf="$root/.github/workflows/cla.yml"
check "cla.yml: no workflow-level concurrency" eval "! grep -q '^concurrency:' '$wf'"
check "cla.yml: the sign job has no concurrency group" eval \
    "! awk '/^  sign:/{s=1} s && /concurrency:/{f=1} END{exit !f}' '$wf'"

# --- 6. retry only infrastructure failures -------------------------------------
retry() { bash "$root/.github/retry/should-retry.sh" >/dev/null <<<"$1"; }
job() { # job <conclusion> <runner> <steps that ran>
    local steps='{"name":"Set up job","conclusion":"success"}' i
    for ((i = 0; i < $3; i++)); do steps="$steps,{\"name\":\"s$i\",\"conclusion\":\"failure\"}"; done
    echo "{\"name\":\"j\",\"conclusion\":\"$1\",\"runner_name\":$([ -n "$2" ] && echo "\"$2\"" || echo null),\"steps\":[$steps]}"
}
check "retry: failure with no runner -> retry" retry "{\"jobs\":[$(job failure '' 0)]}"
check "retry: failure that ran no step -> retry" retry "{\"jobs\":[$(job failure r1 0)]}"
check "retry: real test failure -> no retry" eval "! retry '{\"jobs\":[$(job failure r1 3)]}'"
check "retry: cancelled by a person (no runner yet) -> no retry" eval "! retry '{\"jobs\":[$(job cancelled '' 0)]}'"
check "retry: infra failure next to a cancelled job -> no retry" eval "! retry '{\"jobs\":[$(job failure '' 0),$(job cancelled r1 1)]}'"
check "retry: retry-infra.yml only triggers on failure" grep -q "conclusion == 'failure'" "$root/.github/workflows/retry-infra.yml"

# --- 5. verify-release: the installer gets the version -------------------------
fresh
cat >"$FAKE_GH/bin/curl" <<'EOF'
#!/bin/sh
# the "installer": installs a lockpick that prints the version it was asked for
cat <<'SH'
mkdir -p "$LOCKPICK_INSTALL_DIR"
printf '#!/bin/sh\necho "lockpick %s"\n' "${LOCKPICK_VERSION:-latest}" >"$LOCKPICK_INSTALL_DIR/lockpick"
chmod +x "$LOCKPICK_INSTALL_DIR/lockpick"
SH
EOF
printf '#!/bin/sh\necho Linux\n' >"$FAKE_GH/bin/uname"
chmod +x "$FAKE_GH/bin/curl" "$FAKE_GH/bin/uname"
VERIFY_TIMEOUT=0 sh "$root/packaging/verify-release.sh" 0.3.1-rc.1 script >"$FAKE_GH/out" 2>&1; rc=$?
check "verify-release: the script channel installs the release asked for" eval "[ $rc -eq 0 ] && grep -q 'ok: script gives lockpick 0.3.1-rc.1' '$FAKE_GH/out'"

# --- 6. verify-release: brew taps again after the untap ----------------------
# A fake brew that knows the formula only while the tap is tapped, holds the
# version it was tapped at, and refuses to untap while the formula is
# installed, like the real one.
fresh
cat >"$FAKE_GH/bin/brew" <<'BREW'
#!/bin/sh
st="$FAKE_GH/tapped" in="$FAKE_GH/installed"
case "$1" in
    untap) [ -f "$in" ] && exit 1; rm -f "$st" ;;
    tap) [ "${BREW_TAP_FAILS:-0}" = 1 ] && exit 1; [ -f "$st" ] || echo 0.3.1 >"$st" ;;
    list) [ -f "$in" ] ;;
    uninstall) rm -f "$in" ;;
    info) [ -f "$st" ] && printf '{"formulae":[{"versions":{"stable": "%s"}}]}\n' "$(cat "$st")"; exit 0 ;;
    install)
        [ -f "$st" ] || exit 1
        : >"$in"
        mkdir -p "$FAKE_GH/prefix/bin"
        printf '#!/bin/sh\necho "lockpick %s"\n' "$(cat "$st")" >"$FAKE_GH/prefix/bin/lockpick"
        chmod +x "$FAKE_GH/prefix/bin/lockpick" ;;
    --prefix) echo "$FAKE_GH/prefix" ;;
esac
BREW
chmod +x "$FAKE_GH/bin/brew"
VERIFY_TIMEOUT=0 sh "$root/packaging/verify-release.sh" 0.3.1 brew >"$FAKE_GH/out" 2>&1; rc=$?
check "verify-release: brew taps after the untap and finds the release" eval "[ $rc -eq 0 ] && grep -q 'ok: brew gives lockpick 0.3.1' '$FAKE_GH/out'"
# The previous release installed from a stale tap: uninstall first, or the untap is refused.
echo 0.3.0 >"$FAKE_GH/tapped"; : >"$FAKE_GH/installed"
VERIFY_TIMEOUT=0 sh "$root/packaging/verify-release.sh" 0.3.1 brew >"$FAKE_GH/out" 2>&1; rc=$?
check "verify-release: brew uninstalls before the untap, so a stale tap is replaced" eval "[ $rc -eq 0 ] && grep -q 'ok: brew gives lockpick 0.3.1' '$FAKE_GH/out'"
BREW_TAP_FAILS=1 VERIFY_TIMEOUT=0 sh "$root/packaging/verify-release.sh" 0.3.1 brew >"$FAKE_GH/out" 2>&1; rc=$?
check "verify-release: a failed brew tap fails the channel and says so" eval "[ $rc -ne 0 ] && grep -q 'brew tap lockpickhq/tap failed' '$FAKE_GH/out'"

echo
echo "$pass passed, $fail failed"
[ "$fail" -eq 0 ]
