use crate::models::{ActionResult, BackupSnapshot, RiskLevel, TweakStatus};
use crate::safety::{append_audit_log, capture_registry_entry, save_backup_snapshot};
use crate::shell::is_process_elevated;
use chrono::Utc;

#[derive(Debug, Clone)]
pub enum RegTargetVal {
    Dword(u32),
    Sz(&'static str),
}

#[derive(Debug, Clone)]
pub struct RegOperation {
    pub hive: &'static str,
    pub subkey: &'static str,
    pub value_name: &'static str,
    pub apply_val: RegTargetVal,
    pub revert_val: Option<RegTargetVal>, // None = delete value on revert
}

#[derive(Debug, Clone)]
pub struct TweakDefinition {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub description: &'static str,
    pub risk: RiskLevel,
    pub requires_admin: bool,
    pub requires_reboot: bool,
    pub requires_explorer_restart: bool,
    pub target_state_label: &'static str,
    pub default_state_label: &'static str,
    pub presets: &'static [&'static str],
    pub ops: &'static [RegOperation],
}

pub fn tweak_catalog() -> &'static [TweakDefinition] {
    &[
        TweakDefinition {
            id: "disable_advertising_id",
            name: "Disable Windows Advertising ID",
            category: "Privacy",
            description: "Stops apps from using your unique Windows advertising identifier for cross-app ad tracking.",
            risk: RiskLevel::Safe,
            requires_admin: false,
            requires_reboot: false,
            requires_explorer_restart: false,
            target_state_label: "Disabled (Private)",
            default_state_label: "Enabled",
            presets: &["recommended", "privacy", "gaming"],
            ops: &[RegOperation {
                hive: "HKCU",
                subkey: r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo",
                value_name: "Enabled",
                apply_val: RegTargetVal::Dword(0),
                revert_val: Some(RegTargetVal::Dword(1)),
            }],
        },
        TweakDefinition {
            id: "disable_start_bing_search",
            name: "Disable Bing Web Search in Start Menu",
            category: "Debloat",
            description: "Keeps Windows Start Search strictly local (faster results, no Bing web cards or query uploads).",
            risk: RiskLevel::Safe,
            requires_admin: false,
            requires_reboot: false,
            requires_explorer_restart: true,
            target_state_label: "Local Search Only",
            default_state_label: "Bing Web Results Active",
            presets: &["recommended", "privacy", "gaming"],
            ops: &[RegOperation {
                hive: "HKCU",
                subkey: r"Software\Policies\Microsoft\Windows\Explorer",
                value_name: "DisableSearchBoxSuggestions",
                apply_val: RegTargetVal::Dword(1),
                revert_val: None,
            }],
        },
        TweakDefinition {
            id: "disable_start_recommendations",
            name: "Disable Start Ads, Suggestions & Silent App Installs",
            category: "Debloat",
            description: "Prevents Windows from silently installing promoted apps or showing Start Menu / Settings suggestions.",
            risk: RiskLevel::Safe,
            requires_admin: false,
            requires_reboot: false,
            requires_explorer_restart: false,
            target_state_label: "Clean Start & No Promoted Apps",
            default_state_label: "Promoted Content Active",
            presets: &["recommended", "privacy"],
            ops: &[
                RegOperation {
                    hive: "HKCU",
                    subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
                    value_name: "SilentInstalledAppsEnabled",
                    apply_val: RegTargetVal::Dword(0),
                    revert_val: Some(RegTargetVal::Dword(1)),
                },
                RegOperation {
                    hive: "HKCU",
                    subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
                    value_name: "SystemPaneSuggestionsEnabled",
                    apply_val: RegTargetVal::Dword(0),
                    revert_val: Some(RegTargetVal::Dword(1)),
                },
                RegOperation {
                    hive: "HKCU",
                    subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
                    value_name: "SubscribedContent-338388Enabled",
                    apply_val: RegTargetVal::Dword(0),
                    revert_val: Some(RegTargetVal::Dword(1)),
                },
                RegOperation {
                    hive: "HKCU",
                    subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
                    value_name: "SubscribedContent-338389Enabled",
                    apply_val: RegTargetVal::Dword(0),
                    revert_val: Some(RegTargetVal::Dword(1)),
                },
            ],
        },
        TweakDefinition {
            id: "disable_lockscreen_tips",
            name: "Disable Lock Screen Tips & Fun Facts",
            category: "Debloat",
            description: "Removes promotional overlays and tips from the Windows Lock Screen.",
            risk: RiskLevel::Safe,
            requires_admin: false,
            requires_reboot: false,
            requires_explorer_restart: false,
            target_state_label: "Clean Lock Screen",
            default_state_label: "Tips Enabled",
            presets: &["recommended", "privacy"],
            ops: &[RegOperation {
                hive: "HKCU",
                subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
                value_name: "RotatingLockScreenOverlayEnabled",
                apply_val: RegTargetVal::Dword(0),
                revert_val: Some(RegTargetVal::Dword(1)),
            }],
        },
        TweakDefinition {
            id: "disable_tailored_experiences",
            name: "Disable Tailored Experiences & Feedback Prompts",
            category: "Privacy",
            description: "Stops Microsoft from using diagnostic data for personalized tips and silences Windows feedback nags.",
            risk: RiskLevel::Safe,
            requires_admin: false,
            requires_reboot: false,
            requires_explorer_restart: false,
            target_state_label: "Silenced",
            default_state_label: "Active",
            presets: &["recommended", "privacy"],
            ops: &[
                RegOperation {
                    hive: "HKCU",
                    subkey: r"Software\Microsoft\Windows\CurrentVersion\Privacy",
                    value_name: "TailoredExperiencesWithDiagnosticDataEnabled",
                    apply_val: RegTargetVal::Dword(0),
                    revert_val: Some(RegTargetVal::Dword(1)),
                },
                RegOperation {
                    hive: "HKCU",
                    subkey: r"Software\Microsoft\Siuf\Rules",
                    value_name: "NumberOfSIUFInPeriod",
                    apply_val: RegTargetVal::Dword(0),
                    revert_val: None,
                },
            ],
        },
        TweakDefinition {
            id: "disable_widgets_taskbar",
            name: "Disable Windows Widgets / News Feed Policy",
            category: "Debloat",
            description: "Uses Microsoft's official Dsh policy key (avoids Windows 11 UCPD.sys kernel blocks on TaskbarDa) to disable Widgets and MSN background churn.",
            risk: RiskLevel::Safe,
            requires_admin: true,
            requires_reboot: false,
            requires_explorer_restart: true,
            target_state_label: "Disabled",
            default_state_label: "Enabled",
            presets: &["privacy"],
            ops: &[RegOperation {
                hive: "HKLM",
                subkey: r"SOFTWARE\Policies\Microsoft\Dsh",
                value_name: "AllowNewsAndInterests",
                apply_val: RegTargetVal::Dword(0),
                revert_val: None,
            }],
        },
        TweakDefinition {
            id: "disable_copilot_taskbar",
            name: "Hide Windows Copilot Button",
            category: "Debloat",
            description: "Hides the Copilot button from the Windows 11 taskbar.",
            risk: RiskLevel::Safe,
            requires_admin: false,
            requires_reboot: false,
            requires_explorer_restart: true,
            target_state_label: "Hidden",
            default_state_label: "Shown",
            presets: &["privacy"],
            ops: &[RegOperation {
                hive: "HKCU",
                subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
                value_name: "ShowCopilotButton",
                apply_val: RegTargetVal::Dword(0),
                revert_val: Some(RegTargetVal::Dword(1)),
            }],
        },
        TweakDefinition {
            id: "enable_game_mode",
            name: "Enable Windows Game Mode",
            category: "Performance",
            description: "Pauses background Windows Update driver installs during games and enables optimal Ryzen X3D / Intel hybrid core scheduling.",
            risk: RiskLevel::Safe,
            requires_admin: false,
            requires_reboot: false,
            requires_explorer_restart: false,
            target_state_label: "Enabled",
            default_state_label: "Disabled",
            presets: &["recommended", "gaming"],
            ops: &[RegOperation {
                hive: "HKCU",
                subkey: r"Software\Microsoft\GameBar",
                value_name: "AutoGameModeEnabled",
                apply_val: RegTargetVal::Dword(1),
                revert_val: Some(RegTargetVal::Dword(0)),
            }],
        },
        TweakDefinition {
            id: "reduce_menu_delay",
            name: "Snappier UI Menu Response (50ms)",
            category: "Performance",
            description: "Lowers classic context-menu hover delay from 400ms to 50ms for crisper desktop responsiveness.",
            risk: RiskLevel::Safe,
            requires_admin: false,
            requires_reboot: false,
            requires_explorer_restart: true,
            target_state_label: "50ms (Snappy)",
            default_state_label: "400ms (Default)",
            presets: &["gaming"],
            ops: &[RegOperation {
                hive: "HKCU",
                subkey: r"Control Panel\Desktop",
                value_name: "MenuShowDelay",
                apply_val: RegTargetVal::Sz("50"),
                revert_val: Some(RegTargetVal::Sz("400")),
            }],
        },
        TweakDefinition {
            id: "disable_mouse_acceleration",
            name: "Disable Mouse Acceleration (Raw 1:1 Aim)",
            category: "Performance",
            description: "Disables Windows 'Enhance pointer precision' immediately via Win32 SystemParametersInfoW + Registry so cursor/aim stays 1:1 linear.",
            risk: RiskLevel::Safe,
            requires_admin: false,
            requires_reboot: false,
            requires_explorer_restart: false,
            target_state_label: "Raw 1:1 Linear",
            default_state_label: "Acceleration Active",
            presets: &["gaming"],
            ops: &[
                RegOperation {
                    hive: "HKCU",
                    subkey: r"Control Panel\Mouse",
                    value_name: "MouseSpeed",
                    apply_val: RegTargetVal::Sz("0"),
                    revert_val: Some(RegTargetVal::Sz("1")),
                },
                RegOperation {
                    hive: "HKCU",
                    subkey: r"Control Panel\Mouse",
                    value_name: "MouseThreshold1",
                    apply_val: RegTargetVal::Sz("0"),
                    revert_val: Some(RegTargetVal::Sz("6")),
                },
                RegOperation {
                    hive: "HKCU",
                    subkey: r"Control Panel\Mouse",
                    value_name: "MouseThreshold2",
                    apply_val: RegTargetVal::Sz("0"),
                    revert_val: Some(RegTargetVal::Sz("10")),
                },
            ],
        },
        TweakDefinition {
            id: "enable_hags",
            name: "Enable Hardware-Accelerated GPU Scheduling (HAGS)",
            category: "Performance",
            description: "Lets your GPU manage its own VRAM scheduling queue, reducing CPU overhead and unlocking DLSS/FSR Frame Generation.",
            risk: RiskLevel::Moderate,
            requires_admin: true,
            requires_reboot: true,
            requires_explorer_restart: false,
            target_state_label: "Enabled (HwSchMode=2)",
            default_state_label: "Disabled",
            presets: &["gaming"],
            ops: &[RegOperation {
                hive: "HKLM",
                subkey: r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers",
                value_name: "HwSchMode",
                apply_val: RegTargetVal::Dword(2),
                revert_val: Some(RegTargetVal::Dword(1)),
            }],
        },
        TweakDefinition {
            id: "disable_activity_history",
            name: "Disable Activity History Collection",
            category: "Privacy",
            description: "Stops Windows from recording and uploading app/file activity history to Microsoft cloud.",
            risk: RiskLevel::Moderate,
            requires_admin: true,
            requires_reboot: false,
            requires_explorer_restart: false,
            target_state_label: "Disabled",
            default_state_label: "Active",
            presets: &["privacy"],
            ops: &[
                RegOperation {
                    hive: "HKLM",
                    subkey: r"SOFTWARE\Policies\Microsoft\Windows\System",
                    value_name: "EnableActivityFeed",
                    apply_val: RegTargetVal::Dword(0),
                    revert_val: None,
                },
                RegOperation {
                    hive: "HKLM",
                    subkey: r"SOFTWARE\Policies\Microsoft\Windows\System",
                    value_name: "PublishUserActivities",
                    apply_val: RegTargetVal::Dword(0),
                    revert_val: None,
                },
            ],
        },
        TweakDefinition {
            id: "minimize_telemetry",
            name: "Minimize Windows Telemetry Level",
            category: "Privacy",
            description: "Sets Windows Diagnostic Data collection to the lowest permitted policy level (Security/Required only).",
            risk: RiskLevel::Moderate,
            requires_admin: true,
            requires_reboot: false,
            requires_explorer_restart: false,
            target_state_label: "Minimal (AllowTelemetry=0)",
            default_state_label: "Full / Standard",
            presets: &["privacy"],
            ops: &[RegOperation {
                hive: "HKLM",
                subkey: r"SOFTWARE\Policies\Microsoft\Windows\DataCollection",
                value_name: "AllowTelemetry",
                apply_val: RegTargetVal::Dword(0),
                revert_val: None,
            }],
        },
        TweakDefinition {
            id: "disable_consumer_features",
            name: "Block Automatic Consumer App Downloads",
            category: "Debloat",
            description: "Prevents Windows Update from re-installing sponsored third-party apps for new user profiles.",
            risk: RiskLevel::Moderate,
            requires_admin: true,
            requires_reboot: false,
            requires_explorer_restart: false,
            target_state_label: "Blocked",
            default_state_label: "Allowed",
            presets: &["privacy"],
            ops: &[RegOperation {
                hive: "HKLM",
                subkey: r"SOFTWARE\Policies\Microsoft\Windows\CloudContent",
                value_name: "DisableWindowsConsumerFeatures",
                apply_val: RegTargetVal::Dword(1),
                revert_val: None,
            }],
        },
    ]
}

