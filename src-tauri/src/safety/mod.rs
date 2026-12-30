use crate::models::{
    ActionResult, AuditLogEntry, BackupSnapshot, RegistryBackupEntry, SystemScanReport,
};
use crate::shell::{is_process_elevated, run_command_silent, run_powershell};
use chrono::Utc;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

pub fn rigtune_data_dir() -> PathBuf {
    let mut candidates = Vec::new();
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        candidates.push(PathBuf::from(local).join("RigTune"));
    }
    candidates.push(std::env::temp_dir().join("RigTune"));
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            candidates.push(parent.join("rigtune-data"));
        }
    }

    for dir in &candidates {
        if fs::create_dir_all(dir).is_ok() {
            let probe = dir.join(".probe");
            if fs::write(&probe, b"ok").is_ok() {
                let _ = fs::remove_file(&probe);
                return dir.clone();
            }
        }
    }
    candidates.into_iter().last().unwrap_or_else(std::env::temp_dir)
}

pub fn backups_dir() -> PathBuf {
    let dir = rigtune_data_dir().join("backups");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn audit_log_path() -> PathBuf {
    rigtune_data_dir().join("audit.jsonl")
}

pub fn append_audit_log(action: &str, target: &str, dry_run: bool, success: bool, summary: &str) {
    let entry = AuditLogEntry {
        timestamp: Utc::now().to_rfc3339(),
        action: action.to_string(),
        target: target.to_string(),
        dry_run,
        success,
        summary: summary.to_string(),
    };
    if let Ok(line) = serde_json::to_string(&entry) {
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(audit_log_path())
        {
            let _ = writeln!(file, "{line}");
        }
    }
}

pub fn read_audit_log(limit: usize) -> Vec<AuditLogEntry> {
    let Ok(content) = fs::read_to_string(audit_log_path()) else {
        return Vec::new();
    };
    let mut entries: Vec<AuditLogEntry> = content
        .lines()
        .filter_map(|line| serde_json::from_str::<AuditLogEntry>(line).ok())
        .collect();
    entries.reverse();
    entries.truncate(limit);
    entries
}

pub fn save_backup_snapshot(snapshot: &BackupSnapshot) -> Result<PathBuf, String> {
    let path = backups_dir().join(format!("{}.json", snapshot.id));
    let json = serde_json::to_string_pretty(snapshot)
        .map_err(|e| format!("Failed to serialize backup snapshot: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("Failed to write backup snapshot: {e}"))?;
    Ok(path)
}

pub fn list_backup_snapshots() -> Vec<BackupSnapshot> {
    let Ok(entries) = fs::read_dir(backups_dir()) else {
        return Vec::new();
    };
    let mut snapshots = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) == Some("json") {
            if let Ok(content) = fs::read_to_string(&path) {
                if let Ok(snap) = serde_json::from_str::<BackupSnapshot>(&content) {
                    snapshots.push(snap);
                }
            }
        }
    }
    snapshots.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    snapshots
}

/// Read the current Windows Registry value (if any) into a rollback backup entry.
#[cfg(windows)]
pub fn capture_registry_entry(hive: &str, subkey: &str, value_name: &str) -> RegistryBackupEntry {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, REG_DWORD, REG_SZ};
    use winreg::RegKey;

    let root = match hive {
        "HKLM" => RegKey::predef(HKEY_LOCAL_MACHINE),
        _ => RegKey::predef(HKEY_CURRENT_USER),
    };

    if let Ok(key) = root.open_subkey(subkey) {
        if let Ok(raw_val) = key.get_raw_value(value_name) {
            match raw_val.vtype {
                REG_DWORD => {
                    let dword = key.get_value::<u32, _>(value_name).ok();
                    return RegistryBackupEntry {
                        hive: hive.to_string(),
                        subkey: subkey.to_string(),
                        value_name: value_name.to_string(),
                        existed: true,
                        value_type: Some("DWORD".to_string()),
                        dword_value: dword,
                        string_value: None,
                    };
                }
                REG_SZ => {
                    let s = key.get_value::<String, _>(value_name).ok();
                    return RegistryBackupEntry {
                        hive: hive.to_string(),
                        subkey: subkey.to_string(),
                        value_name: value_name.to_string(),
                        existed: true,
                        value_type: Some("SZ".to_string()),
                        dword_value: None,
                        string_value: s,
                    };
                }
                _ => {
                    let s = key.get_value::<String, _>(value_name).ok();
                    return RegistryBackupEntry {
                        hive: hive.to_string(),
                        subkey: subkey.to_string(),
                        value_name: value_name.to_string(),
                        existed: true,
                        value_type: Some("SZ".to_string()),
                        dword_value: None,
                        string_value: s,
                    };
                }
            }
        }
    }

    RegistryBackupEntry {
        hive: hive.to_string(),
        subkey: subkey.to_string(),
        value_name: value_name.to_string(),
        existed: false,
        value_type: None,
        dword_value: None,
        string_value: None,
    }
}

