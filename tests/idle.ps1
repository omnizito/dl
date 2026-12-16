param([Parameter(Mandatory)][int]$LauncherId)
$ErrorActionPreference = 'Stop'
# Inspect the test launcher and only its WebView2 children.
function Get-LauncherFamily([int]$ProcessId) {
    $ProcessId
    $children = Get-CimInstance Win32_Process -Filter "ParentProcessId = $ProcessId AND Name = 'msedgewebview2.exe'" -Property ProcessId
    foreach ($child in $children) { Get-LauncherFamily $child.ProcessId }
}
$hostProcess = Get-Process -Id $LauncherId
if ($hostProcess.ProcessName -ne 'DL') {throw 'Expected the test launcher process'}
$ids = @(Get-LauncherFamily $LauncherId)
$before = Get-Process -Id $ids
$start = ($before | Measure-Object CPU -Sum).Sum
$clock = [Diagnostics.Stopwatch]::StartNew()
Start-Sleep -Seconds 10
$after = Get-Process -Id $ids
$end = ($after | Measure-Object CPU -Sum).Sum
$elapsed = $clock.Elapsed.TotalSeconds
if (Compare-Object $ids @(Get-LauncherFamily $LauncherId)) { throw 'WebView2 process set changed during this sample' }
[pscustomobject]@{
    seconds = [math]::Round($elapsed,2)
    processes = $ids.Count
    logicalProcessors = [Environment]::ProcessorCount
    cpuSeconds = [math]::Round($end-$start,3)
    machineCpuPercent = [math]::Round(100*($end-$start)/$elapsed/[Environment]::ProcessorCount,3)
    combinedPrivateMiB = [math]::Round(($after | Measure-Object PrivateMemorySize64 -Sum).Sum/1MB,1)
    launcherPrivateMiB = [math]::Round((Get-Process -Id $LauncherId).PrivateMemorySize64/1MB,1)
} | ConvertTo-Json -Compress
