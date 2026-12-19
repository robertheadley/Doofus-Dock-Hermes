[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$CredentialFile,
    [Parameter(Mandatory)][string]$AutomationExe,
    [Parameter(Mandatory)][string]$HermesScripts,
    [ValidateSet('widgets', 'streaming', 'planning', 'approval', 'recovery')][string[]]$Suite = @('widgets', 'streaming'),
    [string]$HermesRoot,
    [string]$GatewayRoot,
    [string]$Python
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..\..\..')).Path
$tempRoot = (Resolve-Path -LiteralPath $env:TEMP).Path
$scripts = (Resolve-Path -LiteralPath $HermesScripts).Path
$exe = (Resolve-Path -LiteralPath $AutomationExe).Path
if (-not $scripts.StartsWith($tempRoot + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Hermes scripts must be inside TEMP.'
}
$gatewayCli = Join-Path $scripts 'hermes.exe'
if (-not (Test-Path -LiteralPath $gatewayCli -PathType Leaf)) { throw 'Pinned Hermes executable is missing.' }
$credentialLines = @(Get-Content -LiteralPath $CredentialFile | Where-Object { $_ -match '^\s*CHEAPERINFERENCE_API_KEY\s*=' })
if ($credentialLines.Count -ne 1) { throw 'Expected exactly one CheaperInference credential assignment.' }
$credential = ($credentialLines[0] -split '=', 2)[1].Trim().Trim('"', "'")
if ([string]::IsNullOrWhiteSpace($credential)) { throw 'CheaperInference credential is empty.' }

$config = @{
    model = @{ default = 'models/deepseek-v4.1-flash-1017'; provider = 'custom:cheaperinference'; api_mode = 'chat_completions' }
    providers = @{ cheaperinference = @{ api = 'https://api.cheaperinference.com/v1'; default_model = 'models/deepseek-v4.1-flash-1017'; discover_models = $false; transport = 'chat_completions'; key_env = 'CHEAPERINFERENCE_API_KEY' } }
} | ConvertTo-Json -Depth 6
$null = $config | ConvertFrom-Json

$names = @('HERMES_TEST_PROFILE', 'HERMES_TEST_EXE', 'HERMES_TEST_SCRIPTS', 'HERMES_TEST_PROVIDER', 'HERMES_TEST_CHAT_UI_COMMANDS', 'HERMES_TEST_WIDGET_LIFECYCLE', 'CHEAPERINFERENCE_API_KEY', 'HERMES_HOME', 'PYTHONDONTWRITEBYTECODE')
$previous = @{}
foreach ($name in $names) { $previous[$name] = [Environment]::GetEnvironmentVariable($name, 'Process') }
try {
    $env:HERMES_TEST_EXE = $exe
    $env:HERMES_TEST_SCRIPTS = $scripts
    $env:HERMES_TEST_PROVIDER = 'cheaperinference'
    $env:HERMES_TEST_CHAT_UI_COMMANDS = '1'
    $env:HERMES_TEST_WIDGET_LIFECYCLE = '1'
    $env:CHEAPERINFERENCE_API_KEY = $credential
    Push-Location $repoRoot
    try {
        $failed = @()
        foreach ($suiteName in $Suite) {
            if ($suiteName -in @('approval', 'recovery')) {
                if (-not $Python) { throw 'Approval and recovery require Python.' }
                $env:HERMES_TEST_EXE = $exe
                $env:HERMES_TEST_SCRIPTS = $scripts
                $env:PYTHONDONTWRITEBYTECODE = '1'
                $tool = if ($suiteName -eq 'approval') { 'live_scoped_approval.py' } else { 'live_error_recovery.py' }
                & $Python (Join-Path $repoRoot "apps\hermes-native\tools\$tool")
                if ($LASTEXITCODE -ne 0) { $failed += $suiteName }
                continue
            }
            if ($suiteName -eq 'planning') {
                if (-not $HermesRoot -or -not $GatewayRoot -or -not $Python) { throw 'Planning requires HermesRoot, GatewayRoot and Python.' }
                $env:PYTHONDONTWRITEBYTECODE = '1'
                # Gateway diagnostics can include complete prompts. Surface only
                # the bounded structured result from the planning fixture.
                & $Python (Join-Path $repoRoot 'apps\hermes-native\tools\test_live_doofus_planning.py') --hermes-root $HermesRoot --gateway-root $GatewayRoot --native-exe $exe 2>&1 | ForEach-Object {
                    $line = $_.ToString()
                    if ($line -match '^\{"outcome": "verified_isolated_real_planning"') { Write-Output $line }
                    elseif ($line -match '^(RuntimeError|ModuleNotFoundError|ValueError|OSError):') {
                        if ($line -match '"bridge_errors": (\[.*?\])') {
                            Write-Output ('Bridge diagnostics ' + $Matches[1])
                        }
                        $safeLine = $line.Replace($credential, '[redacted]')
                        Write-Output ($safeLine.Substring(0, [Math]::Min(500, $safeLine.Length)))
                    }
                }
                if ($LASTEXITCODE -ne 0) { $failed += $suiteName }
                continue
            }
            $runner = if ($suiteName -eq 'widgets') { 'live-widget-generation.mjs' } else { 'live-streaming-ui-edit.mjs' }
            $runRoot = Join-Path $tempRoot ('HermesNative-Delivery-Test-' + [Guid]::NewGuid().ToString('N'))
            $profile = Join-Path $runRoot 'gateway-profile'
            New-Item -ItemType Directory -Path $profile | Out-Null
            $configPath = Join-Path $profile 'config.yaml'
            $configTemp = "$configPath.tmp"
            [IO.File]::WriteAllText($configTemp, $config, [Text.UTF8Encoding]::new($false))
            [IO.File]::Move($configTemp, $configPath)
            $env:HERMES_TEST_PROFILE = $profile
            $env:HERMES_HOME = $profile
            try {
                & node (Join-Path $repoRoot "apps\hermes-native\agent\acceptance\$runner") | Out-Null
                if ($LASTEXITCODE -ne 0) { $failed += $runner }
            } finally {
                if ($env:HERMES_HOME -eq $profile -and (Test-Path -LiteralPath (Join-Path $profile 'gateway_state.json'))) {
                    & $gatewayCli gateway stop *> $null
                }
            }
        }
        if ($failed.Count -gt 0) { throw ('Live acceptance failed for ' + ($failed -join ', ')) }
    } finally { Pop-Location }
} finally {
    foreach ($name in $names) { [Environment]::SetEnvironmentVariable($name, $previous[$name], 'Process') }
    $credential = $null
    $credentialLines = $null
}
