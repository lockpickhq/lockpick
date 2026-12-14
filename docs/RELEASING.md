# Releasing Lockpick

One tag publishes everything: binaries, checksums and signature, build
provenance, SBOMs, npm, crates.io and Homebrew. The installers and the site
never need to change for a new version. Publishing needs one person to
approve the `release` environment; nothing publishes from a branch, a pull
request or a manual run.

```sh
# 1. bump `version` in Cargo.toml (workspace.package) and in the
#    lockpick-engine dependency of crates/cli/Cargo.toml, run `cargo check`
#    so Cargo.lock follows; bump the desktop app to the same version
#    (apps/desktop/package.json + package-lock.json, src-tauri/Cargo.toml +
#    Cargo.lock, src-tauri/tauri.conf.json; the workflow checks they match),
#    bump the lockpick-* entries of bench/Cargo.lock and
#    crates/engine/fuzz/Cargo.lock (their jobs build with --locked), and
#    move the [Unreleased] notes of CHANGELOG.md under a new
#    "## [X.Y.Z] - YYYY-MM-DD" heading
# 2. merge that to main, then tag the merge commit
git tag -a v0.1.0 -m "lockpick 0.1.0"
git push origin v0.1.0
```

The [Release workflow](../.github/workflows/release.yml) refuses a tag that does
not match `Cargo.toml`, has no CHANGELOG section, or points to a commit that
is not on `main`. Then it waits for an approval of the `release` environment
(Actions > the run > "Review deployments"); approve after checking the run
built what you expect. Run it by hand (Actions > Release > Run workflow) to
build and package everything as a dry run: a dry run never signs, attests or
uploads, and gets no secret.

## What the workflow does

| Job | Output | Needs |
|---|---|---|
| build | `lockpick-<target>.tar.gz` (Linux, macOS) / `.zip` (Windows) for the six targets below, each with `LICENSE`, `README.md`, `CHANGELOG.md` | nothing |
| desktop | the desktop app, unsigned: `lockpick-desktop-windows-x64-setup.exe`, `lockpick-desktop-windows-x64.msi` (and `lockpick-desktop-windows-x64-pt-BR.msi`, the same in Portuguese), `lockpick-desktop-macos-universal.dmg` (and `lockpick-desktop-macos-universal.app.tar.gz`, the macOS updater package), `lockpick-desktop-linux-x86_64.AppImage`, `lockpick-desktop-linux-amd64.deb`, `lockpick-desktop-linux-x86_64.rpm` | nothing |
| sbom | `lockpick-cli.cdx.json`, `lockpick-desktop.cdx.json`, `lockpick-desktop-frontend.cdx.json` (CycloneDX 1.5, `packaging/sbom.sh`) | nothing |
| checksums | `SHA256SUMS` of every file above | nothing |
| sign + attest (tag only, `release` environment) | `SHA256SUMS.sigstore.json` (Sigstore keyless); SLSA build provenance for every file; the SBOMs attested against the files they describe; then `gh attestation verify` on every file, as a user would | approval |
| minisign (tag only, `release`) | `SHA256SUMS.minisig` (signed comment `lockpick vX.Y.Z SHA256SUMS`, for `lockpick update`) and `latest.json` (the desktop updater: every package signed, `version:X.Y.Z` in the signed comment), by `packaging/updater-sign.sh` with the signer in `packaging/ci/minisign-sign`. Dry runs do the same with a throwaway key | `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` in `release` |
| publish binaries (tag only, `release`) | a GitHub Release in `RELEASES_REPO` with all of the above and notes from `packaging/release-notes.sh`. On a re-run, only missing files are uploaded; a file already there must have the same SHA-256 or the job fails (nothing is ever replaced). Then `latest.json` replaces the one in the pre-release `beta` (the desktop beta channel); that pointer is the only file ever replaced | `RELEASES_TOKEN` in `release` |
| npm (tag only, `release`) | `@lockpickhq/cli` plus six `@lockpickhq/cli-<os>-<cpu>` packages, with npm provenance (`packaging/npm-publish.sh`): versions already on npm are skipped, and before publishing anything it checks that npm trusts this workflow for every package, so a missing trusted publisher fails the job with the package names instead of publishing half the set | npm trusted publishing |
| crates.io (tag only, `release`) | every publishable workspace crate (`packaging/publish-crates.sh`): versions already on crates.io are skipped; a crate that is not on crates.io yet fails the job before anything is published, with the one-time command | crates.io trusted publishing |
| homebrew (tag only, `release`) | `Formula/lockpick.rb` pushed to `lockpickhq/homebrew-tap`; winget manifests as the `package-manifests` artifact (rendered on every run) | `HOMEBREW_TAP_TOKEN` in `release` |
| verify installs (tag only) | on Linux, macOS and Windows, installs the release the ways users do (npm/npx, the getlockpick.com installer with the signature required, Homebrew, `cargo install`) and checks `lockpick --version`; retries for 15 minutes while registries catch up, then fails the release (`packaging/verify-release.sh`). It runs even when a publishing job failed, so one run lists every channel that is behind | nothing |

