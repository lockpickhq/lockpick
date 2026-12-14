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

| 9 | Windows 10, WebView2 removed | network off | the bootstrapper cannot download WebView2: the installer must say so and leave no app that cannot open; write down exactly what it shows |

Write the result of each row (pass, or what happened) in the release's
pull request.

### Status (X9, 2026-12-14)

No row of the matrix has been run yet. The machine the X9 work was done
on has neither Windows Sandbox nor Hyper-V turned on (and no Windows 10
image), so none of the runs above, which need a clean system, could be
made there. What was checked, on the CI artifacts of the X9 branch, without
installing anything:

| Check | How | Result |
|---|---|---|
| NSIS asks for no admin | the manifest inside the setup `.exe` | `requestedExecutionLevel level="asInvoker"`: no UAC prompt |
| NSIS carries the WebView2 bootstrapper | `7z l` on the setup `.exe` | `$TEMP\MicrosoftEdgeWebview2Setup.exe`, 1,993,952 bytes |
| MSIs carry it and run it silently | the MSI tables (`Binary`, `CustomAction`) | `MicrosoftEdgeWebview2Setup.exe`; `InvokeBootstrapper`: `/silent /install` |
| MSIs are per machine, one per language | the `Property` table | `ALLUSERS=1`; `ProductLanguage` 1033 (en-US) and 1046 (pt-BR); one `UpgradeCode` for both |
| Sizes | the CI artifact | setup `.exe` 19,045,733 bytes; each MSI 26,025,984 bytes (see `apps/desktop/scripts/budgets.mjs`) |

Rows 1 to 9 stay to be run by hand, before the release, as below.

### Running the matrix

**Machines.** Two Hyper-V VMs (Hyper-V needs Windows Pro and virtualization
on in the firmware; `Enable-WindowsOptionalFeature -Online -FeatureName
Microsoft-Hyper-V-All`, then a restart):

- Windows 11: Microsoft's evaluation ISO, or the "Windows 11 development
  environment" VM. It ships with WebView2.
- Windows 10 22H2: the evaluation ISO, installed with the network off, so
  Windows Update and Edge do not bring WebView2 in before row 3 and 9. Check
  it is absent: `reg query
  "HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"`
  must say it cannot find the key (and the same under `HKCU\Software\Microsoft\EdgeUpdate\Clients`).

In each, create a standard user (`net user tester <password> /add`, not in
Administrators), take a checkpoint, and restore it before every row. Copy
the release files in through a shared folder or an ISO, not a download.
Windows Sandbox (`Containers-DisposableClientVM`) is quicker for rows 1, 4
and 7, but its user is an administrator and it is always the host's
Windows 11: it does not stand in for rows 2, 3, 5 or 9.

**Network off** (rows 4, 6, 9): disconnect the VM's network adapter in
Hyper-V (Settings, Network Adapter, "Not connected") before copying in
the installer from the shared folder or ISO.

**Per row**, as `tester`, in PowerShell:

```powershell
# Before (rows 1-4, 9): nothing of Lockpick yet.
Test-Path "$env:LOCALAPPDATA\Lockpick"                # False

.\lockpick-desktop-windows-x64-setup.exe              # watch: no UAC prompt, the system's language

# After: the program per user, its uninstall entry under HKCU, nothing under HKLM.
Get-ChildItem "$env:LOCALAPPDATA\Lockpick"            # lockpick-desktop.exe, uninstall.exe
Get-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*" |
  Where-Object DisplayName -eq Lockpick | Select-Object DisplayName, DisplayVersion, InstallLocation
# Rows 3 and 9: is WebView2 there now?
Get-ItemProperty "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" -ErrorAction SilentlyContinue | Select-Object pv
```

Row 4: open Resource Monitor (`resmon`), Network tab, before starting the
app; after the first run (both switches off) and a minute on the Home
screen, `lockpick-desktop.exe` and its `msedgewebview2.exe` children must
have no TCP connection.

Row 5: install the previous release, open it, turn updates on, add a
project and run a scan; install nothing else. Then publish (or point the
updater at) the new release and press Settings, Check now. After it
reopens: Settings shows the new version; the project, its history and the
switches are as before; the first-run dialog does not show.

Row 6: install a build whose `SOURCE_DATE_EPOCH` is at least 60 days
before the VM's date (or move the VM's clock 61 days ahead: `Set-Date
(Get-Date).AddDays(61)` as admin, with the Hyper-V time sync service off).
The notice shows on the Home screen; "Not now" hides it; 13 days later it
is still hidden, 15 days later it is back.

Row 7: uninstall from Settings, Apps, once with "delete app data"
unchecked and once checked (restore the checkpoint between them):

```powershell
Test-Path "$env:LOCALAPPDATA\Lockpick"                       # False both times
Test-Path "$env:APPDATA\com.getlockpick.desktop"             # True unchecked, False checked
Test-Path "$env:LOCALAPPDATA\com.getlockpick.desktop"        # the WebView2 profile: same as above
```

Row 8, as admin:

```powershell
msiexec /i lockpick-desktop-windows-x64-pt-BR.msi /l*v install.log   # the dialogs in Portuguese
Test-Path "$env:ProgramFiles\Lockpick\lockpick-desktop.exe"          # True
msiexec /x lockpick-desktop-windows-x64-pt-BR.msi /qb
Test-Path "$env:ProgramFiles\Lockpick"                               # False
```
