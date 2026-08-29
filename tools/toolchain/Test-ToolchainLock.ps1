[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$Path
)

$ErrorActionPreference = 'Stop'

function Add-ValidationError {
    param(
        [System.Collections.Generic.List[string]]$Errors,
        [string]$Message
    )

    $Errors.Add($Message)
}

function Test-ExactVersion {
    param([string]$Version)

    if ([string]::IsNullOrWhiteSpace($Version)) {
        return $false
    }

    return $Version -notmatch '(?i)(latest|stable|current)' -and
        $Version -notmatch '[*^~<>]' -and
        $Version -notmatch '\bx\b'
}

try {
    $resolvedPath = (Resolve-Path -LiteralPath $Path).Path
    $document = Get-Content -LiteralPath $resolvedPath -Raw -Encoding UTF8 | ConvertFrom-Json
    $errors = [System.Collections.Generic.List[string]]::new()

    foreach ($property in @('schema_version', 'generated_at', 'platform', 'tools')) {
        if ($null -eq $document.PSObject.Properties[$property]) {
            Add-ValidationError $errors "Missing root property: $property"
        }
    }

    if ($document.schema_version -ne 1) {
        Add-ValidationError $errors 'schema_version must be exactly 1.'
    }

    $parsedDate = [DateTimeOffset]::MinValue
    if (-not [DateTimeOffset]::TryParse([string]$document.generated_at, [ref]$parsedDate)) {
        Add-ValidationError $errors 'generated_at must be an ISO-8601 timestamp.'
    }

    if ($document.platform.os -ne 'windows' -or $document.platform.architecture -ne 'x86_64') {
        Add-ValidationError $errors 'platform must be windows/x86_64.'
    }

    $tools = @($document.tools)
    if ($tools.Count -eq 0) {
        Add-ValidationError $errors 'tools must contain at least one entry.'
    }

    $seenIds = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::Ordinal)
    foreach ($tool in $tools) {
        $id = [string]$tool.id
        if ($id -notmatch '^[a-z0-9][a-z0-9._-]*$') {
            Add-ValidationError $errors "Invalid tool id: $id"
        }
        elseif (-not $seenIds.Add($id)) {
            Add-ValidationError $errors "Duplicate tool id: $id"
        }

        foreach ($property in @('name', 'version', 'source', 'sha256', 'license_record', 'archive_path', 'selected_at', 'selected_by')) {
            if ($null -eq $tool.PSObject.Properties[$property] -or
                [string]::IsNullOrWhiteSpace([string]$tool.$property)) {
                Add-ValidationError $errors "Tool '$id' is missing required property: $property"
            }
        }

        if (-not (Test-ExactVersion ([string]$tool.version))) {
            Add-ValidationError $errors "Tool '$id' uses a floating version: $($tool.version)"
        }

        if ([string]$tool.sha256 -notmatch '^[A-Fa-f0-9]{64}$') {
            Add-ValidationError $errors "Tool '$id' must have a 64-character SHA-256."
        }

        $selectedAt = [DateTimeOffset]::MinValue
        if (-not [DateTimeOffset]::TryParse([string]$tool.selected_at, [ref]$selectedAt)) {
            Add-ValidationError $errors "Tool '$id' selected_at is not an ISO-8601 timestamp."
        }
    }

    if ($errors.Count -gt 0) {
        $errors | ForEach-Object { Write-Error $_ -ErrorAction Continue }
        exit 1
    }

    Write-Output "VALID $resolvedPath ($($tools.Count) tools)"
    exit 0
}
catch {
    Write-Error $_
    exit 1
}
