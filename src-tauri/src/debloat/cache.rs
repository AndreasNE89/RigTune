use crate::models::{ActionResult, CacheLocation, CacheSummary};
use crate::safety::append_audit_log;
use crate::shell::is_process_elevated;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

struct CacheTarget {
    id: &'static str,
    name: &'static str,
    path: PathBuf,
    requires_admin: bool,
    include_in_safe_bulk: bool,
    caution_note: Option<&'static str>,
}

fn measure_dir(path: &Path, max_depth: usize) -> (u64, u64, bool) {
    if !path.exists() {
        return (0, 0, false);
    }
    let root_entries = match fs::read_dir(path) {
        Ok(e) => e,
        Err(err) if err.kind() == ErrorKind::PermissionDenied => return (0, 0, true),
        Err(_) => return (0, 0, false),
    };

    let mut bytes = 0u64;
    let mut files = 0u64;
    let mut stack: Vec<(PathBuf, usize)> = Vec::new();

    for entry in root_entries.flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.is_file() {
            bytes = bytes.saturating_add(meta.len());
            files = files.saturating_add(1);
        } else if meta.is_dir() && max_depth > 0 {
            stack.push((entry.path(), 1));
        }
    }

    while let Some((dir, depth)) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.is_file() {
                bytes = bytes.saturating_add(meta.len());
                files = files.saturating_add(1);
            } else if meta.is_dir() && depth < max_depth {
                stack.push((entry.path(), depth + 1));
            }
        }
    }
    (bytes, files, false)
}

fn known_cache_targets() -> Vec<CacheTarget> {
    let mut targets = Vec::new();
    if let Ok(temp) = std::env::var("TEMP") {
        targets.push(CacheTarget {
            id: "user_temp",
            name: "User Temporary Files (%TEMP%)",
            path: PathBuf::from(temp),
            requires_admin: false,
            include_in_safe_bulk: true,
            caution_note: None,
        });
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        targets.push(CacheTarget {
            id: "crash_dumps",
            name: "Local App Crash Dumps",
            path: PathBuf::from(&local).join("CrashDumps"),
            requires_admin: false,
            include_in_safe_bulk: true,
            caution_note: None,
        });
        targets.push(CacheTarget {
            id: "dx_shader_cache",
            name: "DirectX Shader Cache (Opt-in)",
            path: PathBuf::from(&local).join("D3DSCache"),
            requires_admin: false,
            include_in_safe_bulk: false,
            caution_note: Some("Clearing shader caches may cause temporary shader-compilation stutter in games until rebuilt."),
        });
    }
    targets.push(CacheTarget {
        id: "windows_temp",
        name: "Windows System Temp (C:\\Windows\\Temp)",
        path: PathBuf::from(r"C:\Windows\Temp"),
        requires_admin: true,
        include_in_safe_bulk: true,
        caution_note: None,
    });
    targets
}

pub fn scan_caches() -> CacheSummary {
    let mut locations = Vec::new();
    let mut total_mb = 0.0;

    for target in known_cache_targets() {
        let (bytes, files, access_denied) = measure_dir(&target.path, 4);
        let size_mb = ((bytes as f64) / (1024.0 * 1024.0) * 10.0).round() / 10.0;
        if target.include_in_safe_bulk {
            total_mb += size_mb;
        }
        locations.push(CacheLocation {
            id: target.id.to_string(),
            name: target.name.to_string(),
            path: target.path.to_string_lossy().to_string(),
            size_mb,
            file_count: files,
            safe_to_clean: target.include_in_safe_bulk,
            requires_admin: target.requires_admin,
            access_denied,
            caution_note: target.caution_note.map(|s| s.to_string()),
        });
    }

    CacheSummary {
        total_reclaimable_mb: (total_mb * 10.0).round() / 10.0,
        locations,
    }
}

