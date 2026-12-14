# CI outside GitHub

On GitHub, use the [official Action](github-action.md). Elsewhere, install
the binary with the verifying install script and run `lockpick scan`.

Exit codes: `0` nothing at or above `--fail-on`, `1` findings at or above
it, `2` error.

## GitLab CI

```yaml
# .gitlab-ci.yml
lockpick:
  stage: test
  image: alpine:3.20
  before_script:
    - apk add --no-cache curl cosign
    # The script checks the SHA-256 and, with LOCKPICK_REQUIRE_SIGNATURE=1,
    # refuses to install without a valid Sigstore signature. Pin a version.
    - curl --proto '=https' --tlsv1.2 -fsSL https://getlockpick.com/install
        | LOCKPICK_VERSION=0.3.1 LOCKPICK_REQUIRE_SIGNATURE=1 LOCKPICK_NO_MODIFY_PATH=1 sh
    - export PATH="$HOME/.local/bin:$PATH"
  script:
    - lockpick scan . --fail-on high --sarif -o lockpick.sarif
  artifacts:
    when: always
    paths: [lockpick.sarif]
```

## Vercel (block a deploy with a critical hole)

Vercel runs `vercel-build` when `package.json` has it. Install Lockpick and
run it first, and the build fails, so the deploy does not happen, on a
critical finding:

```json
{
  "scripts": {
    "build": "next build",
    "vercel-build": "curl --proto '=https' --tlsv1.2 -fsSL https://getlockpick.com/install | LOCKPICK_VERSION=0.3.1 LOCKPICK_NO_MODIFY_PATH=1 sh && \"$HOME/.local/bin/lockpick\" scan . --fail-on critical && next build"
  }
}
```

Pin the version (`LOCKPICK_VERSION`) so a deploy never runs a binary you
have not chosen; the script checks the SHA-256 (and the Sigstore signature
when `cosign` is installed, which the Vercel image does not have).
`--fail-on critical` keeps deploys going for high findings, which the pull
request checks already report; use `high` to be strict.

The binary does not come from npm: the npm package can lag behind a
release, and a pinned version that is not there fails the build.

## Netlify, Render, any shell

```sh
curl --proto '=https' --tlsv1.2 -fsSL https://getlockpick.com/install   | LOCKPICK_VERSION=0.3.1 LOCKPICK_NO_MODIFY_PATH=1 sh
"$HOME/.local/bin/lockpick" scan . --fail-on critical && npm run build
```