Every run, dry or not, builds all of the above and runs `npm publish
--dry-run` on the npm packages, so a broken release shows up in the pull
request that breaks it. A publishing job whose secret or trusted publisher is
missing fails: a tag is a release, not a partial one.

### When a release fails halfway

Every publishing step is safe to run again: npm and crates.io skip versions
already there, the binaries job uploads only missing files (and refuses to
replace one), the Homebrew push commits only a change. So fix the cause (a
trusted publisher, a token), then **Re-run failed jobs** on the same run; the
`verify installs` jobs re-run too and turn the release green only when every
channel gives the new version.

Use **Re-run failed jobs**, never **Re-run all jobs** and never a new tag
push: `publish-binaries` adds only the files missing from the existing
GitHub release, and that is only safe when the build jobs it uploads come
from the same run. "Re-run all jobs" rebuilds every binary (the bytes can
differ from the ones already uploaded and signed), and the job then refuses
to replace them, so the release stays red. Check any time with:

```sh
sh packaging/verify-release.sh X.Y.Z npm script brew cargo
```

0.3.0 is the example: binaries and Homebrew went out, npm failed with E404 (no
trusted publisher on the packages) and crates.io with "No Trusted Publishing
config found" (none configured, and four crates that had never been
published).

Targets: `x86_64`/`aarch64` × `pc-windows-msvc`, `apple-darwin`,
`unknown-linux-musl`. The Linux builds are static (musl, built with
`cargo zigbuild`) and run on any distribution, glibc or not.

### CLI size budget

The Release workflow fails a build whose CLI is over its target's budget,
and the Reproducible build workflow checks x86_64 Linux. For 0.3.1 the
budgets went up to the 0.3.1 size plus about 3%, rounded up to the next
0.5 MB (the per-target numbers and the reason are next to the "Size budget"
step of release.yml). Raising them again needs a reason written there too.

### Desktop budget

The Desktop workflow (X8) fails above the limits in
[`apps/desktop/scripts/budgets.mjs`](../apps/desktop/scripts/budgets.mjs):
the page's JS and CSS (gzip) and fonts in "desktop checks"; the executable
and installers of every system, and on Windows the time until the window
shows and the memory at rest (the app opened four times), in "desktop
budget". Each limit has the 0.5 goal and its reason next to it; raising one
needs a reason written there. To measure locally:

```sh
cd apps/desktop
npm run build && node scripts/budget.mjs front
node scripts/budget.mjs bundle windows src-tauri/target/release/bundle src-tauri/target/release/lockpick-desktop.exe
node scripts/budget.mjs run src-tauri/target/release/lockpick-desktop.exe  # Windows, the app closed
```

`run` opens the app with your own data folder, as a normal launch would.

Roadmap:

- 0.4: reduzir tamanho da CLI (avaliar features opcionais / tree-sitter
  grammars sob feature flag). Reduce the CLI size: evaluate optional
  features and putting tree-sitter grammars behind a feature flag. Not
  started.

## Where the binaries live

The source repository is private until launch, and GitHub Releases of a
private repository cannot be downloaded anonymously. So:

- the workflow publishes the release in a **public, releases-only repository**,
  `lockpickhq/lockpick-releases` by default (the repository variable
  `RELEASES_REPO` overrides it);
- the installers download from **`https://getlockpick.com/dl/...`**, and
  [`apps/site/public/_redirects`](../apps/site/public/_redirects) sends that to
  the releases repository:

  ```text
  /dl/latest/download/<asset>      -> github.com/<RELEASES_REPO>/releases/latest/download/<asset>
  /dl/download/v<version>/<asset>  -> github.com/<RELEASES_REPO>/releases/download/v<version>/<asset>
  ```

