#requires -Version 7.2
$ErrorActionPreference = 'Stop'
$folder = Join-Path $PSScriptRoot 'target/release'
$source = Join-Path $folder 'gallery-fixture-v2/asset-4.jpg'
$clip = Join-Path $folder 'gallery-clip.mp4'
if (!(Test-Path -LiteralPath $source -PathType Leaf)) {
    throw "Generate the gallery fixture first. Missing $source"
}
if (Test-Path -LiteralPath $clip) { throw "The clip already exists at $clip" }

# One complete camera cycle over the synthetic landscape, with no repeated endpoint.
$motion = "zoompan=z='1+0.12*(1-cos(on*2*PI/96))':x='(iw-iw/zoom)*(0.5+0.35*sin(on*2*PI/96))':y='(ih-ih/zoom)/2':d=96:s=1280x720:fps=24,setsar=1,format=yuv420p"
& ffmpeg -hide_banner -nostdin -loglevel error -n -i $source -vf $motion -an -frames:v 96 -c:v libx264 -threads 4 -crf 18 -movflags +faststart $clip
if ($LASTEXITCODE -ne 0) { throw "FFmpeg failed with exit code $LASTEXITCODE" }
Write-Output $clip
