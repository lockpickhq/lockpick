#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# Reads a run attempt's jobs (GET .../attempts/N/jobs) on stdin and decides
# whether retry-infra.yml re-runs them. Prints the reason; exits 0 to retry,
# 1 not to.
#
# Retry only when every failed job is an infrastructure failure: it failed
# ("failure", never "cancelled": a cancel is a person or a newer push) and
# never got going, meaning no runner took it (runner_name empty) or not one
# of its steps ran. A job that ran and failed is a real failure.
set -euo pipefail

jobs="$(cat)"
infra='(.runner_name // "") == "" or
    ([.steps[]? | select(.conclusion != null and .conclusion != "skipped" and .name != "Set up job")] | length == 0)'

cancelled="$(jq '[.jobs[] | select(.conclusion == "cancelled")] | length' <<<"$jobs")"
bad="$(jq '[.jobs[] | select(.conclusion == "failure")] | length' <<<"$jobs")"
ok="$(jq "[.jobs[] | select(.conclusion == \"failure\") | select($infra)] | length" <<<"$jobs")"
jq -r ".jobs[] | select(.conclusion == \"failure\" or .conclusion == \"cancelled\")
    | \"  \(.name): \(.conclusion), runner '\(.runner_name // \"\")', infrastructure: \($infra)\"" <<<"$jobs"

if [ "$cancelled" -gt 0 ]; then
    echo "no retry: $cancelled job(s) were cancelled (by a person or a newer run)"
    exit 1
fi
if [ "$bad" -eq 0 ]; then
    echo "no retry: no job failed"
    exit 1
fi
if [ "$ok" -ne "$bad" ]; then
    echo "no retry: only $ok of $bad failed jobs never got going; the others are real failures"
    exit 1
fi
echo "retry: all $bad failed jobs got no runner or ran no step"
