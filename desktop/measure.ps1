#requires -Version 7.2
[CmdletBinding()]
param(
    [Parameter(Mandatory)] [string] $Fixture,
    [Parameter(Mandatory)] [string] $Output,
    [ValidateSet('web-first', 'native-first')] [string] $Order = 'web-first',
    [switch] $NextBuild
)

$ErrorActionPreference = 'Stop'
if (-not $IsWindows) { throw 'This sampler requires Windows.' }
$intervalMs = 250
$app = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../_tools/app'))

# Toolhelp supplies only the process tree. Read memory for the trial and its
# descendants, never the Node wrapper, other WebViews or the desktop app.
if (-not ('GalleryTrialTree' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Diagnostics;
using System.Runtime.InteropServices;

public static class GalleryTrialTree {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct Entry {
        public uint size, usage;
        public int id;
        public UIntPtr heap;
        public uint module, threads;
        public int parent, priority;
        public uint flags;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 260)] public string name;
    }

    [DllImport("kernel32.dll", SetLastError = true)]
    static extern IntPtr CreateToolhelp32Snapshot(uint flags, uint pid);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool Process32FirstW(IntPtr snapshot, ref Entry entry);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool Process32NextW(IntPtr snapshot, ref Entry entry);
    [DllImport("kernel32.dll")]
    static extern bool CloseHandle(IntPtr handle);

    public static long[] Sample(int launcher, string childName) {
        int root = childName.Length == 0 ? launcher : 0;
        var children = new Dictionary<int, List<int>>();
        var snapshot = CreateToolhelp32Snapshot(2, 0); // TH32CS_SNAPPROCESS
        if (snapshot == new IntPtr(-1)) throw new Win32Exception();
        try {
            var entry = new Entry { size = (uint)Marshal.SizeOf<Entry>() };
            if (!Process32FirstW(snapshot, ref entry)) throw new Win32Exception();
            do {
                if (entry.parent == launcher && entry.name.Equals(childName, StringComparison.OrdinalIgnoreCase))
                    root = entry.id;
                if (!children.TryGetValue(entry.parent, out var ids))
                    children[entry.parent] = ids = new List<int>();
                ids.Add(entry.id);
            } while (Process32NextW(snapshot, ref entry));
            if (Marshal.GetLastWin32Error() != 18) throw new Win32Exception();
        } finally { CloseHandle(snapshot); }
        if (root == 0) return null;
        var queue = new List<int> { root };
        long total = 0;
        for (int i = 0; i < queue.Count; i++) {
            int id = queue[i];
            try {
                using var process = Process.GetProcessById(id);
                total += process.PrivateMemorySize64;
            } catch (ArgumentException) { return null; } // Process exited during sampling
              catch (InvalidOperationException) { return null; }
            if (children.TryGetValue(id, out var ids)) {
                foreach (int child in ids) if (!queue.Contains(child)) queue.Add(child);
            }
        }
        return new long[] { root, queue.Count, total };
    }
}
'@
}

function Get-GalleryStatistics($Rows) {
    $memory = @($Rows.privateMiB | Sort-Object)
    $middle = [int][Math]::Floor($memory.Count / 2)
    $median = ($memory[$middle] + $memory[$memory.Count - $middle - 1]) / 2
    [ordered]@{
        count = $memory.Count
        peakMiB = $memory[-1]
        medianMiB = [Math]::Round($median, 2)
        lastMiB = $Rows[-1].privateMiB
    }
}

function Save-GalleryResults($Folder, $Samples) {
    $markers = @(foreach ($line in Get-Content -LiteralPath (Join-Path $Folder 'phase.log')) {
        if ($line -notmatch '^(\d+)\s+([\w-]+)$') { throw "Invalid phase marker $line" }
        [pscustomobject]@{ at = [long]$Matches[1]; name = $Matches[2] }
    })
    $expected = @('idle')
    foreach ($n in 1..3) { $expected += "scroll-$n", "viewer-$n", "return-$n", "reset-$n" }
    $expected += 'idle-end', 'done'
    if (($markers.name -join ',') -ne ($expected -join ',')) {
        throw "Incomplete or unexpected phase sequence in $Folder ($($markers.name -join ', '))"
    }
    $phases = [ordered]@{}
    $selected = @(for ($i = 0; $i -lt $markers.Count - 1; $i++) {
        $name = $markers[$i].name
        $rows = @($Samples | Where-Object { $_.unixMs -ge $markers[$i].at -and $_.unixMs -lt $markers[$i + 1].at })
        if (!$rows.Count) { throw "No samples for $name in $Folder" }
        foreach ($row in $rows) { $row.phase = $name }
        $phases[$name] = Get-GalleryStatistics $rows
        $rows
    })
    $selected | Export-Csv (Join-Path $Folder 'samples.csv') -NoClobber
    [ordered]@{ overall = Get-GalleryStatistics $selected; phases = $phases }
}

