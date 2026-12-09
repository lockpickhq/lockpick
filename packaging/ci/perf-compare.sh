#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
# Is the scan slower than before? Times two lockpick binaries (the base
# branch's and the pull request's) on the same generated "medium" project,
# alternating runs on the same machine so the runner's speed cancels out,
# and compares the medians.
#
#   sh packaging/ci/perf-compare.sh <base-binary> <head-binary>
#
# Warns (annotation + job summary) when the head is more than WARN_PCT
# percent slower (default 15) and fails above FAIL_PCT (default 40) in two
# rounds of measurements in a row (one noisy round never fails it). The
# absolute limit (medium project under 5 s) stays in crates/engine/tests.
set -eu

base="${1:?usage: perf-compare.sh <base-binary> <head-binary>}"
head="${2:?usage: perf-compare.sh <base-binary> <head-binary>}"
runs="${RUNS:-7}"
warn="${WARN_PCT:-15}"
fail="${FAIL_PCT:-40}"
root="$(cd "$(dirname "$0")/../.." && pwd)"

# The project of medium_project_under_five_seconds (crates/engine/tests/examples.rs):
# the vulnerable Next.js example, 2,000 client components, a 1 MB bundle.
proj="$(mktemp -d)"
trap 'rm -rf "$proj"' EXIT
cp -R "$root/examples/next-supabase-vulnerable/." "$proj/"
padding="$(i=0; while [ $i -lt 60 ]; do echo "// padding line to make files realistic"; i=$((i + 1)); done)"
i=0
while [ $i -lt 2000 ]; do
    d="$proj/app/feature$((i % 50))"
    mkdir -p "$d"
    printf '"use client";\nimport { useState } from "react";\n\nexport default function C%s() {\n  const [n, setN] = useState(0);\n  return <button onClick={() => setN(n + 1)}>{n}</button>;\n}\n%s\n' \
        "$i" "$padding" > "$d/component$i.tsx"
    i=$((i + 1))
done
mkdir -p "$proj/.next/static/chunks"
awk 'BEGIN { for (i = 0; i < 130000; i++) printf "var a=1;" }' > "$proj/.next/static/chunks/main.js"

ms() { # ms <binary>: wall time of one scan, in milliseconds
    s="$(date +%s%N)"
    # Not hidden by `set -e` inside $(...): a crash says which binary and how.
    if ! out="$("$1" scan "$proj" --fail-on none 2>&1 >/dev/null)"; then
        echo "::error::$1 failed to scan the medium project: $(printf '%s' "$out" | tail -3)" >&2
        exit 1
    fi
    e="$(date +%s%N)"
    echo $(( (e - s) / 1000000 ))
}
median() { sort -n | awk '{ a[NR] = $1 } END { print a[int((NR + 1) / 2)] }'; }

measure() { # sets b, h (the runs), bm, hm (medians) and pct
    b="" h=""
    n=0
    while [ $n -lt "$runs" ]; do
        t="$(ms "$base")" || exit 1; b="$b $t"
        t="$(ms "$head")" || exit 1; h="$h $t"
        n=$((n + 1))
    done
    bm="$(echo "$b" | tr ' ' '\n' | grep . | median)"
    hm="$(echo "$h" | tr ' ' '\n' | grep . | median)"
    pct=$(( (hm - bm) * 100 / (bm > 0 ? bm : 1) ))
}

# One warm-up each (file cache), then alternate.
ms "$base" >/dev/null || exit 1
ms "$head" >/dev/null || exit 1
measure
# Shared runners have noisy neighbours: above the failure threshold, measure
# again and keep the better round, so only a slowdown seen twice fails.
round=1
if [ "$pct" -gt "$fail" ]; then
    echo "${pct}% slower in round 1; measuring again to rule out a noisy runner"
    first_pct="$pct" first_b="$b" first_h="$h" first_bm="$bm" first_hm="$hm"
    measure
    round=2
    if [ "$first_pct" -lt "$pct" ]; then
        pct="$first_pct" b="$first_b" h="$first_h" bm="$first_bm" hm="$first_hm"
    fi
fi

summary="${GITHUB_STEP_SUMMARY:-/dev/stdout}"
{
    echo "### Scan time, medium project (median of $runs, best of $round round(s))"
    echo
    echo "| | ms | runs |"
    echo "|---|---:|---|"
    echo "| base | $bm |$b |"
    echo "| this PR | $hm |$h |"
    echo
    echo "Change: **${pct}%** (warn above ${warn}%, fail above ${fail}%)"
} >> "$summary"
echo "base ${bm} ms, head ${hm} ms, change ${pct}%"

if [ "$pct" -gt "$fail" ]; then
    echo "::error::the scan is ${pct}% slower than the base branch (${bm} ms -> ${hm} ms)"
    exit 1
elif [ "$pct" -gt "$warn" ]; then
    echo "::warning::the scan is ${pct}% slower than the base branch (${bm} ms -> ${hm} ms)"
fi
