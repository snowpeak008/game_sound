[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$SelectionPath,

    [Parameter(Mandatory = $true)]
    [string]$OutputPath
)

$ErrorActionPreference = 'Stop'
$selection = Get-Content -LiteralPath $SelectionPath -Raw -Encoding UTF8 | ConvertFrom-Json
$tools = @($selection.tools) | Sort-Object -Property id

$document = [ordered]@{
    schema_version = 1
    generated_at = [DateTimeOffset]::UtcNow.ToString('o')
    platform = [ordered]@{
        os = 'windows'
        architecture = 'x86_64'
    }
    tools = $tools
}

$outputDirectory = Split-Path -Parent $OutputPath
if ($outputDirectory -and -not (Test-Path -LiteralPath $outputDirectory)) {
    New-Item -ItemType Directory -Path $outputDirectory | Out-Null
}

$temporaryPath = "$OutputPath.tmp"
$document | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $temporaryPath -Encoding UTF8

$previousPreference = $ErrorActionPreference
$ErrorActionPreference = 'Continue'
& powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$PSScriptRoot\Test-ToolchainLock.ps1" -Path $temporaryPath
$ErrorActionPreference = $previousPreference
if ($LASTEXITCODE -ne 0) {
    Remove-Item -LiteralPath $temporaryPath -Force -ErrorAction SilentlyContinue
    throw 'The explicit toolchain selection is invalid; no lock file was written.'
}

Move-Item -LiteralPath $temporaryPath -Destination $OutputPath -Force
Write-Output "WROTE $OutputPath"
