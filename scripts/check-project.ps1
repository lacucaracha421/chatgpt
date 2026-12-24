#Requires -Version 7.2
# Windows project checks. With no arguments, run every repository suite.
[CmdletBinding(DefaultParameterSetName='Suites')]
param(
    [Parameter(ParameterSetName='Suites')]
    [ValidateSet('ui-copy','pc-vitest','tablet-vitest','pc-tsc','tablet-tsc','rust','pc-app','server','perf','collector')]
    [string[]]$Suite,
    [Parameter(Mandatory, ParameterSetName='PCRelease')]
    [switch]$PCRelease
)
$ErrorActionPreference = 'Stop'
if ($PCRelease) {
    # The installer checks the staged Slint executable separately on generated media.
    $Suite = @('ui-copy', 'rust', 'perf')
}
$root = Split-Path -Parent $PSScriptRoot
$app = Join-Path $root '_tools/app'
$server = Join-Path $root 'server/lakomics-api'
$python = $env:SERVER_PYTHON ?? (Join-Path $server '.venv/Scripts/python.exe')
$timeout = [int]($env:CHECK_TIMEOUT_SECONDS ?? '900')
if ($timeout -lt 1 -or $timeout -gt 2147483) { throw 'Invalid CHECK_TIMEOUT_SECONDS' }
$logs = (New-Item -ItemType Directory -Path (Join-Path $root ".tmp/check-project/$([guid]::NewGuid())")).FullName
$results = [Collections.Generic.List[object]]::new()
$total = [Diagnostics.Stopwatch]::StartNew()
Write-Host "Logs: $logs"
if ((Get-Item -LiteralPath $root).PSDrive.Free -lt 20GB) { Write-Warning 'Less than 20 GiB free' }

function Invoke-LakomicsCheck([string]$Name, [string]$Directory, [string]$Program, [string[]]$Arguments, [int]$Limit = $timeout) {
    if ($Suite -and $Name -notin $Suite) { return }
    Write-Host "Running $Name..."
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $log = Join-Path $logs "$Name.log"
    $errLog = Join-Path $logs "$Name.stderr.log"
    $code = 1
    $process = $null
    try {
        # All arguments are fixed relative paths or switches without spaces.
        $process = Start-Process -FilePath $Program -ArgumentList $Arguments -WorkingDirectory $Directory `
            -WindowStyle Hidden -PassThru -RedirectStandardOutput $log -RedirectStandardError $errLog
        if ($process.WaitForExit($Limit * 1000)) {
            $process.WaitForExit()
            $code = $process.ExitCode
        } else {
            $code = 124
            Write-Warning "$Name exceeded ${Limit}s"
            $process.Kill($true)
            if (-not $process.WaitForExit(10000)) { throw "$Name did not stop" }
        }
    } catch {
        Write-Warning "$Name failed: $_"
        Add-Content -LiteralPath $errLog -Value $_
    } finally {
        if ($process) { $process.Dispose() }
    }
    if ($code -ne 0) {
        Write-Warning "$Name exited with $code"
        foreach ($file in $log, $errLog) {
            if (Test-Path -LiteralPath $file) { Get-Content -LiteralPath $file -Tail 12 }
        }
    }
    $results.Add([pscustomobject]@{ Check = $Name; ExitCode = $code; Seconds = [math]::Round($timer.Elapsed.TotalSeconds, 1) })
}

$env:CARGO_BUILD_JOBS ??= '2'
Invoke-LakomicsCheck ui-copy $root node @('desktop/check-ui-copy.mjs')
# Resolve npm through cmd only for fixed npm package scripts.
Invoke-LakomicsCheck pc-vitest $app $env:ComSpec @('/d','/c','npm.cmd','test','--','--maxWorkers=2')
Invoke-LakomicsCheck tablet-vitest $app $env:ComSpec @('/d','/c','npm.cmd','run','mobile:test','--','--maxWorkers=2')
Invoke-LakomicsCheck pc-tsc $app node @('node_modules/typescript/bin/tsc','--noEmit')
Invoke-LakomicsCheck tablet-tsc $app node @('node_modules/typescript/bin/tsc','-p','tsconfig.mobile.json','--noEmit')
Invoke-LakomicsCheck rust (Join-Path $app 'src-tauri') cargo @('test','--workspace','--lib')
# The release profile reuses the dependencies of an ordinary gallery build.
Invoke-LakomicsCheck pc-app (Join-Path $root 'desktop') cargo @('test','--release','--locked','--no-default-features','--features','home-account','--bin','gallery-native') ([math]::Max($timeout, 2400))
if (!$Suite -or 'server' -in $Suite) {
    # The encoder accepts explicit tool paths. Resolve them in the test runner only.
    $savedFfmpeg = $env:LAKOMICS_FFMPEG
    $savedFfprobe = $env:LAKOMICS_FFPROBE
    try {
        $env:LAKOMICS_FFMPEG ??= (Get-Command ffmpeg.exe -CommandType Application -ErrorAction SilentlyContinue).Source
        $env:LAKOMICS_FFPROBE ??= (Get-Command ffprobe.exe -CommandType Application -ErrorAction SilentlyContinue).Source
        Invoke-LakomicsCheck server $server $python @('-X','utf8','-B','-m','unittest','discover','-s','tests','-t','.')
    } finally {
        $env:LAKOMICS_FFMPEG = $savedFfmpeg
        $env:LAKOMICS_FFPROBE = $savedFfprobe
    }
}
Invoke-LakomicsCheck perf $root node @('--test','--test-isolation=none','_tools/app/scripts/native-check/perf.test.mjs','_tools/app/scripts/perf/report.test.mjs')
Invoke-LakomicsCheck collector (Join-Path $root 'extension-list') $env:ComSpec @('/d','/c','npm.cmd','test')
$results | Format-Table -AutoSize
Write-Host "Total: $([int]$total.Elapsed.TotalSeconds)s. Logs: $logs"
if (-not $results.Count -or ($results | Where-Object ExitCode -ne 0)) { exit 1 }
exit 0
