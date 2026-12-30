pub mod cpu;
pub mod display;
pub mod drivers;
pub mod gpu;
pub mod memory;
pub mod scoring;
pub mod storage;

use crate::debloat;
use crate::hardware::cpu::{
    analyze_cpu, compute_boost_clocks_from_perf, is_on_battery_power, poll_live_cpu_boost_clocks,
    query_power_scheme_and_throttle, read_game_mode_enabled, sample_live_cpu_clocks, RawCpu,
    RawCpuPerfCounter,
};
use crate::hardware::display::enumerate_displays;
use crate::hardware::drivers::{
    analyze_drivers, analyze_motherboard, RawBaseBoard, RawBios, RawProblemDevice, RawSignedDriver,
};
use crate::hardware::gpu::{
    analyze_gpus, enumerate_dxgi_adapters, query_nvidia_smi, query_parent_pcie_link_native,
    query_pcie_link_native, read_hags_enabled, PcieLinkInfo, RawVideoController,
};
use crate::hardware::memory::{analyze_memory, RawDimm};
use crate::hardware::scoring::{build_recommendations, compute_scores};
use crate::hardware::storage::{
    analyze_storage, query_trim_status, RawDiskDrivePnp, RawLogicalDisk, RawPhysicalDisk,
};
use crate::models::{LiveGpuSample, LiveTelemetrySnapshot, SystemScanReport};
use crate::safety;
use crate::shell::{is_process_elevated, run_powershell};
use chrono::Utc;
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OsMeta {
    caption: Option<String>,
    version: Option<String>,
    build_number: Option<String>,
    os_architecture: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BatchedHardwareJson {
    os: Option<OsMeta>,
    cpu: Option<RawCpu>,
    #[serde(default)]
    cpu_perf: Vec<RawCpuPerfCounter>,
    base_board: Option<RawBaseBoard>,
    bios: Option<RawBios>,
    #[serde(default)]
    memory: Vec<RawDimm>,
    #[serde(default)]
    gpus: Vec<RawVideoController>,
    #[serde(default)]
    physical_disks: Vec<RawPhysicalDisk>,
    #[serde(default)]
    disk_drives: Vec<RawDiskDrivePnp>,
    #[serde(default)]
    logical_disks: Vec<RawLogicalDisk>,
    #[serde(default)]
    signed_drivers: Vec<RawSignedDriver>,
    #[serde(default)]
    problem_devices: Vec<RawProblemDevice>,
    vcache_service_running: Option<bool>,
}

/// Run a single batched CIM hardware inventory script via hidden PowerShell (`-EncodedCommand`).
fn collect_batched_cim_inventory() -> Result<BatchedHardwareJson, String> {
    let script = r#"
$ErrorActionPreference = 'SilentlyContinue'
$os = Get-CimInstance Win32_OperatingSystem | Select-Object -First 1 Caption, Version, BuildNumber, OSArchitecture
$cpu = Get-CimInstance Win32_Processor | Select-Object -First 1 Name, Manufacturer, NumberOfCores, NumberOfLogicalProcessors, MaxClockSpeed, CurrentClockSpeed
$cpuPerf = @(Get-CimInstance Win32_PerfFormattedData_Counters_ProcessorInformation | ForEach-Object {
    [PSCustomObject]@{
        Name = $_.Name
        PercentProcessorPerformance = [uint64]$_.PercentProcessorPerformance
        ProcessorFrequency = [uint32]$_.ProcessorFrequency
    }
})
$board = Get-CimInstance Win32_BaseBoard | Select-Object -First 1 Manufacturer, Product
$biosRaw = Get-CimInstance Win32_BIOS | Select-Object -First 1 Manufacturer, SMBIOSBIOSVersion, ReleaseDate
$bios = if ($biosRaw) {
    [PSCustomObject]@{
        Manufacturer = $biosRaw.Manufacturer
        SMBIOSBIOSVersion = $biosRaw.SMBIOSBIOSVersion
        ReleaseDate = if ($biosRaw.ReleaseDate) { $biosRaw.ReleaseDate.ToString('yyyy-MM-dd') } else { $null }
    }
} else { $null }

$mem = @(Get-CimInstance Win32_PhysicalMemory | ForEach-Object {
    [PSCustomObject]@{
        Manufacturer = $_.Manufacturer
        PartNumber = $_.PartNumber
        Capacity = $_.Capacity
        Speed = $_.Speed
        ConfiguredClockSpeed = $_.ConfiguredClockSpeed
        SMBIOSMemoryType = $_.SMBIOSMemoryType
        DeviceLocator = $_.DeviceLocator
        BankLabel = $_.BankLabel
    }
})

$gpus = @(Get-CimInstance Win32_VideoController | ForEach-Object {
    [PSCustomObject]@{
        Name = $_.Name
        DriverVersion = $_.DriverVersion
        DriverDate = if ($_.DriverDate) { $_.DriverDate.ToString('yyyy-MM-dd') } else { $null }
        AdapterRAM = $_.AdapterRAM
        PNPDeviceID = $_.PNPDeviceID
    }
})

$physDisks = @(Get-CimInstance -Namespace root\Microsoft\Windows\Storage -ClassName MSFT_PhysicalDisk | ForEach-Object {
    [PSCustomObject]@{
        FriendlyName = $_.FriendlyName
        MediaType = [uint16]$_.MediaType
        BusType = [uint16]$_.BusType
        HealthStatus = [uint16]$_.HealthStatus
        FirmwareVersion = $_.FirmwareVersion
        Size = [uint64]$_.Size
    }
})

$diskDrives = @(Get-CimInstance Win32_DiskDrive | ForEach-Object {
    [PSCustomObject]@{
        Model = $_.Model
        PNPDeviceID = $_.PNPDeviceID
    }
})

$logDisks = @(Get-CimInstance Win32_LogicalDisk -Filter "DriveType=3" | ForEach-Object {
    [PSCustomObject]@{
        DeviceID = $_.DeviceID
        VolumeName = $_.VolumeName
        Size = [uint64]$_.Size
        FreeSpace = [uint64]$_.FreeSpace
    }
})

$drivers = @(Get-CimInstance Win32_PnPSignedDriver | Where-Object { $_.DeviceName -and $_.DeviceClass } | ForEach-Object {
    [PSCustomObject]@{
        DeviceName = $_.DeviceName
        DeviceClass = $_.DeviceClass
        DriverProviderName = $_.DriverProviderName
        DriverVersion = $_.DriverVersion
        DriverDate = if ($_.DriverDate) { $_.DriverDate.ToString('yyyy-MM-dd') } else { $null }
        Manufacturer = $_.Manufacturer
    }
})

$problems = @(Get-CimInstance Win32_PnPEntity -Filter "ConfigManagerErrorCode <> 0" | ForEach-Object {
    [PSCustomObject]@{
        Name = $_.Name
        PNPClass = $_.PNPClass
        PNPDeviceID = $_.PNPDeviceID
        ConfigManagerErrorCode = [uint32]$_.ConfigManagerErrorCode
    }
})

$vcacheSvc = Get-Service -Name 'amd3dvcacheSvc' -ErrorAction SilentlyContinue
$vcacheRunning = if ($vcacheSvc) { $vcacheSvc.Status -eq 'Running' } else { $null }

$result = [PSCustomObject]@{
    os = if ($os) { @{ caption = $os.Caption; version = $os.Version; buildNumber = $os.BuildNumber; osArchitecture = $os.OSArchitecture } } else { $null }
    cpu = $cpu
    cpuPerf = $cpuPerf
    baseBoard = $board
    bios = $bios
    memory = $mem
    gpus = $gpus
    physicalDisks = $physDisks
    diskDrives = $diskDrives
    logicalDisks = $logDisks
    signedDrivers = $drivers
    problemDevices = $problems
    vcacheServiceRunning = $vcacheRunning
}
$result | ConvertTo-Json -Compress -Depth 5
"#;

    let raw_json = run_powershell(script)?;
    serde_json::from_str::<BatchedHardwareJson>(&raw_json)
        .map_err(|e| format!("Failed to parse CIM hardware inventory JSON: {e}"))
}

/// Lightweight live telemetry sample (CPU real boost clocks + GPU clocks/temp) for 2-second UI polling.
pub fn poll_live_telemetry(base_clock_mhz: u32, logical_processors: usize) -> LiveTelemetrySnapshot {
    let nv_handle = std::thread::spawn(query_nvidia_smi);
    let cpu_clocks = poll_live_cpu_boost_clocks(base_clock_mhz, logical_processors);
    let nv_list = nv_handle.join().unwrap_or_default();

    let gpus = nv_list
        .into_iter()
        .map(|n| LiveGpuSample {
            name: n.name,
            current_core_clock_mhz: n.current_core_mhz,
            current_mem_clock_mhz: n.current_mem_mhz,
            temperature_c: n.temperature_c,
        })
        .collect();

    LiveTelemetrySnapshot {
        sampled_at: Utc::now().to_rfc3339(),
        cpu_average_mhz: cpu_clocks.average_mhz,
        cpu_peak_mhz: cpu_clocks.peak_mhz,
        core_clocks_mhz: cpu_clocks.core_clocks_mhz,
        gpus,
    }
}

/// Run a complete live Windows hardware, frequency, driver, and debloat audit.
pub fn run_full_system_scan() -> Result<SystemScanReport, String> {
    let cim_handle = std::thread::spawn(collect_batched_cim_inventory);
    let nv_handle = std::thread::spawn(query_nvidia_smi);
    let power_handle = std::thread::spawn(query_power_scheme_and_throttle);
    let trim_handle = std::thread::spawn(query_trim_status);
    let debloat_handle = std::thread::spawn(debloat::scan_debloat_state);

    let is_elevated = is_process_elevated();
    let dxgi = enumerate_dxgi_adapters();
    let displays = enumerate_displays();
    let hags_enabled = read_hags_enabled();
    let game_mode_enabled = read_game_mode_enabled();
    let on_battery = is_on_battery_power();

    let cim = cim_handle
        .join()
        .map_err(|_| "CIM scanner thread panicked".to_string())??;
    let nv_list = nv_handle.join().unwrap_or_default();
    let (active_guid, active_name, min_pct, max_pct) = power_handle
        .join()
        .unwrap_or_else(|_| ("unknown".into(), "Unknown".into(), None, None));
    let (trim_ntfs, trim_refs) = trim_handle.join().unwrap_or((None, None));
    let debloat_report = debloat_handle.join().unwrap_or_else(|_| debloat::empty_debloat_state());

    let raw_cpu = cim.cpu.unwrap_or(RawCpu {
        name: Some("Unknown CPU".into()),
        manufacturer: Some("Unknown".into()),
        number_of_cores: Some(1),
        number_of_logical_processors: Some(1),
        max_clock_speed: Some(0),
        current_clock_speed: Some(0),
    });

    let logical_procs = raw_cpu.number_of_logical_processors.unwrap_or(1) as usize;
    let base_mhz = raw_cpu.max_clock_speed.unwrap_or(0);
    // Prefer real CPPC/HWP boost perf counters (>100% base clock), fallback to CallNtPowerInformation
    let live_clocks = compute_boost_clocks_from_perf(&cim.cpu_perf, base_mhz)
        .unwrap_or_else(|| sample_live_cpu_clocks(logical_procs));
    let cpu_vendor = raw_cpu.manufacturer.clone().unwrap_or_default();

    let motherboard = analyze_motherboard(cim.base_board.as_ref(), cim.bios.as_ref());
    let cpu = analyze_cpu(
        &raw_cpu,
        live_clocks,
        active_guid,
        active_name,
        min_pct,
        max_pct,
        on_battery,
        cim.vcache_service_running,
        game_mode_enabled,
    );
    let memory = analyze_memory(&cim.memory, &motherboard.manufacturer, &cpu_vendor);

    // Query GPU PCIe link speed/width via direct native Win32 CfgMgr32
    let mut pcie_map: HashMap<String, PcieLinkInfo> = HashMap::new();
    for g in &cim.gpus {
        if let Some(pnp_id) = g.pnp_device_id.as_deref() {
            if let Some(native_pcie) = query_pcie_link_native(pnp_id) {
                pcie_map.insert(pnp_id.to_uppercase(), native_pcie);
            }
        }
    }
    let gpus = analyze_gpus(&cim.gpus, &dxgi, &pcie_map, &nv_list, hags_enabled);

    // Resolve NVMe drive PCIe Gen/Lane link via native CfgMgr32 CM_Get_Parent on Win32_DiskDrive PNPDeviceID
    let mut nvme_pcie_by_model: HashMap<String, PcieLinkInfo> = HashMap::new();
    for d in &cim.disk_drives {
        if let (Some(model), Some(pnp_id)) = (d.model.as_deref(), d.pnp_device_id.as_deref()) {
            if let Some(pcie) = query_parent_pcie_link_native(pnp_id) {
                nvme_pcie_by_model.insert(model.trim().to_uppercase(), pcie);
            }
        }
    }

    let storage = analyze_storage(
        &cim.physical_disks,
        &cim.logical_disks,
        &nvme_pcie_by_model,
        trim_ntfs,
        trim_refs,
    );
    let drivers = analyze_drivers(
        &cim.signed_drivers,
        &cim.problem_devices,
        &motherboard,
        &cpu_vendor,
    );

    let scores = compute_scores(
        &cpu,
        &memory,
        &gpus,
        &displays,
        &storage,
        &drivers,
        &debloat_report,
    );
    let recommendations = build_recommendations(
        &cpu,
        &memory,
        &gpus,
        &displays,
        &storage,
        &drivers,
        &debloat_report,
    );

    let os_meta = cim.os.unwrap_or_default();
    let os_name = os_meta
        .caption
        .unwrap_or_else(|| "Microsoft Windows".into())
        .trim()
        .to_string();
    let os_build = match (os_meta.version, os_meta.build_number) {
        (Some(v), Some(b)) => format!("{v} (Build {b})"),
        (Some(v), None) => v,
        (None, Some(b)) => format!("Build {b}"),
        _ => "Unknown".into(),
    };
    let architecture = os_meta.os_architecture.unwrap_or_else(|| "64-bit".into());

    Ok(SystemScanReport {
        scanned_at: Utc::now().to_rfc3339(),
        is_elevated,
        backup_dir: safety::backups_dir().to_string_lossy().to_string(),
        os_name,
        os_build,
        architecture,
        motherboard,
        cpu,
        memory,
        gpus,
        displays,
        storage,
        drivers,
        debloat: debloat_report,
        scores,
        recommendations,
    })
}