#[cfg(not(windows))]
pub fn capture_registry_entry(hive: &str, subkey: &str, value_name: &str) -> RegistryBackupEntry {
    RegistryBackupEntry {
        hive: hive.to_string(),
        subkey: subkey.to_string(),
        value_name: value_name.to_string(),
        existed: false,
        value_type: None,
        dword_value: None,
        string_value: None,
    }
}

/// Validate that a snapshot identifier is a safe single-segment filename token
/// (`[A-Za-z0-9_-]`, 1..=64 chars) to prevent path traversal via IPC.
pub fn validate_snapshot_id(snapshot_id: &str) -> Result<(), String> {
    if snapshot_id.is_empty() || snapshot_id.len() > 64 {
        return Err("Invalid backup snapshot identifier length.".to_string());
    }
    if !snapshot_id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err("Invalid backup snapshot identifier characters.".to_string());
    }
    Ok(())
}

/// Validate standard Windows GUID format `xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx`.
pub fn validate_windows_guid(guid: &str) -> Result<(), String> {
    let parts: Vec<&str> = guid.split('-').collect();
    let expected_lens = [8, 4, 4, 4, 12];
    if parts.len() != 5 {
        return Err(format!("Invalid Windows GUID format: '{guid}'."));
    }
    for (part, expected) in parts.iter().zip(expected_lens.iter()) {
        if part.len() != *expected || !part.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(format!("Invalid Windows GUID format: '{guid}'."));
        }
    }
    Ok(())
}

