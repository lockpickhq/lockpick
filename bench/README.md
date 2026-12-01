# lockpick-bench

Precision and recall of every Lockpick rule, measured on projects whose true
and false positives were triaged by hand (plan item Q1).

```sh
cd bench
cargo run --release                                    # synthetic suite, table on stdout
cargo run --release -- --baseline baseline.json        # what CI runs: fails on a drop > 2 points
cargo run --release -- --baseline baseline.json --write-baseline   # accept new numbers
```

## Two suites

**Synthetic** (`synthetic/`, public). Small apps written for the benchmark,
each one reproducing one pattern we see in apps built with Lovable, Bolt, v0,
Cursor and friends: a `service_role` key in the browser, a policy `using
(true)`, a webhook that trusts the body. Near-misses are cases too (a webhook
that *does* verify the signature, a server action that validates), because
they are where false positives come from. Keys in the apps are fixture
placeholders (`{{JWT:service_role}}`, `{{FILL:40}}`) expanded into a temp copy
at run time, so the repository holds no credential-shaped string.

**Real** (private, never in this repository). Public repositories of apps made
with AI tools, each pinned to a full commit hash. Their `case.json` files and
the fetched code live outside git; CI and the published page only ever see
the aggregate numbers.

## A case

```json
{
  "id": "stripe-webhook-unverified",
  "title": "Stripe webhook that trusts the request body",
  "stack": ["nextjs", "stripe"],
  "reviewers": ["EduardoxDev"],
  "labels": [
    { "rule": "LP-STRIPE-001", "file": "app/api/webhooks/stripe/route.ts",
      "verdict": "tp", "note": "A forged checkout.session.completed marks any order as paid." }
  ]
}
```

- `verdict: "tp"`: the rule must fire here (missing it is a false negative).
- `verdict: "fp"`: the rule fires here and is wrong (a known false positive,
  kept so the fix shows up as a gain).
- `gap`: a real hole no rule covers yet. Counted separately, never in a
  rule's numbers.
- `line` is optional: leave it out when the rule may point anywhere in the
  file.
- Any finding that matches no label counts as a false positive and is listed
  under "Unlabeled findings" until someone triages it into the case.
- A case counts as *reviewed* once two different people are in `reviewers`.
- Real cases add `"public": false` and
  `"source": { "repo": "owner/name", "commit": "<40 hex>" }`; the loader
  refuses a real case that is not marked private or not pinned by hash.

## Ethics for real repositories

1. **Read only.** `scripts/fetch-real.sh` does one shallow fetch of the pinned
   commit with hooks off, no submodules and no LFS. Nothing is built,
   installed or run, nothing is opened as an issue or PR, and no request is
   made to the deployed app.
2. **No names next to open holes.** `results.json` and the CI summary carry
   only aggregates for the real suite. Per-repository detail goes to
   `--private-out`, a file that never leaves the maintainer's machine.
3. **Owners hear first.** A critical hole found in a real repository is
   reported privately to its owner (GitHub private vulnerability reporting
   when enabled, otherwise the contact in the repository), with 90 days before
   any public mention, and even then only as an anonymous synthetic case.
4. **Out on request.** An owner who asks is removed from the set, no
   questions asked.
5. **Public code only.** Repositories that are public on GitHub, at a commit
   that was public when fetched. Nothing obtained any other way.

Running the real suite:

```sh
bench/scripts/fetch-real.sh ~/lockpick-bench-private/cases ~/lockpick-bench-private/src
cargo run --release -- --cases synthetic \
  --real ~/lockpick-bench-private/cases --sources ~/lockpick-bench-private/src \
  --out results.json --private-out ~/lockpick-bench-private/triage.json
```

## The CI gate

The `bench` job runs the synthetic suite against `baseline.json` and fails
when any rule's precision or recall drops more than 2 points, or a measured
rule stops firing. When a change makes the numbers better (or a new rule
lands), triage the new findings into the cases and commit the new baseline
with `--write-baseline` in the same PR.
