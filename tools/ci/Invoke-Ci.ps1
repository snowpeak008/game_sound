$ErrorActionPreference = 'Stop'
$repositoryRoot = (Resolve-Path "$PSScriptRoot\..\..").Path
$npm = (Get-Command npm -ErrorAction Stop).Source
$cargo = (Get-Command cargo -ErrorAction Stop).Source
$python = (Get-Command python -ErrorAction Stop).Source

Push-Location $repositoryRoot
try {
    & $npm ci --ignore-scripts
    if ($LASTEXITCODE -ne 0) { throw 'npm ci failed.' }
    & $npm run ci
    if ($LASTEXITCODE -ne 0) { throw 'npm workspace checks failed.' }
    & $npm --workspace '@timbre/desktop' run build
    if ($LASTEXITCODE -ne 0) { throw 'desktop production build failed.' }

    & $cargo fmt --all -- --check
    if ($LASTEXITCODE -ne 0) { throw 'cargo fmt failed.' }
    & $cargo check --workspace --locked --offline
    if ($LASTEXITCODE -ne 0) { throw 'cargo check failed.' }
    & $cargo test --workspace --locked --offline
    if ($LASTEXITCODE -ne 0) { throw 'cargo test failed.' }

    & $python -B -m compileall -q workers tools tests/python
    if ($LASTEXITCODE -ne 0) { throw 'Python compileall failed.' }
    & $python -B -m pytest -q -p no:cacheprovider tests/python
    if ($LASTEXITCODE -ne 0) { throw 'Python tests failed.' }
}
finally {
    Pop-Location
}

Write-Output 'PASS current workspace CI'