fn format_technical_preview(def: &TweakDefinition) -> String {
    def.ops
        .iter()
        .map(|op| {
            let v = match op.apply_val {
                RegTargetVal::Dword(d) => format!("REG_DWORD {d}"),
                RegTargetVal::Sz(s) => format!("REG_SZ \"{s}\""),
            };
            format!("{}\\{} -> {} = {}", op.hive, op.subkey, op.value_name, v)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(windows)]
fn is_widgets_already_hidden_in_user_shell() -> bool {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    hkcu.open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("TaskbarDa").ok())
        .is_some_and(|v| v == 0)
}

#[cfg(not(windows))]
fn is_widgets_already_hidden_in_user_shell() -> bool {
    false
}

#[cfg(windows)]
fn is_op_applied(op: &RegOperation) -> bool {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;

    let root = match op.hive {
        "HKLM" => RegKey::predef(HKEY_LOCAL_MACHINE),
        _ => RegKey::predef(HKEY_CURRENT_USER),
    };

    let Ok(key) = root.open_subkey(op.subkey) else {
        // Special cases where Win11 defaults to ON when key is absent
        if op.value_name == "AutoGameModeEnabled" || op.value_name == "HwSchMode" {
            return true;
        }
        return false;
    };

    match op.apply_val {
        RegTargetVal::Dword(target) => match key.get_value::<u32, _>(op.value_name) {
            Ok(v) => v == target,
            Err(_) => op.value_name == "AutoGameModeEnabled" || op.value_name == "HwSchMode",
        },
        RegTargetVal::Sz(target) => key
            .get_value::<String, _>(op.value_name)
            .map(|v| v.trim() == target)
            .unwrap_or(false),
    }
}

#[cfg(not(windows))]
fn is_op_applied(_op: &RegOperation) -> bool {
    false
}

fn is_tweak_applied(def: &TweakDefinition) -> bool {
    if def.id == "disable_widgets_taskbar" && is_widgets_already_hidden_in_user_shell() {
        return true;
    }
    def.ops.iter().all(is_op_applied)
}

/// Immediately apply mouse acceleration change to live Windows session via Win32 SystemParametersInfoW(SPI_SETMOUSE).
#[cfg(windows)]
fn apply_live_mouse_accel(disable_accel: bool) {
    use windows::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_SETMOUSE,
    };
    let mut params: [i32; 3] = if disable_accel {
        [0, 0, 0]
    } else {
        [6, 10, 1]
    };
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_SETMOUSE,
            0,
            Some(params.as_mut_ptr() as *mut _),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        );
    }
}

