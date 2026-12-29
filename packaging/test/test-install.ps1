# Tests apps/site/public/install.ps1 against a fake release on a local server.
# Runs on Windows PowerShell 5.1 and PowerShell 7. Needs rustc and python.
$ErrorActionPreference = "Stop"
$root = Resolve-Path (Join-Path $PSScriptRoot "..\..")
$installer = Join-Path $root "apps\site\public\install.ps1"
$work = Join-Path ([System.IO.Path]::GetTempPath()) ("lp-test-" + [guid]::NewGuid().ToString("N"))
$port = if ($env:PORT) { $env:PORT } else { "8732" }
New-Item -ItemType Directory -Path $work | Out-Null

# Fake release laid out like GitHub Releases.
$rel = Join-Path $work "srv\download\v0.1.0"
New-Item -ItemType Directory -Force -Path $rel | Out-Null
$bin = Join-Path $work "bin"
New-Item -ItemType Directory -Path $bin | Out-Null
& rustc -O -o (Join-Path $bin "lockpick.exe") (Join-Path $PSScriptRoot "fake-lockpick.rs")
if ($LASTEXITCODE -ne 0) { throw "rustc failed" }
foreach ($t in "x86_64-pc-windows-msvc", "aarch64-pc-windows-msvc") {
    Compress-Archive -Path (Join-Path $bin "lockpick.exe") -DestinationPath (Join-Path $rel "lockpick-$t.zip")
}
$sums = Get-ChildItem $rel -Filter "lockpick-*" | ForEach-Object { "$((Get-FileHash -Algorithm SHA256 $_.FullName).Hash.ToLowerInvariant())  $($_.Name)" }
[System.IO.File]::WriteAllText((Join-Path $rel "SHA256SUMS"), (($sums -join "`n") + "`n"))
# Only downloaded when a cosign is found; the fake one below never reads it.
[System.IO.File]::WriteAllText((Join-Path $rel "SHA256SUMS.sigstore.json"), "{}")
# A fake cosign that, like the real one, reports on stderr, also when it succeeds.
$fakeCosign = Join-Path $work "cosign"
New-Item -ItemType Directory -Path $fakeCosign | Out-Null
[System.IO.File]::WriteAllText((Join-Path $fakeCosign "cosign.cmd"), "@echo off`r`necho %FAKE_COSIGN_SAYS% 1>&2`r`nexit /b %FAKE_COSIGN_EXIT%`r`n")
New-Item -ItemType Directory -Force -Path (Join-Path $work "srv\latest") | Out-Null
Copy-Item -Recurse $rel (Join-Path $work "srv\latest\download")

$python = (Get-Command python3 -ErrorAction SilentlyContinue)
if (-not $python) { $python = Get-Command python }
$server = Start-Process -FilePath $python.Source -ArgumentList "`"$(Join-Path $PSScriptRoot "serve.py")`"", $port -WorkingDirectory (Join-Path $work "srv") -PassThru -WindowStyle Hidden
$ready = $false
foreach ($i in 1..20) {
    try { Invoke-WebRequest -UseBasicParsing "http://127.0.0.1:$port/" | Out-Null; $ready = $true; break } catch { Start-Sleep -Milliseconds 500 }
}
if (-not $ready) { throw "test server did not start" }

$shell = (Get-Process -Id $PID).Path
$fails = 0
function Run-Installer([hashtable]$Env, [switch]$ViaIex, [string]$Before) {
    $vars = @{ LOCKPICK_DOWNLOAD_URL = "http://127.0.0.1:$port"; LOCKPICK_NO_MODIFY_PATH = "1" }
    foreach ($k in $Env.Keys) { $vars[$k] = $Env[$k] }
    $set = ($vars.GetEnumerator() | ForEach-Object { "`$env:$($_.Key) = '$($_.Value)'" }) -join "; "
    if ($Before) { $set = "$set; $Before" }
    $cmd = if ($ViaIex) { "$set; Get-Content -Raw '$installer' | Invoke-Expression" } else { "$set; & '$installer'" }
    $out = & $shell -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command $cmd 2>&1 | Out-String
    return @{ Code = $LASTEXITCODE; Out = $out }
}
function Check([string]$Name, [bool]$Cond, $Result) {
    if ($Cond) { Write-Host "ok   - $Name" } else { Write-Host "FAIL - $Name"; Write-Host $Result.Out; $script:fails++ }
}

