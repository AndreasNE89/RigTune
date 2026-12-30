use crate::models::{CpuReport, Finding, Severity};
use crate::shell::run_command_silent;
use serde::Deserialize;

pub const GUID_BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
pub const GUID_HIGH_PERFORMANCE: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
pub const GUID_POWER_SAVER: &str = "a1841308-3541-4fab-bc81-f71556f20b4a";
pub const GUID_ULTIMATE_PERFORMANCE: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct RawCpu {
    pub name: Option<String>,
    pub manufacturer: Option<String>,
    pub number_of_cores: Option<u32>,
    pub number_of_logical_processors: Option<u32>,
    pub max_clock_speed: Option<u32>,
    pub current_clock_speed: Option<u32>,
}

#[derive(Debug, Clone, Default)]
pub struct LiveCpuClocks {
    pub core_clocks_mhz: Vec<u32>,
    pub max_reported_mhz: u32,
    pub average_mhz: u32,
    pub peak_mhz: u32,
}

/// Detect AMD Dual-CCD 3D V-Cache processors that specifically rely on Balanced power plan
/// + Game Mode + AMD 3D V-Cache Performance Optimizer for core parking on the non-V-Cache CCD.
pub fn is_dual_ccd_x3d_cpu(name: &str) -> bool {
    let upper = name.to_uppercase();
    upper.contains("7900X3D")
        || upper.contains("7950X3D")
        || upper.contains("9900X3D")
        || upper.contains("9950X3D")
}

pub fn is_x3d_cpu(name: &str) -> bool {
    name.to_uppercase().contains("X3D")
}

/// Query real-time per-logical-processor clocks directly via Win32 CallNtPowerInformation(ProcessorInformation).
#[cfg(windows)]
pub fn sample_live_cpu_clocks(logical_processors: usize) -> LiveCpuClocks {
    use windows::Win32::System::Power::{CallNtPowerInformation, ProcessorInformation};

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct ProcessorPowerInformation {
        number: u32,
        max_mhz: u32,
        current_mhz: u32,
        mhz_limit: u32,
        max_idle_state: u32,
        current_idle_state: u32,
    }

    let count = logical_processors.clamp(1, 256);
    let mut buf = vec![ProcessorPowerInformation::default(); count];
    let buf_size = (buf.len() * std::mem::size_of::<ProcessorPowerInformation>()) as u32;

    let status = unsafe {
        CallNtPowerInformation(
            ProcessorInformation,
            None,
            0,
            Some(buf.as_mut_ptr() as *mut _),
            buf_size,
        )
    };

    if status.is_err() {
        return LiveCpuClocks::default();
    }

    let clocks: Vec<u32> = buf.iter().map(|p| p.current_mhz).filter(|&m| m > 0).collect();
    let max_reported = buf.iter().map(|p| p.max_mhz.max(p.mhz_limit)).max().unwrap_or(0);
    let peak = clocks.iter().copied().max().unwrap_or(0);
    let avg = if clocks.is_empty() {
        0
    } else {
        (clocks.iter().map(|&c| c as u64).sum::<u64>() / clocks.len() as u64) as u32
    };

    LiveCpuClocks {
        core_clocks_mhz: clocks,
        max_reported_mhz: max_reported,
        average_mhz: avg,
        peak_mhz: peak,
    }
}

#[cfg(not(windows))]
pub fn sample_live_cpu_clocks(_logical_processors: usize) -> LiveCpuClocks {
    LiveCpuClocks::default()
}

/// Detect whether the PC is currently running on battery power (laptop unplugged).
#[cfg(windows)]
pub fn is_on_battery_power() -> bool {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

    let mut status = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut status) }.is_ok() {
        // ACLineStatus == 0 means Offline (on battery), 1 means Online (plugged in)
        return status.ACLineStatus == 0;
    }
    false
}

#[cfg(not(windows))]
pub fn is_on_battery_power() -> bool {
    false
}

