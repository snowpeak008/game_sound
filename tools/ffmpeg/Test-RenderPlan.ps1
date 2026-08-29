$ErrorActionPreference = 'Stop'
$repositoryRoot = (Resolve-Path "$PSScriptRoot\..\..").Path
$distributionRoot = Get-ChildItem -LiteralPath (Join-Path $repositoryRoot '.toolchain\ffmpeg-n8.1.2-22-g94138f6973-win64-lgpl-shared-8.1') -Directory |
    Select-Object -First 1 -ExpandProperty FullName
$ffmpeg = Join-Path $distributionRoot 'bin\ffmpeg.exe'
$ffprobe = Join-Path $distributionRoot 'bin\ffprobe.exe'
$fixture = Join-Path $repositoryRoot 'tests\fixtures\render-plan\two-tone-mix.json'
$evidence = Join-Path $repositoryRoot '.project-evidence\tests\P0-009\unicode-space'
$planDocument = Get-Content -LiteralPath $fixture -Raw -Encoding UTF8 | ConvertFrom-Json
$inputA = Join-Path $evidence ([string]$planDocument.inputs[0].path)
$inputB = Join-Path $evidence ([string]$planDocument.inputs[1].path)
$output = Join-Path $evidence ([string]$planDocument.output.path)
$inputDirectory = Split-Path -Parent $inputA
$outputDirectory = Split-Path -Parent $output
New-Item -ItemType Directory -Path $evidence, $inputDirectory, $outputDirectory -Force | Out-Null
Copy-Item -LiteralPath $fixture -Destination (Join-Path $evidence 'render-plan.json') -Force
$plan = Join-Path $evidence 'render-plan.json'
$sourceA = Join-Path $evidence 'source-a-ascii.wav'
$sourceB = Join-Path $evidence 'source-b-ascii.wav'

& $ffmpeg -hide_banner -loglevel error -f lavfi -i 'sine=frequency=440:sample_rate=48000:duration=1' -c:a pcm_f32le -y $sourceA
if ($LASTEXITCODE -ne 0) { throw 'Failed to generate tone A.' }
& $ffmpeg -hide_banner -loglevel error -f lavfi -i 'sine=frequency=660:sample_rate=48000:duration=1' -c:a pcm_f32le -y $sourceB
if ($LASTEXITCODE -ne 0) { throw 'Failed to generate tone B.' }
Copy-Item -LiteralPath $sourceA -Destination $inputA -Force
Copy-Item -LiteralPath $sourceB -Destination $inputB -Force
$inputAHash = (Get-FileHash -Algorithm SHA256 -LiteralPath $inputA).Hash
$inputBHash = (Get-FileHash -Algorithm SHA256 -LiteralPath $inputB).Hash

& rustup run 1.96.1-x86_64-pc-windows-msvc cargo run -q -p timbre-render-probe --locked --offline -- $ffmpeg $plan
if ($LASTEXITCODE -ne 0) { throw 'RenderPlan probe failed.' }
$analysisCopy = Join-Path $evidence 'rendered-analysis.wav'
if (-not (Test-Path -LiteralPath $output)) { throw 'Rust argv runner did not create the Unicode output path.' }
Copy-Item -LiteralPath $output -Destination $analysisCopy -Force

$probe = & $ffprobe -v error -select_streams a:0 -show_entries stream=codec_name,sample_rate,channels,duration_ts,time_base -of json $analysisCopy |
    ConvertFrom-Json
$stream = @($probe.streams)[0]
if ($stream.codec_name -ne 'pcm_s24le' -or $stream.sample_rate -ne '48000' -or $stream.channels -ne 1) {
    throw 'Rendered output violates the PCM contract.'
}
if ($stream.duration_ts -ne 38400 -or $stream.time_base -ne '1/48000') {
    throw "Expected exactly 38400 frames, got duration_ts=$($stream.duration_ts) time_base=$($stream.time_base)."
}
if ((Get-FileHash -Algorithm SHA256 -LiteralPath $inputA).Hash -ne $inputAHash -or
    (Get-FileHash -Algorithm SHA256 -LiteralPath $inputB).Hash -ne $inputBHash) {
    throw 'RenderPlan modified a source asset.'
}

