#requires -Version 7.2
# Install a checked native build at a stable Windows path.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $InstallRoot,
    [string] $BootstrapFrom,
    [ValidateSet('pc', 'desktop')][string] $Check = 'desktop',
    [switch] $RetirePrevious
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

Assert-LakomicsStopped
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
    if (!$update -or !$RetirePrevious) {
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
Assert-LakomicsStopped
$inventory = @(Get-ReleaseInventory $stage)
@{ application = 'gallery-native'; files = $inventory } | ConvertTo-Json |
    Set-Content -LiteralPath (Join-Path $stage $manifest) -Encoding utf8
if (Test-Path -LiteralPath $previous) {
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