/// Parse `powercfg /getactivescheme` output into (guid, name).
pub fn parse_active_power_scheme(output: &str) -> (String, String) {
    // Example: "Power Scheme GUID: 8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c  (High performance)"
    let guid = output
        .split("GUID:")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .unwrap_or("unknown")
        .to_lowercase();

    let name = output
        .find('(')
        .and_then(|start| output[start + 1..].rfind(')').map(|end| output[start + 1..start + 1 + end].trim().to_string()))
        .unwrap_or_else(|| "Unknown".to_string());

    (guid, name)
}

/// Parse AC percentage value from `powercfg /query SCHEME_CURRENT SUB_PROCESSOR PROCTHROTTLEMAX`.
pub fn parse_powercfg_ac_percent(output: &str) -> Option<u32> {
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.contains("Current AC Power Setting Index:") {
            if let Some(hex_str) = trimmed.split(':').nth(1) {
                let cleaned = hex_str.trim().trim_start_matches("0x").trim_start_matches("0X");
                if let Ok(val) = u32::from_str_radix(cleaned, 16) {
                    return Some(val);
                }
            }
        }
    }
    None
}

pub fn query_power_scheme_and_throttle() -> (String, String, Option<u32>, Option<u32>) {
    let scheme_out = run_command_silent("powercfg", &["/getactivescheme"]).unwrap_or_default();
    let (guid, name) = parse_active_power_scheme(&scheme_out);

    let max_out = run_command_silent(
        "powercfg",
        &["/query", "SCHEME_CURRENT", "SUB_PROCESSOR", "PROCTHROTTLEMAX"],
    )
    .unwrap_or_default();
    let min_out = run_command_silent(
        "powercfg",
        &["/query", "SCHEME_CURRENT", "SUB_PROCESSOR", "PROCTHROTTLEMIN"],
    )
    .unwrap_or_default();

    (
        guid,
        name,
        parse_powercfg_ac_percent(&min_out),
        parse_powercfg_ac_percent(&max_out),
    )
}

/// Read Windows Game Mode registry setting (Win11 defaults to Enabled when unset).
pub fn read_game_mode_enabled() -> bool {
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(key) = hkcu.open_subkey("Software\\Microsoft\\GameBar") {
            if let Ok(val) = key.get_value::<u32, _>("AutoGameModeEnabled") {
                return val != 0;
            }
        }
        // On Windows 11, AutoGameModeEnabled is ON by default if the registry value is absent.
        true
    }
    #[cfg(not(windows))]
    {
        true
    }
}

