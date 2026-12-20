#requires -Version 7.2
# Read the step marker in both test windows, independently from the two renderers.
[CmdletBinding()]
param(
    [Parameter(Mandatory)] [string] $Fixture,
    [Parameter(Mandatory)] [string] $Output,
    [switch] $NextBuild
)
$ErrorActionPreference = 'Stop'
if (![IO.Path]::IsPathFullyQualified($Output) -or (Test-Path -LiteralPath $Output)) {
    throw "Choose a new absolute directory for the observation."
}
$native = if ($NextBuild) { 'target/pc-next/release/gallery-native.exe' } else { 'target/release/gallery-native.exe' }
$exe = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot $native)).Path
$null = New-Item -ItemType Directory -Path $Output
$csv = Join-Path $Output steps.csv
$stop = Join-Path $Output stop
$run = Join-Path $Output run
$job = Start-ThreadJob -ArgumentList $PSScriptRoot,$exe,$csv,$stop -ScriptBlock {
    param($base,$exe,$csv,$stop)
    & (Join-Path $base 'frame-probe.ps1') -Output $csv -StopFile $stop -NativePath $exe -TimeoutSeconds 400
}
$old = $env:LAKOMICS_GALLERY_PROBE
try {
    $env:LAKOMICS_GALLERY_PROBE = '1'
    & (Join-Path $PSScriptRoot 'measure.ps1') -Fixture $Fixture -Output $run -Order native-first -NextBuild:$NextBuild
} finally {
    $env:LAKOMICS_GALLERY_PROBE = $old
    $null = New-Item -ItemType File -Path $stop
    Receive-Job $job -Wait -AutoRemoveJob
}

$observations = Import-Csv -LiteralPath $csv
$summary = foreach ($kind in 'native','web') {
    $markers = @{}
    foreach ($line in Get-Content -LiteralPath (Join-Path $run "$kind/phase.log")) {
        $time, $phase = $line -split ' '
        $markers[$phase] = [long]$time
    }
    foreach ($pass in 1..3) {
        $seen = [Collections.Generic.HashSet[int]]::new()
        $previous = 0
        $samples = 0
        foreach ($row in $observations) {
            if ($row.kind -ne $kind -or [long]$row.unixMs -lt $markers["scroll-$pass"] -or
                [long]$row.unixMs -ge $markers["viewer-$pass"]) { continue }
            $step = [int]$row.step
            if ($step -lt $previous) { throw "Non-monotonic step in $kind pass $pass" }
            $previous = $step
            $null = $seen.Add($step)
            $samples++
        }
        if (!$samples) { throw "No samples for $kind pass $pass" }
        [pscustomobject]@{
            Kind = $kind
            Pass = $pass
            Samples = $samples
            DistinctSteps = $seen.Count
            First = ($seen | Measure-Object -Minimum).Minimum
            Last = $previous
        }
    }
}
$summary | Export-Csv (Join-Path $Output observed.csv) -NoClobber
$summary | Format-Table -AutoSize