function Measure-GalleryRun([string] $Kind) {
    $folder = (New-Item -ItemType Directory -Path (Join-Path $Output $Kind)).FullName
    if ($Kind -eq 'web') {
        $exe = (Get-Command node.exe -CommandType Application | Select-Object -First 1).Source
        $arguments = @('scripts/perf/gallery/run.mjs', '--fixture', $Fixture, '--report', $folder)
        $childName = 'gallery-trial.exe'
    } else {
        $exe = Join-Path $PSScriptRoot $(if ($NextBuild) { 'target/pc-next/release/gallery-native.exe' } else { 'target/release/gallery-native.exe' })
        $arguments = @('--bench', $Fixture, $folder)
        $childName = ''
    }
    $start = [Diagnostics.ProcessStartInfo]::new($exe)
    $start.WorkingDirectory = $app
    $start.UseShellExecute = $false
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    foreach ($value in $arguments) { $start.ArgumentList.Add($value) }
    $samples = [Collections.Generic.List[object]]::new()
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $process = [Diagnostics.Process]::Start($start)
    try {
        $stdout = $process.StandardOutput.ReadToEndAsync()
        $stderr = $process.StandardError.ReadToEndAsync()
        $next = 0L
        while (!$process.HasExited) {
            if ($clock.Elapsed.TotalSeconds -gt 180) { throw "Timeout waiting for $Kind (PID $($process.Id))" }
            $at = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
            $reading = [GalleryTrialTree]::Sample($process.Id, $childName)
            if ($reading) {
                $samples.Add([pscustomobject]@{
                    unixMs = $at
                    phase = ''
                    rootPid = $reading[0]
                    processes = $reading[1]
                    privateMiB = [Math]::Round($reading[2] / 1MB, 2)
                })
            }
            # Anchor the cadence to the monotonic clock, skipping missed slots.
            do { $next += $intervalMs } until ($next -gt $clock.ElapsedMilliseconds)
            if ($process.WaitForExit([Math]::Max(0L, $next - $clock.ElapsedMilliseconds))) { break }
        }
        $out = $stdout.GetAwaiter().GetResult()
        $err = $stderr.GetAwaiter().GetResult()
        if ($process.ExitCode) { throw "$Kind failed (exit $($process.ExitCode)) $err $out" }
        if ($err) { Write-Warning $err }
    } finally {
        $process.Dispose()
    }
    Save-GalleryResults $folder $samples
}

if (![IO.Path]::IsPathFullyQualified($Fixture) -or ![IO.Path]::IsPathFullyQualified($Output)) {
    throw 'Use absolute paths for the fixture and the new output directory.'
}
if (!(Test-Path -LiteralPath $Fixture -PathType Container)) { throw "Fixture not found at $Fixture" }
if (Test-Path -LiteralPath $Output) { throw "Choose a new output directory. $Output already exists." }
$null = New-Item -ItemType Directory -Path $Output
$result = [ordered]@{ intervalMs = $intervalMs; order = $Order; probe = $env:LAKOMICS_GALLERY_PROBE -eq '1' }
$kinds = if ($Order -eq 'web-first') { 'web', 'native' } else { 'native', 'web' }
foreach ($kind in $kinds) {
    Write-Host "Measuring $kind"
    $result[$kind] = Measure-GalleryRun $kind
    Write-Host "$kind peak private MiB $($result[$kind].overall.peakMiB)"
}
$result | ConvertTo-Json -Depth 6 | Out-File (Join-Path $Output 'summary.json') -Encoding utf8 -NoClobber
