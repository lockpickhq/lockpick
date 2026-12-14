# SPDX-License-Identifier: AGPL-3.0-only
# The desktop budget (X8), Windows: opens the app a few times and measures,
# for each launch, the time until its window is on screen and the memory at
# rest of the app with its WebView2 processes. Prints the launches as one
# JSON array; scripts/budget.mjs checks them.
#
# The window is born hidden and shows when the page has painted its first
# screen (D29), so "visible" is the first paint. Process.MainWindowHandle
# does not tell: the app's helper windows (tao's event target, the
# single-instance window) count as visible top-level windows within a few
# hundred milliseconds, at 16 x 16 pixels. The app's window is the visible
# one at least 400 pixels wide (its minimum is 960).
#
# It uses the data folder of whoever runs it, as opening the app would.
param(
    [Parameter(Mandatory = $true)] [string] $Exe,
    [int] $Runs = 4,
    [int] $RestSeconds = 8,
    [int] $TimeoutSeconds = 60
)
$ErrorActionPreference = 'Stop'

Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class BudgetWindow {
    delegate bool EnumProc(IntPtr hwnd, IntPtr lParam);
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc f, IntPtr lParam);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr hwnd, uint cmd);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hwnd, out Rect r);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hwnd, uint msg, IntPtr w, IntPtr l);
    // The process's visible, unowned (GW_OWNER = 4) top-level window at least 400 px wide.
    public static IntPtr Find(int pid) {
        IntPtr found = IntPtr.Zero;
        EnumWindows(delegate (IntPtr h, IntPtr l) {
            uint owner;
            GetWindowThreadProcessId(h, out owner);
            Rect r;
            if (owner == (uint)pid && IsWindowVisible(h) && GetWindow(h, 4) == IntPtr.Zero
                && GetWindowRect(h, out r) && r.Right - r.Left >= 400) {
                found = h;
                return false;
            }
            return true;
        }, IntPtr.Zero);
        return found;
    }
}
'@

# The app and every process it started (WebView2: its browser process, then
# the renderer, GPU and utility processes under it). A process counts only if
# it started after the app did: a dead parent's id can be reused.
function Get-Tree([System.Diagnostics.Process] $App) {
    $since = $App.StartTime.AddSeconds(-1)
    $all = @(Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, CreationDate)
    $ids = [System.Collections.Generic.List[int]]::new()
    $ids.Add($App.Id)
    for ($i = 0; $i -lt $ids.Count; $i++) {
        foreach ($p in $all) {
            if ($p.ParentProcessId -eq $ids[$i] -and $p.CreationDate -ge $since -and -not $ids.Contains([int]$p.ProcessId)) {
                $ids.Add([int]$p.ProcessId)
            }
        }
    }
    return , $ids.ToArray()
}

function Wait-Gone([int[]] $Ids, [int] $Seconds) {
    $deadline = (Get-Date).AddSeconds($Seconds)
    while ((Get-Date) -lt $deadline) {
        if (-not (Get-Process -Id $Ids -ErrorAction SilentlyContinue)) { return $true }
        Start-Sleep -Milliseconds 200
    }
    return $false
}

$name = [System.IO.Path]::GetFileNameWithoutExtension($Exe)
if (Get-Process -Name $name -ErrorAction SilentlyContinue) {
    # A second launch would only focus the first one (single instance).
    throw "$name is already running; close it first"
}

$launches = @()
for ($r = 0; $r -lt $Runs; $r++) {
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $app = Start-Process -FilePath $Exe -PassThru
    $shown = $null
    $window = [IntPtr]::Zero
    while ($clock.Elapsed.TotalSeconds -lt $TimeoutSeconds) {
        if ($app.HasExited) { throw "the app exited with code $($app.ExitCode) before showing its window" }
        $window = [BudgetWindow]::Find($app.Id)
        if ($window -ne [IntPtr]::Zero) { $shown = [int]$clock.Elapsed.TotalMilliseconds; break }
        Start-Sleep -Milliseconds 5
    }
    if ($null -eq $shown) {
        Stop-Process -Id (Get-Tree $app) -Force -ErrorAction SilentlyContinue
        throw "no window after $TimeoutSeconds s"
    }

    Start-Sleep -Seconds $RestSeconds
    $tree = Get-Tree $app
    $procs = @(Get-Process -Id $tree -ErrorAction SilentlyContinue)
    $launches += [pscustomobject]@{
        window_ms         = $shown
        private_bytes     = [long]($procs | Measure-Object PrivateMemorySize64 -Sum).Sum
        working_set_bytes = [long]($procs | Measure-Object WorkingSet64 -Sum).Sum
        processes         = $procs.Count
    }

    # Closing the window (WM_CLOSE) quits the app; force only what is left.
    [void][BudgetWindow]::PostMessage($window, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero)
    if (-not (Wait-Gone $tree 15)) {
        Stop-Process -Id $tree -Force -ErrorAction SilentlyContinue
        [void](Wait-Gone $tree 15)
    }
    Start-Sleep -Seconds 2
}

ConvertTo-Json -InputObject @($launches) -Compress
