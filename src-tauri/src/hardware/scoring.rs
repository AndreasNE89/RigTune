use crate::models::{
    CpuReport, DebloatStateReport, DisplayReport, DriverReport, GpuReport, MemoryReport,
    Recommendation, ScoreBreakdown, Severity, StorageReport, XmpExpoStatus,
};

/// Compute transparent 0–100 category sub-scores and overall optimization score.
pub fn compute_scores(
    cpu: &CpuReport,
    memory: &MemoryReport,
    gpus: &[GpuReport],
    displays: &[DisplayReport],
    storage: &StorageReport,
    drivers: &DriverReport,
    debloat: &DebloatStateReport,
) -> ScoreBreakdown {
    // 1. Frequencies & Hardware Bandwidth Score (CPU boost/power, RAM XMP/EXPO, Display Hz, GPU PCIe)
    let mut freq: i32 = 100;
    if memory.xmp_expo_status == XmpExpoStatus::Inactive {
        freq -= 25;
    }
    if memory.dimm_count == 1 {
        freq -= 15;
    }
    if cpu.processor_max_state_pct.is_some_and(|p| p < 100) && !cpu.is_on_battery {
        freq -= 25;
    }
    if cpu.is_dual_ccd_x3d && cpu.active_power_plan_guid != crate::hardware::cpu::GUID_BALANCED {
        freq -= 14;
    } else if cpu.active_power_plan_guid == crate::hardware::cpu::GUID_POWER_SAVER && !cpu.is_on_battery {
        freq -= 18;
    }
    for d in displays {
        if d.status == Severity::Warning {
            freq -= 15;
        }
    }
    for g in gpus.iter().filter(|g| !g.is_integrated) {
        if let (Some(cw), Some(mw)) = (g.pcie_current_width, g.pcie_max_width) {
            if cw > 0 && mw > cw {
                freq -= if cw <= 4 { 20 } else { 10 };
            }
        }
    }

    // 2. Drivers & Firmware Score
    let mut drv: i32 = 100;
    drv -= (drivers.problem_count as i32) * 20;
    drv -= (drivers.outdated_count as i32) * 10;
    drv -= (drivers.aging_count as i32) * 3;
    if gpus.iter().any(|g| g.vendor == "Microsoft Basic") {
        drv -= 35;
    }

    // 3. Debloat & Privacy Score
    let safe_tweaks: Vec<_> = debloat
        .tweaks
        .iter()
        .filter(|t| t.presets.iter().any(|p| p == "recommended"))
        .collect();
    let safe_applied = safe_tweaks.iter().filter(|t| t.is_applied).count();
    let tweak_ratio = if safe_tweaks.is_empty() {
        1.0
    } else {
        safe_applied as f64 / safe_tweaks.len() as f64
    };
    let total_bloat = debloat
        .bloat_finder
        .bloat_count
        .max(debloat.removable_bloat_count);
    let bloat_penalty = (total_bloat.min(12) as f64) * 2.5;
    let debloat_score = ((55.0 + tweak_ratio * 45.0) - bloat_penalty).clamp(20.0, 100.0).round() as i32;

    // 4. System & Storage Health Score
    let mut sys: i32 = 100;
    if storage.trim_ntfs_enabled == Some(false) {
        sys -= 25;
    }
    if storage.volumes.iter().any(|v| v.status == Severity::Warning) {
        sys -= 12;
    }
    if storage.drives.iter().any(|d| d.status == Severity::Critical) {
        sys -= 35;
    } else if storage.drives.iter().any(|d| d.status == Severity::Warning) {
        sys -= 15;
    }
    if !cpu.game_mode_enabled {
        sys -= 8;
    }
    if gpus.iter().any(|g| !g.is_integrated && g.hags_enabled == Some(false)) {
        sys -= 8;
    }
    if debloat.cache_summary.total_reclaimable_mb > 2048.0 {
        sys -= 6;
    }

    let frequencies = freq.clamp(10, 100) as u8;
    let drivers_s = drv.clamp(10, 100) as u8;
    let debloat_s = debloat_score.clamp(10, 100) as u8;
    let system = sys.clamp(10, 100) as u8;

    // Weighted composite emphasizing hardware frequencies & drivers (user's core request) + debloat + system
    let overall = ((frequencies as f64 * 0.35)
        + (drivers_s as f64 * 0.25)
        + (debloat_s as f64 * 0.20)
        + (system as f64 * 0.20))
        .round()
        .clamp(0.0, 100.0) as u8;

    ScoreBreakdown {
        overall,
        frequencies,
        drivers: drivers_s,
        debloat: debloat_s,
        system,
    }
}

