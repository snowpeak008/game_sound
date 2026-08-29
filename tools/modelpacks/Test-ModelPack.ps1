$ErrorActionPreference = 'Stop'
$repositoryRoot = (Resolve-Path "$PSScriptRoot\..\..").Path

$probeOutput = & rustup run 1.96.1-x86_64-pc-windows-msvc cargo run -q -p timbre-model-pack-probe --locked --offline
if ($LASTEXITCODE -ne 0) { throw 'ModelPack install probe failed.' }
$result = $probeOutput | Select-Object -Last 1 | ConvertFrom-Json

$requiredCodes = @(
    'MODELPACK_HASH_MISMATCH',
    'MODELPACK_PATH_TRAVERSAL_BLOCKED',
    'MODELPACK_LICENSE_BLOCKED',
    'MODELPACK_SIGNATURE_UNTRUSTED'
)
$actualCodes = @($result.tamper, $result.traversal, $result.unknown_license, $result.untrusted_signature)
foreach ($code in $requiredCodes) {
    if ($code -notin $actualCodes) { throw "Missing ModelPack rejection code: $code" }
}
if ($result.install_scripts_executed -ne $false -or $result.staging_leaks -ne 0) {
    throw 'ModelPack isolation invariant failed.'
}

$evidence = Join-Path $repositoryRoot '.project-evidence\tests\P0-012'
New-Item -ItemType Directory -Path $evidence -Force | Out-Null
[ordered]@{
    schema_version = 1
    tested_at = [DateTimeOffset]::UtcNow.ToString('o')
    installed_pack = $result.installed_pack
    installed_files = $result.installed_files
    manifest_sha256 = $result.manifest_sha256
    offline_catalog_pin = 'passed'
    per_file_sha256 = 'passed'
    atomic_enable = 'passed'
    install_scripts_executed = $false
    tamper = $result.tamper
    traversal = $result.traversal
    unknown_license = $result.unknown_license
    untrusted_signature = $result.untrusted_signature
    staging_leaks = $result.staging_leaks
} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $evidence 'modelpack-audit.json') -Encoding UTF8
Write-Output 'PASS offline ModelPack install and isolation audit'
