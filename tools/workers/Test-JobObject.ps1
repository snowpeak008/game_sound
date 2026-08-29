$ErrorActionPreference = 'Stop'
$repositoryRoot = (Resolve-Path "$PSScriptRoot\..\..").Path
$environmentPython = (& uv python find 3.11.15 --managed-python).Trim()
$python = (& $environmentPython -c "import sys; print(sys._base_executable)").Trim()
$helper = Join-Path $repositoryRoot 'workers\shared\job_tree_helper.py'

& $python -m compileall -q $helper
if ($LASTEXITCODE -ne 0) { throw 'Job Object helper failed Python compilation.' }

$probeOutput = & rustup run 1.96.1-x86_64-pc-windows-msvc cargo run -q -p timbre-job-object-probe --locked --offline -- $python $helper
if ($LASTEXITCODE -ne 0) { throw 'Job Object probe failed.' }
$result = $probeOutput | Select-Object -Last 1 | ConvertFrom-Json

$deadline = [DateTimeOffset]::UtcNow.AddSeconds(10)
do {
    $assigned = Get-Process -Id $result.assigned_pid -ErrorAction SilentlyContinue
    $parent = Get-Process -Id $result.parent_pid -ErrorAction SilentlyContinue
    $child = Get-Process -Id $result.child_pid -ErrorAction SilentlyContinue
    if ($null -eq $assigned -and $null -eq $parent -and $null -eq $child) { break }
    Start-Sleep -Milliseconds 100
} while ([DateTimeOffset]::UtcNow -lt $deadline)

if ($null -ne $assigned -or $null -ne $parent -or $null -ne $child) {
    throw "Job Object leaked process tree: assigned=$($result.assigned_pid), parent=$($result.parent_pid), child=$($result.child_pid)"
}

$listenerReaped = $true
if ($null -ne $result.listen_port) {
    $client = [System.Net.Sockets.TcpClient]::new()
    try {
        $connect = $client.BeginConnect('127.0.0.1', [int]$result.listen_port, $null, $null)
        if ($connect.AsyncWaitHandle.WaitOne(250)) {
            $client.EndConnect($connect)
            $listenerReaped = $false
        }
    }
    catch {
        $listenerReaped = $true
    }
    finally {
        $client.Close()
    }
}
if (-not $listenerReaped) {
    throw "Job Object leaked loopback listener on port $($result.listen_port)"
}

$evidence = Join-Path $repositoryRoot '.project-evidence\tests\P0-011'
New-Item -ItemType Directory -Path $evidence -Force | Out-Null
[ordered]@{
    schema_version = 1
    tested_at = [DateTimeOffset]::UtcNow.ToString('o')
    platform = 'windows'
    containment = 'job-object'
    kill_on_job_close = 'passed'
    assigned_pid = $result.assigned_pid
    parent_pid = $result.parent_pid
    child_pid = $result.child_pid
    parent_reaped = $true
    descendant_reaped = $true
    loopback_listener_port = $result.listen_port
    loopback_listener_reaped = $listenerReaped
    timeout_ms = $result.timeout_ms
    scheduling_class = $result.scheduling_class
    hard_memory_limit = 'deferred-requires-additional-security-design'
    administrator_required = $false
    app_container = 'deferred-to-MG-004'
} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $evidence 'job-object-audit.json') -Encoding UTF8
Write-Output 'PASS Windows Job Object process-tree audit'