/// Restore a previously saved JSON backup snapshot (registry entries + power plan).
pub fn rollback_snapshot(snapshot_id: &str, dry_run: bool) -> ActionResult {
    if let Err(err) = validate_snapshot_id(snapshot_id) {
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

    let base_dir = backups_dir();
    let path = base_dir.join(format!("{snapshot_id}.json"));
    if let (Ok(canon_base), Ok(canon_path)) = (fs::canonicalize(&base_dir), fs::canonicalize(&path)) {
        if !canon_path.starts_with(&canon_base) {
            let err = "Blocked path traversal outside backups directory.".to_string();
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
    }

    let Ok(content) = fs::read_to_string(&path) else {
        return ActionResult {
            success: false,
            dry_run,
            message: format!("Backup snapshot '{snapshot_id}' not found."),
            details: vec![],
            errors: vec![format!("Missing snapshot file: {snapshot_id}.json")],
            backup_id: None,
            requires_reboot: false,
            requires_admin: false,
            previous_hz: None,
        };
    };

    let Ok(snap) = serde_json::from_str::<BackupSnapshot>(&content) else {
        return ActionResult {
            success: false,
            dry_run,
            message: "Failed to parse backup snapshot JSON.".to_string(),
            details: vec![],
            errors: vec!["Backup JSON is malformed.".to_string()],
            backup_id: None,
            requires_reboot: false,
            requires_admin: false,
            previous_hz: None,
        };
    };

    let needs_admin = snap.registry_entries.iter().any(|e| e.hive == "HKLM");
    if needs_admin && !dry_run && !is_process_elevated() {
        return ActionResult {
            success: false,
            dry_run,
            message: "This backup includes HKLM system registry keys. Relaunch RigTune as Administrator to roll it back.".to_string(),
            details: vec![],
            errors: vec!["Administrator privileges required for HKLM rollback.".to_string()],
            backup_id: Some(snap.id),
            requires_reboot: false,
            requires_admin: true,
            previous_hz: None,
        };
    }

    let mut details = Vec::new();
    let mut errors = Vec::new();

    for entry in &snap.registry_entries {
        if dry_run {
            let desc = if entry.existed {
                format!(
                    "[Dry Run] Restore {}\\{}\\{} -> {:?}",
                    entry.hive,
                    entry.subkey,
                    entry.value_name,
                    entry
                        .dword_value
                        .map(|d| d.to_string())
                        .or_else(|| entry.string_value.clone())
                )
            } else {
                format!(
                    "[Dry Run] Delete {}\\{}\\{} (did not exist before change)",
                    entry.hive, entry.subkey, entry.value_name
                )
            };
            details.push(desc);
        } else {
            match restore_registry_entry(entry) {
                Ok(msg) => details.push(msg),
                Err(e) => errors.push(e),
            }
        }
    }

    if let Some(guid) = &snap.previous_power_plan_guid {
        if let Err(e) = validate_windows_guid(guid) {
            errors.push(e);
        } else if dry_run {
            details.push(format!("[Dry Run] Restore power scheme GUID {guid}"));
        } else {
            match run_command_silent("powercfg", &["/setactive", guid]) {
                Ok(_) => details.push(format!("Restored Windows power scheme {guid}")),
                Err(e) => errors.push(format!("Failed to restore power scheme {guid}: {e}")),
            }
        }
    }

    let success = errors.is_empty();
    let message = if success {
        if dry_run {
            format!("[Dry Run] Verified rollback plan for '{}' ({} operations).", snap.label, details.len())
        } else {
            format!("Successfully rolled back '{}' ({} settings restored).", snap.label, details.len())
        }
    } else {
        format!(
            "Rollback of '{}' completed with {} error(s).",
            snap.label,
            errors.len()
        )
    };

    append_audit_log("rollback_snapshot", &snap.id, dry_run, success, &message);

    ActionResult {
        success,
        dry_run,
        message,
        details,
        errors,
        backup_id: Some(snap.id),
        requires_reboot: needs_admin,
        requires_admin: false,
        previous_hz: None,
    }
}

#[cfg(windows)]
fn restore_registry_entry(entry: &RegistryBackupEntry) -> Result<String, String> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_SET_VALUE};
    use winreg::RegKey;

    let root = match entry.hive.as_str() {
        "HKLM" => RegKey::predef(HKEY_LOCAL_MACHINE),
        _ => RegKey::predef(HKEY_CURRENT_USER),
    };

    if entry.existed {
        let (key, _) = root
            .create_subkey(&entry.subkey)
            .map_err(|e| format!("Cannot open {}\\{}: {e}", entry.hive, entry.subkey))?;
        match entry.value_type.as_deref() {
            Some("DWORD") => {
                if let Some(v) = entry.dword_value {
                    key.set_value(&entry.value_name, &v)
                        .map_err(|e| format!("Failed restoring DWORD {}: {e}", entry.value_name))?;
                    return Ok(format!(
                        "Restored {}\\{}\\{} = {v}",
                        entry.hive, entry.subkey, entry.value_name
                    ));
                }
            }
            _ => {
                if let Some(s) = &entry.string_value {
                    key.set_value(&entry.value_name, s)
                        .map_err(|e| format!("Failed restoring SZ {}: {e}", entry.value_name))?;
                    return Ok(format!(
                        "Restored {}\\{}\\{} = \"{s}\"",
                        entry.hive, entry.subkey, entry.value_name
                    ));
                }
            }
        }
    } else if let Ok(key) = root.open_subkey_with_flags(&entry.subkey, KEY_SET_VALUE) {
        let _ = key.delete_value(&entry.value_name);
        return Ok(format!(
            "Removed {}\\{}\\{} (restored to absent)",
            entry.hive, entry.subkey, entry.value_name
        ));
    }

    Ok(format!(
        "No change needed for {}\\{}\\{}",
        entry.hive, entry.subkey, entry.value_name
    ))
}

#[cfg(not(windows))]
fn restore_registry_entry(entry: &RegistryBackupEntry) -> Result<String, String> {
    Ok(format!("Skipped non-Windows registry entry {}", entry.value_name))
}