$previousPreference = $ErrorActionPreference
$ErrorActionPreference = 'Continue'
$volumeOutput = (& $ffmpeg -hide_banner -i $analysisCopy -af volumedetect -f null NUL 2>&1) -join "`n"
$volumeExit = $LASTEXITCODE
$ErrorActionPreference = $previousPreference
if ($volumeExit -ne 0) { throw 'FFmpeg peak analysis failed.' }
$peakMatch = [regex]::Match($volumeOutput, 'max_volume:\s*(-?[0-9.]+) dB')
if (-not $peakMatch.Success) { throw 'Could not read rendered peak level.' }
$peakDb = [double]$peakMatch.Groups[1].Value
if ($peakDb -ge -0.1 -or $peakDb -le -30) { throw "Rendered peak is outside the probe tolerance: $peakDb dB" }

$previousPreference = $ErrorActionPreference
$ErrorActionPreference = 'Continue'
$loudnessOutput = (& $ffmpeg -hide_banner -i $analysisCopy -af 'loudnorm=I=-23:TP=-1:LRA=7:print_format=json' -f null NUL 2>&1) -join "`n"
$loudnessExit = $LASTEXITCODE
$ErrorActionPreference = $previousPreference
if ($loudnessExit -ne 0) { throw 'FFmpeg loudness analysis failed.' }
$loudnessMatch = [regex]::Match($loudnessOutput, '(?s)\{\s*"input_i".*?\}')
if (-not $loudnessMatch.Success) { throw 'Could not read rendered LUFS analysis.' }
$loudness = $loudnessMatch.Value | ConvertFrom-Json
$inputLufs = [double]$loudness.input_i
if ([double]::IsNaN($inputLufs) -or [double]::IsInfinity($inputLufs) -or $inputLufs -lt -40 -or $inputLufs -gt -1) {
    throw "Rendered LUFS is outside the probe tolerance: $inputLufs"
}

$repeatPlan = Get-Content -LiteralPath $plan -Raw -Encoding UTF8 | ConvertFrom-Json
$repeatPlan.output.path = ([string]$repeatPlan.output.path) -replace 'rendered\.wav$', 'rendered-repeat.wav'
$repeatPlanPath = Join-Path $evidence 'render-plan-repeat.json'
$repeatPlan | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $repeatPlanPath -Encoding UTF8
$previousPreference = $ErrorActionPreference
$ErrorActionPreference = 'Continue'
& rustup run 1.96.1-x86_64-pc-windows-msvc cargo run -q -p timbre-render-probe --locked --offline -- $ffmpeg $repeatPlanPath *> $null
$repeatExit = $LASTEXITCODE
$ErrorActionPreference = $previousPreference
if ($repeatExit -ne 0) { throw 'Repeat RenderPlan probe failed.' }
$repeatOutput = Join-Path $evidence ([string]$repeatPlan.output.path)
$outputHash = (Get-FileHash -Algorithm SHA256 -LiteralPath $output).Hash
if ((Get-FileHash -Algorithm SHA256 -LiteralPath $repeatOutput).Hash -ne $outputHash) {
    throw 'Repeated render is not byte-for-byte deterministic.'
}

$report = [ordered]@{
    schema_version = 1
    tested_at = [DateTimeOffset]::UtcNow.ToString('o')
    output_frames = [int64]$stream.duration_ts
    sample_rate = [int]$stream.sample_rate
    channels = [int]$stream.channels
    codec = $stream.codec_name
    peak_db = $peakDb
    input_lufs = $inputLufs
    output_sha256 = $outputHash
    sources_unchanged = $true
    deterministic_repeat = $true
    unicode_paths_staged = $true
}
$report | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $evidence 'render-audit.json') -Encoding UTF8
Write-Output "PASS RenderPlan frames=$($stream.duration_ts) peak=$peakDb LUFS=$inputLufs hash=$outputHash"
