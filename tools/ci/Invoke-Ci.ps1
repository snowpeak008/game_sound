$ErrorActionPreference = 'Stop'
$repositoryRoot = (Resolve-Path "$PSScriptRoot\..\..").Path
$nodeRoot = Join-Path $repositoryRoot '.toolchain\node-v24.18.0-win-x64'
$npm = Join-Path $nodeRoot 'npm.cmd'
$python = (& uv python find 3.11.15 --managed-python).Trim()

Push-Location $repositoryRoot
try {
    & $npm ci --offline --ignore-scripts
    if ($LASTEXITCODE -ne 0) { throw 'npm ci failed.' }
    & $npm run ci
    if ($LASTEXITCODE -ne 0) { throw 'npm workspace checks failed.' }

    & rustup run 1.96.1-x86_64-pc-windows-msvc cargo fmt --all -- --check
    if ($LASTEXITCODE -ne 0) { throw 'cargo fmt failed.' }
    & rustup run 1.96.1-x86_64-pc-windows-msvc cargo check --workspace --locked --offline
    if ($LASTEXITCODE -ne 0) { throw 'cargo check failed.' }
    & rustup run 1.96.1-x86_64-pc-windows-msvc cargo clippy --workspace --all-targets --locked --offline -- -D warnings
    if ($LASTEXITCODE -ne 0) { throw 'cargo clippy failed.' }
    & rustup run 1.96.1-x86_64-pc-windows-msvc cargo test --workspace --locked --offline
    if ($LASTEXITCODE -ne 0) { throw 'cargo test failed.' }

    & uv sync --frozen --offline --no-install-workspace
    if ($LASTEXITCODE -ne 0) { throw 'uv sync failed.' }
    & $python -m compileall -q workers tools/ci/test_python_workspace.py
    if ($LASTEXITCODE -ne 0) { throw 'Python compileall failed.' }
    & $python -m unittest tools.ci.test_python_workspace
    if ($LASTEXITCODE -ne 0) { throw 'Python workspace tests failed.' }

    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File tools/schema/Test-SchemaRoundTrip.ps1
    if ($LASTEXITCODE -ne 0) { throw 'Cross-language schema round-trip failed.' }

    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File tools/toolchain/Test-ToolchainLock.ps1 -Path toolchain-lock.json
    if ($LASTEXITCODE -ne 0) { throw 'Toolchain lock validation failed.' }
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File tools/ffmpeg/Test-FfmpegDistribution.ps1
    if ($LASTEXITCODE -ne 0) { throw 'FFmpeg distribution audit failed.' }
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File tools/ffmpeg/Test-RenderPlan.ps1
    if ($LASTEXITCODE -ne 0) { throw 'RenderPlan audio golden probe failed.' }
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File tools/workers/Test-WorkerProtocol.ps1
    if ($LASTEXITCODE -ne 0) { throw 'Worker protocol probe failed.' }
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File tools/workers/Test-JobObject.ps1
    if ($LASTEXITCODE -ne 0) { throw 'Windows Job Object probe failed.' }
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File tools/modelpacks/Test-ModelPack.ps1
    if ($LASTEXITCODE -ne 0) { throw 'Offline ModelPack install probe failed.' }
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File tools/licenses/Test-LicenseMatrix.ps1
    if ($LASTEXITCODE -ne 0) { throw 'Commercial license matrix audit failed.' }
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File tools/tts/Test-KokoroAudit.ps1
    if ($LASTEXITCODE -ne 0) { throw 'Kokoro dependency and import audit failed.' }
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File tools/tts/Test-KokoroZh.ps1
    if ($LASTEXITCODE -ne 0) { throw 'Kokoro Chinese TTS spike failed.' }
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File tools/tts/Test-KokoroEn.ps1
    if ($LASTEXITCODE -ne 0) { throw 'Kokoro English TTS spike failed.' }
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File tools/sfx/Test-DspCandidates.ps1
    if ($LASTEXITCODE -ne 0) { throw 'Procedural SFX candidate spike failed.' }
}
finally {
    Pop-Location
}

Write-Output 'PASS offline workspace CI'
