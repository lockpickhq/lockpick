#!/bin/sh
# Tests apps/site/public/install against a fake release on a local server.
set -eu
root="$(cd "$(dirname "$0")/../.." && pwd)"
installer="$root/apps/site/public/install"
work="$(mktemp -d)"
port="${PORT:-8731}"
cleanup() { [ -n "${server:-}" ] && kill "$server" 2>/dev/null; rm -rf "$work"; }
trap cleanup EXIT

sh "$root/packaging/test/make-fake-release.sh" "$work/srv"
(cd "$work/srv" && exec python3 "$root/packaging/test/serve.py" "$port" >/dev/null 2>&1) &
server=$!
for _ in 1 2 3 4 5 6 7 8 9 10; do curl -fs "http://127.0.0.1:$port/" >/dev/null 2>&1 && break; sleep 0.5; done
export LOCKPICK_DOWNLOAD_URL="http://127.0.0.1:$port"

fails=0
pass() { echo "ok   - $1"; }
fail() { echo "FAIL - $1"; fails=$((fails + 1)); }

# 1. latest, explicit dir, no PATH edits
d="$work/t1"
if sh "$installer" --dir "$d" --no-modify-path >"$work/out1" 2>&1 && [ "$("$d/lockpick" --version)" = "lockpick 0.1.0" ]; then
    pass "installs latest"
else cat "$work/out1"; fail "installs latest"; fi

# 2. pinned version from the environment, piped through sh like the real thing
d="$work/t2"
if LOCKPICK_VERSION=v0.1.0 LOCKPICK_INSTALL_DIR="$d" LOCKPICK_NO_MODIFY_PATH=1 sh <"$installer" >"$work/out2" 2>&1 \
    && grep -q "lockpick 0.1.0" "$work/out2" && [ -x "$d/lockpick" ]; then
    pass "installs a pinned version via stdin"
else cat "$work/out2"; fail "installs a pinned version via stdin"; fi

# 3. missing version gives a clear error
if sh "$installer" --version 9.9.9 --dir "$work/t3" --no-modify-path >"$work/out3" 2>&1; then
    fail "unknown version must fail"
elif grep -q "download failed" "$work/out3" && [ ! -e "$work/t3/lockpick" ]; then
    pass "unknown version fails clearly"
else cat "$work/out3"; fail "unknown version fails clearly"; fi

# 4. tampered checksum is refused and nothing is installed
sums="$work/srv/latest/download/SHA256SUMS"
cp "$sums" "$work/sums.bak"
sed 's/^[0-9a-f]\{8\}/deadbeef/' "$work/sums.bak" >"$sums"
if sh "$installer" --dir "$work/t4" --no-modify-path >"$work/out4" 2>&1; then
    fail "tampered checksum must fail"
elif grep -q "checksum mismatch" "$work/out4" && [ ! -e "$work/t4/lockpick" ]; then
    pass "tampered checksum is refused"
else cat "$work/out4"; fail "tampered checksum is refused"; fi
cp "$work/sums.bak" "$sums"

# 5. --require-signature without cosign fails before installing
if command -v cosign >/dev/null 2>&1; then
    pass "require-signature (skipped: cosign installed)"
elif sh "$installer" --dir "$work/t5" --no-modify-path --require-signature >"$work/out5" 2>&1; then
    fail "--require-signature without cosign must fail"
elif grep -q "cosign is not installed" "$work/out5" && [ ! -e "$work/t5/lockpick" ]; then
    pass "--require-signature without cosign fails"
else cat "$work/out5"; fail "--require-signature without cosign fails"; fi

# 6. adds the folder to the shell profile once
h="$work/home"; mkdir -p "$h"
for _ in 1 2; do
    HOME="$h" SHELL=/bin/zsh PATH="/usr/bin:/bin" sh "$installer" >"$work/out6" 2>&1 || { cat "$work/out6"; fail "PATH edit run"; }
done
if [ -x "$h/.local/bin/lockpick" ] && [ "$(grep -c "$h/.local/bin" "$h/.zshrc")" = "1" ]; then
    pass "adds ~/.local/bin to .zshrc exactly once"
else cat "$work/out6"; cat "$h/.zshrc" 2>/dev/null; fail "adds ~/.local/bin to .zshrc exactly once"; fi

# 7. follows redirects, like getlockpick.com/dl -> GitHub Releases
if LOCKPICK_DOWNLOAD_URL="http://127.0.0.1:$port/redirect" sh "$installer" --dir "$work/t8" --no-modify-path >"$work/out8" 2>&1 \
    && [ -x "$work/t8/lockpick" ]; then
    pass "follows redirects to the release host"
else cat "$work/out8"; fail "follows redirects to the release host"; fi

# 8. HTTPS only: a plain http mirror that is not on this machine is refused,
#    and curl may not follow a redirect to http (B4, v0.1.1 audit)
if LOCKPICK_DOWNLOAD_URL="http://example.com" sh "$installer" --dir "$work/t9" --no-modify-path >"$work/out9" 2>&1     || [ -e "$work/t9/lockpick" ]; then
    cat "$work/out9"; fail "refuses a plain http download URL"
else pass "refuses a plain http download URL"; fi
if grep -q "curl --proto '=https' --proto-redir '=https' --tlsv1.2" "$installer" && grep -q "wget -q --https-only" "$installer"; then
    pass "curl and wget are limited to https"
else fail "curl and wget are limited to https"; fi

# 9. upgrade in place over an existing binary
if sh "$installer" --dir "$work/t1" --no-modify-path >"$work/out7" 2>&1 && [ -x "$work/t1/lockpick" ]; then
    pass "reinstalls over an existing binary"
else cat "$work/out7"; fail "reinstalls over an existing binary"; fi

[ "$fails" = "0" ] || { echo "$fails installer test(s) failed"; exit 1; }
echo "all installer tests passed"
