[CmdletBinding()]
param(
    [string]$RepositoryRoot,
    [int]$RetryDelaySeconds = 2
)

$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($RepositoryRoot)) {
    $RepositoryRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
}

$stageRoot = Join-Path $RepositoryRoot "offline-cache\staging\moss-soundeffect-v2.0"
$python = Join-Path $stageRoot ".venv\Scripts\python.exe"
$packageRoot = Join-Path $stageRoot "source\moss_soundeffect_v2"
$wheelRoot = Join-Path $stageRoot "runtime-wheels"
$legacyTorchWheel = Join-Path $stageRoot "torch-2.9.0+cu128-cp312-cp312-win_amd64.whl"

if (-not (Test-Path -LiteralPath $python -PathType Leaf)) {
    throw "MOSS Python 3.12 environment is missing: $python"
}
if (-not (Test-Path -LiteralPath $packageRoot -PathType Container)) {
    throw "frozen MOSS package source is missing: $packageRoot"
}
New-Item -ItemType Directory -Force -Path $wheelRoot | Out-Null

$wheels = @(
    [pscustomobject]@{
        Name = "torch"
        FileName = "torch-2.9.0+cu128-cp312-cp312-win_amd64.whl"
        Url = "https://download-r2.pytorch.org/whl/cu128/torch-2.9.0%2Bcu128-cp312-cp312-win_amd64.whl"
        ExpectedBytes = [int64]2860231824
        Sha256 = "c97dc47a1f64745d439dd9471a96d216b728d528011029b4f9ae780e985529e0"
        SeedPath = $legacyTorchWheel
    }
    [pscustomobject]@{
        Name = "torchaudio"
        FileName = "torchaudio-2.9.0+cu128-cp312-cp312-win_amd64.whl"
        Url = "https://download-r2.pytorch.org/whl/cu128/torchaudio-2.9.0%2Bcu128-cp312-cp312-win_amd64.whl"
        ExpectedBytes = [int64]2216975
        Sha256 = "90cd2b4d7c375c9a5c2d79117985f8f506718f494914ad9b5c5dee5581216898"
        SeedPath = $null
    }
    [pscustomobject]@{
        Name = "torchvision"
        FileName = "torchvision-0.24.0+cu128-cp312-cp312-win_amd64.whl"
        Url = "https://download-r2.pytorch.org/whl/cu128/torchvision-0.24.0%2Bcu128-cp312-cp312-win_amd64.whl"
        ExpectedBytes = [int64]9620438
        Sha256 = "1aa36ac00106e1381c38348611a1ec0eebe942570ebaf0490f026b061dfc212c"
        SeedPath = $null
    }
)

function Write-RuntimeStatus {
    param([string]$Message)
    Write-Output ("{0:o} {1}" -f (Get-Date), $Message)
}

function Assert-Hash {
    param([pscustomobject]$Wheel, [string]$Path)
    $actual = (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -ne $Wheel.Sha256) {
        throw "$($Wheel.Name) SHA-256 mismatch: expected $($Wheel.Sha256), got $actual"
    }
}

