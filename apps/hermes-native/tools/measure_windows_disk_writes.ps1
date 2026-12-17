[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Executable,
    [string[]]$ArgumentList = @(),
    [Parameter(Mandatory)][string]$OutputPath,
    [ValidateRange(1, 60)][int]$BaselineSeconds = 2,
    [ValidateRange(1, 60)][int]$DrainSeconds = 2,
    [ValidateRange(1, 3600)][int]$TimeoutSeconds = 300
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path -LiteralPath $Executable).Path
$output = [IO.Path]::GetFullPath($OutputPath)
if (Test-Path -LiteralPath $output) { throw 'Output must be a new file.' }
if (!(Test-Path -LiteralPath (Split-Path -Parent $output) -PathType Container)) { throw 'Output directory must exist.' }

# Raw physical disk byte counters are cumulative and machine-wide.
function Get-PhysicalDiskSnapshot {
    $rows = @(Get-CimInstance -ClassName Win32_PerfRawData_PerfDisk_PhysicalDisk -ErrorAction Stop |
        Where-Object { $_.Name -ne '_Total' } | Sort-Object Name)
    if ($rows.Count -eq 0) { throw 'Physical disk counters are unavailable.' }
    $values = @{}
    foreach ($row in $rows) { $values[[string]$row.Name] = [uint64]$row.DiskWriteBytesPersec }
    return $values
}
function Get-DiskDelta($Before, $After) {
    $values = @{}
    foreach ($name in $Before.Keys) {
        if (!$After.ContainsKey($name) -or $After[$name] -lt $Before[$name]) { throw "Physical disk counter changed or reset for $name." }
        $values[$name] = [uint64]($After[$name] - $Before[$name])
    }
    if ($After.Count -ne $Before.Count) { throw 'Physical disk set changed during measurement.' }
    return $values
}
$baselineStart = Get-PhysicalDiskSnapshot
Start-Sleep -Seconds $BaselineSeconds
$before = Get-PhysicalDiskSnapshot
$baseline = Get-DiskDelta $baselineStart $before
$info = [Diagnostics.ProcessStartInfo]::new()
$info.FileName = $exe
$info.UseShellExecute = $false
$info.CreateNoWindow = $true
$info.RedirectStandardOutput = $true
$info.RedirectStandardError = $true
foreach ($argument in $ArgumentList) { $info.ArgumentList.Add($argument) }
$process = [Diagnostics.Process]::new()
$process.StartInfo = $info
$watch = [Diagnostics.Stopwatch]::StartNew()
try {
    if (!$process.Start()) { throw 'Child process did not start.' }
    $stdout = $process.StandardOutput.ReadToEndAsync()
    $stderr = $process.StandardError.ReadToEndAsync()
    if (!$process.WaitForExit($TimeoutSeconds * 1000)) {
        $process.Kill($true)
        $process.WaitForExit()
        throw 'Child process timed out.'
    }
    $watch.Stop()
    $exitCode = $process.ExitCode
    $null = $stdout.GetAwaiter().GetResult()
    $null = $stderr.GetAwaiter().GetResult()
    Start-Sleep -Seconds $DrainSeconds
    $after = Get-PhysicalDiskSnapshot
} finally { $process.Dispose() }
$receipt = [ordered]@{
    schema_version = 1
    kind = 'windows_physical_disk_write_sample'
    timestamp_utc = [DateTime]::UtcNow.ToString('o')
    executable_sha256 = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()
    argument_count = $ArgumentList.Count
    exit_code = $exitCode
    child_duration_ms = $watch.Elapsed.TotalMilliseconds
    baseline_seconds = $BaselineSeconds
    drain_seconds = $DrainSeconds
    baseline_physical_write_bytes_by_disk = $baseline
    workload_and_drain_physical_write_bytes_by_disk = (Get-DiskDelta $before $after)
    scope = 'Machine-wide physical disk writes including unrelated processes and delayed writes. No per-process attribution.'
    limitations = @('Baseline and workload windows differ in duration.', 'Sampling and OS caching affect timing and attribution.')
}
$temp = "$output.$([Guid]::NewGuid().ToString('N')).tmp"
try {
    [IO.File]::WriteAllText($temp, ($receipt | ConvertTo-Json -Depth 8), [Text.UTF8Encoding]::new($false))
    $null = Get-Content -LiteralPath $temp -Raw | ConvertFrom-Json
    [IO.File]::Move($temp, $output)
} finally { if (Test-Path -LiteralPath $temp) { Remove-Item -LiteralPath $temp } }
Write-Output $output
if ($exitCode -ne 0) { exit $exitCode }
