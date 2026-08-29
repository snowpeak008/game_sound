$ErrorActionPreference = 'Stop'
$repositoryRoot = (Resolve-Path "$PSScriptRoot\..\..").Path
$python = (& uv python find 3.11.15 --managed-python).Trim()
$worker = Join-Path $repositoryRoot 'workers\shared\fake_worker.py'

& $python -m compileall -q $worker
if ($LASTEXITCODE -ne 0) { throw 'Fake worker failed Python compilation.' }
& rustup run 1.96.1-x86_64-pc-windows-msvc cargo run -q -p timbre-worker-probe --locked --offline -- $python $worker
if ($LASTEXITCODE -ne 0) { throw 'Worker protocol probe failed.' }

$evidence = Join-Path $repositoryRoot '.project-evidence\tests\P0-010'
New-Item -ItemType Directory -Path $evidence -Force | Out-Null
[ordered]@{
    schema_version = 1
    tested_at = [DateTimeOffset]::UtcNow.ToString('o')
    protocol_version = 1
    transport = 'stdio-length-prefixed-json'
    max_frame_bytes = 1048576
    handshake = 'passed'
    nonce_mismatch = 'rejected'
    echo = 'passed'
    cancellation = 'passed'
    oversized_frame_exit = 20
    invalid_json_exit = 21
} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $evidence 'worker-protocol-audit.json') -Encoding UTF8
Write-Output 'PASS worker protocol audit'
