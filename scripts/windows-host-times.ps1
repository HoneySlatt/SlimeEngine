<#
.SYNOPSIS
Compares, on a Windows machine with a graphics card, uwui's desktop host's frames drawn on the
display's signal and drawn just in time (UWUI_JUST_IN_TIME): input to present, input to shown and
the frames that missed their refresh
(docs/adr/0309-input-to-shown-measured-beside-input-to-present-in-motion-an-input-reaches-the-next-image.md,
docs/adr/0341-windows-images-times-from-dxgis-statistics-borrowed-from-wgpu-just-in-time-asked-until-measured.md).

.DESCRIPTION
    powershell -ExecutionPolicy Bypass -File windows-host-times.ps1 [-Program <path>] [-Out <folder>]

It runs the example `application`, built in release, `application.exe` beside this script by default,
in turn with each pacing, three rounds of about twelve seconds each. In each it turns the wheel over
the window's list, down and up in turn, as scripts/host-cost.py does on Linux: 40 notches 100 ms
apart, the program at rest between them, then 1,000 notches 400 a second. The mouse moves by itself
meanwhile: leave it, and close what else draws.

Each notch's time is read as it is sent, and each image takes the notches that its frame counts in
the trace. The input to shown needs DXGI's statistics, which some drivers and Windows Server 2025
without a card do not give: `not told` then. It writes the table to `times.txt` in `-Out`,
`windows-host-times` beside the script by default, with each run's trace.
#>
param(
    [string]$Program = (Join-Path $PSScriptRoot 'application.exe'),
    [string]$Out = (Join-Path $PSScriptRoot 'windows-host-times'),
    [int]$Rounds = 3
)
$ErrorActionPreference = 'Stop'
$Apart = 40
$InMotion = 1000

# C# 5, which Windows PowerShell compiles.
Add-Type -TypeDefinition @'
using System;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Threading;

public static class Wheel {
    [StructLayout(LayoutKind.Sequential)] struct MouseInput { public int dx, dy; public int data; public uint flags, time; public IntPtr extra; }
    [StructLayout(LayoutKind.Sequential)] struct Input { public uint type; public MouseInput mouse; }
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int left, top, right, bottom; }
    [DllImport("user32.dll")] static extern uint SendInput(uint count, Input[] inputs, int size);
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr window, out Rect rect);
    [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
    [DllImport("kernel32.dll")] static extern void GetSystemTimePreciseAsFileTime(out long time);

    // Microseconds since the Unix epoch, as the trace's.
    static double Now() { long time; GetSystemTimePreciseAsFileTime(out time); return (time - 116444736000000000L) / 10.0; }

    // Puts the pointer over the window's list, in its middle across, below its middle down.
    public static void Over(IntPtr window) {
        SetProcessDPIAware();
        SetForegroundWindow(window);
        Rect rect; GetWindowRect(window, out rect);
        SetCursorPos((rect.left + rect.right) / 2, rect.top + (rect.bottom - rect.top) * 3 / 5);
    }

    // Turns the wheel, a notch every `every` milliseconds: when each was sent.
    public static double[] Turn(int notches, double every) {
        var sent = new double[notches];
        var clock = Stopwatch.StartNew();
        for (int notch = 0; notch < notches; notch++) {
            while (clock.Elapsed.TotalMilliseconds < notch * every) {
                if (notch * every - clock.Elapsed.TotalMilliseconds > 20) Thread.Sleep(1);
            }
            var input = new Input { type = 0, mouse = new MouseInput { data = notch % 2 == 0 ? -120 : 120, flags = 0x0800 } };
            sent[notch] = Now();
            if (SendInput(1, new[] { input }, Marshal.SizeOf(typeof(Input))) != 1) throw new Exception("Windows refused the wheel's notch");
        }
        return sent;
    }
}
'@

function Percentile($values, $share) {
    $sorted = @($values | Sort-Object)
    $sorted[[Math]::Max(0, [Math]::Ceiling($share * $sorted.Count) - 1)]
}

function Told($values) {
    $values = @($values | Where-Object { $null -ne $_ })
    if ($values.Count -eq 0) { return 'not told' }
    '{0:F2} / {1:F2} / {2:F2} ms ({3} images)' -f (Percentile $values 0.5), (Percentile $values 0.99), (Percentile $values 1), $values.Count
}