/// Build the ranked, actionable "Path to 100%" recommendation queue tailored to this exact PC.
pub fn build_recommendations(
    cpu: &CpuReport,
    memory: &MemoryReport,
    gpus: &[GpuReport],
    displays: &[DisplayReport],
    storage: &StorageReport,
    drivers: &DriverReport,
    debloat: &DebloatStateReport,
) -> Vec<Recommendation> {
    let mut recs = Vec::new();

    // 1. CPU max state cap
    if let Some(max_pct) = cpu.processor_max_state_pct {
        if max_pct < 100 && !cpu.is_on_battery {
            recs.push(Recommendation {
                id: "rec-cpu-max-state".into(),
                subsystem: "CPU Frequency".into(),
                severity: Severity::Critical,
                title: format!("Remove CPU {max_pct}% throttle cap"),
                detail: "Maximum Processor State is below 100%, which prevents Turbo Boost / Precision Boost from engaging.".into(),
                impact_label: "+20–40% Boost Speed".into(),
                action_type: "fix_cpu_throttle".into(),
                action_target: "100".into(),
                action_label: "Restore 100% Max State".into(),
                requires_admin: false,
                preview_command: "powercfg /setacvalueindex SCHEME_CURRENT SUB_PROCESSOR PROCTHROTTLEMAX 100 && powercfg /setactive SCHEME_CURRENT".into(),
            });
        }
    }

    // 2. RAM XMP / EXPO disabled
    if memory.xmp_expo_status == XmpExpoStatus::Inactive {
        recs.push(Recommendation {
            id: "rec-ram-xmp".into(),
            subsystem: "Memory Frequency".into(),
            severity: Severity::Warning,
            title: format!(
                "Enable {} to boost RAM from {} to {} MT/s",
                memory.bios_guide.profile_name, memory.configured_speed_mt, memory.estimated_rated_speed_mt
            ),
            detail: format!(
                "Your {} kit is running at JEDEC fallback speed. Open {} BIOS ({}) to enable Profile 1.",
                memory.ddr_generation, memory.bios_guide.brand, memory.bios_guide.bios_key
            ),
            impact_label: "+5–15% Gaming 1% Lows".into(),
            action_type: "open_bios_guide".into(),
            action_target: "memory".into(),
            action_label: format!("View {} BIOS Guide", memory.bios_guide.brand),
            requires_admin: false,
            preview_command: format!("BIOS setting: {} -> Profile 1", memory.bios_guide.profile_name),
        });
    }

    // 3. Display refresh rate below max
    for d in displays {
        if d.status == Severity::Warning {
            recs.push(Recommendation {
                id: format!("rec-display-hz-{}", d.device_name),
                subsystem: "Display Refresh".into(),
                severity: Severity::Warning,
                title: format!("Raise {} from {}Hz to {}Hz", d.friendly_name, d.current_hz, d.max_supported_hz),
                detail: format!("Native {}x{} mode supports {}Hz via Win32 Display API.", d.width, d.height, d.max_supported_hz),
                impact_label: format!("{}Hz Smoother Motion", d.max_supported_hz),
                action_type: "set_display_refresh".into(),
                action_target: format!("{}|{}", d.device_name, d.max_supported_hz),
                action_label: format!("Apply {}Hz Now", d.max_supported_hz),
                requires_admin: false,
                preview_command: format!("ChangeDisplaySettingsExW({}, {}Hz)", d.device_name, d.max_supported_hz),
            });
        }
    }

    // 4. Dual-CCD Ryzen X3D or Power Saver power plan
    if cpu.is_dual_ccd_x3d && cpu.active_power_plan_guid != crate::hardware::cpu::GUID_BALANCED {
        recs.push(Recommendation {
            id: "rec-cpu-x3d-balanced".into(),
            subsystem: "CPU Scheduling".into(),
            severity: Severity::Warning,
            title: "Switch Power Plan to Balanced for Dual-CCD X3D".into(),
            detail: format!(
                "{} is using '{}'. AMD recommends 'Balanced' so Windows Core Parking keeps games on the 3D V-Cache CCD.",
                cpu.name, cpu.active_power_plan_name
            ),
            impact_label: "Optimal X3D CCD Parking".into(),
            action_type: "set_power_plan".into(),
            action_target: crate::hardware::cpu::GUID_BALANCED.into(),
            action_label: "Switch to Balanced".into(),
            requires_admin: false,
            preview_command: format!("powercfg /setactive {}", crate::hardware::cpu::GUID_BALANCED),
        });
    } else if cpu.active_power_plan_guid == crate::hardware::cpu::GUID_POWER_SAVER && !cpu.is_on_battery {
        recs.push(Recommendation {
            id: "rec-cpu-leave-powersaver".into(),
            subsystem: "CPU Power".into(),
            severity: Severity::Warning,
            title: "Exit Power Saver plan while on AC power".into(),
            detail: "Power Saver limits CPU frequency scaling while plugged in.".into(),
            impact_label: "Full Boost Clocks".into(),
            action_type: "set_power_plan".into(),
            action_target: crate::hardware::cpu::GUID_BALANCED.into(),
            action_label: "Switch to Balanced".into(),
            requires_admin: false,
            preview_command: format!("powercfg /setactive {}", crate::hardware::cpu::GUID_BALANCED),
        });
    }

    // 5. GPU PCIe lane width bottleneck
    for g in gpus.iter().filter(|g| !g.is_integrated) {
        if let (Some(cw), Some(mw)) = (g.pcie_current_width, g.pcie_max_width) {
            if cw > 0 && mw > cw {
                recs.push(Recommendation {
                    id: format!("rec-gpu-pcie-{}", g.vendor.to_lowercase()),
                    subsystem: "GPU PCIe Bus".into(),
                    severity: if cw <= 4 { Severity::Critical } else { Severity::Warning },
                    title: format!("{} linked at PCIe x{} instead of x{}", g.name, cw, mw),
                    detail: "Check motherboard M.2 lane-sharing slots or GPU seating in the primary x16 slot to unlock all 16 PCIe lanes.".into(),
                    impact_label: format!("x{cw} to x{mw} Bus Bandwidth"),
                    action_type: "navigate".into(),
                    action_target: "hardware".into(),
                    action_label: "Inspect PCIe Details".into(),
                    requires_admin: false,
                    preview_command: "Hardware advisory — check M.2 slot lane sharing in motherboard manual".into(),
                });
            }
        }
    }

    // 6. Device Manager error devices
    if drivers.problem_count > 0 {
        recs.push(Recommendation {
            id: "rec-driver-problems".into(),
            subsystem: "Drivers".into(),
            severity: Severity::Critical,
            title: format!("Fix {} broken/missing hardware driver(s)", drivers.problem_count),
            detail: "Device Manager reports hardware components with error codes or missing drivers.".into(),
            impact_label: "System Stability".into(),
            action_type: "navigate".into(),
            action_target: "drivers".into(),
            action_label: "Review Problem Devices".into(),
            requires_admin: false,
            preview_command: "Open Drivers & Firmware view to inspect error codes and vendor links".into(),
        });
    }

    // 7. SSD TRIM disabled
    if storage.trim_ntfs_enabled == Some(false) {
        recs.push(Recommendation {
            id: "rec-storage-trim".into(),
            subsystem: "Storage".into(),
            severity: Severity::Critical,
            title: "Enable NTFS SSD TRIM".into(),
            detail: "TRIM is currently disabled, which degrades SSD sustained write performance and lifespan.".into(),
            impact_label: "SSD Speed & Longevity".into(),
            action_type: "enable_trim".into(),
            action_target: "ntfs".into(),
            action_label: "Enable TRIM".into(),
            requires_admin: true,
            preview_command: "fsutil behavior set DisableDeleteNotify 0".into(),
        });
    }

    // 8. Outdated drivers
    if drivers.outdated_count > 0 {
        recs.push(Recommendation {
            id: "rec-drivers-outdated".into(),
            subsystem: "Drivers".into(),
            severity: Severity::Warning,
            title: format!("Update {} outdated core driver/firmware item(s)", drivers.outdated_count),
            detail: "Run the Windows Update driver scan or download directly from official vendor portals.".into(),
            impact_label: "Driver Freshness".into(),
            action_type: "navigate".into(),
            action_target: "drivers".into(),
            action_label: "Open Drivers Tab".into(),
            requires_admin: false,
            preview_command: "Scan Microsoft.Update.Session for Driver updates".into(),
        });
    }

    // 9. Recommended safe Windows debloat tweaks not yet applied
    let pending_safe_tweaks: Vec<&str> = debloat
        .tweaks
        .iter()
        .filter(|t| !t.is_applied && t.presets.iter().any(|p| p == "recommended"))
        .map(|t| t.id.as_str())
        .collect();
    if !pending_safe_tweaks.is_empty() {
        recs.push(Recommendation {
            id: "rec-debloat-recommended".into(),
            subsystem: "Windows Debloat".into(),
            severity: Severity::Info,
            title: format!("Apply {} safe privacy & debloat optimization(s)", pending_safe_tweaks.len()),
            detail: "Disables Windows ads, Start Menu Bing clutter, advertising ID, and background telemetry with automatic rollback backup.".into(),
            impact_label: "Cleaner, Faster Windows".into(),
            action_type: "apply_preset".into(),
            action_target: "recommended".into(),
            action_label: "Apply Safe Preset".into(),
            requires_admin: false,
            preview_command: format!("Apply {} reversible registry tweaks (creates JSON backup first)", pending_safe_tweaks.len()),
        });
    }

    // 10. Bloat Software Finder (Win32 + Store bloatware)
    let total_bloat = debloat
        .bloat_finder
        .bloat_count
        .max(debloat.removable_bloat_count);
    if total_bloat > 0 {
        recs.push(Recommendation {
            id: "rec-bloat-software".into(),
            subsystem: "Bloat Finder".into(),
            severity: Severity::Info,
            title: format!("Review {total_bloat} detected bloat software item(s)"),
            detail: format!(
                "{} bloat and {} heavy background app(s) found across Win32 & Microsoft Store (drivers, runtimes, and core Windows apps stay protected).",
                debloat.bloat_finder.bloat_count, debloat.bloat_finder.heavy_background_count
            ),
            impact_label: "Less Background Overhead".into(),
            action_type: "navigate".into(),
            action_target: "bloat-finder".into(),
            action_label: "Open Bloat Finder".into(),
            requires_admin: false,
            preview_command: "Open Bloat Finder to inspect scores, running services, and safe uninstallers".into(),
        });
    }

    // 11. Reclaimable temp caches (> 500 MB)
    if debloat.cache_summary.total_reclaimable_mb >= 500.0 {
        recs.push(Recommendation {
            id: "rec-clean-cache".into(),
            subsystem: "Storage Cleanup".into(),
            severity: Severity::Info,
            title: format!(
                "Reclaim {:.0} MB of temporary & cache files",
                debloat.cache_summary.total_reclaimable_mb
            ),
            detail: "Safe cleanup of temporary folders and stale local crash dumps.".into(),
            impact_label: format!("{:.1} GB Free Space", debloat.cache_summary.total_reclaimable_mb / 1024.0),
            action_type: "clean_cache".into(),
            action_target: "safe".into(),
            action_label: "Clean Temp Caches".into(),
            requires_admin: false,
            preview_command: "Remove stale files in %TEMP% and local crash dumps".into(),
        });
    }

    recs.sort_by_key(|r| match r.severity {
        Severity::Critical => 0,
        Severity::Warning => 1,
        Severity::Info => 2,
        Severity::Optimal => 3,
    });

    recs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::cpu::{analyze_cpu, LiveCpuClocks, RawCpu, GUID_BALANCED};
    use crate::hardware::memory::{analyze_memory, RawDimm};
    use crate::models::{CacheSummary, DriverReport, StorageReport};

    #[test]
    fn high_score_for_clean_optimal_system() {
        let cpu = analyze_cpu(
            &RawCpu {
                name: Some("AMD Ryzen 9 9900X3D".into()),
                manufacturer: Some("AuthenticAMD".into()),
                number_of_cores: Some(12),
                number_of_logical_processors: Some(24),
                max_clock_speed: Some(4400),
                current_clock_speed: Some(4400),
            },
            LiveCpuClocks::default(),
            GUID_BALANCED.into(),
            "Balanced".into(),
            Some(5),
            Some(100),
            false,
            Some(true),
            true,
        );
        let mem = analyze_memory(
            &[
                RawDimm {
                    manufacturer: Some("Kingston".into()),
                    part_number: Some("KF560C36-16".into()),
                    capacity: Some(17179869184),
                    speed: Some(4800),
                    configured_clock_speed: Some(6000),
                    smbios_memory_type: Some(34),
                    device_locator: Some("DIMM_A2".into()),
                    bank_label: Some("P0 CHANNEL A".into()),
                },
                RawDimm {
                    manufacturer: Some("Kingston".into()),
                    part_number: Some("KF560C36-16".into()),
                    capacity: Some(17179869184),
                    speed: Some(4800),
                    configured_clock_speed: Some(6000),
                    smbios_memory_type: Some(34),
                    device_locator: Some("DIMM_B2".into()),
                    bank_label: Some("P0 CHANNEL B".into()),
                },
            ],
            "ASUS",
            "AuthenticAMD",
        );
        let storage = StorageReport {
            drives: vec![],
            volumes: vec![],
            trim_ntfs_enabled: Some(true),
            trim_refs_enabled: Some(true),
            status: Severity::Optimal,
            findings: vec![],
        };
        let drivers = DriverReport {
            total_signed_drivers: 120,
            problem_devices: vec![],
            critical_drivers: vec![],
            outdated_count: 0,
            aging_count: 0,
            problem_count: 0,
            vendor_links: vec![],
            status: Severity::Optimal,
            findings: vec![],
        };
        let debloat = DebloatStateReport {
            tweaks: vec![],
            appx_packages: vec![],
            startup_items: vec![],
            cache_summary: CacheSummary {
                total_reclaimable_mb: 50.0,
                locations: vec![],
            },
            bloat_finder: crate::models::BloatFinderReport {
                scanned_at: String::new(),
                total_installed: 0,
                bloat_count: 0,
                heavy_background_count: 0,
                reclaimable_bloat_mb: 0.0,
                bloat_background_ram_mb: 0.0,
                items: vec![],
            },
            applied_tweak_count: 0,
            total_tweak_count: 0,
            removable_bloat_count: 0,
        };

        let scores = compute_scores(&cpu, &mem, &[], &[], &storage, &drivers, &debloat);
        assert_eq!(scores.overall, 100);
        assert_eq!(scores.frequencies, 100);
        assert_eq!(scores.drivers, 100);
    }
}