/// Clean selected cache directories, skipping locked files and respecting Admin requirements.
/// `"safe"` cleans safe temp & crash dump caches only (excluding opt-in DirectX Shader Cache).
pub fn clean_caches(location_ids: &[String], dry_run: bool) -> ActionResult {
    let elevated = is_process_elevated();
    let is_safe_bulk = location_ids.is_empty() || location_ids.iter().any(|x| x == "safe");
    let targets = known_cache_targets();

    let mut selected = Vec::new();
    let mut skipped_admin = Vec::new();

    for t in targets {
        let matches = if is_safe_bulk {
            t.include_in_safe_bulk
        } else {
            location_ids.iter().any(|x| x == t.id)
        };
        if !matches {
            continue;
        }
        if t.requires_admin && !dry_run && !elevated {
            skipped_admin.push(t.name);
            continue;
        }
        selected.push(t);
    }

    if selected.is_empty() {
        if !skipped_admin.is_empty() {
            let msg = format!(
                "Administrator privileges required to clean: {}.",
                skipped_admin.join(", ")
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
        return ActionResult {
            success: false,
            dry_run,
            message: "No cache locations matched.".into(),
            details: vec![],
            errors: vec!["No matching cache location IDs.".into()],
            backup_id: None,
            requires_reboot: false,
            requires_admin: false,
            previous_hz: None,
        };
    }

    let mut freed_bytes = 0u64;
    let mut removed_files = 0u64;
    let mut skipped_locked = 0u64;
    let mut details = Vec::new();

    for target in selected {
        if !target.path.exists() {
            continue;
        }
        if dry_run {
            let (b, f, denied) = measure_dir(&target.path, 4);
            if denied {
                details.push(format!("[Dry Run] {} requires Administrator access.", target.name));
            } else {
                details.push(format!(
                    "[Dry Run] Would clean {}: {:.1} MB across {f} files",
                    target.name,
                    (b as f64) / (1024.0 * 1024.0)
                ));
                freed_bytes += b;
                removed_files += f;
            }
            continue;
        }

        let mut dir_freed = 0u64;
        let mut dir_removed = 0u64;
        if let Ok(entries) = fs::read_dir(&target.path) {
            for entry in entries.flatten() {
                let p = entry.path();
                if let Ok(meta) = entry.metadata() {
                    if meta.is_file() {
                        let len = meta.len();
                        if fs::remove_file(&p).is_ok() {
                            dir_freed += len;
                            dir_removed += 1;
                        } else {
                            skipped_locked += 1;
                        }
                    } else if meta.is_dir() {
                        let (sub_b, sub_f, _) = measure_dir(&p, 3);
                        if fs::remove_dir_all(&p).is_ok() {
                            dir_freed += sub_b;
                            dir_removed += sub_f;
                        } else {
                            skipped_locked += 1;
                        }
                    }
                }
            }
        }
        freed_bytes += dir_freed;
        removed_files += dir_removed;
        details.push(format!(
            "Cleaned {}: {:.1} MB ({dir_removed} files removed)",
            target.name,
            (dir_freed as f64) / (1024.0 * 1024.0)
        ));
    }

    if !skipped_admin.is_empty() {
        details.push(format!(
            "Skipped admin-only cache(s): {} (relaunch as Admin to clean).",
            skipped_admin.join(", ")
        ));
    }

    let freed_mb = (freed_bytes as f64) / (1024.0 * 1024.0);
    let message = if dry_run {
        format!("[Dry Run] Would reclaim {:.1} MB across {removed_files} files.", freed_mb)
    } else {
        format!(
            "Reclaimed {:.1} MB ({removed_files} files removed, {skipped_locked} in-use items safely skipped).",
            freed_mb
        )
    };

    append_audit_log("clean_cache", &location_ids.join(","), dry_run, true, &message);

    ActionResult {
        success: true,
        dry_run,
        message,
        details,
        errors: vec![],
        backup_id: None,
        requires_reboot: false,
        requires_admin: !skipped_admin.is_empty(),
        previous_hz: None,
    }
}
