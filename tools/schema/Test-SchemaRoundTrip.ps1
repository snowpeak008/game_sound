$ErrorActionPreference = 'Stop'
$utf8 = New-Object System.Text.UTF8Encoding($false)
[Console]::OutputEncoding = $utf8
$OutputEncoding = $utf8
$env:PYTHONUTF8 = '1'
$repositoryRoot = (Resolve-Path "$PSScriptRoot\..\..").Path
$node = Join-Path $repositoryRoot '.toolchain\node-v24.18.0-win-x64\node.exe'
$npm = Join-Path $repositoryRoot '.toolchain\node-v24.18.0-win-x64\npm.cmd'
$python = (& uv python find 3.11.15 --managed-python).Trim()
$fixture = Join-Path $repositoryRoot 'tests\fixtures\contracts\schema-probe.canonical.json'
$evidence = Join-Path $repositoryRoot '.project-evidence\tests\P0-006'
New-Item -ItemType Directory -Path $evidence -Force | Out-Null

Push-Location $repositoryRoot
try {
    & $node tools/schema/generate-contracts.mjs
    if ($LASTEXITCODE -ne 0) { throw 'Schema generation failed.' }

    & $npm run build --workspace @timbre/schema
    if ($LASTEXITCODE -ne 0) { throw 'TypeScript schema probe build failed.' }
    & $node packages/schema/dist/probe.js $fixture | Set-Content -LiteralPath (Join-Path $evidence 'typescript.json') -Encoding UTF8

    & rustup run 1.96.1-x86_64-pc-windows-msvc cargo run -q -p timbre-schema-probe --bin timbre-schema-probe --locked --offline -- $fixture |
        Set-Content -LiteralPath (Join-Path $evidence 'rust.json') -Encoding UTF8
    if ($LASTEXITCODE -ne 0) { throw 'Rust schema probe failed.' }

    & $python workers/shared/schema_probe_runner.py $fixture |
        Set-Content -LiteralPath (Join-Path $evidence 'python.json') -Encoding UTF8
    if ($LASTEXITCODE -ne 0) { throw 'Python schema probe failed.' }

    & dotnet restore tests/csharp/SchemaProbeRoundTrip/SchemaProbeRoundTrip.csproj --ignore-failed-sources *> $null
    if ($LASTEXITCODE -ne 0) { throw 'C# schema probe restore failed.' }
    & dotnet run --project tests/csharp/SchemaProbeRoundTrip/SchemaProbeRoundTrip.csproj --no-restore -- $fixture |
        Set-Content -LiteralPath (Join-Path $evidence 'csharp.json') -Encoding UTF8
    if ($LASTEXITCODE -ne 0) { throw 'C# schema probe failed.' }

    & $node tools/schema/compare-roundtrips.mjs $fixture `
        (Join-Path $evidence 'typescript.json') `
        (Join-Path $evidence 'rust.json') `
        (Join-Path $evidence 'python.json') `
        (Join-Path $evidence 'csharp.json')
    if ($LASTEXITCODE -ne 0) { throw 'Cross-language canonical comparison failed.' }

    & $node tools/schema/verify-music-quality-schemas.mjs
    if ($LASTEXITCODE -ne 0) { throw 'Music quality schema strictness validation failed.' }

    $musicSchemaEvidence = Join-Path $evidence 'music-quality-schema-roundtrips'
    New-Item -ItemType Directory -Path $musicSchemaEvidence -Force | Out-Null
    Get-ChildItem -LiteralPath (Join-Path $repositoryRoot 'schemas\music') -Filter '*.schema.json' -File |
        ForEach-Object {
            $name = $_.BaseName
            $typescriptOutput = Join-Path $musicSchemaEvidence "$name.typescript.json"
            $rustOutput = Join-Path $musicSchemaEvidence "$name.rust.json"
            $pythonOutput = Join-Path $musicSchemaEvidence "$name.python.json"
            $csharpOutput = Join-Path $musicSchemaEvidence "$name.csharp.json"
            & $node packages/schema/dist/raw-json-roundtrip.js $_.FullName | Set-Content -LiteralPath $typescriptOutput -Encoding UTF8
            if ($LASTEXITCODE -ne 0) { throw "TypeScript music schema round-trip failed: $($_.Name)" }
            & rustup run 1.96.1-x86_64-pc-windows-msvc cargo run -q -p timbre-schema-probe --bin music_quality_raw_json_roundtrip --locked --offline -- $_.FullName |
                Set-Content -LiteralPath $rustOutput -Encoding UTF8
            if ($LASTEXITCODE -ne 0) { throw "Rust music schema round-trip failed: $($_.Name)" }
            & $python workers/shared/music_quality_raw_json_roundtrip.py $_.FullName | Set-Content -LiteralPath $pythonOutput -Encoding UTF8
            if ($LASTEXITCODE -ne 0) { throw "Python music schema round-trip failed: $($_.Name)" }
            & dotnet run --project tests/csharp/SchemaProbeRoundTrip/SchemaProbeRoundTrip.csproj --no-restore -- --raw-json $_.FullName |
                Set-Content -LiteralPath $csharpOutput -Encoding UTF8
            if ($LASTEXITCODE -ne 0) { throw "C# music schema round-trip failed: $($_.Name)" }
            & $node tools/schema/compare-roundtrips.mjs $_.FullName $typescriptOutput $rustOutput $pythonOutput $csharpOutput
            if ($LASTEXITCODE -ne 0) { throw "Cross-language music schema comparison failed: $($_.Name)" }
        }
}
finally {
    Pop-Location
}
