<#
.SYNOPSIS
Compares, on a Windows machine with a graphics card, uwui's desktop host's frames drawn on the
display's signal and drawn just in time (UWUI_JUST_IN_TIME): input to present, input to shown, and
the refreshes that no new image reached
(docs/adr/0309-input-to-shown-measured-beside-input-to-present-in-motion-an-input-reaches-the-next-image.md,
docs/adr/0341-windows-images-times-from-dxgis-statistics-borrowed-from-wgpu-just-in-time-asked-until-measured.md).

.DESCRIPTION
    powershell -ExecutionPolicy Bypass -File windows-host-times.ps1 [-Program <path>] [-Out <folder>]

It runs the example `application`, built in release, `application.exe` beside this script by default,
in turn with each pacing, three rounds of about fifteen seconds each. In each it turns the wheel over
the window's list, down and up in turn, as scripts/host-cost.py does on Linux: 40 notches 100 ms
apart, the program at rest between them, then 1,000 notches 400 a second. The mouse moves by itself
meanwhile: leave it, and close what else draws.

Each notch's time is read as it is sent, and each image whose frame took the wheel is counted from
the oldest notch sent since the frame before it started. Their times tell which, not their count:
Windows merges the notches that wait while a frame is drawn. The input to shown needs DXGI's
statistics, which some drivers and Windows Server 2025 without a card do not give: `not told` then.
For the frames in motion, the table gives too:

- *start to shown*, from when a frame started to when its image showed: shorter just in time than on
  the signal, or the frames were not drawn just in time;
- the images shown each second, to compare with the display's rate;
- the refreshes that showed no new image, one refresh being the shortest usual gap between two
  images of the whole measure: the same count for both pacings, where the host itself judges only
  the frames that it draws just in time. An image shown that DXGI did not tell counts as none.

A run that other programs disturbed, above half a core while it ran or 10 % of the graphics card
just before it, is named at the end of the table: take the measure again. What starts to draw during
a run is not seen. So is named a run where notches sent apart had no image of their own: another
window was under the pointer, or frames took longer than the 100 ms between them. It writes the
table to `times.txt` in `-Out`, `windows-host-times` beside the script by default, with each run's
trace and the example's own state.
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
    [DllImport("kernel32.dll")] static extern bool GetSystemTimes(out long idle, out long kernel, out long user);

    // The seconds that every program used of the processor since Windows started, its cores added up.
    public static double Used() { long idle, kernel, user; GetSystemTimes(out idle, out kernel, out user); return (kernel + user - idle) / 1e7; }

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

# The busiest engine of the graphics card, in percent, while the example does not run; none where
# Windows does not count it. The class's names are the same in every language of Windows.
function Get-CardLoad {
    try {
        $engines = Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine -ErrorAction Stop
        $engines | Group-Object { $_.Name -replace '^pid_\d+_', '' } |
            ForEach-Object { ($_.Group | Measure-Object UtilizationPercentage -Sum).Sum } |
            Measure-Object -Maximum | ForEach-Object { $_.Maximum }
    } catch { $null }
}

function Told($values) {
    $values = @($values | Where-Object { $null -ne $_ })
    if ($values.Count -eq 0) { return 'not told' }
    '{0:F2} / {1:F2} / {2:F2} ms ({3} images)' -f (Percentile $values 0.5), (Percentile $values 0.99), (Percentile $values 1), $values.Count
}

