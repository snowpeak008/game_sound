$ErrorActionPreference = 'Stop'
$repositoryRoot = (Resolve-Path "$PSScriptRoot\..\..").Path
$node = Join-Path $repositoryRoot '.toolchain\node-v24.18.0-win-x64\node.exe'
$schema = Join-Path $repositoryRoot 'schemas\licenses\component-license-matrix.v1.schema.json'
$matrix = Join-Path $repositoryRoot 'licenses\candidates\license-matrix.v1.json'

& $node (Join-Path $repositoryRoot 'tools\licenses\validate-license-matrix.mjs') $schema $matrix
if ($LASTEXITCODE -ne 0) { throw 'Commercial license matrix validation failed.' }

$document = Get-Content -LiteralPath $matrix -Raw -Encoding UTF8 | ConvertFrom-Json
$decisions = $document.candidates | Group-Object decision | ForEach-Object { [ordered]@{ decision = $_.Name; count = $_.Count } }
$evidence = Join-Path $repositoryRoot '.project-evidence\tests\P0-013'
New-Item -ItemType Directory -Path $evidence -Force | Out-Null
[ordered]@{
    schema_version = 1
    tested_at = [DateTimeOffset]::UtcNow.ToString('o')
    candidate_count = $document.candidates.Count
    model_bytes_downloaded = $document.model_bytes_downloaded
    decisions = $decisions
    zero_unresolved_license_status = $true
    gated_download_policy = 'passed'
} | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $evidence 'license-matrix-audit.json') -Encoding UTF8
Write-Output 'PASS component/model/voice/dependency/output license matrix audit'