# One run: for each image that took notches, from its oldest notch to its present and to its showing.
function Run($name, $asked) {
    $trace = Join-Path $Out "$name.json"
    Remove-Item $trace -ErrorAction SilentlyContinue
    $env:UWUI_TRACE = $trace
    $env:UWUI_JUST_IN_TIME = $asked
    $process = Start-Process $Program -PassThru
    try {
        for ($tries = 0; $process.MainWindowHandle -eq 0 -and $tries -lt 100; $tries++) {
            Start-Sleep -Milliseconds 100; $process.Refresh()
        }
        if ($process.MainWindowHandle -eq 0) { throw 'the example showed no window' }
        Start-Sleep 2
        [Wheel]::Over($process.MainWindowHandle)
        Start-Sleep 1
        $sent = [Wheel]::Turn($Apart, 100)
        Start-Sleep 1
        $sent += [Wheel]::Turn($InMotion, 2.5)
        Start-Sleep 2
        $null = $process.CloseMainWindow()
        if (-not $process.WaitForExit(20000)) { throw 'the example did not end' }
    } finally {
        if (-not $process.HasExited) { $process.Kill() }
    }
    # The trace is an array without its closing bracket.
    $events = ConvertFrom-Json ((Get-Content $trace -Raw).TrimEnd().TrimEnd(',') + ']')
    $shown = @{}
    foreach ($event in $events) { if ($event.name -eq 'shown') { $shown[[string]$event.args.image] = $event.ts } }
    $frames = @($events | Where-Object { $_.name -eq 'frame' })
    # An image never told is followed by the first later one that is.
    $first = New-Object object[] $frames.Count
    $later = $null
    for ($at = $frames.Count - 1; $at -ge 0; $at--) {
        $image = [string]$frames[$at].args.image
        if ($shown.ContainsKey($image)) { $later = $shown[$image] }
        $first[$at] = $later
    }
    $result = @{ present = @(@(), @()); shown = @(@(), @()); frames = $frames.Count
        told = $shown.Count; missed = @($events | Where-Object { $_.name -eq 'missed' }).Count }
    $taken = 0
    for ($at = 0; $at -lt $frames.Count; $at++) {
        $count = $frames[$at].args.wheel
        if ($count -eq 0 -or $taken -ge $sent.Count) { continue }
        $motion = [int]($taken -ge $Apart)
        $result.present[$motion] += ($frames[$at].ts + $frames[$at].dur - $sent[$taken]) / 1000
        if ($null -ne $first[$at]) { $result.shown[$motion] += ($first[$at] - $sent[$taken]) / 1000 }
        $taken += $count
    }
    if ($taken -ne $sent.Count) { Write-Warning "$name took $taken of the $($sent.Count) notches sent: another window was under the pointer" }
    $result
}

New-Item -ItemType Directory -Force $Out | Out-Null
$pacings = @(@('signal', '0'), @('just in time', '1'))
$runs = @{}
for ($round = 1; $round -le $Rounds; $round++) {
    foreach ($pacing in $pacings) {
        Write-Host "round $round of ${Rounds}: $($pacing[0])"
        $runs["$($pacing[0]) $round"] = Run "$($pacing[0] -replace ' ', '-')-$round" $pacing[1]
    }
}
$lines = @((Get-CimInstance Win32_OperatingSystem | ForEach-Object { "$($_.Caption) $($_.Version)" }))
$lines += Get-CimInstance Win32_VideoController | ForEach-Object {
    "$($_.Name), driver $($_.DriverVersion), $($_.CurrentHorizontalResolution)x$($_.CurrentVerticalResolution) at $($_.CurrentRefreshRate) Hz"
}
$lines += '', 'Median / 99th / longest, every round together.', ''
foreach ($pacing in $pacings) {
    $theirs = 1..$Rounds | ForEach-Object { $runs["$($pacing[0]) $_"] }
    $lines += "$($pacing[0]):"
    foreach ($motion in 0, 1) {
        $label = @('apart', 'in motion')[$motion]
        $lines += "  input to present, ${label}: " + (Told ($theirs | ForEach-Object { $_.present[$motion] }))
        $lines += "  input to shown, ${label}:   " + (Told ($theirs | ForEach-Object { $_.shown[$motion] }))
    }
    $sum = { param($what) ($theirs | ForEach-Object { $_[$what] } | Measure-Object -Sum).Sum }
    $lines += "  $(& $sum 'frames') frames, $(& $sum 'told') images told, $(& $sum 'missed') missed"
}
$lines | Set-Content (Join-Path $Out 'times.txt')
$lines
