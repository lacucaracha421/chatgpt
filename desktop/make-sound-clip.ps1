#requires -Version 7.2
$ErrorActionPreference = 'Stop'
$folder = Join-Path $PSScriptRoot 'target/release'
$source = Join-Path $folder 'gallery-clip.mp4'
$clip = Join-Path $folder 'gallery-sound.mp4'
if (!(Test-Path -LiteralPath $source -PathType Leaf)) {
    throw "Run make-clip.ps1 first. Missing $source"
}
if (Test-Path -LiteralPath $clip) { throw "The clip already exists at $clip" }

# Eight half-second notes. The envelope fades to silence at each transition.
$notes = 294, 370, 440, 554, 494, 440, 330, 247
$tones = foreach ($i in 0..7) {
    "between(t,$i/2,($i+1)/2)*sin(2*PI*$($notes[$i])*t)"
}
$melody = "aevalsrc=exprs='0.06*pow(sin(2*PI*t),2)*($($tones -join '+'))':s=48000:d=4"
& ffmpeg -hide_banner -nostdin -loglevel error -n -i $source -f lavfi -i $melody -map 0:v:0 -map 1:a:0 -c:v copy -c:a aac -b:a 128k -ac 1 -movflags +faststart $clip
if ($LASTEXITCODE -ne 0) { throw "FFmpeg failed with exit code $LASTEXITCODE" }
Write-Output $clip
