use crate::models::{ActionResult, CacheLocation, CacheSummary};
use crate::safety::append_audit_log;
use std::fs;
use std::path::{Path, PathBuf};

fn measure_dir(path: &Path, max_depth: usize) -> (u64, u64) {
    if !path.exists() {
        return (0, 0);
    }
    let mut bytes = 0u64;
    let mut files = 0u64;
    let mut stack = vec![(path.to_path_buf(), 0usize)];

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
    (bytes, files)
}

fn known_cache_targets() -> Vec<(&'static str, &'static str, PathBuf, bool)> {
    let mut targets = Vec::new();
    if let Ok(temp) = std::env::var("TEMP") {
        targets.push(("user_temp", "User Temporary Files (%TEMP%)", PathBuf::from(temp), false));
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        targets.push((
            "dx_shader_cache",
            "DirectX Shader Cache",
            PathBuf::from(&local).join("D3DSCache"),
            false,
        ));
        targets.push((
            "crash_dumps",
            "Local App Crash Dumps",
            PathBuf::from(&local).join("CrashDumps"),
            false,
        ));
    }
    targets.push((
        "windows_temp",
        "Windows System Temp (C:\\Windows\\Temp)",
        PathBuf::from(r"C:\Windows\Temp"),
        true,
    ));
    targets
}

pub fn scan_caches() -> CacheSummary {
    let mut locations = Vec::new();
    let mut total_mb = 0.0;

    for (id, name, path, requires_admin) in known_cache_targets() {
        let (bytes, files) = measure_dir(&path, 4);
        let size_mb = ((bytes as f64) / (1024.0 * 1024.0) * 10.0).round() / 10.0;
        total_mb += size_mb;
        locations.push(CacheLocation {
            id: id.to_string(),
            name: name.to_string(),
            path: path.to_string_lossy().to_string(),
            size_mb,
            file_count: files,
            safe_to_clean: true,
            requires_admin,
        });
    }

    CacheSummary {
        total_reclaimable_mb: (total_mb * 10.0).round() / 10.0,
        locations,
    }
}

/// Clean selected safe cache directories, skipping any files currently locked by running processes.
pub fn clean_caches(location_ids: &[String], dry_run: bool) -> ActionResult {
    let targets = known_cache_targets();
    let selected: Vec<_> = targets
        .into_iter()
        .filter(|(id, _, _, _)| location_ids.is_empty() || location_ids.iter().any(|x| x == id || x == "safe"))
        .collect();

    if selected.is_empty() {
        return ActionResult {
            success: false,
            dry_run,
            message: "No cache locations matched.".into(),
            details: vec![],
            backup_id: None,
            requires_reboot: false,
            requires_admin: false,
        };
    }

    let mut freed_bytes = 0u64;
    let mut removed_files = 0u64;
    let mut skipped_locked = 0u64;
    let mut details = Vec::new();

    for (_id, name, path, _) in selected {
        if !path.exists() {
            continue;
        }
        if dry_run {
            let (b, f) = measure_dir(&path, 4);
            details.push(format!(
                "[Dry Run] Would clean {name}: {:.1} MB across {f} files",
                (b as f64) / (1024.0 * 1024.0)
            ));
            freed_bytes += b;
            removed_files += f;
            continue;
        }

        let mut dir_freed = 0u64;
        let mut dir_removed = 0u64;
        if let Ok(entries) = fs::read_dir(&path) {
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
                        let (sub_b, sub_f) = measure_dir(&p, 3);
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
            "Cleaned {name}: {:.1} MB ({dir_removed} files removed)",
            (dir_freed as f64) / (1024.0 * 1024.0)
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
        backup_id: None,
        requires_reboot: false,
        requires_admin: false,
    }
}
