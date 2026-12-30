use crate::models::{CpuReport, Finding, Severity};
use crate::shell::{run_command_silent, run_powershell};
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

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct RawCpuPerfCounter {
    pub name: Option<String>,
    pub percent_processor_performance: Option<u64>,
    pub processor_frequency: Option<u32>,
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

/// Convert `Win32_PerfFormattedData_Counters_ProcessorInformation` per-core `% Processor Performance`
/// into real effective boost MHz (captures CPPC / Intel HWP boost clocks > 100% of base clock).
pub fn compute_boost_clocks_from_perf(
    counters: &[RawCpuPerfCounter],
    base_clock_mhz: u32,
) -> Option<LiveCpuClocks> {
    let mut per_core: Vec<(u32, u32, u32)> = Vec::new(); // (group, core_idx, mhz)

    for c in counters {
        let Some(name) = c.name.as_deref() else {
            continue;
        };
        if name.contains("_Total") {
            continue;
        }
        let Some((grp_s, idx_s)) = name.split_once(',') else {
            continue;
        };
        let (Ok(grp), Ok(idx)) = (grp_s.trim().parse::<u32>(), idx_s.trim().parse::<u32>()) else {
            continue;
        };
        let pct = c.percent_processor_performance.unwrap_or(0);
        let base = c
            .processor_frequency
            .filter(|&f| f > 0)
            .unwrap_or(base_clock_mhz);
        if pct > 0 && base > 0 {
            let eff_mhz = ((base as u64 * pct) / 100).clamp(400, 9000) as u32;
            per_core.push((grp, idx, eff_mhz));
        }
    }

    if per_core.is_empty() {
        return None;
    }

    per_core.sort_by_key(|&(g, i, _)| (g, i));
    let clocks: Vec<u32> = per_core.into_iter().map(|(_, _, mhz)| mhz).collect();
    let peak = clocks.iter().copied().max().unwrap_or(0);
    let avg = (clocks.iter().map(|&c| c as u64).sum::<u64>() / clocks.len() as u64) as u32;

    Some(LiveCpuClocks {
        core_clocks_mhz: clocks,
        max_reported_mhz: peak.max(base_clock_mhz),
        average_mhz: avg,
        peak_mhz: peak,
    })
}

/// Fast live boost clock query for the 2-second Hardware & Clocks live telemetry poller.
pub fn poll_live_cpu_boost_clocks(base_clock_mhz: u32, logical_processors: usize) -> LiveCpuClocks {
    let script = r#"
@(Get-CimInstance Win32_PerfFormattedData_Counters_ProcessorInformation | ForEach-Object {
    [PSCustomObject]@{
        Name = $_.Name
        PercentProcessorPerformance = [uint64]$_.PercentProcessorPerformance
        ProcessorFrequency = [uint32]$_.ProcessorFrequency
    }
}) | ConvertTo-Json -Compress
"#;
    if let Ok(json) = run_powershell(script) {
        if let Ok(counters) = serde_json::from_str::<Vec<RawCpuPerfCounter>>(&json) {
            if let Some(boost) = compute_boost_clocks_from_perf(&counters, base_clock_mhz) {
                return boost;
            }
        }
    }
    sample_live_cpu_clocks(logical_processors)
}

/// Query per-logical-processor clocks directly via Win32 CallNtPowerInformation(ProcessorInformation)
/// (used as instant fallback if perf counters are unavailable).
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
        return status.ACLineStatus == 0;
    }
    false
}

#[cfg(not(windows))]
pub fn is_on_battery_power() -> bool {
    false
}

/// Format a Win32 GUID into lowercase canonical string `xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx`.
#[cfg(windows)]
fn format_win_guid(g: &windows::core::GUID) -> String {
    format!(
        "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        g.data1,
        g.data2,
        g.data3,
        g.data4[0],
        g.data4[1],
        g.data4[2],
        g.data4[3],
        g.data4[4],
        g.data4[5],
        g.data4[6],
        g.data4[7],
    )
}