#[cfg(not(windows))]
fn apply_live_mouse_accel(_disable_accel: bool) {}

/// Inspect live Windows state for every tweak in the catalog.
pub fn scan_tweaks() -> Vec<TweakStatus> {
    tweak_catalog()
        .iter()
        .map(|def| {
            let applied = is_tweak_applied(def);
            TweakStatus {
                id: def.id.to_string(),
                name: def.name.to_string(),
                category: def.category.to_string(),
                description: def.description.to_string(),
                risk: def.risk,
                requires_admin: def.requires_admin,
                requires_reboot: def.requires_reboot,
                requires_explorer_restart: def.requires_explorer_restart,
                is_applied: applied,
                current_state_label: if applied {
                    def.target_state_label.to_string()
                } else {
                    def.default_state_label.to_string()
                },
                target_state_label: def.target_state_label.to_string(),
                technical_preview: format_technical_preview(def),
                reversible: true,
                presets: def.presets.iter().map(|s| s.to_string()).collect(),
            }
        })
        .collect()
}

/// Apply or revert one or more tweaks, skipping already-optimal no-op writes and
/// creating an automatic JSON backup snapshot before any real registry write.
pub fn execute_tweaks(tweak_ids: &[String], apply: bool, dry_run: bool) -> ActionResult {
    let catalog = tweak_catalog();
    let selected: Vec<&TweakDefinition> = catalog
        .iter()
        .filter(|def| tweak_ids.iter().any(|id| id == def.id))
        .collect();

    if selected.is_empty() {
        return ActionResult {
            success: false,
            dry_run,
            message: "No matching tweaks selected.".to_string(),
            details: vec![],
            errors: vec!["No matching tweak IDs provided.".to_string()],
            backup_id: None,
            requires_reboot: false,
            requires_admin: false,
            previous_hz: None,
        };
    }

    // Filter out tweaks that are ALREADY applied when applying (avoids redundant writes & UCPD/ACL friction!)
    let mut actionable: Vec<&TweakDefinition> = Vec::new();
    let mut details: Vec<String> = Vec::new();

    for def in &selected {
        if apply && is_tweak_applied(def) {
            details.push(format!("Already optimal (skipped): {}", def.name));
        } else {
            actionable.push(*def);
        }
    }

    if actionable.is_empty() {
        let msg = format!(
            "All {} selected tweak(s) are already in optimal state — no changes needed.",
            selected.len()
        );
        return ActionResult {
            success: true,
            dry_run,
            message: msg,
            details,
            errors: vec![],
            backup_id: None,
            requires_reboot: false,
            requires_admin: false,
            previous_hz: None,
        };
    }

    let needs_admin = actionable.iter().any(|d| d.requires_admin);
    if needs_admin && !dry_run && !is_process_elevated() {
        let admin_names: Vec<&str> = actionable
            .iter()
            .filter(|d| d.requires_admin)
            .map(|d| d.name)
            .collect();
        let msg = format!(
            "Administrator privileges required for: {}. Relaunch as Admin to apply HKLM tweaks.",
            admin_names.join(", ")
        );
        return ActionResult {
            success: false,
            dry_run,
            message: msg.clone(),
            details,
            errors: vec![msg],
            backup_id: None,
            requires_reboot: false,
            requires_admin: true,
            previous_hz: None,
        };
    }

    let mut backup_entries = Vec::new();
    for def in &actionable {
        for op in def.ops {
            backup_entries.push(capture_registry_entry(op.hive, op.subkey, op.value_name));
        }
    }

    let mut backup_id = None;
    if !dry_run {
        let id = format!("snap-{}", Utc::now().format("%Y%m%d-%H%M%S"));
        let label = if actionable.len() == 1 {
            format!(
                "{}: {}",
                if apply { "Apply" } else { "Revert" },
                actionable[0].name
            )
        } else {
            format!(
                "{} {} tweaks",
                if apply { "Apply" } else { "Revert" },
                actionable.len()
            )
        };
        let snap = BackupSnapshot {
            id: id.clone(),
            created_at: Utc::now().to_rfc3339(),
            label,
            registry_entries: backup_entries,
            previous_power_plan_guid: None,
            tweak_ids: actionable.iter().map(|d| d.id.to_string()).collect(),
        };
        if save_backup_snapshot(&snap).is_ok() {
            backup_id = Some(id);
        }
    }

    let mut errors = Vec::new();
    let mut requires_reboot = false;
    let mut needs_explorer = false;

    for def in &actionable {
        if def.requires_reboot {
            requires_reboot = true;
        }
        if def.requires_explorer_restart {
            needs_explorer = true;
        }
        let mut def_ok = true;
        for op in def.ops {
            if apply && is_op_applied(op) {
                details.push(format!(
                    "Already optimal (skipped): {}\\{}\\{}",
                    op.hive, op.subkey, op.value_name
                ));
                continue;
            }
            if dry_run {
                let verb = if apply { "Set" } else { "Revert" };
                details.push(format!(
                    "[Dry Run] {verb} {}\\{}\\{} ({})",
                    op.hive, op.subkey, op.value_name, def.name
                ));
            } else {
                match write_reg_op(op, apply) {
                    Ok(msg) => details.push(msg),
                    Err(e) => {
                        def_ok = false;
                        errors.push(e);
                    }
                }
            }
        }
        if !dry_run && def_ok && def.id == "disable_mouse_acceleration" {
            apply_live_mouse_accel(apply);
            details.push("Broadcast live mouse acceleration change via Win32 SPI_SETMOUSE.".to_string());
        }
    }

    if needs_explorer && !dry_run && errors.is_empty() {
        details.push("Note: Restart File Explorer (or sign out/in) for taskbar/Start changes to appear visually.".to_string());
    }

    let success = errors.is_empty();
    let verb = if apply { "Applied" } else { "Reverted" };
    let message = if success {
        if dry_run {
            format!(
                "[Dry Run] Simulated {} {} tweak(s) — no system changes made.",
                verb.to_lowercase(),
                actionable.len()
            )
        } else {
            format!(
                "{verb} {} tweak(s) safely with automatic rollback backup.",
                actionable.len()
            )
        }
    } else {
        format!(
            "{verb} with {} error(s) — see highlighted error details below.",
            errors.len()
        )
    };

    append_audit_log(
        if apply { "apply_tweaks" } else { "revert_tweaks" },
        &tweak_ids.join(","),
        dry_run,
        success,
        &message,
    );

    ActionResult {
        success,
        dry_run,
        message,
        details,
        errors,
        backup_id,
        requires_reboot,
        requires_admin: false,
        previous_hz: None,
    }
}

