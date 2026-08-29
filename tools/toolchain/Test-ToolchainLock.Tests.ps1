$ErrorActionPreference = 'Stop'
$repositoryRoot = (Resolve-Path "$PSScriptRoot\..\..").Path
$validator = Join-Path $PSScriptRoot 'Test-ToolchainLock.ps1'
$fixtures = Join-Path $repositoryRoot 'tests\fixtures\toolchain-lock'

function Invoke-Fixture {
    param(
        [string]$Name,
        [int]$ExpectedExitCode
    )

    $path = Join-Path $fixtures $Name
    $previousPreference = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $validator -Path $path 2>$null 1>$null
    $actualExitCode = $LASTEXITCODE
    $ErrorActionPreference = $previousPreference
    if ($actualExitCode -ne $ExpectedExitCode) {
        throw "Fixture '$Name' returned $actualExitCode; expected $ExpectedExitCode."
    }
}

Invoke-Fixture 'valid.json' 0
Invoke-Fixture 'invalid-floating-version.json' 1
Invoke-Fixture 'invalid-missing-hash.json' 1

$selectionPath = Join-Path $env:TEMP "timbre-toolchain-selection-$PID.json"
$outputPath = Join-Path $env:TEMP "timbre-toolchain-lock-$PID.json"
try {
    $valid = Get-Content -LiteralPath (Join-Path $fixtures 'valid.json') -Raw -Encoding UTF8 | ConvertFrom-Json
    [ordered]@{ tools = @($valid.tools) } | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $selectionPath -Encoding UTF8
    & "$PSScriptRoot\New-ToolchainLock.ps1" -SelectionPath $selectionPath -OutputPath $outputPath *> $null
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $outputPath)) {
        throw 'New-ToolchainLock did not create a valid lock file.'
    }
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $validator -Path $outputPath *> $null
    if ($LASTEXITCODE -ne 0) {
        throw 'Generated lock file failed validation.'
    }
}
finally {
    Remove-Item -LiteralPath $selectionPath, $outputPath -Force -ErrorAction SilentlyContinue
}

Write-Output 'PASS toolchain lock schema and negative fixtures'
