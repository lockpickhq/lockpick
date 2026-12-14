# Desktop install and update (X9)

How the desktop app installs and stays current, and the manual matrix to
run before a release. The configuration itself is pinned by
`apps/desktop/src-tauri/tests/installer.rs`; what a test cannot reach (a
clean Windows, no admin, no network) is checked here, by hand.

## What ships

| File | For | Installs |
|---|---|---|
| `lockpick-desktop-windows-x64-setup.exe` | everyone; the only Windows file the site offers | per user (`%LOCALAPPDATA%\Lockpick`), no admin, in English or Portuguese by the system's language |
| `lockpick-desktop-windows-x64.msi` | IT, deployment tools | per machine, English |
| `lockpick-desktop-windows-x64-pt-BR.msi` | the same | per machine, Portuguese |

Both installers carry the WebView2 bootstrapper (`embedBootstrapper`, about
1.8 MB): on a Windows without WebView2 it installs it silently, which needs
the network. Windows 11 and an updated Windows 10 already have WebView2, so
the app installs and runs offline there. A machine with neither WebView2
nor network needs Microsoft's offline WebView2 installer first.

The updater (when the user turns updates on) downloads the setup `.exe`
and runs it in `passive` mode: a progress bar, no questions. An MSI
install follows the English MSI.

## Is this version old? (no network)

The build carries its own date (`SOURCE_DATE_EPOCH`, the commit's time, in
a release). The app compares it with the computer's clock and, 60 days
after the build, suggests updating or turning updates on. "Not now" puts
it off for 14 days. No request is made to know any of this
(`src-tauri/src/freshness.rs`, `src/lib/install.ts`).

## First run

One dialog asks which network features to turn on: updates and the
advisory base, both off. Continuing, or closing it, records the answer, so
it does not come back. GitHub turns on only when the user connects it.

## Manual matrix

Run on fresh virtual machines, as a standard (non-admin) user, with the
release's setup `.exe` unless the row says otherwise.

| # | System | Condition | Expect |
|---|---|---|---|
| 1 | Windows 11 | standard user | installs without a UAC prompt, in the system's language; Start menu entry; the app opens on the first-run dialog with both switches off |
| 2 | Windows 10 22H2 | standard user | as 1 |
| 3 | Windows 10, WebView2 removed | standard user, network on | the installer installs WebView2 with no extra window, then the app |
| 4 | Windows 11 | network off (adapter disabled) | installs and opens; continuing the first run with everything off makes no request (check with Resource Monitor) |
| 5 | Windows 11, the previous release installed, updates on | standard user | Settings, Check now: the new version installs in passive mode and the app reopens; projects, history and switches are kept; the first-run dialog does not show |
| 6 | Windows 11, a build more than 60 days old | clock moved ahead, network off | the "this version is from ..." notice shows; "Not now" hides it; it comes back after 14 days |
| 7 | Windows 11 | uninstall from Settings, Apps | no files left in `%LOCALAPPDATA%\Lockpick` (program); the data folder is removed only when the uninstaller's "delete app data" box is checked |
| 8 | Windows 11 | `msiexec /i lockpick-desktop-windows-x64-pt-BR.msi` as admin | installs per machine, in Portuguese; uninstalls cleanly from Apps |

Write the result of each row (pass, or what happened) in the release's
pull request.