/// Create a Windows System Restore Point (requires Administrator).
pub fn create_windows_restore_point(description: &str, dry_run: bool) -> ActionResult {
    let safe_desc = if description.trim().is_empty() {
        "RigTune Pre-Optimization Checkpoint"
    } else {
        description.trim()
    };

    if dry_run {
        let msg = format!("[Dry Run] Would create Windows System Restore Point: '{safe_desc}'.");
        append_audit_log("create_restore_point", safe_desc, true, true, &msg);
        return ActionResult {
            success: true,
            dry_run: true,
            message: msg,
            details: vec![format!("Checkpoint-Computer -Description '{}' -RestorePointType MODIFY_SETTINGS", safe_desc)],
            errors: vec![],
            backup_id: None,
            requires_reboot: false,
            requires_admin: false,
            previous_hz: None,
        };
    }

    if !is_process_elevated() {
        return ActionResult {
            success: false,
            dry_run: false,
            message: "Creating a Windows System Restore Point requires Administrator privileges.".to_string(),
            details: vec![],
            errors: vec!["Click 'Relaunch as Admin' in the sidebar to create a System Restore Point.".to_string()],
            backup_id: None,
            requires_reboot: false,
            requires_admin: true,
            previous_hz: None,
        };
    }

    let script = format!(
        "Enable-ComputerRestore -Drive $env:SystemDrive -ErrorAction SilentlyContinue; Checkpoint-Computer -Description {} -RestorePointType MODIFY_SETTINGS -ErrorAction Stop; 'OK'",
        crate::shell::ps_single_quote(safe_desc)
    );
    match run_powershell(&script) {
        Ok(_) => {
            let msg = format!("Windows System Restore Point '{safe_desc}' created successfully.");
            append_audit_log("create_restore_point", safe_desc, false, true, &msg);
            ActionResult {
                success: true,
                dry_run: false,
                message: msg,
                details: vec!["Restore point registered with Windows System Protection.".to_string()],
                errors: vec![],
                backup_id: None,
                requires_reboot: false,
                requires_admin: false,
                previous_hz: None,
            }
        }
        Err(e) => {
            let msg = format!("Could not create System Restore Point: {e}");
            append_audit_log("create_restore_point", safe_desc, false, false, &msg);
            ActionResult {
                success: false,
                dry_run: false,
                message: msg.clone(),
                details: vec![
                    "Note: Windows limits creating more than one Restore Point every 24 hours by default, and System Protection must be enabled on C:.".to_string(),
                ],
                errors: vec![msg],
                backup_id: None,
                requires_reboot: false,
                requires_admin: false,
                previous_hz: None,
            }
        }
    }
}

