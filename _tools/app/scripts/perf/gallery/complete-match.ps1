#requires -Version 7.2
# Finish a numbered Windows release and retire superseded local builds.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidateRange(1, 2147483647)][int] $Number,
    [string] $CheckDirectory,
    [ValidateSet('pc', 'desktop')][string] $Check = 'pc'
)
$ErrorActionPreference = 'Stop'
$target = Get-Item -LiteralPath (Join-Path $PSScriptRoot 'target')
$current = Get-Item -LiteralPath (Join-Path $target.FullName "match$Number")
$release = Get-Item -LiteralPath (Join-Path $current.FullName 'release')
$exe = Get-Item -LiteralPath (Join-Path $release.FullName 'gallery-native.exe')
foreach ($item in @($target, $current, $release, $exe)) {
    if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Redirected path: $item" }
}
if (!$exe.Length) { throw 'Missing release binary' }

$runtime = 'libmpv-2.dll', 'gallery-clip.mp4', 'gallery-sound.mp4', 'gallery-window-size.txt'
$links = 'Lakomics PC.lnk', 'Lakomics PC - NVDEC.lnk', 'Lakomics PC - NVDEC Copy.lnk'
$outputs = $runtime + $links + @('gallery-native.exe', 'gallery-native.d', 'gallery_native.pdb',
    '.cargo-lock', '.cargo-artifact-lock')
$older = @(Get-ChildItem -LiteralPath $target.FullName -Directory -Filter 'match*' |
    Where-Object { $_.Name -cmatch '^match[1-9][0-9]*$' -and [long]$_.Name.Substring(5) -lt $Number } |
    Sort-Object { [long]$_.Name.Substring(5) } -Descending)
$previous = $older | Where-Object {
    !($_.Attributes -band [IO.FileAttributes]::ReparsePoint) -and
        (Test-Path -LiteralPath (Join-Path $_.FullName 'release/Lakomics PC.lnk') -PathType Leaf)
} | Select-Object -First 1

foreach ($name in $runtime) {
    $path = Join-Path $release.FullName $name
    if (!(Test-Path -LiteralPath $path) -and $previous) {
        Copy-Item -LiteralPath (Join-Path $previous.FullName "release/$name") -Destination $path
    }
    $file = Get-Item -LiteralPath $path
    if (!$file.Length -or ($file.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Invalid runtime file: $path"
    }
}

if (!$CheckDirectory) {
    $CheckDirectory = Join-Path $target.FullName "$Check$Number-$([guid]::NewGuid().ToString('N'))"
    $process = Start-Process -WindowStyle Hidden -PassThru -FilePath $exe.FullName `
        -ArgumentList "--$Check-check", ('"{0}"' -f $CheckDirectory) `
        -RedirectStandardOutput "$CheckDirectory.log" -RedirectStandardError "$CheckDirectory.err"
    if (!$process.WaitForExit(240000) -or $process.ExitCode -ne 0) {
        throw "Check failed or timed out. See $CheckDirectory.err"
    }
}
$marker = Get-Item -LiteralPath (Join-Path $CheckDirectory 'complete.txt')
if ($marker.LastWriteTimeUtc -lt $exe.LastWriteTimeUtc -or
    (Get-Content -LiteralPath $marker.FullName -Raw).Trim() -notin
        @('PC trial completed', 'Desktop trial completed', 'Release check completed')) {
    throw 'No successful check for this build'
}

$shell = New-Object -ComObject WScript.Shell
function Set-MatchShortcut([string] $Path) {
    $shortcut = $shell.CreateShortcut($Path)
    $arguments = $shortcut.Arguments
    if ($shortcut.TargetPath -ne $exe.FullName -or $shortcut.WorkingDirectory -ne $release.FullName) {
        $shortcut.TargetPath = $exe.FullName
        $shortcut.WorkingDirectory = $release.FullName
        $shortcut.Save()
    }
    $saved = $shell.CreateShortcut($Path)
    if ($saved.TargetPath -ne $exe.FullName -or $saved.WorkingDirectory -ne $release.FullName -or
        $saved.Arguments -cne $arguments) { throw "Shortcut verification failed: $Path" }
}
foreach ($name in $links) {
    $path = Join-Path $release.FullName $name
    if (!(Test-Path -LiteralPath $path) -and $previous) {
        Copy-Item -LiteralPath (Join-Path $previous.FullName "release/$name") -Destination $path
    }
    $file = Get-Item -LiteralPath $path
    if ($file.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Redirected shortcut: $path" }
    Set-MatchShortcut $path
}

# Only follow existing taskbar shortcuts that point at these exact builds.
$pins = Join-Path $env:APPDATA 'Microsoft/Internet Explorer/Quick Launch/User Pinned/TaskBar'
if (Test-Path -LiteralPath $pins) {
    $oldPaths = @($older | ForEach-Object { Join-Path $_.FullName 'release/gallery-native.exe' })
    foreach ($pin in Get-ChildItem -LiteralPath $pins -File -Filter 'Lakomics PC*.lnk') {
        if ($shell.CreateShortcut($pin.FullName).TargetPath -in $oldPaths) {
            if ($pin.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Redirected pin: $pin" }
            Set-MatchShortcut $pin.FullName
        }
    }
}

$removed = 0
$bytes = 0L
foreach ($dir in $older) {
    if ($dir.Parent.FullName -ne $target.FullName -or
        ($dir.Attributes -band [IO.FileAttributes]::ReparsePoint)) { continue }
    $oldExe = Join-Path $dir.FullName 'release/gallery-native.exe'
    $running = Get-Process -Name gallery-native -ErrorAction SilentlyContinue
    if ($running | Where-Object { !$_.Path -or $_.Path -eq $oldExe }) { continue }
    $entries = @(Get-ChildItem -LiteralPath $dir.FullName -Force -Recurse)
    $unexpected = $entries | Where-Object {
        $relative = [IO.Path]::GetRelativePath($dir.FullName, $_.FullName)
        if ($_.Attributes -band [IO.FileAttributes]::ReparsePoint) { return $true }
        if ($_.PSIsContainer) { return $relative -notin @('release', 'release\examples') }
        $relative -ne 'CACHEDIR.TAG' -and
            ($_.DirectoryName -ne (Join-Path $dir.FullName 'release') -or $_.Name -notin $outputs)
    }
    if ($unexpected -or $oldExe -notin $entries.FullName) {
        Write-Warning "Keeping unrecognized build $dir"
        continue
    }
    # Delete only the verified files. A new or unknown file prevents directory removal.
    foreach ($file in $entries | Where-Object { !$_.PSIsContainer }) {
        Remove-Item -LiteralPath $file.FullName -Force
        $bytes += $file.Length
    }
    foreach ($sub in $entries | Where-Object PSIsContainer | Sort-Object FullName -Descending) {
        [IO.Directory]::Delete($sub.FullName, $false)
    }
    [IO.Directory]::Delete($dir.FullName, $false)
    $removed++
}
"Kept match$Number. Removed $removed older builds ($bytes bytes)."
