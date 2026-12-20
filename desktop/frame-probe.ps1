#requires -Version 7.2
# Run beside measure.ps1. Keep the visible trial in front and its marker uncovered.
# The CSV contains visible step observations, including repeats, not present events.
[CmdletBinding(DefaultParameterSetName = 'Capture')]
param(
    [Parameter(Mandatory, ParameterSetName = 'Capture')] [string] $Output,
    [Parameter(ParameterSetName = 'Capture')] [string] $StopFile,
    [Parameter(ParameterSetName = 'Capture')] [string] $NativePath = (Join-Path $PSScriptRoot 'target/release/gallery-native.exe'),
    [Parameter(ParameterSetName = 'Capture')] [ValidateRange(1, 1800)] [int] $TimeoutSeconds = 300,
    [Parameter(Mandatory, ParameterSetName = 'SelfTest')] [switch] $SelfTest
)

$ErrorActionPreference = 'Stop'
if (!$IsWindows) { throw 'The desktop marker probe requires Windows.' }
if (-not ('GalleryFrameProbe' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Threading;

public static class GalleryFrameProbe {
    [StructLayout(LayoutKind.Sequential)] struct Point { public int x, y; }
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int left, top, right, bottom; }

    [DllImport("dwmapi.dll")] static extern int DwmFlush();
    [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out int pid);
    [DllImport("user32.dll")] static extern bool IsIconic(IntPtr hwnd);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr hwnd, out Rect rect);
    [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr hwnd, ref Point point);
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point point);
    [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr hwnd, uint flags);
    [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr hwnd);
    [DllImport("user32.dll")] static extern int ReleaseDC(IntPtr hwnd, IntPtr dc);
    [DllImport("gdi32.dll")] static extern IntPtr CreateCompatibleDC(IntPtr dc);
    [DllImport("gdi32.dll")] static extern IntPtr CreateCompatibleBitmap(IntPtr dc, int w, int h);
    [DllImport("gdi32.dll")] static extern IntPtr SelectObject(IntPtr dc, IntPtr obj);
    [DllImport("gdi32.dll")] static extern bool DeleteObject(IntPtr obj);
    [DllImport("gdi32.dll")] static extern bool DeleteDC(IntPtr dc);
    [DllImport("gdi32.dll")] static extern uint GetPixel(IntPtr dc, int x, int y);
    [DllImport("gdi32.dll")] static extern bool BitBlt(IntPtr dest, int dx, int dy,
        int width, int height, IntPtr source, int sx, int sy, uint operation);

    static string TrialKind(int pid, string release, string nativePath) {
        try {
            using var process = Process.GetProcessById(pid);
            var name = process.ProcessName;
            if (name != "gallery-trial" && name != "gallery-native") return null;
            string target = name == "gallery-native" ? nativePath : Path.Combine(release, name + ".exe");
            if (!String.Equals(process.MainModule.FileName, target,
                StringComparison.OrdinalIgnoreCase)) return null;
            return name == "gallery-trial" ? "web" : "native";
        } catch (ArgumentException) { return null; }
          catch (InvalidOperationException) { return null; }
          catch (System.ComponentModel.Win32Exception) { return null; }
    }

    static int Decode(uint[] cells) {
        int step = 0;
        for (int i = 0; i < cells.Length; i++) {
            uint pixel = cells[i];
            if (pixel == 0xffffffff) return 0; // CLR_INVALID
            uint r = pixel & 255, g = (pixel >> 8) & 255, b = (pixel >> 16) & 255;
            bool white = r >= 200 && g >= 200 && b >= 200;
            bool black = r <= 55 && g <= 55 && b <= 55;
            if (!white && !black) return 0;
            if (i == 0 && !white || i == 11 && !black) return 0;
            if (i >= 1 && i <= 10 && white) step |= 1 << (i - 1);
        }
        return step <= 840 ? step : 0;
    }

    public static void SelfTest() {
        uint[] cells = new uint[12];
        foreach (int id in new[] { 0, 1, 321, 840, 841 }) {
            cells[0] = 0xffffff;
            for (int i = 0; i < 10; i++) cells[i + 1] = ((id >> i) & 1) != 0 ? 0xffffffu : 0u;
            if (Decode(cells) != (id <= 840 ? id : 0)) throw new Exception("Step decoding failed");
        }
        cells[1] = 0;
        cells[11] = 0xffffff;
        if (Decode(cells) != 0) throw new Exception("Invalid marker accepted");
    }

    // Use physical client coordinates even when the calling shell is DPI virtualized.
    // WebView2 can put a child window under the point. GA_ROOT must still be the trial.
    static bool Visible(IntPtr hwnd, Point[] points) {
        if (hwnd != GetForegroundWindow() || IsIconic(hwnd) || !IsWindowVisible(hwnd)) return false;
        if (!GetClientRect(hwnd, out var rect) || rect.right < 640 || rect.right > 5120 ||
            Math.Abs(rect.bottom - rect.right * 800.0 / 1280) > 2) return false;
        var origin = new Point();
        if (!ClientToScreen(hwnd, ref origin)) return false;
        for (int i = 0; i < points.Length; i++) {
            points[i].x = origin.x + (22 + 12 * i) * rect.right / 1280;
            points[i].y = origin.y + 14 * rect.bottom / 800;
            if (GetAncestor(WindowFromPoint(points[i]), 2) != hwnd) return false;
        }
        return true;
    }

    public static int Run(string release, string nativePath, string output, string stopFile, int timeout) {
        using var csv = new StreamWriter(new FileStream(output, FileMode.CreateNew, FileAccess.Write, FileShare.Read));
        csv.WriteLine("qpc,frequency,unixMs,kind,pid,step");
        csv.Flush();
        var previous = SetThreadDpiAwarenessContext(new IntPtr(-4));
        if (previous == IntPtr.Zero) throw new Exception("Cannot establish per-monitor DPI coordinates");
        IntPtr screen = IntPtr.Zero, local = IntPtr.Zero, bitmap = IntPtr.Zero, old = IntPtr.Zero;
        int count = 0;
        try {
            screen = GetDC(IntPtr.Zero);
            local = CreateCompatibleDC(screen);
            bitmap = CreateCompatibleBitmap(screen, 529, 1); // 11 cell gaps at 400% + 1
            if (screen == IntPtr.Zero || local == IntPtr.Zero || bitmap == IntPtr.Zero)
                throw new Exception("Unable to prepare marker scan line");
            old = SelectObject(local, bitmap);
            if (old == IntPtr.Zero) throw new Exception("Cannot select marker bitmap");

            var clock = Stopwatch.StartNew();
            long nextStopCheck = 0;
            var points = new Point[12];
            var colors = new uint[12];
            IntPtr lastWindow = IntPtr.Zero;
            int lastPid = 0;
            string kind = null;
            while (clock.Elapsed.TotalSeconds < timeout) {
                if (clock.ElapsedMilliseconds >= nextStopCheck) {
                    if (File.Exists(stopFile)) break;
                    nextStopCheck = clock.ElapsedMilliseconds + 100;
                    csv.Flush();
                }
                var window = GetForegroundWindow();
                GetWindowThreadProcessId(window, out int pid);
                if (window != lastWindow || pid != lastPid) {
                    lastWindow = window;
                    lastPid = pid;
                    kind = pid > 0 ? TrialKind(pid, release, nativePath) : null;
                }
                if (kind == null) { Thread.Sleep(100); continue; }
                long before = Stopwatch.GetTimestamp();
                Marshal.ThrowExceptionForHR(DwmFlush());
                if (!Visible(window, points)) { Thread.Sleep(20); continue; }
                var first = points[0];
                if (!BitBlt(local, 0, 0, points[11].x - first.x + 1, 1, screen, first.x, first.y, 0x00CC0020))
                    throw new Exception("Marker scan failed");
                for (int i = 0; i < colors.Length; i++)
                    colors[i] = GetPixel(local, points[i].x - first.x, 0);
                long stamp = Stopwatch.GetTimestamp();
                long unix = DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
                int step = Decode(colors);
                if (step != 0 && window == GetForegroundWindow()) {
                    csv.WriteLine($"{stamp},{Stopwatch.Frequency},{unix},{kind},{pid},{step}");
                    count++;
                }
                // Some sessions return from DwmFlush immediately when the desktop is idle.
                if (stamp - before < Stopwatch.Frequency / 1000) Thread.Sleep(1);
            }
        } finally {
            if (old != IntPtr.Zero) SelectObject(local, old);
            if (bitmap != IntPtr.Zero) DeleteObject(bitmap);
            if (local != IntPtr.Zero) DeleteDC(local);
            if (screen != IntPtr.Zero) ReleaseDC(IntPtr.Zero, screen);
            SetThreadDpiAwarenessContext(previous);
        }
        return count;
    }
}
'@
}

if ($SelfTest) {
    [GalleryFrameProbe]::SelfTest()
    Write-Output 'Marker decoding passed without screen access.'
    return
}
if (![IO.Path]::IsPathFullyQualified($Output) -or ($StopFile -and ![IO.Path]::IsPathFullyQualified($StopFile))) {
    throw 'Use absolute paths for the output CSV and stop file.'
}
if ($StopFile -and (Test-Path -LiteralPath $StopFile)) { throw 'Choose a stop file that does not yet exist.' }
$release = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot 'target/release')).Path
$NativePath = (Resolve-Path -LiteralPath $NativePath).Path
$allowed = @(
    (Join-Path $release 'gallery-native.exe')
    (Join-Path $PSScriptRoot 'target/pc-next/release/gallery-native.exe')
)
if ($NativePath -notin $allowed) { throw 'Select the gallery-native.exe in target/release or target/pc-next/release.' }
$count = [GalleryFrameProbe]::Run($release, $NativePath, $Output, $StopFile, $TimeoutSeconds)
if (!$count) { throw 'No visible trial markers sampled. Check window focus, marker placement and display scale.' }
Write-Output "Recorded $count visible step observations."
