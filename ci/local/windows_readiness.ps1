# Collect local Windows guest inventory. Run with Windows PowerShell or pwsh.
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$resourceHolds = @()
$metrics = [ordered]@{}
$hostProfile = $null
$plannedTargets = @()

function Get-LocalInventory {
    param([string]$Class, [string]$Filter)
    $arguments = @{ ClassName = $Class; OperationTimeoutSec = 5; ErrorAction = 'Stop' }
    if ($Filter) { $arguments.Filter = $Filter }
    Get-CimInstance @arguments
}

if ([Environment]::OSVersion.Platform -ne [PlatformID]::Win32NT) {
    $resourceHolds += 'unsupported_host_platform'
} else {
    $hostProfile = 'acer'
    $plannedTargets = @('linux-amd64', 'windows-amd64')
    try {
        $processors = @(Get-LocalInventory -Class 'Win32_Processor')
        if ($processors.Count -eq 0) { throw 'No processor inventory' }
        foreach ($processor in $processors) {
            if ($null -eq $processor.Architecture -or $null -eq $processor.AddressWidth) {
                throw 'Missing processor inventory'
            }
            if ($processor.Architecture -ne 9 -or $processor.AddressWidth -ne 64) {
                $resourceHolds += 'windows_amd64_required'
                break
            }
        }
    } catch {
        $resourceHolds += 'windows_architecture_unavailable'
    }

    $os = $null
    try {
        $operatingSystems = @(Get-LocalInventory -Class 'Win32_OperatingSystem')
        if ($operatingSystems.Count -ne 1) { throw 'Ambiguous OS inventory' }
        $os = $operatingSystems[0]
        if ($null -eq $os.TotalVisibleMemorySize -or $null -eq $os.FreePhysicalMemory) {
            throw 'Missing memory inventory'
        }
        $total = [long]$os.TotalVisibleMemorySize * 1KB
        $available = [long]$os.FreePhysicalMemory * 1KB
        if ($total -le 0 -or $available -lt 0 -or $available -gt $total) {
            throw 'Invalid memory inventory'
        }
        $metrics.memory_total_bytes = @{ observed = $total; minimum = 7GB }
        $metrics.memory_available_bytes = @{ observed = $available; minimum = 2GB }
        if ($total -lt 7GB) { $resourceHolds += 'memory_total_bytes_below_floor' }
        if ($available -lt 2GB) { $resourceHolds += 'memory_available_bytes_below_floor' }
    } catch {
        $resourceHolds += 'windows_memory_unavailable'
    }

    $drive = $null
    try {
        if ($null -eq $os -or $os.SystemDrive -cnotmatch '^[A-Z]:$') {
            throw 'Missing OS volume'
        }
        $drive = $os.SystemDrive
        $disks = @(Get-LocalInventory -Class 'Win32_LogicalDisk' -Filter "DeviceID='$drive' AND DriveType=3")
        if ($disks.Count -ne 1 -or $disks[0].DeviceID -cne $drive -or $disks[0].DriveType -ne 3 -or
            $null -eq $disks[0].Size -or $null -eq $disks[0].FreeSpace) {
            throw 'Unverified fixed disk'
        }
        $size = [long]$disks[0].Size
        $free = [long]$disks[0].FreeSpace
        if ($size -le 0 -or $free -lt 0 -or $free -gt $size) { throw 'Invalid disk inventory' }
        $metrics.windows_system_disk_free_bytes = @{ observed = $free; minimum = 50GB; provisional = $true }
        if ($free -lt 50GB) { $resourceHolds += 'windows_system_disk_free_bytes_below_floor' }
    } catch {
        $resourceHolds += 'windows_system_disk_unverified'
    }

    try {
        if ($null -eq $drive) { throw 'Missing system drive' }
        $counters = @(Get-LocalInventory -Class 'Win32_PerfFormattedData_PerfDisk_LogicalDisk' -Filter "Name='$drive'")
        if ($counters.Count -ne 1 -or $counters[0].Name -cne $drive -or
            $null -eq $counters[0].CurrentDiskQueueLength) {
            throw 'Missing disk counters'
        }
        $queue = [long]$counters[0].CurrentDiskQueueLength
        if ($queue -lt 0) { throw 'Invalid disk queue' }
        $metrics.windows_system_disk_queue_length = @{ observed = $queue; maximum = 2; provisional = $true }
        if ($queue -gt 2) { $resourceHolds += 'windows_system_disk_queue_length_above_ceiling' }
    } catch {
        $resourceHolds += 'windows_io_pressure_unavailable'
    }
}

$status = 'within_probe_limits'
if ($resourceHolds.Count -gt 0) { $status = 'hold' }
[ordered]@{
    schema_version = 1
    scope = 'inventory_only'
    observed_at_utc = [DateTime]::UtcNow.ToString('o')
    host_profile = $hostProfile
    planned_targets = $plannedTargets
    metrics = $metrics
    resource_status = $status
    hold_reasons = $resourceHolds + @(
        'acer_host_health_unverified_by_guest'
        'advoura_interlock_unverified'
        'workload_isolation_unverified'
        'dispatch_authorization_unverified'
    )
    workload_authorized = $false
} | ConvertTo-Json -Depth 5 -Compress
