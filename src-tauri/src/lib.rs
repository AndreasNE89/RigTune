pub mod debloat;
pub mod hardware;
pub mod models;
pub mod safety;
pub mod shell;

use crate::models::{
    ActionResult, AuditLogEntry, BackupSnapshot, BloatFinderReport, DriverUpdateCheckResult,
    LiveTelemetrySnapshot, SystemScanReport,
};
use tauri_plugin_opener::OpenerExt;

#[tauri::command]
async fn scan_system() -> Result<SystemScanReport, String> {
    tauri::async_runtime::spawn_blocking(hardware::run_full_system_scan)
        .await
        .map_err(|e| format!("Scan task failed: {e}"))?
}

#[tauri::command]
async fn poll_live_telemetry(
    base_clock_mhz: u32,
    logical_processors: usize,
) -> Result<LiveTelemetrySnapshot, String> {
    tauri::async_runtime::spawn_blocking(move || {
        hardware::poll_live_telemetry(base_clock_mhz, logical_processors)
    })
    .await
    .map_err(|e| format!("Live telemetry poll failed: {e}"))
}

#[tauri::command]
async fn check_driver_updates() -> Result<DriverUpdateCheckResult, String> {
    tauri::async_runtime::spawn_blocking(hardware::drivers::check_online_driver_updates)
        .await
        .map_err(|e| format!("Driver update scan failed: {e}"))
}

#[tauri::command]
async fn apply_tweaks(tweak_ids: Vec<String>, apply: bool, dry_run: bool) -> Result<ActionResult, String> {
    tauri::async_runtime::spawn_blocking(move || debloat::tweaks::execute_tweaks(&tweak_ids, apply, dry_run))
        .await
        .map_err(|e| format!("Tweak task failed: {e}"))
}

#[tauri::command]
async fn apply_preset(preset: String, dry_run: bool) -> Result<ActionResult, String> {
    tauri::async_runtime::spawn_blocking(move || debloat::apply_preset(&preset, dry_run))
        .await
        .map_err(|e| format!("Preset task failed: {e}"))
}

#[tauri::command]
async fn remove_appx_packages(package_full_names: Vec<String>, dry_run: bool) -> Result<ActionResult, String> {
    tauri::async_runtime::spawn_blocking(move || debloat::appx::remove_appx_packages(&package_full_names, dry_run))
        .await
        .map_err(|e| format!("Appx removal failed: {e}"))
}

#[tauri::command]
async fn scan_bloat_software() -> Result<BloatFinderReport, String> {
    tauri::async_runtime::spawn_blocking(|| debloat::bloat_finder::scan_bloat_software(None))
        .await
        .map_err(|e| format!("Bloat software scan failed: {e}"))
}

#[tauri::command]
async fn uninstall_software(software_id: String, dry_run: bool) -> Result<ActionResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        debloat::bloat_finder::uninstall_software(&software_id, dry_run)
    })
    .await
    .map_err(|e| format!("Uninstall task failed: {e}"))
}

#[tauri::command]
async fn toggle_startup_item(item_id: String, enable: bool, dry_run: bool) -> Result<ActionResult, String> {
    tauri::async_runtime::spawn_blocking(move || debloat::startup::toggle_startup_item(&item_id, enable, dry_run))
        .await
        .map_err(|e| format!("Startup toggle failed: {e}"))
}

#[tauri::command]
async fn clean_caches(location_ids: Vec<String>, dry_run: bool) -> Result<ActionResult, String> {
    tauri::async_runtime::spawn_blocking(move || debloat::cache::clean_caches(&location_ids, dry_run))
        .await
        .map_err(|e| format!("Cache cleanup failed: {e}"))
}

#[tauri::command]
async fn set_display_refresh(
    device_name: String,
    target_hz: u32,
    persist: Option<bool>,
    dry_run: bool,
) -> Result<ActionResult, String> {
    let should_persist = persist.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || {
        match hardware::display::apply_display_refresh_rate(
            &device_name,
            target_hz,
            should_persist,
            dry_run,
        ) {
            Ok((msg, prev_hz)) => {
                safety::append_audit_log(
                    if should_persist {
                        "persist_display_refresh"
                    } else {
                        "test_display_refresh"
                    },
                    &format!("{device_name}@{target_hz}Hz"),
                    dry_run,
                    true,
                    &msg,
                );
                ActionResult {
                    success: true,
                    dry_run,
                    message: msg,
                    details: vec![],
                    errors: vec![],
                    backup_id: None,
                    requires_reboot: false,
                    requires_admin: false,
                    previous_hz: Some(prev_hz),
                }
            }
            Err(err) => {
                safety::append_audit_log(
                    "set_display_refresh",
                    &format!("{device_name}@{target_hz}Hz"),
                    dry_run,
                    false,
                    &err,
                );
                ActionResult {
                    success: false,
                    dry_run,
                    message: err.clone(),
                    details: vec![],
                    errors: vec![err],
                    backup_id: None,
                    requires_reboot: false,
                    requires_admin: false,
                    previous_hz: None,
                }
            }
        }
    })
    .await
    .map_err(|e| format!("Display update failed: {e}"))
}

#[tauri::command]
fn open_backup_folder(app: tauri::AppHandle) -> Result<(), String> {
    let path = safety::backups_dir().to_string_lossy().to_string();
    app.opener()
        .open_path(path, None::<&str>)
        .map_err(|e| format!("Failed to open backups folder: {e}"))
}

