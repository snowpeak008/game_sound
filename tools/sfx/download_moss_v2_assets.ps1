[CmdletBinding()]
param(
    [string]$RepositoryRoot,
    [int]$RetryDelaySeconds = 2
)

$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($RepositoryRoot)) {
    $RepositoryRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
}

$revision = "e35df4d82fbe87fcd5d14e5d100e349c0c3c076d"
$repository = "OpenMOSS-Team/MOSS-SoundEffect-v2.0"
$stageRoot = Join-Path $RepositoryRoot "offline-cache\staging\moss-soundeffect-v2.0"
$modelRoot = Join-Path $stageRoot "model"
$downloadRoot = Join-Path $modelRoot ".cache\huggingface\download"

$assets = @(
    [pscustomobject]@{
        Name = "transformer"
        RelativeUrl = "transformer/diffusion_pytorch_model.safetensors"
        PartialPath = Join-Path $downloadRoot "transformer\4SfAgk9U607e8pVunEB9nSiU10k=.bda86e4d6730ff47cea47851d219880191e9d21d4d264b21a6ffe7cb2db9dfb0.incomplete"
        FinalPath = Join-Path $modelRoot "transformer\diffusion_pytorch_model.safetensors"
        ExpectedBytes = [int64]5664274560
        Sha256 = "bda86e4d6730ff47cea47851d219880191e9d21d4d264b21a6ffe7cb2db9dfb0"
    }
    [pscustomobject]@{
        Name = "text_encoder_shard_1"
        RelativeUrl = "text_encoder/model-00001-of-00002.safetensors"
        PartialPath = Join-Path $downloadRoot "text_encoder\aoe4E07IMh7reFyUkVoVk040mQk=.169ad53ec313c3a34b06c0809216e4fc072cce444a5d4ff2b59690d064130ed5.incomplete"
        FinalPath = Join-Path $modelRoot "text_encoder\model-00001-of-00002.safetensors"
        ExpectedBytes = [int64]3441185608
        Sha256 = "169ad53ec313c3a34b06c0809216e4fc072cce444a5d4ff2b59690d064130ed5"
    }
    [pscustomobject]@{
        Name = "text_encoder_shard_2"
        RelativeUrl = "text_encoder/model-00002-of-00002.safetensors"
        PartialPath = Join-Path $downloadRoot "text_encoder\model-00002-of-00002.safetensors.incomplete"
        FinalPath = Join-Path $modelRoot "text_encoder\model-00002-of-00002.safetensors"
        ExpectedBytes = [int64]622329984
        Sha256 = "912becff8d60672aa8628ef08c05898d9adf17c2ad4ae3caf99b065622fdeff9"
    }
    [pscustomobject]@{
        Name = "vae"
        RelativeUrl = "vae/vae_128d_48k.pth"
        PartialPath = Join-Path $downloadRoot "vae\zya3C78uLo30J36i3zT1Zfo-4Xw=.07e6139ff33bd21ba8a7a7f40ed24aab13ac0d100cd686f8a9f3e03dc5251cb1.incomplete"
        FinalPath = Join-Path $modelRoot "vae\vae_128d_48k.pth"
        ExpectedBytes = [int64]1486465965
        Sha256 = "07e6139ff33bd21ba8a7a7f40ed24aab13ac0d100cd686f8a9f3e03dc5251cb1"
    }
)

function Write-DownloadStatus {
    param([string]$Message)
    Write-Output ("{0:o} {1}" -f (Get-Date), $Message)
}

function Assert-ArtifactHash {
    param([pscustomobject]$Asset, [string]$Path)

    $actualHash = (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actualHash -ne $Asset.Sha256) {
        throw "$($Asset.Name) SHA-256 mismatch: expected $($Asset.Sha256), got $actualHash"
    }
}

foreach ($asset in $assets) {
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $asset.FinalPath) | Out-Null
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $asset.PartialPath) | Out-Null

    if (Test-Path -LiteralPath $asset.FinalPath) {
        $finalLength = (Get-Item -LiteralPath $asset.FinalPath).Length
        if ($finalLength -ne $asset.ExpectedBytes) {
            throw "$($asset.Name) final file has unexpected length $finalLength"
        }
        Write-DownloadStatus "verifying existing $($asset.Name)"
        Assert-ArtifactHash -Asset $asset -Path $asset.FinalPath
        Write-DownloadStatus "$($asset.Name) already complete"
        continue
    }

    if (-not (Test-Path -LiteralPath $asset.PartialPath)) {
        New-Item -ItemType File -Path $asset.PartialPath | Out-Null
    }

    $url = "https://huggingface.co/$repository/resolve/$revision/$($asset.RelativeUrl)"
    $noProgressAttempts = 0
    while ($true) {
        $before = (Get-Item -LiteralPath $asset.PartialPath).Length
        if ($before -gt $asset.ExpectedBytes) {
            throw "$($asset.Name) partial file exceeds expected length"
        }
        if ($before -eq $asset.ExpectedBytes) {
            break
        }

        Write-DownloadStatus ("downloading {0}: {1}/{2} bytes" -f $asset.Name, $before, $asset.ExpectedBytes)
        & curl.exe `
            --location `
            --fail `
            --show-error `
            --connect-timeout 30 `
            --speed-time 180 `
            --speed-limit 1024 `
            --continue-at - `
            --output $asset.PartialPath `
            $url
        $curlExit = $LASTEXITCODE
        $after = (Get-Item -LiteralPath $asset.PartialPath).Length
        Write-DownloadStatus ("curl exit={0}; {1} now has {2}/{3} bytes" -f $curlExit, $asset.Name, $after, $asset.ExpectedBytes)

        if ($after -gt $asset.ExpectedBytes) {
            throw "$($asset.Name) download exceeds expected length"
        }
        if ($after -eq $asset.ExpectedBytes) {
            break
        }
        if ($after -le $before) {
            $noProgressAttempts++
            if ($noProgressAttempts -ge 20) {
                throw "$($asset.Name) made no progress for 20 direct download attempts"
            }
        } else {
            $noProgressAttempts = 0
        }
        Start-Sleep -Seconds $RetryDelaySeconds
    }

    Write-DownloadStatus "verifying downloaded $($asset.Name)"
    Assert-ArtifactHash -Asset $asset -Path $asset.PartialPath
    Move-Item -LiteralPath $asset.PartialPath -Destination $asset.FinalPath
    Write-DownloadStatus "$($asset.Name) complete and promoted"
}

Write-DownloadStatus "all frozen MOSS-SoundEffect v2 assets are complete and verified"
