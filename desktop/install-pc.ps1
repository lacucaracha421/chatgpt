#requires -Version 7.2
# Install a checked native build at a stable Windows path.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $InstallRoot,
    [string] $BootstrapFrom,
    [ValidateSet('pc', 'desktop')][string] $Check = 'desktop',
    [switch] $RetirePrevious,
    [switch] $WaitForExit
)
$ErrorActionPreference = 'Stop'
if (!$IsWindows -or ![IO.Path]::IsPathFullyQualified($InstallRoot)) {
    throw 'Use an absolute Windows installation root.'
}
$root = [IO.Path]::GetFullPath($InstallRoot)
$pc = Join-Path $root 'PC'
$previous = Join-Path $root 'Previous'
$stage = Join-Path $root 'PC.next'
$build = Join-Path $PSScriptRoot 'target/release'
$binary = 'gallery-native.exe'
$links = 'Lakomics PC.lnk', 'Lakomics PC - NVDEC.lnk', 'Lakomics PC - NVDEC Copy.lnk'
$manifest = 'installed-files.json'

function Assert-LakomicsStopped {
    if (Get-Process -Name gallery-native, lakomics -ErrorAction SilentlyContinue) {
        throw 'Close Lakomics before installing.'
    }
}

function Get-ReleaseEntries([string] $Directory) {
    $dir = Get-Item -LiteralPath $Directory -Force
    if (!$dir.PSIsContainer -or ($dir.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Invalid directory: $Directory"
    }
    foreach ($entry in Get-ChildItem -LiteralPath $Directory -Force -Recurse) {
        if ($entry.Attributes -band [IO.FileAttributes]::ReparsePoint) {
            throw "Redirected path: $entry"
        }
        $entry
    }
}

function Get-ReleaseInventory([string] $Directory) {
    foreach ($entry in Get-ReleaseEntries $Directory) {
        $name = [IO.Path]::GetRelativePath($Directory, $entry.FullName)
        if ($name -eq $manifest) { continue }
        $hash = if ($entry.PSIsContainer) { 'directory' }
                elseif ($name -eq 'gallery-window-size.txt' -or $name -in $links) { 'settings' }
                else { (Get-FileHash -LiteralPath $entry.FullName).Hash }
        "$hash $name"
    }
}

function Get-PreviousEntries {
    $entries = @(Get-ReleaseEntries $previous)
    $saved = Get-Content -LiteralPath (Join-Path $previous $manifest) -Raw | ConvertFrom-Json
    $actual = @(Get-ReleaseInventory $previous)
    if ($saved.application -ne 'gallery-native' -or
        !(Test-Path -LiteralPath (Join-Path $previous $binary) -PathType Leaf) -or
        (Compare-Object $saved.files $actual -CaseSensitive)) {
        throw "Unexpected files in $previous. Keep this copy for manual review."
    }
    $entries
}

function Remove-PreviousRelease {
    $entries = @(Get-PreviousEntries)
    # Delete only the inspected entries. New files prevent directory removal.
    foreach ($item in $entries | Where-Object { !$_.PSIsContainer }) {
        Remove-Item -LiteralPath $item.FullName -Force
    }
    foreach ($dir in $entries | Where-Object PSIsContainer | Sort-Object FullName -Descending) {
        [IO.Directory]::Delete($dir.FullName, $false)
    }
    [IO.Directory]::Delete($previous, $false)
}

if ($WaitForExit) {
    if ($BootstrapFrom -or $RetirePrevious) { throw 'Deferred installation requires an existing release and preserved rollback.' }
    $currentBinary = Join-Path $pc $binary
    $currentHash = (Get-FileHash -LiteralPath $currentBinary).Hash
} else {
    Assert-LakomicsStopped
}
$expected = (Get-FileHash -LiteralPath (Join-Path $build $binary)).Hash
if (!(Test-Path -LiteralPath $root)) { $null = New-Item -ItemType Directory -Path $root }
if ((Get-Item -LiteralPath $root).Attributes -band [IO.FileAttributes]::ReparsePoint) {
    throw "Redirected installation root: $root"
}
$update = Test-Path -LiteralPath $pc
if ($update) {
    if ($BootstrapFrom -or !(Test-Path -LiteralPath (Join-Path $pc $manifest) -PathType Leaf)) {
        throw "Expected an existing managed installation in $pc."
    }
    $null = Get-ReleaseEntries $pc
    $source = $pc
} elseif ($BootstrapFrom) {
    $source = (Get-Item -LiteralPath $BootstrapFrom).FullName
} else { throw 'First install requires -BootstrapFrom.' }
if (Test-Path -LiteralPath $previous) {
    if (!$update -or !($RetirePrevious -or $WaitForExit)) {
        throw "Preserving $previous. Use -RetirePrevious only for an authorized rotation."
    }
    $null = Get-PreviousEntries
}

# A fixed, newly created staging directory prevents concurrent installs.
$null = New-Item -ItemType Directory -Path $stage
Write-Output "Staging in $stage"
foreach ($name in @($binary, 'ffmpeg.exe', 'ffprobe.exe', 'character-runtime',
    'nl-search-runtime', 'licenses', 'ffmpeg-license')) {
    Copy-Item -LiteralPath (Join-Path $build $name) -Destination $stage -Recurse
}
$dlls = Get-ChildItem -LiteralPath (Join-Path $PSScriptRoot '../_tools/app/src-tauri/binaries') -File -Filter '*.dll'
foreach ($dll in $dlls) {
    Copy-Item -LiteralPath (Join-Path $build $dll.Name) -Destination $stage
}
foreach ($name in @('libmpv-2.dll', 'gallery-clip.mp4', 'gallery-sound.mp4', 'gallery-window-size.txt') + $links) {
    $item = Get-Item -LiteralPath (Join-Path $source $name)
    if (!$item.Length -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Invalid runtime file: $item"
    }
    Copy-Item -LiteralPath $item.FullName -Destination $stage
}

$temp = (Get-Item -LiteralPath ([IO.Path]::GetTempPath())).FullName
$trial = Join-Path $temp "lakomics-$Check-$([guid]::NewGuid().ToString('N'))"
if (Test-Path -LiteralPath $trial) { throw "Unexpected check directory: $trial" }
Write-Output "Generated-media check: $trial"
$test = Start-Process -WindowStyle Hidden -PassThru -FilePath (Join-Path $stage $binary) `
    -WorkingDirectory $stage -ArgumentList "--$Check-check", ('"{0}"' -f $trial) `
    -RedirectStandardOutput "$trial.log" -RedirectStandardError "$trial.err"
if (!$test.WaitForExit(240000) -or $test.ExitCode -ne 0 -or
    (Get-Content -LiteralPath (Join-Path $trial 'complete.txt') -Raw).Trim() -ne "$Check trial completed") {
    throw "Check failed or incomplete. See $trial.err"
}
if ($WaitForExit) {
    # The generated-media check uses its own catalog. Never close or signal a live window.
    $verified = @(Get-ReleaseInventory $stage)
    if ((Get-FileHash -LiteralPath (Join-Path $stage $binary)).Hash -ne $expected) {
        throw 'Unexpected staged binary.'
    }
    Write-Output "Verified $stage ($expected). Waiting for Lakomics to exit."
    do {
        while ($running = @(Get-Process -Name gallery-native, lakomics -ErrorAction SilentlyContinue)) {
            foreach ($process in $running) { $process.WaitForExit() }
        }
        $inventory = @(Get-ReleaseInventory $stage)
        if ((Get-FileHash -LiteralPath $currentBinary).Hash -ne $currentHash -or
            (Compare-Object $verified $inventory -CaseSensitive)) {
            throw 'Installation or stage changed while waiting.'
        }
        # A quick relaunch may have won the race with verification.
    } while (Get-Process -Name gallery-native, lakomics -ErrorAction SilentlyContinue)
    # Window size is persisted on close. Keep any shortcut edits made since staging.
    foreach ($name in @('gallery-window-size.txt') + $links) {
        $item = Get-Item -LiteralPath (Join-Path $pc $name)
        if (!$item.Length -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw "Invalid live setting: $name"
        }
        Copy-Item -LiteralPath $item.FullName -Destination $stage -Force
    }
} else {
    $inventory = @(Get-ReleaseInventory $stage)
}
Assert-LakomicsStopped
@{ application = 'gallery-native'; files = $inventory } | ConvertTo-Json |
    Set-Content -LiteralPath (Join-Path $stage $manifest) -Encoding utf8
if ($WaitForExit -and (Test-Path -LiteralPath $previous)) {
    $dir = Get-Item -LiteralPath $previous -Force
    if (!$dir.PSIsContainer -or ($dir.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Invalid rollback directory: $previous"
    }
    [IO.Directory]::Move($previous, "$previous.before-$($expected.Substring(0,12))")
} elseif (Test-Path -LiteralPath $previous) {
    if (!$update -or !$RetirePrevious) { throw "Preserving $previous." }
    Remove-PreviousRelease
}
if ($update) { [IO.Directory]::Move($pc, $previous) }
try {
    [IO.Directory]::Move($stage, $pc)
} catch {
    if ($update) { [IO.Directory]::Move($previous, $pc) }
    throw
}
try {
    $installed = Join-Path $pc $binary
    if ((Get-FileHash -LiteralPath $installed).Hash -ne $expected) { throw 'Installed binary mismatch.' }
    $shell = New-Object -ComObject WScript.Shell
    foreach ($name in $links) {
        $path = Join-Path $pc $name
        $link = $shell.CreateShortcut($path)
        $arguments = $link.Arguments
        $link.TargetPath = $installed
        $link.WorkingDirectory = $pc
        $link.Save()
        $saved = $shell.CreateShortcut($path)
        if ($saved.TargetPath -ne $installed -or $saved.WorkingDirectory -ne $pc -or
            $saved.Arguments -cne $arguments) { throw "Shortcut verification failed: $name" }
    }
} catch {
    [IO.Directory]::Move($pc, $stage)
    if ($update) { [IO.Directory]::Move($previous, $pc) }
    throw
}
Write-Output "Installed $installed ($expected)"
# Explorer can cache a blank icon while the PC directory is being swapped.
# Refresh just the executable and its existing pins after the path is stable.
try {
    if (!('Lakomics.ShellIcons' -as [type])) {
        Add-Type -Namespace Lakomics -Name ShellIcons -MemberDefinition @'
            [System.Runtime.InteropServices.DllImport("shell32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode, ExactSpelling = true)]
            private static extern void SHChangeNotify(int change, uint flags, string path, System.IntPtr unused);
            public static void Refresh(string path) {
                const int SHCNE_UPDATEITEM = 0x2000;
                const uint SHCNF_PATHW = 5, SHCNF_FLUSH = 0x1000;
                SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW | SHCNF_FLUSH, path, System.IntPtr.Zero);
            }
'@
    }
    [Lakomics.ShellIcons]::Refresh($installed)
    $pins = Join-Path ([Environment]::GetFolderPath('ApplicationData')) 'Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar'
    foreach ($name in $links) {
        $pin = Join-Path $pins $name
        if ((Test-Path -LiteralPath $pin -PathType Leaf) -and $shell.CreateShortcut($pin).TargetPath -eq $installed) {
            [Lakomics.ShellIcons]::Refresh($pin)
            Write-Output "Requested taskbar icon refresh: $name"
        }
    }
} catch {
    Write-Warning "Installed successfully, but Explorer icon refresh failed. $_"
}
# Keep failed checks for diagnosis. Successful checks use disposable generated media.
try {
    $checked = Get-Item -LiteralPath $trial
    if ($checked.FullName -ne $trial -or $checked.Parent.FullName -ne $temp.TrimEnd('\')) {
        throw "Unexpected check directory: $trial"
    }
    $null = Get-ReleaseEntries $trial
    Remove-Item -LiteralPath $checked.FullName -Recurse -Force
    Remove-Item -LiteralPath "$trial.log", "$trial.err" -Force
} catch {
    Write-Warning "Check output retained in $trial. $_"
}