#[tauri::command]
async fn set_power_plan(guid: String, dry_run: bool) -> Result<ActionResult, String> {
    tauri::async_runtime::spawn_blocking(move || debloat::set_power_plan(&guid, dry_run))
        .await
        .map_err(|e| format!("Power plan update failed: {e}"))
}

#[tauri::command]
async fn fix_cpu_throttle(dry_run: bool) -> Result<ActionResult, String> {
    tauri::async_runtime::spawn_blocking(move || debloat::fix_cpu_max_throttle(dry_run))
        .await
        .map_err(|e| format!("CPU throttle fix failed: {e}"))
}

#[tauri::command]
async fn enable_ntfs_trim(dry_run: bool) -> Result<ActionResult, String> {
    tauri::async_runtime::spawn_blocking(move || debloat::enable_ntfs_trim(dry_run))
        .await
        .map_err(|e| format!("TRIM update failed: {e}"))
}

#[tauri::command]
fn list_backups() -> Vec<BackupSnapshot> {
    safety::list_backup_snapshots()
}

#[tauri::command]
async fn rollback_backup(snapshot_id: String, dry_run: bool) -> Result<ActionResult, String> {
    tauri::async_runtime::spawn_blocking(move || safety::rollback_snapshot(&snapshot_id, dry_run))
        .await
        .map_err(|e| format!("Rollback failed: {e}"))
}

#[tauri::command]
fn get_audit_log(limit: Option<usize>) -> Vec<AuditLogEntry> {
    safety::read_audit_log(limit.unwrap_or(100))
}

#[tauri::command]
async fn create_restore_point(description: String, dry_run: bool) -> Result<ActionResult, String> {
    tauri::async_runtime::spawn_blocking(move || safety::create_windows_restore_point(&description, dry_run))
        .await
        .map_err(|e| format!("Restore point failed: {e}"))
}

#[tauri::command]
fn export_report_markdown(report: SystemScanReport) -> String {
    safety::format_markdown_report(&report)
}

#[tauri::command]
fn open_external_url(app: tauri::AppHandle, url: String) -> Result<(), String> {
    // Allow only safe schemes (https, http, ms-settings)
    let lower = url.to_lowercase();
    if !(lower.starts_with("https://") || lower.starts_with("http://") || lower.starts_with("ms-settings:")) {
        return Err("Blocked unsupported URL scheme.".to_string());
    }
    app.opener()
        .open_url(&url, None::<&str>)
        .map_err(|e| format!("Failed to open URL: {e}"))
}

#[tauri::command]
fn request_elevation(app: tauri::AppHandle) -> Result<(), String> {
    shell::relaunch_as_admin()?;
    app.exit(0);
    Ok(())
}

/// Pick the first writable directory for WebView2 user data.
/// Falls back cleanly from `%LOCALAPPDATA%\org.rigtune.desktop` to `%TEMP%\RigTune-WebView2`
/// and finally `<exe_dir>\rigtune-webview2-data` so strict Windows folder protections never
/// crash startup with `Access is denied (os error 5)` or WebView2 `0x8000FFFF`.
fn resolve_writable_webview_dir(app: &tauri::App) -> Option<std::path::PathBuf> {
    use tauri::Manager;
    let mut candidates: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(local) = app.path().app_local_data_dir() {
        candidates.push(local);
    }
    candidates.push(std::env::temp_dir().join("RigTune-WebView2"));
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            candidates.push(parent.join("rigtune-webview2-data"));
        }
    }

    for dir in candidates {
        if std::fs::create_dir_all(&dir).is_ok() {
            let probe = dir.join(".rigtune_write_probe");
            if std::fs::write(&probe, b"ok").is_ok() {
                let _ = std::fs::remove_file(&probe);
                return Some(dir);
            }
        }
    }
    None
}

#[cfg(windows)]
fn show_startup_error_dialog(message: &str) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};

    let title: Vec<u16> = OsStr::new("RigTune — Startup Error")
        .encode_wide()
        .chain(Some(0))
        .collect();
    let body: Vec<u16> = OsStr::new(message).encode_wide().chain(Some(0)).collect();
    unsafe {
        let _ = MessageBoxW(
            None,
            PCWSTR(body.as_ptr()),
            PCWSTR(title.as_ptr()),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(not(windows))]
fn show_startup_error_dialog(message: &str) {
    eprintln!("RigTune startup error: {message}");
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let chosen_dir = resolve_writable_webview_dir(app);
            let win_cfg = app
                .config()
                .app
                .windows
                .first()
                .cloned()
                .ok_or_else(|| std::io::Error::other("Missing main window config"))?;

            let mut builder = tauri::WebviewWindowBuilder::from_config(app.handle(), &win_cfg)?;
            if let Some(dir) = chosen_dir {
                builder = builder.data_directory(dir);
            }

            if let Err(err) = builder.build() {
                show_startup_error_dialog(&format!(
                    "RigTune could not initialize its desktop window (WebView2).\n\nDetails: {err}"
                ));
                return Err(err.into());
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            scan_system,
            poll_live_telemetry,
            check_driver_updates,
            apply_tweaks,
            apply_preset,
            remove_appx_packages,
            scan_bloat_software,
            uninstall_software,
            toggle_startup_item,
            clean_caches,
            set_display_refresh,
            set_power_plan,
            fix_cpu_throttle,
            enable_ntfs_trim,
            list_backups,
            rollback_backup,
            get_audit_log,
            create_restore_point,
            export_report_markdown,
            open_external_url,
            open_backup_folder,
            request_elevation,
        ])
        .run(tauri::generate_context!())
        .expect("error while running RigTune");
}
