# SPDX-License-Identifier: AGPL-3.0-only
#
# Lockpick installer for Windows (PowerShell 5.1 or 7+).
#
#   irm https://getlockpick.com/install.ps1 | iex
#
# What it does: detects your CPU (x64 or ARM64), downloads the matching
# lockpick.exe, checks its SHA-256 against the release's SHA256SUMS, verifies
# the Sigstore signature of SHA256SUMS when cosign is installed, copies it to
# %LOCALAPPDATA%\lockpick\bin and adds that folder to your user PATH.
# No administrator rights needed. Nothing else is downloaded or changed.
#
# Options (environment variables, set before running):
#   $env:LOCKPICK_VERSION = "0.1.0"        release to install (default: latest)
#   $env:LOCKPICK_INSTALL_DIR = "C:\tools"  where to put lockpick.exe
#   $env:LOCKPICK_NO_MODIFY_PATH = "1"      do not touch the user PATH
#   $env:LOCKPICK_REQUIRE_SIGNATURE = "1"   fail if cosign is not installed
#   $env:LOCKPICK_DOWNLOAD_URL              base URL of the releases (mirrors, tests)
#
# Everything is inside one function, so a partial download runs nothing.

function Install-Lockpick {
    $ErrorActionPreference = "Stop"
    $ProgressPreference = "SilentlyContinue"

    # getlockpick.com/dl redirects to wherever the release binaries are published
    # (apps/site/public/_redirects), so this URL never changes; see docs/RELEASING.md.
    $DefaultDownloadUrl = "https://getlockpick.com/dl"
    $SignerIdentity = '^https://github\.com/lockpickhq/lockpick/\.github/workflows/release\.yml@refs/tags/v'
    $SignerIssuer = "https://token.actions.githubusercontent.com"

    function Say([string]$Text) { Write-Host $Text }
    function Step([string]$Text) { Write-Host "> $Text" -ForegroundColor DarkGray }
    function Ok([string]$Text) { Write-Host "  + " -ForegroundColor Green -NoNewline; Write-Host $Text }
    function Warn([string]$Text) { Write-Host "  ! " -ForegroundColor Yellow -NoNewline; Write-Host $Text }
    function Fail([string]$Text) { throw [System.Exception]::new($Text) }
    # Windows PowerShell 5.1 turns a program's redirected stderr into an error that
    # "Stop" throws even on success (cosign writes "Verified OK" there). Programs run
    # through here are judged by their exit code, preset to 1 so that one that never
    # starts is not read as a success.
    function Run-Program([scriptblock]$Command) {
        $ErrorActionPreference = "Continue"
        $global:LASTEXITCODE = 1
        & $Command
    }

    $version = if ($env:LOCKPICK_VERSION) { $env:LOCKPICK_VERSION.TrimStart("v") } else { "latest" }
    $installDir = if ($env:LOCKPICK_INSTALL_DIR) { $env:LOCKPICK_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA "lockpick\bin" }
    $baseUrl = if ($env:LOCKPICK_DOWNLOAD_URL) { $env:LOCKPICK_DOWNLOAD_URL.TrimEnd("/") } else { $DefaultDownloadUrl }
    $requireSig = $env:LOCKPICK_REQUIRE_SIGNATURE -eq "1"
    # HTTPS only. Plain http is accepted only for a mirror on this machine (the installer tests).
    if ($baseUrl -notmatch '^https://' -and $baseUrl -notmatch '^http://(127\.0\.0\.1|localhost)(:\d+)?(/|$)') {
        Fail "LOCKPICK_DOWNLOAD_URL must be an https:// URL: $baseUrl"
    }

    Write-Host "lockpick installer" -ForegroundColor White

    # PowerShell 5.1 may still default to TLS 1.0.
    try { [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12 } catch {}

    # The registry reports the real CPU even when this shell runs emulated.
    $cpu = $null
    try { $cpu = (Get-ItemProperty "HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Environment").PROCESSOR_ARCHITECTURE } catch {}
    if (-not $cpu) { $cpu = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE } }
    switch ($cpu) {
        "AMD64" { $arch = "x86_64" }
        "ARM64" { $arch = "aarch64" }
        default { Fail "no prebuilt lockpick for Windows on '$cpu' yet (only x64 and ARM64)." }
    }
    $target = "$arch-pc-windows-msvc"
    $asset = "lockpick-$target.zip"
    $releaseUrl = if ($version -eq "latest") { "$baseUrl/latest/download" } else { "$baseUrl/download/v$version" }

    $tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("lockpick-" + [System.Guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Path $tmp | Out-Null
    try {
        Step "Downloading lockpick $version for $target"
        try {
            Invoke-WebRequest -UseBasicParsing -Uri "$releaseUrl/$asset" -OutFile (Join-Path $tmp $asset)
        } catch {
            Fail "download failed: $releaseUrl/$asset`n       Check the version exists, or that you can reach getlockpick.com and github.com. ($($_.Exception.Message))"
        }
        try {
            Invoke-WebRequest -UseBasicParsing -Uri "$releaseUrl/SHA256SUMS" -OutFile (Join-Path $tmp "SHA256SUMS")
        } catch {
            Fail "could not download SHA256SUMS from $releaseUrl"
        }

        Step "Checking the SHA-256 checksum"
        $expected = $null
        foreach ($line in Get-Content (Join-Path $tmp "SHA256SUMS")) {
            $parts = $line.Trim() -split "\s+", 2
            if ($parts.Count -eq 2 -and $parts[1].TrimStart("*") -eq $asset) { $expected = $parts[0].ToLowerInvariant(); break }
        }
        if (-not $expected) { Fail "SHA256SUMS has no entry for $asset" }
        $actual = (Get-FileHash -Algorithm SHA256 (Join-Path $tmp $asset)).Hash.ToLowerInvariant()
        if ($expected -ne $actual) {
            Fail "checksum mismatch for $asset`n       expected $expected`n       got      $actual`n       The download is corrupted or was tampered with. Nothing was installed."
        }
        Ok "checksum matches ($actual)"

        $cosign = Get-Command cosign -ErrorAction SilentlyContinue
        if (-not $cosign) {
            if ($requireSig) { Fail "signature check required but cosign is not installed (https://docs.sigstore.dev/cosign/system_config/installation/)" }
            Warn "cosign not found: the signature was not checked (the checksum was)."
            Say "    Install cosign to also verify who built this binary."
        } else {
            Step "Checking the Sigstore signature"
            $bundle = Join-Path $tmp "SHA256SUMS.sigstore.json"
            try {
                Invoke-WebRequest -UseBasicParsing -Uri "$releaseUrl/SHA256SUMS.sigstore.json" -OutFile $bundle
            } catch {
                Fail "could not download SHA256SUMS.sigstore.json; refusing to install an unsigned release"
            }
            Run-Program { & $cosign.Source verify-blob --bundle $bundle --certificate-identity-regexp $SignerIdentity --certificate-oidc-issuer $SignerIssuer (Join-Path $tmp "SHA256SUMS") 2>&1 | Out-Null }
            if ($LASTEXITCODE -ne 0) { Fail "the signature of SHA256SUMS is not valid. Nothing was installed." }
            Ok "signed by the Lockpick release workflow"
        }

        Step "Installing to $installDir"
        $unpacked = Join-Path $tmp "unpacked"
        Expand-Archive -Path (Join-Path $tmp $asset) -DestinationPath $unpacked -Force
        $exe = Join-Path $unpacked "lockpick.exe"
        if (-not (Test-Path $exe)) { Fail "$asset does not contain lockpick.exe" }
        try {
            New-Item -ItemType Directory -Force -Path $installDir | Out-Null
            $dest = Join-Path $installDir "lockpick.exe"
            # A running lockpick.exe cannot be overwritten, but it can be renamed away.
            if (Test-Path $dest) {
                $old = "$dest.old"
                Remove-Item $old -Force -ErrorAction SilentlyContinue
                Move-Item $dest $old -Force
            }
            Copy-Item $exe $dest -Force
            Remove-Item "$dest.old" -Force -ErrorAction SilentlyContinue
        } catch {
            Fail "could not write to $installDir ($($_.Exception.Message)). Set `$env:LOCKPICK_INSTALL_DIR to choose another folder."
        }

        $installed = Run-Program { & $dest --version 2>$null }
        if ($LASTEXITCODE -ne 0 -or -not $installed) { Fail "the installed lockpick.exe does not run on this machine ($target). Please open an issue." }
        Ok $installed

        $sessionPath = ($env:Path -split ";") | Where-Object { $_ } | ForEach-Object { $_.TrimEnd("\") }
        if ($env:LOCKPICK_NO_MODIFY_PATH -eq "1") {
            if ($sessionPath -notcontains $installDir.TrimEnd("\")) {
                Warn "$installDir is not on your PATH. Add it in Settings > System > About > Advanced system settings > Environment Variables."
            }
        } else {
            # Edit the raw registry value so entries like %USERPROFILE%\bin stay unexpanded.
            $key = Get-Item -Path "HKCU:\Environment"
            $userPath = $key.GetValue("Path", "", [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
            $entries = ($userPath -split ";") | Where-Object { $_ } | ForEach-Object { $_.TrimEnd("\") }
            if ($entries -notcontains $installDir.TrimEnd("\")) {
                $newPath = if ($userPath) { "$($userPath.TrimEnd(';'));$installDir" } else { $installDir }
                Set-ItemProperty -Path "HKCU:\Environment" -Name "Path" -Value $newPath -Type ExpandString
                # Tell Explorer and new terminals that the environment changed.
                [Environment]::SetEnvironmentVariable("LOCKPICK_INSTALLER", "1", "User")
                [Environment]::SetEnvironmentVariable("LOCKPICK_INSTALLER", $null, "User")
                Ok "added $installDir to your user PATH"
            }
            if ($sessionPath -notcontains $installDir.TrimEnd("\")) { $env:Path = "$env:Path;$installDir" }
        }

        Say ""
        Write-Host "Done." -ForegroundColor Green -NoNewline
        Say " Scan a project with (open a new terminal if 'lockpick' is not found):"
        Say ""
        Say "    lockpick scan .\my-app"
        Say ""
        return $true
    } finally {
        Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
    }
}

try {
    $null = Install-Lockpick
} catch {
    Write-Host "error: " -ForegroundColor Red -NoNewline
    Write-Host $_.Exception.Message
    # Under `irm | iex` there is no script to exit from; only set the code when run as a file.
    if ($PSCommandPath) { exit 1 }
}
