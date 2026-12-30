pub mod appx;
pub mod bloat_finder;
pub mod cache;
pub mod startup;
pub mod tweaks;

use crate::hardware::cpu::query_power_scheme_and_throttle;
use crate::models::{
    ActionResult, BackupSnapshot, BloatFinderReport, CacheSummary, DebloatStateReport, RiskLevel,
};
use crate::safety::{append_audit_log, save_backup_snapshot, validate_windows_guid};
use crate::shell::{is_process_elevated, run_command_silent};
use chrono::Utc;

pub fn empty_debloat_state() -> DebloatStateReport {
    DebloatStateReport {
        tweaks: vec![],
        appx_packages: vec![],
        startup_items: vec![],
        cache_summary: CacheSummary {
            total_reclaimable_mb: 0.0,
            locations: vec![],
        },
        bloat_finder: BloatFinderReport {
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
    }
}

/// Scan all debloat subsystems (registry tweaks, installed Appx bloatware, Win32+Store bloat finder, startup items, temp caches).
pub fn scan_debloat_state() -> DebloatStateReport {
    let appx_handle = std::thread::spawn(appx::scan_installed_bloatware);
    let cache_handle = std::thread::spawn(cache::scan_caches);
    let footprint_handle = std::thread::spawn(bloat_finder::collect_live_footprint);

    let tweak_list = tweaks::scan_tweaks();
    let startup_items = startup::scan_startup_items();
    let win32_apps = bloat_finder::scan_win32_uninstall_registry();
    let store_apps = bloat_finder::scan_all_store_packages();

    let appx_packages = appx_handle.join().unwrap_or_default();
    let cache_summary = cache_handle.join().unwrap_or(CacheSummary {
        total_reclaimable_mb: 0.0,
        locations: vec![],
    });
    let footprint = footprint_handle.join().unwrap_or_default();
    let bloat_finder_report = bloat_finder::analyze_installed_software(
        &win32_apps,
        &store_apps,
        &footprint,
        &startup_items,
    );

    let applied_tweak_count = tweak_list.iter().filter(|t| t.is_applied).count();
    let total_tweak_count = tweak_list.len();
    let removable_bloat_count = appx_packages
        .iter()
        .filter(|p| p.risk == RiskLevel::Safe && !p.protected)
        .count();

    DebloatStateReport {
        tweaks: tweak_list,
        appx_packages,
        startup_items,
        cache_summary,
        bloat_finder: bloat_finder_report,
        applied_tweak_count,
        total_tweak_count,
        removable_bloat_count,
    }
}

/// Switch Windows active power plan GUID with strict validation and automatic rollback snapshot.
pub fn set_power_plan(target_guid: &str, dry_run: bool) -> ActionResult {
    if let Err(err) = validate_windows_guid(target_guid) {
        return ActionResult {
            success: false,
            dry_run,
            message: err.clone(),
            details: vec![],
            errors: vec![err],
            backup_id: None,
            requires_reboot: false,
            requires_admin: false,
            previous_hz: None,
        };
    }

    let (prev_guid, prev_name, _, _) = query_power_scheme_and_throttle();

    if dry_run {
        let msg = format!(
            "[Dry Run] Would switch Windows power plan from '{prev_name}' ({prev_guid}) to {target_guid}."
        );
        append_audit_log("set_power_plan", target_guid, true, true, &msg);
        return ActionResult {
            success: true,
            dry_run: true,
            message: msg,
            details: vec![format!("powercfg /setactive {target_guid}")],
            errors: vec![],
            backup_id: None,
            requires_reboot: false,
            requires_admin: false,
            previous_hz: None,
        };
    }

    let id = format!("snap-power-{}", Utc::now().format("%Y%m%d-%H%M%S"));
    let snap = BackupSnapshot {
        id: id.clone(),
        created_at: Utc::now().to_rfc3339(),
        label: format!("Power Plan Change (from {prev_name})"),
        registry_entries: vec![],
        previous_power_plan_guid: validate_windows_guid(&prev_guid).ok().map(|_| prev_guid),
        tweak_ids: vec![],
    };
    let backup_id = save_backup_snapshot(&snap).ok().map(|_| id);

    match run_command_silent("powercfg", &["/setactive", target_guid]) {
        Ok(_) => {
            let msg = format!("Switched active Windows power scheme to {target_guid}.");
            append_audit_log("set_power_plan", target_guid, false, true, &msg);
            ActionResult {
                success: true,
                dry_run: false,
                message: msg,
                details: vec![format!("Executed: powercfg /setactive {target_guid}")],
                errors: vec![],
                backup_id,
                requires_reboot: false,
                requires_admin: false,
                previous_hz: None,
            }
        }
        Err(e) => {
            let msg = format!("Failed to switch power plan: {e}");
            append_audit_log("set_power_plan", target_guid, false, false, &msg);
            ActionResult {
                success: false,
                dry_run: false,
                message: msg.clone(),
                details: vec![],
                errors: vec![msg],
                backup_id,
                requires_reboot: false,
                requires_admin: false,
                previous_hz: None,
            }
        }
    }
}

/// Restore Maximum Processor State to 100% on AC so CPU Turbo/Precision Boost works unrestricted.
pub fn fix_cpu_max_throttle(dry_run: bool) -> ActionResult {
    if dry_run {
        let msg = "[Dry Run] Would set AC Maximum Processor State to 100% on active power scheme.".to_string();
        append_audit_log("fix_cpu_throttle", "100", true, true, &msg);
        return ActionResult {
            success: true,
            dry_run: true,
            message: msg,
            details: vec![
                "powercfg /setacvalueindex SCHEME_CURRENT SUB_PROCESSOR PROCTHROTTLEMAX 100".into(),
                "powercfg /setactive SCHEME_CURRENT".into(),
            ],
            errors: vec![],
            backup_id: None,
            requires_reboot: false,
            requires_admin: false,
            previous_hz: None,
        };
    }

    let r1 = run_command_silent(
        "powercfg",
        &["/setacvalueindex", "SCHEME_CURRENT", "SUB_PROCESSOR", "PROCTHROTTLEMAX", "100"],
    );
    let r2 = run_command_silent("powercfg", &["/setactive", "SCHEME_CURRENT"]);

    match (r1, r2) {
        (Ok(_), Ok(_)) => {
            let msg = "Restored AC Maximum Processor State to 100% (Turbo/Precision Boost unlocked).".to_string();
            append_audit_log("fix_cpu_throttle", "100", false, true, &msg);
            ActionResult {
                success: true,
                dry_run: false,
                message: msg,
                details: vec!["Active power scheme updated and reloaded.".into()],
                errors: vec![],
                backup_id: None,
                requires_reboot: false,
                requires_admin: false,
                previous_hz: None,
            }
        }
        (Err(e), _) | (_, Err(e)) => {
            let msg = format!("Failed updating processor max state: {e}");
            ActionResult {
                success: false,
                dry_run: false,
                message: msg.clone(),
                details: vec![],
                errors: vec![msg],
                backup_id: None,
                requires_reboot: false,
                requires_admin: false,
                previous_hz: None,
            }
        }
    }
}

/// Enable NTFS SSD TRIM (`fsutil behavior set DisableDeleteNotify 0`).
pub fn enable_ntfs_trim(dry_run: bool) -> ActionResult {
    if dry_run {
        let msg = "[Dry Run] Would enable NTFS SSD TRIM (DisableDeleteNotify = 0).".to_string();
        append_audit_log("enable_trim", "ntfs", true, true, &msg);
        return ActionResult {
            success: true,
            dry_run: true,
            message: msg,
            details: vec!["fsutil behavior set DisableDeleteNotify 0".into()],
            errors: vec![],
            backup_id: None,
            requires_reboot: false,
            requires_admin: false,
            previous_hz: None,
        };
    }

    if !is_process_elevated() {
        let msg = "Enabling NTFS TRIM via fsutil requires Administrator privileges.".to_string();
        return ActionResult {
            success: false,
            dry_run: false,
            message: msg.clone(),
            details: vec![],
            errors: vec![msg],
            backup_id: None,
            requires_reboot: false,
            requires_admin: true,
            previous_hz: None,
        };
    }

    match run_command_silent("fsutil", &["behavior", "set", "DisableDeleteNotify", "0"]) {
        Ok(out) => {
            let msg = "Enabled NTFS SSD TRIM successfully.".to_string();
            append_audit_log("enable_trim", "ntfs", false, true, &msg);
            ActionResult {
                success: true,
                dry_run: false,
                message: msg,
                details: vec![out],
                errors: vec![],
                backup_id: None,
                requires_reboot: false,
                requires_admin: false,
                previous_hz: None,
            }
        }
        Err(e) => {
            let msg = format!("Failed enabling NTFS TRIM: {e}");
            append_audit_log("enable_trim", "ntfs", false, false, &msg);
            ActionResult {
                success: false,
                dry_run: false,
                message: msg.clone(),
                details: vec![],
                errors: vec![msg],
                backup_id: None,
                requires_reboot: false,
                requires_admin: false,
                previous_hz: None,
            }
        }
    }
}

/// Apply all tweaks belonging to a named preset ("recommended", "gaming", "privacy").
/// Explicitly reports any HKLM admin-only tweaks that were skipped when running as Standard User.
pub fn apply_preset(preset: &str, dry_run: bool) -> ActionResult {
    let elevated = is_process_elevated();
    let all_in_preset: Vec<_> = tweaks::tweak_catalog()
        .iter()
        .filter(|t| t.presets.contains(&preset))
        .collect();

    let mut runnable_ids = Vec::new();
    let mut skipped_admin_names = Vec::new();

    for t in &all_in_preset {
        if dry_run || elevated || !t.requires_admin {
            runnable_ids.push(t.id.to_string());
        } else {
            skipped_admin_names.push(t.name);
        }
    }

    if runnable_ids.is_empty() && !skipped_admin_names.is_empty() {
        let msg = format!(
            "Preset '{preset}' requires Administrator privileges for: {}.",
            skipped_admin_names.join(", ")
        );
        return ActionResult {
            success: false,
            dry_run,
            message: msg.clone(),
            details: vec![],
            errors: vec![msg],
            backup_id: None,
            requires_reboot: false,
            requires_admin: true,
            previous_hz: None,
        };
    }

    let mut res = tweaks::execute_tweaks(&runnable_ids, true, dry_run);
    if !skipped_admin_names.is_empty() {
        res.requires_admin = true;
        res.details.push(format!(
            "Skipped {} admin-only HKLM tweak(s) — relaunch as Admin to apply: {}",
            skipped_admin_names.len(),
            skipped_admin_names.join(", ")
        ));
        if res.success {
            res.message = format!(
                "{} ({} admin-only HKLM tweak(s) skipped — relaunch as Admin for full preset.)",
                res.message,
                skipped_admin_names.len()
            );
        }
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_power_plan_rejects_malformed_guid() {
        let res = set_power_plan("bad-guid && calc.exe", true);
        assert!(!res.success);
        assert!(!res.errors.is_empty());
    }
}
