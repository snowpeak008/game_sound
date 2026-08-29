[CmdletBinding()]
param(
    [string]$OutputPath = '.project-evidence/environment-report.json'
)

$ErrorActionPreference = 'Stop'
$repositoryRoot = (Resolve-Path "$PSScriptRoot\..\..").Path
$nodeRoot = Join-Path $repositoryRoot '.toolchain\node-v24.18.0-win-x64'
$nodeExe = Join-Path $nodeRoot 'node.exe'
$npmCmd = Join-Path $nodeRoot 'npm.cmd'
$pythonExe = (& uv python find 3.11.15 --managed-python).Trim()
$ffmpegExe = Get-ChildItem -LiteralPath (Join-Path $repositoryRoot '.toolchain') -Filter ffmpeg.exe -File -Recurse -ErrorAction SilentlyContinue |
    Select-Object -First 1 -ExpandProperty FullName
$unityInstallRootCandidates = @(
    $env:TIMBRE_UNITY_INSTALL_ROOT
    $env:UNITY_INSTALL_ROOT
    'E:\workwork\steamgamework\unit'
    'C:\Program Files\Unity\Hub\Editor'
    'C:\Program Files\Unity'
) | Where-Object { -not [string]::IsNullOrWhiteSpace($_) } | Select-Object -Unique
$unityEditors = @()
foreach ($unityInstallRoot in $unityInstallRootCandidates) {
    if (Test-Path -LiteralPath $unityInstallRoot) {
        $unityEditors += @(Get-ChildItem -LiteralPath $unityInstallRoot -Filter Unity.exe -File -Recurse -Depth 4 -ErrorAction SilentlyContinue | ForEach-Object {
            [ordered]@{
                path = $_.FullName
                file_version = $_.VersionInfo.FileVersion
            }
        })
    }
}

$webViewRoot = 'C:\Program Files (x86)\Microsoft\EdgeWebView\Application'
$webViewVersion = $null
if (Test-Path -LiteralPath $webViewRoot) {
    $webViewVersion = Get-ChildItem -LiteralPath $webViewRoot -Directory |
        Where-Object { $_.Name -match '^\d+(\.\d+){3}$' } |
        Sort-Object { [version]$_.Name } -Descending |
        Select-Object -First 1 -ExpandProperty Name
}

$cpu = Get-CimInstance Win32_Processor | Select-Object -First 1
$computer = Get-CimInstance Win32_ComputerSystem
$nvidia = Get-Command nvidia-smi -ErrorAction SilentlyContinue
$gpu = @()
if ($nvidia) {
    $gpu = @(& $nvidia.Source --query-gpu=name,memory.total,driver_version --format=csv,noheader | ForEach-Object {
        $parts = $_ -split ',\s*'
        [ordered]@{ name = $parts[0]; memory = $parts[1]; driver = $parts[2] }
    })
}

$licenseFile = 'C:\ProgramData\Unity\Unity_lic.ulf'
$unityTarget = '2022.3.62f3c1'
$unityTargetRevision = '1623fc0bbb97'
$unityTargetInstalled = $null -ne ($unityEditors | Where-Object {
    $_.path -match [regex]::Escape($unityTarget)
} | Select-Object -First 1)
$report = [ordered]@{
    schema_version = 1
    generated_at = [DateTimeOffset]::UtcNow.ToString('o')
    platform = [ordered]@{
        os = [System.Environment]::OSVersion.VersionString
        architecture = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString()
        cpu = [ordered]@{
            name = $cpu.Name.Trim()
            cores = $cpu.NumberOfCores
            logical_processors = $cpu.NumberOfLogicalProcessors
        }
        ram_bytes = [int64]$computer.TotalPhysicalMemory
        gpu = $gpu
    }
    tools = [ordered]@{
        git = (& git --version).Trim()
        node = (& $nodeExe --version).Trim()
        npm = (& $npmCmd --version).Trim()
        rustc = (& rustup run 1.96.1-x86_64-pc-windows-msvc rustc --version).Trim()
        cargo = (& rustup run 1.96.1-x86_64-pc-windows-msvc cargo --version).Trim()
        python = (& $pythonExe --version 2>&1).Trim()
        uv = (& uv --version).Trim()
        webview2 = $webViewVersion
        ffmpeg = if ($ffmpegExe) { (& $ffmpegExe -version | Select-Object -First 1).Trim() } else { 'missing:P0-008' }
        unity_editors = $unityEditors
        unity_license_file_present = Test-Path -LiteralPath $licenseFile
        unity_target = $unityTarget
        unity_target_revision = $unityTargetRevision
        unity_target_status = if ($unityTargetInstalled) { 'installed' } else { 'waiting:MG-001' }
    }
}

$resolvedOutput = if ([System.IO.Path]::IsPathRooted($OutputPath)) { $OutputPath } else { Join-Path $repositoryRoot $OutputPath }
$outputDirectory = Split-Path -Parent $resolvedOutput
if (-not (Test-Path -LiteralPath $outputDirectory)) {
    New-Item -ItemType Directory -Path $outputDirectory -Force | Out-Null
}
$report | ConvertTo-Json -Depth 10 | Set-Content -LiteralPath $resolvedOutput -Encoding UTF8
Write-Output $resolvedOutput