The Homebrew formula and winget manifests point straight at the releases
repository (they pin one version each).

**When the source goes public**, switch to the main repository's releases:

1. set the repository variable `RELEASES_REPO` to `lockpickhq/lockpick` (or
   delete it and change the default in `release.yml`), and give
   `RELEASES_TOKEN` access to it, or replace it with `GITHUB_TOKEN` plus
   `contents: write` on that job;
2. change the two `/dl/` lines and `/releases` in `_redirects` to
   `github.com/lockpickhq/lockpick`;
3. publish the next tag. Old versions stay downloadable from
   `lockpick-releases`; archive that repository once nobody pins them.

The installers, npm packages and the site's commands do not change.

Alternative considered: serving the binaries from the site itself
(`getlockpick.com/dl/` as files). Cloudflare Pages limits files to 25 MiB and
every release would have to redeploy the site; GitHub Releases has neither
limit and keeps every old version available.

## Verifying a release

`SHA256SUMS` is signed with [Sigstore](https://www.sigstore.dev) keyless
signing: the certificate says it was made by
`.github/workflows/release.yml` of `lockpickhq/lockpick` on a `v*` tag, and
the signature is recorded in the public Rekor log. There is no private key to
leak or rotate.

```sh
cosign verify-blob --bundle SHA256SUMS.sigstore.json \
  --certificate-identity-regexp '^https://github\.com/lockpickhq/lockpick/\.github/workflows/release\.yml@refs/tags/v' \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com SHA256SUMS
sha256sum --ignore-missing -c SHA256SUMS
```

The installers always check the SHA-256 and check the signature too when
`cosign` is on the machine (`--require-signature` /
`LOCKPICK_REQUIRE_SIGNATURE=1` makes it mandatory).

Every file also has SLSA build provenance, which says which workflow, commit
and tag built it:

```sh
gh attestation verify lockpick-x86_64-unknown-linux-musl.tar.gz \
  --repo lockpickhq/lockpick \
  --signer-workflow lockpickhq/lockpick/.github/workflows/release.yml
```

And its SBOM, attested against the same file:

```sh
gh attestation verify lockpick-x86_64-unknown-linux-musl.tar.gz \
  --repo lockpickhq/lockpick --predicate-type https://cyclonedx.org/bom
```

For the npm packages, `npm audit signatures` checks their provenance.

### Reproducible builds

The CLI is built by [`packaging/build-cli.sh`](../packaging/build-cli.sh): a
fixed compiler (`rust-toolchain.toml`), `--locked`, `SOURCE_DATE_EPOCH` from
the commit, and the checkout and Cargo paths rewritten
(`--remap-path-prefix`). The [Reproducible build workflow](../.github/workflows/reproducible.yml)
builds `x86_64-unknown-linux-musl` on two runner images in two different
folders and fails if the bytes differ. To check a release yourself, on any
x86_64 Linux machine:

```sh
git clone https://github.com/lockpickhq/lockpick && cd lockpick
git checkout vX.Y.Z
pip install --require-hashes -r packaging/ci/zig-requirements.txt
cargo install --locked cargo-zigbuild@0.24.1
sh packaging/build-cli.sh x86_64-unknown-linux-musl zig
sha256sum target/x86_64-unknown-linux-musl/release/lockpick
# compare with the lockpick binary inside lockpick-x86_64-unknown-linux-musl.tar.gz
```

macOS and Windows builds use the same script and flags, but are best
effort: the Apple and Microsoft linkers record details of the machine (SDK
versions, the PDB path) that are not pinned yet, so CI does not compare
them.

## Installers

[`apps/site/public/install`](../apps/site/public/install) (POSIX sh, Linux and
macOS) and [`install.ps1`](../apps/site/public/install.ps1) (Windows
PowerShell 5.1 and 7) are served by the site at `/install` and `/install.ps1`.
They detect the OS and CPU (including Apple silicon under Rosetta and ARM64
Windows running an emulated shell), download the archive and `SHA256SUMS`,
verify, and install to `~/.local/bin` or `%LOCALAPPDATA%\lockpick\bin`
without admin rights, adding the folder to the user's PATH once.

Options: `--version X` / `LOCKPICK_VERSION`, `--dir` / `LOCKPICK_INSTALL_DIR`,
`--no-modify-path` / `LOCKPICK_NO_MODIFY_PATH=1`, `--require-signature` /
`LOCKPICK_REQUIRE_SIGNATURE=1`, and `LOCKPICK_DOWNLOAD_URL` for mirrors.

Tests: `packaging/test/test-install.sh` and `test-install.ps1` build a fake
release, serve it locally (with a redirect, like `/dl`) and check install,
pinned versions, a missing version, a tampered checksum, the signature
requirement, PATH edits and reinstalling. CI runs them on Linux, macOS and
Windows (PowerShell 5.1 and 7).

## npm

The name `lockpick` is taken on npm, so the packages live under the
`@lockpickhq` scope, following the esbuild/Biome pattern:

- `@lockpickhq/cli`: a small Node launcher with `bin: lockpick`, and the six
  platform packages as `optionalDependencies` pinned to the same version;
- `@lockpickhq/cli-{win32,darwin,linux}-{x64,arm64}`: the native binary, with
  `os`/`cpu` set so npm installs only the matching one. Nothing is downloaded
  at install time and there is no `postinstall` script.

```sh
npx @lockpickhq/cli scan
npm install -g @lockpickhq/cli && lockpick scan
```

`packaging/npm/build.mjs` builds them from the release archives;
`packaging/test/test-npm.mjs` packs and installs them on each CI OS.

Publishing uses npm [trusted publishing](https://docs.npmjs.com/trusted-publishers):
npm trades the job's OIDC token for a one-time token, so there is no npm token
to leak, and every package gets npm provenance.

## crates.io

`lockpick` is taken on crates.io. The CLI is published as `lockpick-cli`
(binary still called `lockpick`) and needs `lockpick-engine`, published first
by the same command:

```sh
cargo install lockpick-cli
```

It is worth publishing: `cargo install` and `cargo binstall` users expect it,
and it is the fallback for platforms without a prebuilt binary. Both names
were free on 2026-11-27.

Publishing uses crates.io [trusted publishing](https://crates.io/docs/trusted-publishing)
(`rust-lang/crates-io-auth-action`): a token that lives for one job and is
revoked at its end. A **new** crate (for example `lockpick-report-schema`
in v0.2) cannot be published that way the first time: publish its first
version by hand with a short-lived token (`cargo publish -p <crate>`), revoke
the token, then add the trusted publisher (see the one-time setup below).

**Before 0.3.1, by hand, once:** four crates of the workspace have never
been on crates.io: `lockpick-report-schema`, `lockpick-mcp`,
`lockpick-report` and `lockpick-tui` (`lockpick-cli` depends on them). Until
they are, the `crates` job stops with "not on crates.io yet" and prints the
exact command. The order:

1. Bump the version first (step 1 at the top): `Cargo.toml` still says
   `version = "0.3.0"` on `release/0.3.1`, and 0.3.0 of `lockpick-engine` /
   `lockpick-cli` is already taken on crates.io.
2. From a checkout of the tag, with a crates.io token that expires in a day
   (scopes publish-new + publish-update), publish what is missing; cargo
   orders the crates by dependency:
   `CARGO_REGISTRY_TOKEN=<token> cargo publish --workspace --locked`
   (add `--exclude <crate>` for any crate already published at this version;
   `sh packaging/publish-crates.sh --check` lists them).
3. Revoke the token, then add the trusted publisher on each of the four new
   crates (one-time setup below), so 0.3.2 onwards publishes without a token.

## Homebrew and winget

- Homebrew: `packaging/homebrew/lockpick.rb.in` becomes `Formula/lockpick.rb`
  in `lockpickhq/homebrew-tap`, so users run
  `brew install lockpickhq/tap/lockpick`. The workflow pushes it on every tag
  once the tap repository and `HOMEBREW_TAP_TOKEN` exist.
- winget: `packaging/winget/*.yaml.in` render to the three manifests of
  `LockpickHQ.Lockpick` (portable zip, command `lockpick`). The workflow
  uploads them as the `package-manifests` artifact. Submitting is a pull
  request to `microsoft/winget-pkgs` from any GitHub account:

  ```powershell
  winget install wingetcreate
  wingetcreate submit --token <github token> <folder with the three yaml files>
  ```

  After the first version is accepted, later ones can be submitted with
  `wingetcreate update LockpickHQ.Lockpick --version X.Y.Z --urls <x64 zip> <arm64 zip> --submit`.

Render both locally with `sh packaging/render.sh <version> <SHA256SUMS> out/`.

## One-time setup (repository settings)

These live in GitHub, npm and crates.io, not in the repository, so an owner
does them once:

1. **`release` environment** (Settings > Environments > New environment,
   `release`): "Required reviewers" = the maintainers; "Deployment branches
   and tags" = selected tags, pattern `v*`. Move `RELEASES_TOKEN` and
   `HOMEBREW_TAP_TOKEN` there (environment secrets), then delete the
   repository secrets `RELEASES_TOKEN`, `HOMEBREW_TAP_TOKEN`, `NPM_TOKEN` and
   `CARGO_REGISTRY_TOKEN`. Both remaining tokens are fine-grained PATs with
   an expiry (at most 90 days) and access to their one repository.
2. **Tag protection**: only admins create, move or delete `v*` tags.

   ```sh
   gh api -X POST repos/lockpickhq/lockpick/rulesets --input .github/rulesets/release-tags.json
   ```

3. **npm trusted publishers**: for `@lockpickhq/cli` and each
   `@lockpickhq/cli-<os>-<cpu>` package: repository `lockpickhq/lockpick`,
   workflow `release.yml`, environment `release`, publishing allowed. One
   command does all seven (after `npm login` as an owner, npm 11.10+):
   `sh packaging/npm-trust.sh`. Or on npmjs.com, each package > Settings >
   Trusted publishing > GitHub Actions. Then, in the package's publishing
   access, "Require two-factor authentication and disallow tokens".
4. **crates.io trusted publishers**: for each published crate, Settings >
   Trusted Publishing > Add: owner `lockpickhq`, repository `lockpick`,
   workflow `release.yml`, environment `release`. A crate must exist
   before it can have one: `sh packaging/publish-crates.sh --check` lists the
   crates not on crates.io yet; publish those once by hand (see "crates.io"
   above).
5. **Private Vulnerability Reporting** on (Settings > Code security), as
   `SECURITY.md` promises.
6. **Dependency updates**: [Dependabot](../.github/dependabot.yml) needs no
   install; turn on "Dependabot security updates" in Settings > Code security.
   (Renovate, configured in [`renovate.json`](../renovate.json), was never
   installed; if you install the [Renovate GitHub app](https://github.com/apps/renovate)
   instead, delete `.github/dependabot.yml` so updates do not come twice.)
   Updates come grouped on Monday mornings (São Paulo time), at least 7 days
   after their release (3 for patches); security fixes come at any time. A
   daily [audit](../.github/workflows/audit.yml) also runs cargo-deny and npm
   audit, so a new advisory shows up even when nothing was pushed. The
   CI tools pinned with their own checksums (`packaging/ci/install-tool.sh`,
   `packaging/ci/zig-requirements.txt`) are bumped by hand.
7. **CLA**: nothing to set. The check no longer uses `pull_request_target`
   (GitHub blocks it on public repositories by default since 2026-12-08): a
   pull request runs `cla-pr.yml` with no permissions, and `cla.yml` then runs
   from the default branch (`workflow_run`) and sets the `CLA` status. To make
   it required, add the status check `CLA` to the `main` branch ruleset.

## Signing: what is ready and what needs you

| What | State | Needs |
|---|---|---|
| `SHA256SUMS` (Sigstore keyless) and SLSA provenance + SBOM attestations | runs on every tag | nothing (no key) |
| `SHA256SUMS.minisig` and the desktop updater's `latest.json` (minisign) | runs on every tag; dry runs sign with a throwaway key, so the path is tested on every release pull request | `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` in the `release` environment (set: 0.3.0 was signed) |
| Windows Authenticode (the `.exe`/`.msi` and `lockpick.exe`) | not done: SmartScreen warns on first run | a code-signing certificate (an OV/EV certificate, or Azure Trusted Signing) and its secret in `release` |
| macOS Developer ID signing and notarization (the `.dmg`, the CLI) | not done: Gatekeeper asks to confirm | an Apple Developer account (USD 99/year), a Developer ID certificate (`.p12` + password) and an App Store Connect API key, as secrets in `release` |