# One run: for each image that took notches, from its oldest notch to its present and to its showing;
# in motion, from its frame's start to its showing, and when each image showed.
function Run($name, $asked) {
    $trace = Join-Path $Out "$name.json"
    Remove-Item $trace -ErrorAction SilentlyContinue
    $env:UWUI_TRACE = $trace
    $env:UWUI_JUST_IN_TIME = $asked
    $disturbed = @()
    $card = Get-CardLoad
    if ($card -gt 10) { $disturbed += "other programs used $card % of the graphics card before it" }
    $local = $env:LOCALAPPDATA
    # In this console: one of its own could be taken for the example's window.
    try {
        $env:LOCALAPPDATA = $State
        $process = Start-Process $Program -PassThru -NoNewWindow
    } finally { $env:LOCALAPPDATA = $local }
    try {
        for ($tries = 0; $process.MainWindowHandle -eq 0 -and $tries -lt 100; $tries++) {
            Start-Sleep -Milliseconds 100; $process.Refresh()
        }
        if ($process.MainWindowHandle -eq 0) { throw 'the example showed no window' }
        Start-Sleep 2
        [Wheel]::Over($process.MainWindowHandle)
        Start-Sleep 1
        # What every program uses, less the example and this script.
        $me = Get-Process -Id $PID
        $others = { $process.Refresh(); $me.Refresh()
            [Wheel]::Used() - $process.TotalProcessorTime.TotalSeconds - $me.TotalProcessorTime.TotalSeconds }
        $clock = [Diagnostics.Stopwatch]::StartNew()
        $before = & $others
        $sent = [Wheel]::Turn($Apart, 100)
        Start-Sleep 1
        $sent += [Wheel]::Turn($InMotion, 2.5)
        $cores = ((& $others) - $before) / $clock.Elapsed.TotalSeconds
        if ($cores -gt 0.5) { $disturbed += 'other programs used {0:F1} cores of the processor' -f $cores }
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
    $result = @{ present = @(@(), @()); shown = @(@(), @()); started = @(); frames = $frames.Count
        told = $shown.Count; missed = @($events | Where-Object { $_.name -eq 'missed' }).Count
        disturbed = $disturbed; gaps = @() }
    $next = 0
    for ($at = 0; $at -lt $frames.Count; $at++) {
        $oldest = $next
        while ($next -lt $sent.Count -and $sent[$next] -le $frames[$at].ts) { $next++ }
        if ($next -eq $oldest -or $frames[$at].args.wheel -eq 0) { continue }
        $motion = [int]($oldest -ge $Apart)
        $result.present[$motion] += ($frames[$at].ts + $frames[$at].dur - $sent[$oldest]) / 1000
        if ($null -ne $first[$at]) { $result.shown[$motion] += ($first[$at] - $sent[$oldest]) / 1000 }
        $image = [string]$frames[$at].args.image
        if ($motion -and $shown.ContainsKey($image)) { $result.started += ($shown[$image] - $frames[$at].ts) / 1000 }
    }
    $moving = @($shown.Values | Where-Object { $_ -ge $sent[$Apart] -and $_ -le $sent[-1] } | Sort-Object)
    for ($at = 1; $at -lt $moving.Count; $at++) { $result.gaps += ($moving[$at] - $moving[$at - 1]) / 1000 }
    if ($result.present[0].Count -lt $Apart) {
        $result.disturbed += "$($result.present[0].Count) of the $Apart notches sent apart had an image of their own"
    }
    $result
}

New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$State = Join-Path $Out 'state'
New-Item -ItemType Directory -Force $State | Out-Null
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
$lines += '', 'Median / 99th / longest, every round together.'
$gaps = @($runs.Values | ForEach-Object { $_.gaps })
$refresh = if ($gaps.Count) { Percentile $gaps 0.1 }
if ($refresh) { $lines += 'One refresh, from the images shown: {0:F2} ms.' -f $refresh }
$lines += ''
foreach ($pacing in $pacings) {
    $theirs = 1..$Rounds | ForEach-Object { $runs["$($pacing[0]) $_"] }
    $lines += "$($pacing[0]):"
    foreach ($motion in 0, 1) {
        $label = @('apart', 'in motion')[$motion]
        $lines += "  input to present, ${label}: " + (Told ($theirs | ForEach-Object { $_.present[$motion] }))
        $lines += "  input to shown, ${label}:   " + (Told ($theirs | ForEach-Object { $_.shown[$motion] }))
    }
    $lines += '  start to shown, in motion:   ' + (Told ($theirs | ForEach-Object { $_.started }))
    $gaps = @($theirs | ForEach-Object { $_.gaps })
    if ($gaps.Count) {
        $empty = ($gaps | ForEach-Object { [Math]::Max(0, [Math]::Round($_ / $refresh) - 1) } | Measure-Object -Sum).Sum
        $lines += '  in motion, {0:F1} images shown a second, {1} refreshes without a new image for {2} with one' -f `
            (1000 * $gaps.Count / ($gaps | Measure-Object -Sum).Sum), $empty, $gaps.Count
    }
    $sum = { param($what) ($theirs | ForEach-Object { $_[$what] } | Measure-Object -Sum).Sum }
    $missed = if ($pacing[1] -eq '1') { ", $(& $sum 'missed') missed as the host judges" }
    $lines += "  $(& $sum 'frames') frames, $(& $sum 'told') images told$missed"
}
$lines += ''
$disturbed = @(foreach ($name in $runs.Keys | Sort-Object) { foreach ($why in $runs[$name].disturbed) { "  ${name}: $why" } })
$lines += if ($disturbed) { @('Disturbed runs, to take again:') + $disturbed } else { 'No run disturbed by other programs, as far as Windows tells.' }
$lines | Set-Content (Join-Path $Out 'times.txt')
$lines