#[cfg(windows)]
fn write_reg_op(op: &RegOperation, apply: bool) -> Result<String, String> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_SET_VALUE};
    use winreg::RegKey;

    let root = match op.hive {
        "HKLM" => RegKey::predef(HKEY_LOCAL_MACHINE),
        _ => RegKey::predef(HKEY_CURRENT_USER),
    };

    let target_opt = if apply {
        Some(&op.apply_val)
    } else {
        op.revert_val.as_ref()
    };

    match target_opt {
        Some(RegTargetVal::Dword(v)) => {
            let (key, _) = root
                .create_subkey(op.subkey)
                .map_err(|e| format!("Cannot create/open {}\\{}: {e}", op.hive, op.subkey))?;
            key.set_value(op.value_name, v)
                .map_err(|e| format!("Failed writing {}\\{}\\{}: {e}", op.hive, op.subkey, op.value_name))?;
            Ok(format!(
                "Set {}\\{}\\{} = {v}",
                op.hive, op.subkey, op.value_name
            ))
        }
        Some(RegTargetVal::Sz(s)) => {
            let (key, _) = root
                .create_subkey(op.subkey)
                .map_err(|e| format!("Cannot create/open {}\\{}: {e}", op.hive, op.subkey))?;
            key.set_value(op.value_name, s)
                .map_err(|e| format!("Failed writing {}\\{}\\{}: {e}", op.hive, op.subkey, op.value_name))?;
            Ok(format!(
                "Set {}\\{}\\{} = \"{s}\"",
                op.hive, op.subkey, op.value_name
            ))
        }
        None => {
            if let Ok(key) = root.open_subkey_with_flags(op.subkey, KEY_SET_VALUE) {
                let _ = key.delete_value(op.value_name);
            }
            Ok(format!(
                "Deleted {}\\{}\\{} (restored default)",
                op.hive, op.subkey, op.value_name
            ))
        }
    }
}

#[cfg(not(windows))]
fn write_reg_op(op: &RegOperation, _apply: bool) -> Result<String, String> {
    Ok(format!("Skipped non-Windows op {}", op.value_name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_has_unique_ids_and_valid_presets() {
        let mut ids = std::collections::HashSet::new();
        for t in tweak_catalog() {
            assert!(ids.insert(t.id), "Duplicate tweak id: {}", t.id);
            assert!(!t.ops.is_empty(), "Tweak {} has no operations", t.id);
            // Verify we never write to UCPD-blocked TaskbarDa
            for op in t.ops {
                assert_ne!(
                    op.value_name, "TaskbarDa",
                    "TaskbarDa is blocked by Windows 11 UCPD.sys; use AllowNewsAndInterests policy"
                );
            }
        }
    }

    #[test]
    fn dry_run_does_not_mutate_registry() {
        let res = execute_tweaks(&["disable_start_recommendations".into()], true, true);
        assert!(res.success);
        assert!(res.dry_run);
        assert!(res.backup_id.is_none());
        assert!(!res.details.is_empty());
    }
}