try {
    $d = Join-Path $work "t1"
    $r = Run-Installer @{ LOCKPICK_INSTALL_DIR = $d }
    Check "installs latest" ($r.Code -eq 0 -and (& (Join-Path $d "lockpick.exe") --version) -eq "lockpick 0.1.0") $r

    $d = Join-Path $work "t2"
    $r = Run-Installer @{ LOCKPICK_INSTALL_DIR = $d; LOCKPICK_VERSION = "v0.1.0" } -ViaIex
    Check "installs a pinned version via iex" ((Test-Path (Join-Path $d "lockpick.exe")) -and $r.Out -match "lockpick 0.1.0") $r

    $d = Join-Path $work "t3"
    $r = Run-Installer @{ LOCKPICK_INSTALL_DIR = $d; LOCKPICK_VERSION = "9.9.9" }
    Check "unknown version fails clearly" ($r.Code -ne 0 -and $r.Out -match "download failed" -and -not (Test-Path (Join-Path $d "lockpick.exe"))) $r

    $sumsFile = Join-Path $work "srv\latest\download\SHA256SUMS"
    $orig = [System.IO.File]::ReadAllText($sumsFile)
    [System.IO.File]::WriteAllText($sumsFile, ($orig -replace "(?m)^[0-9a-f]{8}", "deadbeef"))
    $d = Join-Path $work "t4"
    $r = Run-Installer @{ LOCKPICK_INSTALL_DIR = $d }
    Check "tampered checksum is refused" ($r.Code -ne 0 -and $r.Out -match "checksum mismatch" -and -not (Test-Path (Join-Path $d "lockpick.exe"))) $r
    [System.IO.File]::WriteAllText($sumsFile, $orig)

    if (Get-Command cosign -ErrorAction SilentlyContinue) {
        Write-Host "ok   - require-signature (skipped: cosign installed)"
    } else {
        $d = Join-Path $work "t5"
        $r = Run-Installer @{ LOCKPICK_INSTALL_DIR = $d; LOCKPICK_REQUIRE_SIGNATURE = "1" }
        Check "require-signature without cosign fails" ($r.Code -ne 0 -and $r.Out -match "cosign is not installed" -and -not (Test-Path (Join-Path $d "lockpick.exe"))) $r
    }

    # With the fake cosign first on PATH (it wins over a real one).
    $path = $env:PATH
    $env:PATH = "$fakeCosign;$env:PATH"
    try {
        $d = Join-Path $work "t9"
        $r = Run-Installer @{ LOCKPICK_INSTALL_DIR = $d; FAKE_COSIGN_SAYS = "Verified OK"; FAKE_COSIGN_EXIT = "0" }
        Check "installs when cosign accepts the signature" ($r.Code -eq 0 -and $r.Out -match "signed by the Lockpick release workflow" -and (Test-Path (Join-Path $d "lockpick.exe"))) $r

        $d = Join-Path $work "t10"
        $r = Run-Installer @{ LOCKPICK_INSTALL_DIR = $d; FAKE_COSIGN_SAYS = "Error: no matching signatures"; FAKE_COSIGN_EXIT = "1" }
        Check "refuses a signature cosign rejects" ($r.Code -ne 0 -and $r.Out -match "signature of SHA256SUMS is not valid" -and -not (Test-Path (Join-Path $d "lockpick.exe"))) $r
        # A cosign that cannot even start must not pass, not even in a session
        # whose last program succeeded.
        $broken = Join-Path $work "broken"
        New-Item -ItemType Directory -Path $broken | Out-Null
        [System.IO.File]::WriteAllText((Join-Path $broken "cosign.exe"), "not a program")
        $env:PATH = "$broken;$path"
        $d = Join-Path $work "t11"
        $r = Run-Installer @{ LOCKPICK_INSTALL_DIR = $d } -ViaIex -Before "cmd /c exit 0"
        Check "refuses when cosign cannot run" ($r.Out -match "error: " -and -not (Test-Path (Join-Path $d "lockpick.exe"))) $r
    } finally {
        $env:PATH = $path
    }

    # A warning on stderr from the installed program is not a failed install.
    $d = Join-Path $work "t12"
    $r = Run-Installer @{ LOCKPICK_INSTALL_DIR = $d; FAKE_LOCKPICK_WARN = "1" }
    Check "installs when lockpick warns on stderr" ($r.Code -eq 0 -and $r.Out -match "lockpick 0.1.0") $r

    $d = Join-Path $work "t7"
    $r = Run-Installer @{ LOCKPICK_INSTALL_DIR = $d; LOCKPICK_DOWNLOAD_URL = "http://127.0.0.1:$port/redirect" }
    Check "follows redirects to the release host" ($r.Code -eq 0 -and (Test-Path (Join-Path $d "lockpick.exe"))) $r

    $d = Join-Path $work "t8"
    $r = Run-Installer @{ LOCKPICK_INSTALL_DIR = $d; LOCKPICK_DOWNLOAD_URL = "http://example.com" }
    Check "refuses a plain http download URL" ($r.Code -ne 0 -and $r.Out -match "must be an https" -and -not (Test-Path (Join-Path $d "lockpick.exe"))) $r

    $r = Run-Installer @{ LOCKPICK_INSTALL_DIR = (Join-Path $work "t1") }
    Check "reinstalls over an existing binary" ($r.Code -eq 0) $r

    # The user PATH is only edited on CI runners, never on a developer's machine.
    if ($env:CI -eq "true") {
        $d = Join-Path $work "t6"
        $r = Run-Installer @{ LOCKPICK_INSTALL_DIR = $d; LOCKPICK_NO_MODIFY_PATH = "0" }
        $r2 = Run-Installer @{ LOCKPICK_INSTALL_DIR = $d; LOCKPICK_NO_MODIFY_PATH = "0" }
        $userPath = (Get-Item "HKCU:\Environment").GetValue("Path", "", [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
        $count = @(($userPath -split ";") | Where-Object { $_ -eq $d }).Count
        Check "adds the folder to the user PATH exactly once" ($r.Code -eq 0 -and $r2.Code -eq 0 -and $count -eq 1) $r
    }
} finally {
    Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}

if ($fails -gt 0) { Write-Host "$fails installer test(s) failed"; exit 1 }
Write-Host "all installer tests passed"