/// Pure analyzer for CPU frequency, power plan, throttle caps, and X3D scheduling health.
#[allow(clippy::too_many_arguments)]
pub fn analyze_cpu(
    raw: &RawCpu,
    clocks: LiveCpuClocks,
    active_guid: String,
    active_name: String,
    min_state_pct: Option<u32>,
    max_state_pct: Option<u32>,
    is_on_battery: bool,
    vcache_service_running: Option<bool>,
    game_mode_enabled: bool,
) -> CpuReport {
    let name = raw
        .name
        .clone()
        .unwrap_or_else(|| "Unknown Processor".to_string())
        .trim()
        .to_string();
    let vendor = raw
        .manufacturer
        .clone()
        .unwrap_or_else(|| "Unknown".to_string())
        .trim()
        .to_string();
    let physical_cores = raw.number_of_cores.unwrap_or(0);
    let logical_processors = raw.number_of_logical_processors.unwrap_or(physical_cores);
    let base_clock_mhz = raw.max_clock_speed.unwrap_or(0);
    let live_average_mhz = if clocks.average_mhz > 0 {
        clocks.average_mhz
    } else {
        raw.current_clock_speed.unwrap_or(base_clock_mhz)
    };
    let live_peak_mhz = if clocks.peak_mhz > 0 {
        clocks.peak_mhz
    } else {
        live_average_mhz
    };
    let max_reported_mhz = clocks.max_reported_mhz.max(base_clock_mhz);

    let is_dual_ccd_x3d = is_dual_ccd_x3d_cpu(&name);
    let is_x3d = is_x3d_cpu(&name);

    let (rec_guid, rec_name) = if is_dual_ccd_x3d {
        (GUID_BALANCED.to_string(), "Balanced (Required for Dual-CCD X3D Core Parking)".to_string())
    } else if is_on_battery {
        (GUID_BALANCED.to_string(), "Balanced".to_string())
    } else {
        // Modern Windows 11 CPPC/Thread Director works great on Balanced or High Performance,
        // only Power Saver severely throttles desktops.
        if active_guid == GUID_HIGH_PERFORMANCE || active_guid == GUID_ULTIMATE_PERFORMANCE {
            (active_guid.clone(), active_name.clone())
        } else {
            (GUID_BALANCED.to_string(), "Balanced".to_string())
        }
    };

    let mut findings = Vec::new();
    let mut status = Severity::Optimal;

    // 1. Check Processor Maximum State throttle cap (< 100%)
    if let Some(max_pct) = max_state_pct {
        if max_pct < 100 && !is_on_battery {
            status = Severity::Critical;
            findings.push(Finding {
                id: "cpu-max-state-capped".to_string(),
                severity: Severity::Critical,
                title: format!("CPU Maximum Processor State capped at {max_pct}%"),
                summary: format!(
                    "Windows Power Options limit AC maximum processor state to {max_pct}%. Setting this below 100% disables Turbo Boost / Precision Boost on most CPUs!"
                ),
                recommendation: "Set Maximum Processor State to 100% (AC) in your active power plan.".to_string(),
                impact: "Critical — restores full CPU boost frequencies (+20% to +40% performance)".to_string(),
            });
        }
    }

    // 2. Check Power Saver mode while plugged in
    if active_guid == GUID_POWER_SAVER && !is_on_battery {
        if status != Severity::Critical {
            status = Severity::Warning;
        }
        findings.push(Finding {
            id: "cpu-power-saver-ac".to_string(),
            severity: Severity::Warning,
            title: "Power Saver plan active while plugged in".to_string(),
            summary: "Windows Power Saver aggressively throttles CPU clock ramp-up and boost clocks even on AC power.".to_string(),
            recommendation: "Switch power plan to Balanced (or High Performance on non-dual-CCD-X3D desktops).".to_string(),
            impact: "High — removes artificial frequency throttling".to_string(),
        });
    }

    // 3. Dual-CCD Ryzen X3D specialist check (7900X3D, 7950X3D, 9900X3D, 9950X3D)
    if is_dual_ccd_x3d {
        if active_guid != GUID_BALANCED {
            if status == Severity::Optimal {
                status = Severity::Warning;
            }
            findings.push(Finding {
                id: "cpu-x3d-power-plan".to_string(),
                severity: Severity::Warning,
                title: format!("Dual-CCD X3D CPU running '{}' instead of Balanced", active_name),
                summary: format!(
                    "{name} has two CCDs (one with 3D V-Cache, one standard). AMD requires the Windows 'Balanced' power plan so Core Parking can keep games pinned to the 3D V-Cache CCD."
                ),
                recommendation: "Switch Windows Power Plan to 'Balanced' and ensure AMD Chipset Drivers + Game Mode are active.".to_string(),
                impact: "High — prevents cross-CCD latency spikes and unlocks full 3D V-Cache gaming FPS".to_string(),
            });
        }

        if vcache_service_running == Some(false) {
            if status == Severity::Optimal {
                status = Severity::Warning;
            }
            findings.push(Finding {
                id: "cpu-x3d-vcache-service".to_string(),
                severity: Severity::Warning,
                title: "AMD 3D V-Cache Performance Optimizer service not running".to_string(),
                summary: "The AMD 3D V-Cache Performance Optimizer driver/service is missing or stopped, which prevents optimal CCD scheduling on Dual-CCD X3D CPUs.".to_string(),
                recommendation: "Install the latest AMD Chipset Drivers from amd.com and reboot.".to_string(),
                impact: "High — enables automatic game CCD affinity".to_string(),
            });
        }
    }

    if !game_mode_enabled {
        if status == Severity::Optimal {
            status = Severity::Info;
        }
        findings.push(Finding {
            id: "cpu-game-mode-off".to_string(),
            severity: Severity::Info,
            title: "Windows Game Mode is disabled".to_string(),
            summary: "Game Mode prevents background Windows Update driver installs during games and aids core scheduling (especially critical on Ryzen X3D and Intel hybrid CPUs).".to_string(),
            recommendation: "Enable Windows Game Mode in one click from RigTune.".to_string(),
            impact: "Medium — cleaner frame times and proper CCD/P-core scheduling".to_string(),
        });
    }

    if findings.is_empty() {
        findings.push(Finding {
            id: "cpu-optimal".to_string(),
            severity: Severity::Optimal,
            title: "CPU frequency policy and power plan are optimal".to_string(),
            summary: format!(
                "{name} ({physical_cores}C/{logical_processors}T) running with '{}' plan and full 100% processor headroom.",
                active_name
            ),
            recommendation: "No CPU power or boost policy changes required.".to_string(),
            impact: "Optimal".to_string(),
        });
    }

    CpuReport {
        name,
        vendor,
        physical_cores,
        logical_processors,
        base_clock_mhz,
        live_average_mhz,
        live_peak_mhz,
        max_reported_mhz,
        core_clocks_mhz: clocks.core_clocks_mhz,
        active_power_plan_name: active_name,
        active_power_plan_guid: active_guid,
        recommended_power_plan_name: rec_name,
        recommended_power_plan_guid: rec_guid,
        processor_min_state_pct: min_state_pct,
        processor_max_state_pct: max_state_pct,
        is_on_battery,
        is_dual_ccd_x3d,
        is_x3d,
        vcache_service_running,
        game_mode_enabled,
        status,
        findings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_powercfg_outputs() {
        let out = "Power Scheme GUID: 8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c  (High performance)";
        let (guid, name) = parse_active_power_scheme(out);
        assert_eq!(guid, GUID_HIGH_PERFORMANCE);
        assert_eq!(name, "High performance");

        let q = "    Current AC Power Setting Index: 0x00000064\n    Current DC Power Setting Index: 0x00000050";
        assert_eq!(parse_powercfg_ac_percent(q), Some(100));
    }

    #[test]
    fn flags_dual_ccd_x3d_on_high_performance_plan() {
        let raw = RawCpu {
            name: Some("AMD Ryzen 9 9900X3D 12-Core Processor".into()),
            manufacturer: Some("AuthenticAMD".into()),
            number_of_cores: Some(12),
            number_of_logical_processors: Some(24),
            max_clock_speed: Some(4400),
            current_clock_speed: Some(4400),
        };
        let rep = analyze_cpu(
            &raw,
            LiveCpuClocks::default(),
            GUID_HIGH_PERFORMANCE.into(),
            "High performance".into(),
            Some(100),
            Some(100),
            false,
            Some(true),
            true,
        );
        assert!(rep.is_dual_ccd_x3d);
        assert_eq!(rep.status, Severity::Warning);
        assert_eq!(rep.recommended_power_plan_guid, GUID_BALANCED);
        assert!(rep.findings.iter().any(|f| f.id == "cpu-x3d-power-plan"));
    }

    #[test]
    fn flags_capped_max_processor_state_as_critical() {
        let raw = RawCpu {
            name: Some("Intel(R) Core(TM) i7-14700K".into()),
            manufacturer: Some("GenuineIntel".into()),
            number_of_cores: Some(20),
            number_of_logical_processors: Some(28),
            max_clock_speed: Some(3400),
            current_clock_speed: Some(3300),
        };
        let rep = analyze_cpu(
            &raw,
            LiveCpuClocks::default(),
            GUID_BALANCED.into(),
            "Balanced".into(),
            Some(5),
            Some(99),
            false,
            None,
            true,
        );
        assert_eq!(rep.status, Severity::Critical);
        assert!(rep.findings.iter().any(|f| f.id == "cpu-max-state-capped"));
    }
}
