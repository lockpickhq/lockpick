# Releasing Lockpick

One tag publishes everything: binaries, checksums and signature, npm,
crates.io and Homebrew. The installers and the site never need to change for
a new version.

```sh
# 1. bump `version` in Cargo.toml (workspace.package) and in the
#    lockpick-engine dependency of crates/cli/Cargo.toml, run `cargo check`
#    so Cargo.lock follows; bump the desktop app to the same version
#    (apps/desktop/package.json + package-lock.json, src-tauri/Cargo.toml +
#    Cargo.lock, src-tauri/tauri.conf.json; the workflow checks they match), and move the [Unreleased] notes of CHANGELOG.md
#    under a new "## [X.Y.Z] - YYYY-MM-DD" heading
# 2. merge that to main, then tag the merge commit
git tag -a v0.1.0 -m "lockpick 0.1.0"
git push origin v0.1.0
```

The [Release workflow](../.github/workflows/release.yml) refuses a tag that does
not match `Cargo.toml` or has no CHANGELOG section. Run it by hand (Actions >
Release > Run workflow) to build, sign and package everything as a dry run.

## What the workflow does

| Job | Output | Needs |
|---|---|---|
| build | `lockpick-<target>.tar.gz` (Linux, macOS) / `.zip` (Windows) for the six targets below, each with `LICENSE`, `README.md`, `CHANGELOG.md` | nothing |
| desktop | the desktop app, unsigned: `lockpick-desktop-windows-x64-setup.exe`, `lockpick-desktop-windows-x64.msi`, `lockpick-desktop-macos-universal.dmg`, `lockpick-desktop-linux-x86_64.AppImage`, `lockpick-desktop-linux-amd64.deb`, `lockpick-desktop-linux-x86_64.rpm` | nothing |
| sign | `SHA256SUMS` and `SHA256SUMS.sigstore.json` (Sigstore keyless, from the workflow's OIDC identity) | nothing |
| publish binaries | a GitHub Release in `RELEASES_REPO` with all of the above and notes from `packaging/release-notes.sh` | secret `RELEASES_TOKEN` |
| npm | `@lockpickhq/cli` plus six `@lockpickhq/cli-<os>-<cpu>` packages | secret `NPM_TOKEN` |
| crates.io | `lockpick-engine`, then `lockpick-cli` (`cargo publish --workspace`) | secret `CARGO_REGISTRY_TOKEN` |
| homebrew | `Formula/lockpick.rb` pushed to `lockpickhq/homebrew-tap`; winget manifests as the `package-manifests` artifact | secret `HOMEBREW_TAP_TOKEN` |

A job whose secret is missing still builds and checks its output, then skips
the upload with a warning, so the first release can go out one channel at a
time.

Targets: `x86_64`/`aarch64` × `pc-windows-msvc`, `apple-darwin`,
`unknown-linux-musl`. The Linux builds are static (musl, built with
`cargo zigbuild`) and run on any distribution, glibc or not.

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

npm provenance (`--provenance`) needs a public source repository; add it to
the publish command when the repository opens.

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
