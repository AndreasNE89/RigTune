pub mod debloat;
pub mod hardware;
pub mod models;
pub mod safety;
pub mod shell;

use crate::models::{
    ActionResult, AuditLogEntry, BackupSnapshot, DriverUpdateCheckResult, SystemScanReport,
};
use tauri_plugin_opener::OpenerExt;

#[tauri::command]
async fn scan_system() -> Result<SystemScanReport, String> {
    tauri::async_runtime::spawn_blocking(hardware::run_full_system_scan)
        .await
        .map_err(|e| format!("Scan task failed: {e}"))?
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
async fn set_display_refresh(device_name: String, target_hz: u32, dry_run: bool) -> Result<ActionResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        match hardware::display::apply_display_refresh_rate(&device_name, target_hz, dry_run) {
            Ok(msg) => {
                safety::append_audit_log("set_display_refresh", &format!("{device_name}@{target_hz}Hz"), dry_run, true, &msg);
                ActionResult {
                    success: true,
                    dry_run,
                    message: msg,
                    details: vec![],
                    backup_id: None,
                    requires_reboot: false,
                    requires_admin: false,
                }
            }
            Err(err) => {
                safety::append_audit_log("set_display_refresh", &format!("{device_name}@{target_hz}Hz"), dry_run, false, &err);
                ActionResult {
                    success: false,
                    dry_run,
                    message: err,
                    details: vec![],
                    backup_id: None,
                    requires_reboot: false,
                    requires_admin: false,
                }
            }
        }
    })
    .await
    .map_err(|e| format!("Display update failed: {e}"))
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            scan_system,
            check_driver_updates,
            apply_tweaks,
            apply_preset,
            remove_appx_packages,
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
            request_elevation,
        ])
        .run(tauri::generate_context!())
        .expect("error while running RigTune");
}
