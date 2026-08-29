$ErrorActionPreference = 'Stop'
$repositoryRoot = (Resolve-Path "$PSScriptRoot\..\..").Path
$archive = Join-Path $repositoryRoot 'offline-cache\toolchain\ffmpeg-n8.1.2-22-g94138f6973-win64-lgpl-shared-8.1.zip'
$expectedArchiveHash = 'CD39114D50AD2D17D892571D896F67FBE8B25333958682430F095EEFFBB58598'
$distributionRoot = Get-ChildItem -LiteralPath (Join-Path $repositoryRoot '.toolchain\ffmpeg-n8.1.2-22-g94138f6973-win64-lgpl-shared-8.1') -Directory |
    Select-Object -First 1 -ExpandProperty FullName
$bin = Join-Path $distributionRoot 'bin'
$ffmpeg = Join-Path $bin 'ffmpeg.exe'
$ffprobe = Join-Path $bin 'ffprobe.exe'
$license = Join-Path $distributionRoot 'LICENSE.txt'

foreach ($path in @($archive, $ffmpeg, $ffprobe, $license)) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        throw "Required FFmpeg distribution file is missing: $path"
    }
}
if ((Get-FileHash -Algorithm SHA256 -LiteralPath $archive).Hash -ne $expectedArchiveHash) {
    throw 'FFmpeg archive SHA-256 does not match the immutable GitHub release digest.'
}

$versionOutput = (& $ffmpeg -hide_banner -version 2>&1) -join "`n"
$probeVersionOutput = (& $ffprobe -hide_banner -version 2>&1) -join "`n"
$buildConfiguration = (& $ffmpeg -hide_banner -buildconf 2>&1) -join "`n"
if ($versionOutput -notmatch 'n8\.1\.2-22-g94138f6973-20260710') {
    throw 'FFmpeg reports an unexpected version.'
}
if ($probeVersionOutput -notmatch 'n8\.1\.2-22-g94138f6973-20260710') {
    throw 'ffprobe does not match the selected FFmpeg build.'
}
foreach ($forbidden in @('--enable-gpl', '--enable-nonfree')) {
    if ($buildConfiguration.Contains($forbidden)) {
        throw "Forbidden FFmpeg configure flag detected: $forbidden"
    }
}
foreach ($required in @('--enable-shared', '--disable-static', '--disable-libx264', '--disable-libx265', '--disable-libfdk-aac')) {
    if (-not $buildConfiguration.Contains($required)) {
        throw "Required FFmpeg configure flag is missing: $required"
    }
}

$sharedLibraries = @(Get-ChildItem -LiteralPath $bin -File -Filter '*.dll')
if ($sharedLibraries.Count -lt 6) {
    throw 'The selected FFmpeg distribution does not contain the expected replaceable shared libraries.'
}

$encoders = (& $ffmpeg -hide_banner -encoders 2>&1) -join "`n"
foreach ($encoder in @('pcm_s16le', 'pcm_s24le', 'pcm_f32le', 'flac')) {
    if ($encoders -notmatch "(?m)^\s*A\S*\s+$encoder\s") {
        throw "Required audio encoder is missing: $encoder"
    }
}
$filters = (& $ffmpeg -hide_banner -filters 2>&1) -join "`n"
foreach ($filter in @('loudnorm', 'afade', 'acrossfade', 'amix', 'pan', 'aresample', 'astats', 'silencedetect')) {
    if ($filters -notmatch "(?m)^\s*\S+\s+$filter\s") {
        throw "Required audio filter is missing: $filter"
    }
}

$evidenceDirectory = Join-Path $repositoryRoot '.project-evidence\tests\P0-008'
New-Item -ItemType Directory -Path $evidenceDirectory -Force | Out-Null
$wave = Join-Path $evidenceDirectory 'probe-48k-mono-s24.wav'
& $ffmpeg -hide_banner -loglevel error -f lavfi -i 'sine=frequency=1000:sample_rate=48000:duration=0.25' -c:a pcm_s24le -y $wave
if ($LASTEXITCODE -ne 0) { throw 'FFmpeg failed to create the PCM capability probe.' }
$probe = & $ffprobe -v error -select_streams a:0 -show_entries stream=codec_name,sample_rate,channels -of json $wave |
    ConvertFrom-Json
$stream = @($probe.streams)[0]
if ($stream.codec_name -ne 'pcm_s24le' -or $stream.sample_rate -ne '48000' -or $stream.channels -ne 1) {
    throw 'FFmpeg capability probe did not satisfy the 48 kHz mono PCM contract.'
}

$report = [ordered]@{
    schema_version = 1
    audited_at = [DateTimeOffset]::UtcNow.ToString('o')
    version = ($versionOutput -split "`n")[0]
    archive_sha256 = $expectedArchiveHash
    ffmpeg_exe_sha256 = (Get-FileHash -Algorithm SHA256 -LiteralPath $ffmpeg).Hash
    ffprobe_exe_sha256 = (Get-FileHash -Algorithm SHA256 -LiteralPath $ffprobe).Hash
    license_sha256 = (Get-FileHash -Algorithm SHA256 -LiteralPath $license).Hash
    shared_library_count = $sharedLibraries.Count
    forbidden_flags_absent = $true
    pcm_probe = [ordered]@{ codec = $stream.codec_name; sample_rate = $stream.sample_rate; channels = $stream.channels }
}
$report | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $evidenceDirectory 'ffmpeg-audit.json') -Encoding UTF8
Write-Output "PASS FFmpeg LGPL shared distribution audit ($($sharedLibraries.Count) DLLs)"