foreach ($wheel in $wheels) {
    $finalPath = Join-Path $wheelRoot $wheel.FileName
    $partialPath = "$finalPath.partial"

    if ((-not (Test-Path -LiteralPath $finalPath)) -and
        (-not (Test-Path -LiteralPath $partialPath)) -and
        $wheel.SeedPath -and
        (Test-Path -LiteralPath $wheel.SeedPath)) {
        $seedLength = (Get-Item -LiteralPath $wheel.SeedPath).Length
        if ($seedLength -gt 0 -and $seedLength -lt $wheel.ExpectedBytes) {
            Move-Item -LiteralPath $wheel.SeedPath -Destination $partialPath
            Write-RuntimeStatus "preserved $seedLength existing bytes for $($wheel.Name)"
        }
    }

    if (Test-Path -LiteralPath $finalPath) {
        $finalLength = (Get-Item -LiteralPath $finalPath).Length
        if ($finalLength -ne $wheel.ExpectedBytes) {
            throw "$($wheel.Name) final wheel has unexpected length $finalLength"
        }
        Write-RuntimeStatus "verifying existing $($wheel.Name) wheel"
        Assert-Hash -Wheel $wheel -Path $finalPath
        Write-RuntimeStatus "$($wheel.Name) wheel already complete"
        continue
    }

    if (-not (Test-Path -LiteralPath $partialPath)) {
        New-Item -ItemType File -Path $partialPath | Out-Null
    }

    $noProgressAttempts = 0
    while ($true) {
        $before = (Get-Item -LiteralPath $partialPath).Length
        if ($before -gt $wheel.ExpectedBytes) {
            throw "$($wheel.Name) partial wheel exceeds expected length"
        }
        if ($before -eq $wheel.ExpectedBytes) {
            break
        }

        Write-RuntimeStatus ("downloading {0}: {1}/{2} bytes" -f $wheel.Name, $before, $wheel.ExpectedBytes)
        & curl.exe `
            --location `
            --fail `
            --show-error `
            --connect-timeout 30 `
            --speed-time 180 `
            --speed-limit 1024 `
            --continue-at - `
            --output $partialPath `
            $wheel.Url
        $curlExit = $LASTEXITCODE
        $after = (Get-Item -LiteralPath $partialPath).Length
        Write-RuntimeStatus ("curl exit={0}; {1} now has {2}/{3} bytes" -f $curlExit, $wheel.Name, $after, $wheel.ExpectedBytes)

        if ($after -gt $wheel.ExpectedBytes) {
            throw "$($wheel.Name) download exceeds expected length"
        }
        if ($after -eq $wheel.ExpectedBytes) {
            break
        }
        if ($after -le $before) {
            $noProgressAttempts++
            if ($noProgressAttempts -ge 20) {
                throw "$($wheel.Name) made no progress for 20 direct download attempts"
            }
        } else {
            $noProgressAttempts = 0
        }
        Start-Sleep -Seconds $RetryDelaySeconds
    }

    Write-RuntimeStatus "verifying downloaded $($wheel.Name) wheel"
    Assert-Hash -Wheel $wheel -Path $partialPath
    Move-Item -LiteralPath $partialPath -Destination $finalPath
    Write-RuntimeStatus "$($wheel.Name) wheel complete"
}

$torchWheel = Join-Path $wheelRoot $wheels[0].FileName
$audioWheel = Join-Path $wheelRoot $wheels[1].FileName
$visionWheel = Join-Path $wheelRoot $wheels[2].FileName

Write-RuntimeStatus "installing frozen CUDA PyTorch wheels"
& $python -m pip install --disable-pip-version-check --no-index $torchWheel $audioWheel $visionWheel
if ($LASTEXITCODE -ne 0) {
    throw "CUDA PyTorch wheel installation failed with exit code $LASTEXITCODE"
}

Write-RuntimeStatus "installing frozen MOSS inference package and core dependencies"
& $python -m pip install --disable-pip-version-check --retries 20 --timeout 120 --editable $packageRoot
if ($LASTEXITCODE -ne 0) {
    throw "MOSS inference package installation failed with exit code $LASTEXITCODE"
}

Write-RuntimeStatus "checking installed dependency closure"
& $python -m pip check
if ($LASTEXITCODE -ne 0) {
    throw "pip check reported an inconsistent MOSS runtime"
}

Write-RuntimeStatus "probing imports and CUDA"
& $python -c "import torch, torchaudio, torchvision, transformers, diffusers, audiotools, moss_soundeffect_v2; assert torch.cuda.is_available(); print({'torch': torch.__version__, 'cuda': torch.version.cuda, 'gpu': torch.cuda.get_device_name(0), 'torchaudio': torchaudio.__version__, 'torchvision': torchvision.__version__, 'transformers': transformers.__version__, 'diffusers': diffusers.__version__})"
if ($LASTEXITCODE -ne 0) {
    throw "MOSS import/CUDA probe failed"
}

Write-RuntimeStatus "MOSS Python 3.12 CUDA runtime is complete"
