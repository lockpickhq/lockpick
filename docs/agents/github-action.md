# GitHub Action

[`lockpickhq/lockpick-action`](https://github.com/lockpickhq/lockpick-action)
(MIT) runs Lockpick on pushes and pull requests:

- downloads the pinned release and runs it **only if** the Sigstore
  signature of `SHA256SUMS` comes from this repository's release workflow
  for that exact tag, and the archive matches the signed checksum;
- uploads SARIF to code scanning;
- on a pull request, compares with the base commit and comments **only the
  new findings**, in one comment kept up to date;
- writes a job summary and fails the job on new findings at or above
  `fail-on`.

```yaml
# .github/workflows/lockpick.yml
name: lockpick
on:
  pull_request:
  push:
    branches: [main]

permissions: {}

jobs:
  lockpick:
    runs-on: ubuntu-latest
    permissions:
      contents: read
      security-events: write
      pull-requests: write
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
      - uses: lockpickhq/lockpick-action@<commit-sha> # v1
        with:
          fail-on: high
```

`lockpick init --workflow` writes a workflow that uses this action, pinned
to the commit of the `v1` tag and with `version` set to the binary's own
version. It never uses `npx @lockpickhq/cli`: npm can lag behind a release.

```yaml
      - name: lockpick ci
        uses: lockpickhq/lockpick-action@b4e40507737dad98c8e659aad57622d3f3f4d12c # v1
        with:
          version: "0.3.1"
          baseline: "origin/${{ github.base_ref || 'main' }}"
          sarif: "false"
          comment: "false"
```

(It follows `actions/checkout` with `fetch-depth: 0`, so the baseline
exists; `permissions` is `contents: read`, so SARIF and the comment are off.)

- Pin by commit SHA with the tag in a comment; a tag can be moved.
- `permissions: {}` at the top, and only what the job needs below it.
- Use `pull_request`, never `pull_request_target`: the action needs no
  secret, and a fork's code must never run with a write token.

All inputs and the baseline workflow are in the action's README.
