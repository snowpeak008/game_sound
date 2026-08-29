[CmdletBinding()]
param(
    [string]$RepositoryRoot,
    [int]$MaximumUsedMemoryMiB = 2048,
    [int]$PollSeconds = 15,
    [int]$RequiredConsecutiveSamples = 3,
    [int]$MaximumWaitMinutes = 360
)

$ErrorActionPreference = "Stop"
if ([string]::IsNullOrWhiteSpace($RepositoryRoot)) {
    $RepositoryRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
}
if ($MaximumUsedMemoryMiB -lt 512 -or $MaximumUsedMemoryMiB -gt 4096) {
    throw "MaximumUsedMemoryMiB must be in 512..4096"
}
if ($PollSeconds -lt 5 -or $PollSeconds -gt 300) {
    throw "PollSeconds must be in 5..300"
}
if ($RequiredConsecutiveSamples -lt 1 -or $RequiredConsecutiveSamples -gt 10) {
    throw "RequiredConsecutiveSamples must be in 1..10"
}

$mossRoot = Join-Path $RepositoryRoot "offline-cache\staging\moss-soundeffect-v2.0"
$python = Join-Path $mossRoot ".venv\Scripts\python.exe"
$model = Join-Path $mossRoot "model"
$runner = Join-Path $RepositoryRoot "tools\sfx\run_moss_v2_qualification.py"
$plan = Join-Path $RepositoryRoot "outputs\sfx-batch10\moss-v2-animal-pilot-plan-v1.json"
$output = Join-Path $RepositoryRoot "outputs\sfx-batch10\moss-v2-animal-pilot-v1"
$generationManifest = Join-Path $output "generation-manifest.json"
$scoreReport = Join-Path $output "qualification-score-report.json"
$scorerPython = Join-Path $RepositoryRoot "offline-cache\staging\stable-audio-3-runtime\.venv\Scripts\python.exe"
$scorer = Join-Path $RepositoryRoot "tools\sfx\score_moss_v2_animal_pilot.py"
$calibrationReport = Join-Path $RepositoryRoot ".project-evidence\qualification\SFX-BATCH6C-automated-gate-v1\perceptual-calibration-report.json"
$evaluatorRoot = Join-Path $RepositoryRoot "offline-cache\staging\sfx-evaluators-v1"
$clapRoot = Join-Path $evaluatorRoot "clap-htsat-unfused"
$audioboxRoot = Join-Path $evaluatorRoot "audiobox-aesthetics"
$pythonPackages = Join-Path $evaluatorRoot "python-packages"

foreach ($path in ($python, $runner, $plan, $scorerPython, $scorer, $calibrationReport)) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        throw "required animal pilot file is missing: $path"
    }
}
foreach ($directory in ($model, $clapRoot, $audioboxRoot, $pythonPackages)) {
    if (-not (Test-Path -LiteralPath $directory -PathType Container)) {
        throw "required animal pilot directory is missing: $directory"
    }
}

function Write-PilotStatus {
    param([string]$Message)
    Write-Output ("{0:o} {1}" -f (Get-Date), $Message)
}

$deadline = (Get-Date).AddMinutes($MaximumWaitMinutes)
$consecutive = 0
while ((Get-Date) -lt $deadline) {
    $usedText = & nvidia-smi --query-gpu=memory.used --format=csv,noheader,nounits
    if ($LASTEXITCODE -ne 0 -or -not $usedText) {
        throw "nvidia-smi memory probe failed"
    }
    $usedMemoryMiB = [int](($usedText | Select-Object -First 1).Trim())
    if ($usedMemoryMiB -le $MaximumUsedMemoryMiB) {
        $consecutive++
    } else {
        $consecutive = 0
    }
    Write-PilotStatus ("GPU used={0} MiB; free-gate sample {1}/{2}" -f $usedMemoryMiB, $consecutive, $RequiredConsecutiveSamples)
    if ($consecutive -ge $RequiredConsecutiveSamples) {
        break
    }
    Start-Sleep -Seconds $PollSeconds
}
if ($consecutive -lt $RequiredConsecutiveSamples) {
    throw "GPU did not become available within $MaximumWaitMinutes minutes"
}

$existing = Get-CimInstance Win32_Process | Where-Object {
    $_.CommandLine -match "run_moss_v2_qualification\.py" -and
    $_.CommandLine -match "moss-v2-animal-pilot"
}
if ($existing) {
    throw "an animal qualification process is already running"
}

$env:TORCHDYNAMO_DISABLE = "1"
$env:PYTHONUTF8 = "1"
Write-PilotStatus "starting frozen 9-trial animal generation"
& $python $runner --plan $plan --model-root $model --output $output
if ($LASTEXITCODE -ne 0) {
    throw "animal generation failed with exit code $LASTEXITCODE"
}
if (-not (Test-Path -LiteralPath $generationManifest -PathType Leaf)) {
    throw "animal generation manifest was not published"
}

$env:HF_HUB_OFFLINE = "1"
$env:TRANSFORMERS_OFFLINE = "1"
$env:HF_DATASETS_OFFLINE = "1"
Write-PilotStatus "scoring frozen animal pilot"
& $scorerPython $scorer `
    --plan $plan `
    --generation-manifest $generationManifest `
    --calibration-report $calibrationReport `
    --audio-root $output `
    --clap-root $clapRoot `
    --audiobox-root $audioboxRoot `
    --python-packages $pythonPackages `
    --output $scoreReport
if ($LASTEXITCODE -ne 0) {
    throw "animal scoring failed with exit code $LASTEXITCODE"
}
Write-PilotStatus "animal pilot complete: $scoreReport"