/// Locale-independent native Win32 Power API query (`powrprof.dll`):
/// reads active power scheme GUID, friendly name, and AC Processor Min/Max State (%)
/// without parsing localized `powercfg.exe` stdout strings.
#[cfg(windows)]
fn query_power_scheme_native() -> Option<(String, String, Option<u32>, Option<u32>)> {
    use windows::core::GUID;
    use windows::Win32::Foundation::{LocalFree, ERROR_SUCCESS, HLOCAL};
    use windows::Win32::System::Power::{
        PowerGetActiveScheme, PowerReadACValueIndex, PowerReadFriendlyName,
    };

    // Standard Windows Power Policy Subgroup & Setting GUIDs:
    // SUB_PROCESSOR:   54533251-82be-4824-96c1-47b60b740d00
    // PROCTHROTTLEMIN: 893dee8e-2bef-41e0-89c6-b55d0929964c
    // PROCTHROTTLEMAX: bc5038f7-23e0-4960-96da-33abaf5935ec
    const SUB_PROCESSOR: GUID = GUID::from_u128(0x54533251_82be_4824_96c1_47b60b740d00);
    const PROCTHROTTLEMIN: GUID = GUID::from_u128(0x893dee8e_2bef_41e0_89c6_b55d0929964c);
    const PROCTHROTTLEMAX: GUID = GUID::from_u128(0xbc5038f7_23e0_4960_96da_33abaf5935ec);

    unsafe {
        let mut scheme_ptr: *mut GUID = std::ptr::null_mut();
        if PowerGetActiveScheme(None, &mut scheme_ptr) != ERROR_SUCCESS || scheme_ptr.is_null() {
            return None;
        }
        let scheme_guid = *scheme_ptr;
        let _ = LocalFree(HLOCAL(scheme_ptr as *mut _));

        let guid_str = format_win_guid(&scheme_guid);

        // Read friendly scheme name (UTF-16)
        let mut name_buf_bytes: u32 = 0;
        let _ = PowerReadFriendlyName(
            None,
            Some(&scheme_guid),
            None,
            None,
            None,
            &mut name_buf_bytes,
        );
        let friendly_name = if name_buf_bytes >= 2 {
            let mut buf = vec![0u8; name_buf_bytes as usize];
            if PowerReadFriendlyName(
                None,
                Some(&scheme_guid),
                None,
                None,
                Some(buf.as_mut_ptr()),
                &mut name_buf_bytes,
            ) == ERROR_SUCCESS
            {
                let u16s: Vec<u16> = buf
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|c| u16::from_le_bytes(*c))
                    .take_while(|&w| w != 0)
                    .collect();
                String::from_utf16_lossy(&u16s).trim().to_string()
            } else {
                known_power_plan_name(&guid_str)
            }
        } else {
            known_power_plan_name(&guid_str)
        };

        let mut min_val: u32 = 0;
        let min_pct = if PowerReadACValueIndex(
            None,
            Some(&scheme_guid),
            Some(&SUB_PROCESSOR),
            Some(&PROCTHROTTLEMIN),
            &mut min_val,
        ) == ERROR_SUCCESS
        {
            Some(min_val)
        } else {
            None
        };

        let mut max_val: u32 = 0;
        let max_pct = if PowerReadACValueIndex(
            None,
            Some(&scheme_guid),
            Some(&SUB_PROCESSOR),
            Some(&PROCTHROTTLEMAX),
            &mut max_val,
        ) == ERROR_SUCCESS
        {
            Some(max_val)
        } else {
            None
        };

        Some((guid_str, friendly_name, min_pct, max_pct))
    }
}

#[cfg(windows)]
fn known_power_plan_name(guid: &str) -> String {
    match guid {
        GUID_BALANCED => "Balanced".to_string(),
        GUID_HIGH_PERFORMANCE => "High performance".to_string(),
        GUID_POWER_SAVER => "Power saver".to_string(),
        GUID_ULTIMATE_PERFORMANCE => "Ultimate Performance".to_string(),
        _ => "Custom Power Plan".to_string(),
    }
}

/// Parse `powercfg /getactivescheme` output into (guid, name) (fallback path).
pub fn parse_active_power_scheme(output: &str) -> (String, String) {
    let guid = output
        .split("GUID:")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .unwrap_or("unknown")
        .to_lowercase();

    let name = output
        .find('(')
        .and_then(|start| {
            output[start + 1..]
                .rfind(')')
                .map(|end| output[start + 1..start + 1 + end].trim().to_string())
        })
        .unwrap_or_else(|| "Unknown".to_string());

    (guid, name)
}

/// Parse AC percentage value from `powercfg /query` (fallback path for English systems).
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
    #[cfg(windows)]
    if let Some(native) = query_power_scheme_native() {
        return native;
    }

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
        (
            GUID_BALANCED.to_string(),
            "Balanced (Required for Dual-CCD X3D Core Parking)".to_string(),
        )
    } else if is_on_battery {
        (GUID_BALANCED.to_string(), "Balanced".to_string())
    } else if active_guid == GUID_HIGH_PERFORMANCE || active_guid == GUID_ULTIMATE_PERFORMANCE {
        (active_guid.clone(), active_name.clone())
    } else {
        (GUID_BALANCED.to_string(), "Balanced".to_string())
    };

    let mut findings = Vec::new();
    let mut status = Severity::Optimal;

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
    fn computes_real_boost_clocks_above_base_from_perf_counters() {
        let counters = vec![
            RawCpuPerfCounter {
                name: Some("0,0".into()),
                percent_processor_performance: Some(121),
                processor_frequency: Some(4400),
            },
            RawCpuPerfCounter {
                name: Some("0,1".into()),
                percent_processor_performance: Some(125),
                processor_frequency: Some(4400),
            },
            RawCpuPerfCounter {
                name: Some("_Total".into()),
                percent_processor_performance: Some(123),
                processor_frequency: Some(4400),
            },
        ];
        let boost = compute_boost_clocks_from_perf(&counters, 4400).unwrap();
        assert_eq!(boost.core_clocks_mhz, vec![5324, 5500]);
        assert_eq!(boost.peak_mhz, 5500);
        assert_eq!(boost.average_mhz, 5412);
    }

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
