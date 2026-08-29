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

$stageRoot = Join-Path $RepositoryRoot "offline-cache\staging\moss-soundeffect-v2.0"
$python = Join-Path $stageRoot ".venv\Scripts\python.exe"
$runner = Join-Path $RepositoryRoot "tools\sfx\run_moss_v2_qualification.py"
$scorerPython = Join-Path $RepositoryRoot "offline-cache\staging\stable-audio-3-runtime\.venv\Scripts\python.exe"
$scorer = Join-Path $RepositoryRoot "tools\sfx\score_moss_v2_qualification.py"
$plan = Join-Path $RepositoryRoot "outputs\sfx-batch7\moss-v2-qualification-plan-v1.json"
$model = Join-Path $stageRoot "model"
$output = Join-Path $RepositoryRoot "outputs\sfx-batch7\moss-v2-qualification-v1"
$statePath = Join-Path $output "run-state.json"
$generationManifest = Join-Path $output "generation-manifest.json"
$calibrationReport = Join-Path $RepositoryRoot ".project-evidence\qualification\SFX-BATCH6C-automated-gate-v1\perceptual-calibration-report.json"
$evaluatorRoot = Join-Path $RepositoryRoot "offline-cache\staging\sfx-evaluators-v1"
$clapRoot = Join-Path $evaluatorRoot "clap-htsat-unfused"
$audioboxRoot = Join-Path $evaluatorRoot "audiobox-aesthetics"
$pythonPackages = Join-Path $evaluatorRoot "python-packages"
$scoreReport = Join-Path $output "qualification-score-report.json"

foreach ($requiredPath in ($python, $runner, $scorerPython, $scorer, $plan, $statePath, $calibrationReport)) {
    if (-not (Test-Path -LiteralPath $requiredPath -PathType Leaf)) {
        throw "required qualification resume file is missing: $requiredPath"
    }
}
if (-not (Test-Path -LiteralPath $model -PathType Container)) {
    throw "MOSS model directory is missing: $model"
}
foreach ($requiredDirectory in ($clapRoot, $audioboxRoot, $pythonPackages)) {
    if (-not (Test-Path -LiteralPath $requiredDirectory -PathType Container)) {
        throw "required evaluator directory is missing: $requiredDirectory"
    }
}

function Write-ResumeStatus {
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
    Write-ResumeStatus ("GPU used={0} MiB; free-gate sample {1}/{2}" -f $usedMemoryMiB, $consecutive, $RequiredConsecutiveSamples)
    if ($consecutive -ge $RequiredConsecutiveSamples) {
        break
    }
    Start-Sleep -Seconds $PollSeconds
}
if ($consecutive -lt $RequiredConsecutiveSamples) {
    throw "GPU did not become available within $MaximumWaitMinutes minutes"
}

$existing = Get-CimInstance Win32_Process | Where-Object {
    $_.CommandLine -match "run_moss_v2_qualification\.py"
}
if ($existing) {
    throw "a MOSS qualification process is already running"
}

$state = Get-Content -LiteralPath $statePath -Raw | ConvertFrom-Json
if ($state.terminal_trial_count -ge $state.expected_trial_count) {
    Write-ResumeStatus "qualification is already complete"
} else {
    Write-ResumeStatus ("resuming qualification from {0}/{1}" -f $state.terminal_trial_count, $state.expected_trial_count)
    $env:TORCHDYNAMO_DISABLE = "1"
    $env:PYTHONUTF8 = "1"
    & $python $runner --plan $plan --model-root $model --output $output
    if ($LASTEXITCODE -ne 0) {
        throw "qualification resume failed with exit code $LASTEXITCODE"
    }
    Write-ResumeStatus "qualification resume completed"
}

if (-not (Test-Path -LiteralPath $generationManifest -PathType Leaf)) {
    throw "qualification generation manifest was not published"
}
$env:HF_HUB_OFFLINE = "1"
$env:TRANSFORMERS_OFFLINE = "1"
$env:HF_DATASETS_OFFLINE = "1"
Write-ResumeStatus "scoring frozen qualification with CLAP and Audiobox"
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
    throw "qualification scoring failed with exit code $LASTEXITCODE"
}
Write-ResumeStatus "qualification scoring completed: $scoreReport"
