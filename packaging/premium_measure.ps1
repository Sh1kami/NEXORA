param([Parameter(Mandatory)][int]$RootPid)
$ErrorActionPreference = 'Stop'

function Read-ProcessTree {
    $rows = Get-CimInstance -ClassName Win32_Process -Property ProcessId, ParentProcessId
    $ids = [System.Collections.Generic.HashSet[int]]::new()
    $queue = [System.Collections.Generic.Queue[int]]::new()
    $queue.Enqueue($RootPid)
    while ($queue.Count) {
        $current = $queue.Dequeue()
        if ($ids.Add($current)) {
            foreach ($row in $rows | Where-Object ParentProcessId -eq $current) {
                $queue.Enqueue([int]$row.ProcessId)
            }
        }
    }
    @(Get-Process -Id ([int[]]@($ids)) -ErrorAction SilentlyContinue)
}

$tree = Read-ProcessTree
if (!$tree) { throw 'Application process tree is unavailable.' }
$when = [System.Diagnostics.Stopwatch]::StartNew()
$start = @{}
foreach ($process in $tree) { $start[$process.Id] = $process.CPU }
[Console]::Out.WriteLine('READY')
$wanted = $start.Keys -join '|'
$gpu = $null
try {
    $sample = Get-Counter -Counter '\GPU Engine(*)\Utilization Percentage' -SampleInterval 1 -MaxSamples 2
    $gpu = $sample | ForEach-Object {
        ($_.CounterSamples | Where-Object InstanceName -Match "^pid_($wanted)_" | Measure-Object CookedValue -Sum).Sum
    } | Measure-Object -Average | Select-Object -ExpandProperty Average
} catch {
    Start-Sleep -Milliseconds 1100
}
$tree = Read-ProcessTree
$delta = 0.0
foreach ($process in $tree) {
    if ($start.ContainsKey($process.Id)) { $delta += [Math]::Max(0, $process.CPU - $start[$process.Id]) }
}
[ordered]@{
    processes = $tree.Count
    webview_processes = @($tree | Where-Object ProcessName -eq 'msedgewebview2').Count
    working_set_mib = [Math]::Round((($tree | Measure-Object WorkingSet64 -Sum).Sum / 1MB), 2)
    sampled_seconds = [Math]::Round($when.Elapsed.TotalSeconds, 2)
    cpu_system_pct = [Math]::Round($delta * 100 / $when.Elapsed.TotalSeconds / [Environment]::ProcessorCount, 3)
    gpu_engine_pct_sum = if ($null -eq $gpu) { $null } else { [Math]::Round($gpu, 3) }
} | ConvertTo-Json -Compress