/// Format a crisp Markdown diagnostic report for sharing or saving.
pub fn format_markdown_report(report: &SystemScanReport) -> String {
    let mut out = String::new();
    out.push_str("# RigTune System Optimization Report\n\n");
    out.push_str(&format!("- **Scanned:** {}\n", report.scanned_at));
    out.push_str(&format!("- **OS:** {} ({}, {})\n", report.os_name, report.os_build, report.architecture));
    out.push_str(&format!(
        "- **Motherboard:** {} {} (BIOS {} / {})\n",
        report.motherboard.manufacturer,
        report.motherboard.product,
        report.motherboard.bios_version,
        report.motherboard.bios_date.as_deref().unwrap_or("Unknown")
    ));
    out.push_str(&format!(
        "- **Overall Score:** **{}/100** (Frequencies: {}, Drivers: {}, Debloat: {}, System: {})\n\n",
        report.scores.overall,
        report.scores.frequencies,
        report.scores.drivers,
        report.scores.debloat,
        report.scores.system
    ));

    out.push_str("## Hardware & Frequency Summary\n\n");
    out.push_str(&format!(
        "- **CPU:** {} ({}C/{}T) — Base {} MHz, Live Avg {} MHz, Power Plan: `{}`\n",
        report.cpu.name,
        report.cpu.physical_cores,
        report.cpu.logical_processors,
        report.cpu.base_clock_mhz,
        report.cpu.live_average_mhz,
        report.cpu.active_power_plan_name
    ));
    out.push_str(&format!(
        "- **Memory:** {:.1} GB {} — Running **{} MT/s** (Rated: {} MT/s, XMP/EXPO: {:?}, Channels: {:?})\n",
        report.memory.total_gb,
        report.memory.ddr_generation,
        report.memory.configured_speed_mt,
        report.memory.estimated_rated_speed_mt,
        report.memory.xmp_expo_status,
        report.memory.channel_mode
    ));
    for g in &report.gpus {
        let pcie = match (g.pcie_current_gen, g.pcie_current_width, g.pcie_max_width) {
            (Some(gen), Some(cw), Some(mw)) => format!("PCIe {}.0 x{}/x{}", gen, cw, mw),
            _ => "PCIe N/A".into(),
        };
        out.push_str(&format!(
            "- **GPU:** {} ({} MB VRAM) — Driver `{}`, {}\n",
            g.name, g.vram_mb, g.driver_version_friendly, pcie
        ));
    }
    for d in &report.displays {
        out.push_str(&format!(
            "- **Display:** {} — {}x{} @ **{}Hz** (Max {}Hz)\n",
            d.friendly_name, d.width, d.height, d.current_hz, d.max_supported_hz
        ));
    }

    out.push_str("\n## Bloat Software Finder\n\n");
    out.push_str(&format!(
        "- **Scanned Apps:** {} total ({} detected bloat, {} heavy background)\n",
        report.debloat.bloat_finder.total_installed,
        report.debloat.bloat_finder.bloat_count,
        report.debloat.bloat_finder.heavy_background_count
    ));
    out.push_str(&format!(
        "- **Footprint:** {:.1} MB bloat disk · {:.1} MB active background RAM\n",
        report.debloat.bloat_finder.reclaimable_bloat_mb,
        report.debloat.bloat_finder.bloat_background_ram_mb
    ));
    for item in report
        .debloat
        .bloat_finder
        .items
        .iter()
        .filter(|i| i.classification == crate::models::BloatClassification::Bloat)
        .take(10)
    {
        out.push_str(&format!(
            "- **{}** ({:?} · {}, score {}/100) — {}\n",
            item.name,
            item.source,
            item.category,
            item.bloat_score,
            item.reasons.join("; ")
        ));
    }

    out.push_str("\n## Priority Recommendations\n\n");
    if report.recommendations.is_empty() {
        out.push_str("All hardware frequencies, drivers, and system checks are optimal!\n");
    } else {
        for r in &report.recommendations {
            out.push_str(&format!(
                "- **[{:?}] {}** ({}) — {}\n",
                r.severity, r.title, r.subsystem, r.detail
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_path_traversal_snapshot_ids() {
        assert!(validate_snapshot_id("snap-20261230-140552").is_ok());
        assert!(validate_snapshot_id("../secret").is_err());
        assert!(validate_snapshot_id("..\\secret").is_err());
        assert!(validate_snapshot_id("foo/bar").is_err());
        assert!(validate_snapshot_id("").is_err());
        let res = rollback_snapshot("../evil", true);
        assert!(!res.success);
        assert!(!res.errors.is_empty());
    }

    #[test]
    fn validates_windows_guid_format() {
        assert!(validate_windows_guid("381b4222-f694-41f0-9685-ff5bb260df2e").is_ok());
        assert!(validate_windows_guid("381b4222-f694-41f0-9685-ff5bb260df2e /delete").is_err());
        assert!(validate_windows_guid("not-a-guid").is_err());
    }

    #[test]
    fn serializes_and_deserializes_backup_snapshot() {
        let snap = BackupSnapshot {
            id: "snap-test-1".into(),
            created_at: "2026-12-30T12:00:00Z".into(),
            label: "Safe Debloat Preset".into(),
            registry_entries: vec![RegistryBackupEntry {
                hive: "HKCU".into(),
                subkey: "Software\\Microsoft\\Windows\\CurrentVersion\\AdvertisingInfo".into(),
                value_name: "Enabled".into(),
                existed: true,
                value_type: Some("DWORD".into()),
                dword_value: Some(1),
                string_value: None,
            }],
            previous_power_plan_guid: None,
            tweak_ids: vec!["disable_advertising_id".into()],
        };
        let json = serde_json::to_string(&snap).unwrap();
        let back: BackupSnapshot = serde_json::from_str(&json).unwrap();
        assert_eq!(back.id, "snap-test-1");
        assert_eq!(back.registry_entries.len(), 1);
        assert_eq!(back.registry_entries[0].dword_value, Some(1));
    }
}
