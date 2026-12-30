use crate::models::{ActionResult, StartupItem};
use crate::safety::append_audit_log;
use crate::shell::is_process_elevated;

#[cfg(windows)]
fn read_startup_approved_state(hive: winreg::HKEY, subkey: &str, name: &str) -> bool {
    use winreg::RegKey;
    let root = RegKey::predef(hive);
    let Ok(key) = root.open_subkey(subkey) else {
        return true;
    };
    let Ok(raw) = key.get_raw_value(name) else {
        return true;
    };
    // Windows StartupApproved binary blob: first byte 0x02 / 0x06 = enabled, 0x03 / 0x07 = disabled
    if let Some(&first) = raw.bytes.first() {
        return (first & 0x01) == 0;
    }
    true
}

fn estimate_startup_impact(name: &str, command: &str) -> String {
    let combined = format!("{} {}", name.to_lowercase(), command.to_lowercase());
    if combined.contains("securityhealth") || combined.contains("defender") {
        return "System Security".into();
    }
    if combined.contains("steam")
        || combined.contains("discord")
        || combined.contains("teams")
        || combined.contains("onedrive")
        || combined.contains("epicgames")
        || combined.contains("adobe")
        || combined.contains("spotify")
        || combined.contains("chrome")
        || combined.contains("edge")
    {
        "High".into()
    } else if combined.contains("update") || combined.contains("helper") || combined.contains("tray") {
        "Medium".into()
    } else {
        "Low".into()
    }
}

/// Scan HKCU and HKLM Run startup registry entries without modifying anything.
#[cfg(windows)]
pub fn scan_startup_items() -> Vec<StartupItem> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;

    let mut items = Vec::new();

    let sources = [
        (
            HKEY_CURRENT_USER,
            "HKCU",
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
            "Current User",
            false,
        ),
        (
            HKEY_LOCAL_MACHINE,
            "HKLM",
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run",
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
            "All Users (Machine)",
            true,
        ),
    ];

    for (hive, hive_name, run_key, approved_key, scope, requires_admin) in sources {
        let root = RegKey::predef(hive);
        if let Ok(key) = root.open_subkey(run_key) {
            for (name, val) in key.enum_values().flatten() {
                let command = val.to_string();
                let enabled = read_startup_approved_state(hive, approved_key, &name);
                let impact = estimate_startup_impact(&name, &command);
                items.push(StartupItem {
                    id: format!("{hive_name}::{name}"),
                    name,
                    command,
                    location: format!("{hive_name}\\{run_key}"),
                    scope: scope.to_string(),
                    enabled,
                    impact,
                    requires_admin,
                });
            }
        }
    }

    items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    items
}

#[cfg(not(windows))]
pub fn scan_startup_items() -> Vec<StartupItem> {
    Vec::new()
}

/// Safely enable or disable a Windows startup entry via StartupApproved\Run
/// (non-destructive: identical to Windows Task Manager -> Startup Apps).
#[cfg(windows)]
pub fn toggle_startup_item(item_id: &str, enable: bool, dry_run: bool) -> ActionResult {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, REG_BINARY};
    use winreg::{RegKey, RegValue};

    let Some((hive_name, name)) = item_id.split_once("::") else {
        let msg = format!("Invalid startup item identifier: {item_id}");
        return ActionResult {
            success: false,
            dry_run,
            message: msg.clone(),
            details: vec![],
            errors: vec![msg],
            backup_id: None,
            requires_reboot: false,
            requires_admin: false,
            previous_hz: None,
        };
    };

    let requires_admin = hive_name == "HKLM";
    if requires_admin && !dry_run && !is_process_elevated() {
        let msg = "Changing machine-wide (HKLM) startup entries requires Administrator privileges.".to_string();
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

    let approved_path = match hive_name {
        "HKLM" => r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
        _ => r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
    };

    if dry_run {
        let state = if enable { "Enable" } else { "Disable" };
        let msg = format!("[Dry Run] Would {state} startup item '{name}' in {hive_name}\\{approved_path}.");
        append_audit_log("toggle_startup", item_id, true, true, &msg);
        return ActionResult {
            success: true,
            dry_run: true,
            message: msg,
            details: vec![format!("StartupApproved\\Run\\{name} -> {}", if enable { "02 00..." } else { "03 00..." })],
            errors: vec![],
            backup_id: None,
            requires_reboot: false,
            requires_admin: false,
            previous_hz: None,
        };
    }

    let root = match hive_name {
        "HKLM" => RegKey::predef(HKEY_LOCAL_MACHINE),
        _ => RegKey::predef(HKEY_CURRENT_USER),
    };

    let (key, _) = match root.create_subkey(approved_path) {
        Ok(k) => k,
        Err(e) => {
            let msg = format!("Failed to open StartupApproved registry key: {e}");
            return ActionResult {
                success: false,
                dry_run: false,
                message: msg.clone(),
                details: vec![],
                errors: vec![msg],
                backup_id: None,
                requires_reboot: false,
                requires_admin,
                previous_hz: None,
            };
        }
    };

    // Standard 12-byte StartupApproved binary structure (first byte 0x02=enabled, 0x03=disabled)
    let bytes: Vec<u8> = if enable {
        vec![0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]
    } else {
        vec![0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]
    };
    let val = RegValue {
        bytes: bytes.into(),
        vtype: REG_BINARY,
    };

    match key.set_raw_value(name, &val) {
        Ok(_) => {
            let verb = if enable { "Enabled" } else { "Disabled" };
            let msg = format!("{verb} startup item '{name}' (non-destructive, mirrors Task Manager).");
            append_audit_log("toggle_startup", item_id, false, true, &msg);
            ActionResult {
                success: true,
                dry_run: false,
                message: msg,
                details: vec![format!("Updated {hive_name}\\{approved_path}\\{name}")],
                errors: vec![],
                backup_id: None,
                requires_reboot: false,
                requires_admin: false,
                previous_hz: None,
            }
        }
        Err(e) => {
            let msg = format!("Failed updating startup state for '{name}': {e}");
            ActionResult {
                success: false,
                dry_run: false,
                message: msg.clone(),
                details: vec![],
                errors: vec![msg],
                backup_id: None,
                requires_reboot: false,
                requires_admin,
                previous_hz: None,
            }
        }
    }
}

#[cfg(not(windows))]
pub fn toggle_startup_item(item_id: &str, _enable: bool, dry_run: bool) -> ActionResult {
    let msg = format!("Startup management unavailable on non-Windows host ({item_id}).");
    ActionResult {
        success: false,
        dry_run,
        message: msg.clone(),
        details: vec![],
        errors: vec![msg],
        backup_id: None,
        requires_reboot: false,
        requires_admin: false,
        previous_hz: None,
    }
}
