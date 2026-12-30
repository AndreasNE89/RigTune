use crate::hardware::gpu::PcieLinkInfo;
use crate::models::{Finding, Severity, StorageDrive, StorageReport, VolumeSpace};
use crate::shell::run_command_silent;
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct RawPhysicalDisk {
    pub friendly_name: Option<String>,
    pub media_type: Option<u16>,
    pub bus_type: Option<u16>,
    pub health_status: Option<u16>,
    pub firmware_version: Option<String>,
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct RawDiskDrivePnp {
    pub model: Option<String>,
    #[serde(rename = "PNPDeviceID")]
    pub pnp_device_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct RawLogicalDisk {
    #[serde(rename = "DeviceID")]
    pub device_id: Option<String>,
    pub volume_name: Option<String>,
    pub size: Option<u64>,
    pub free_space: Option<u64>,
}

pub fn decode_bus_type(code: u16) -> String {
    match code {
        3 => "ATA".into(),
        7 => "USB".into(),
        8 => "RAID".into(),
        10 => "SAS".into(),
        11 => "SATA".into(),
        14 => "Virtual".into(),
        17 => "NVMe".into(),
        _ => format!("Bus({code})"),
    }
}

pub fn decode_media_type(code: u16) -> String {
    match code {
        3 => "HDD".into(),
        4 => "SSD".into(),
        5 => "SCM".into(),
        _ => "Unspecified".into(),
    }
}

pub fn decode_health_status(code: u16) -> (String, Severity) {
    match code {
        0 => ("Healthy".into(), Severity::Optimal),
        1 => ("Warning".into(), Severity::Warning),
        2 => ("Unhealthy".into(), Severity::Critical),
        _ => ("Unknown".into(), Severity::Info),
    }
}

/// Parse `fsutil behavior query DisableDeleteNotify` output.
/// Value `0` means TRIM is ENABLED; value `1` means TRIM is DISABLED!
pub fn parse_trim_output(output: &str) -> (Option<bool>, Option<bool>) {
    let mut ntfs = None;
    let mut refs = None;

    for line in output.lines() {
        let lower = line.to_lowercase();
        if lower.contains("ntfs") && lower.contains("disabledeletenotify") {
            if lower.contains("= 0") {
                ntfs = Some(true);
            } else if lower.contains("= 1") {
                ntfs = Some(false);
            }
        } else if lower.contains("refs") && lower.contains("disabledeletenotify") {
            if lower.contains("= 0") {
                refs = Some(true);
            } else if lower.contains("= 1") {
                refs = Some(false);
            }
        } else if lower.contains("disabledeletenotify") && ntfs.is_none() {
            if lower.contains("= 0") {
                ntfs = Some(true);
            } else if lower.contains("= 1") {
                ntfs = Some(false);
            }
        }
    }
    (ntfs, refs)
}

pub fn query_trim_status() -> (Option<bool>, Option<bool>) {
    let out = run_command_silent("fsutil", &["behavior", "query", "DisableDeleteNotify"]).unwrap_or_default();
    parse_trim_output(&out)
}

pub fn analyze_storage(
    raw_disks: &[RawPhysicalDisk],
    raw_volumes: &[RawLogicalDisk],
    nvme_pcie_by_model: &HashMap<String, PcieLinkInfo>,
    trim_ntfs: Option<bool>,
    trim_refs: Option<bool>,
) -> StorageReport {
    let mut drives = Vec::new();
    let mut has_ssd = false;
    let mut status = Severity::Optimal;
    let mut findings = Vec::new();

    for d in raw_disks {
        let media = decode_media_type(d.media_type.unwrap_or(0));
        let bus = decode_bus_type(d.bus_type.unwrap_or(0));
        if media == "SSD" || bus == "NVMe" {
            has_ssd = true;
        }
        let (health_label, mut drv_sev) = decode_health_status(d.health_status.unwrap_or(0));
        let size_gb = ((d.size.unwrap_or(0) as f64) / 1_000_000_000.0 * 10.0).round() / 10.0;
        let model = d
            .friendly_name
            .clone()
            .unwrap_or_else(|| "Unknown Drive".into())
            .trim()
            .to_string();

        let pcie = if bus == "NVMe" {
            nvme_pcie_by_model.get(&model.to_uppercase())
        } else {
            None
        };
        let pcie_cur_gen = pcie.and_then(|p| p.current_speed);
        let pcie_max_gen = pcie.and_then(|p| p.max_speed);
        let pcie_cur_w = pcie.and_then(|p| p.current_width);
        let pcie_max_w = pcie.and_then(|p| p.max_width);

        if bus == "NVMe" {
            if let (Some(cw), Some(mw)) = (pcie_cur_w, pcie_max_w) {
                if cw > 0 && mw > cw {
                    if drv_sev == Severity::Optimal {
                        drv_sev = Severity::Warning;
                    }
                    if status == Severity::Optimal {
                        status = Severity::Warning;
                    }
                    findings.push(Finding {
                        id: format!("storage-nvme-lanes-{}", drives.len()),
                        severity: Severity::Warning,
                        title: format!("NVMe {model} running at PCIe x{cw} instead of x{mw}"),
                        summary: format!(
                            "Drive supports x{mw} lanes but negotiated x{cw}. Check M.2 slot lane sharing or BIOS bifurcation."
                        ),
                        recommendation: "Move this NVMe drive to a dedicated x4 M.2 slot if available.".to_string(),
                        impact: "Medium — reduces peak sequential NVMe throughput".to_string(),
                    });
                }
            }
        }

        if drv_sev == Severity::Critical {
            status = Severity::Critical;
            findings.push(Finding {
                id: format!("storage-unhealthy-{}", drives.len()),
                severity: Severity::Critical,
                title: format!("Drive health critical: {model}"),
                summary: "Windows Storage reports this disk as Unhealthy. Back up critical data immediately.".to_string(),
                recommendation: "Back up your data and inspect SMART diagnostics with the drive vendor's utility.".to_string(),
                impact: "Critical — imminent data loss or severe I/O stalls".to_string(),
            });
        } else if health_label == "Warning" && status != Severity::Critical {
            status = Severity::Warning;
            findings.push(Finding {
                id: format!("storage-warning-{}", drives.len()),
                severity: Severity::Warning,
                title: format!("Drive health warning: {model}"),
                summary: "Windows Storage reports a Warning status on this drive.".to_string(),
                recommendation: "Check SMART health and firmware updates via the SSD vendor utility.".to_string(),
                impact: "High — potential reliability or performance degradation".to_string(),
            });
        }

        drives.push(StorageDrive {
            model,
            bus_type: bus,
            media_type: media,
            size_gb,
            health_status: health_label,
            firmware_version: d
                .firmware_version
                .clone()
                .unwrap_or_else(|| "N/A".into())
                .trim()
                .to_string(),
            pcie_current_gen: pcie_cur_gen,
            pcie_max_gen,
            pcie_current_width: pcie_cur_w,
            pcie_max_width: pcie_max_w,
            status: drv_sev,
        });
    }

    let mut volumes = Vec::new();
    for v in raw_volumes {
        let total = v.size.unwrap_or(0);
        if total == 0 {
            continue;
        }
        let free = v.free_space.unwrap_or(0);
        let total_gb = ((total as f64) / (1024.0 * 1024.0 * 1024.0) * 10.0).round() / 10.0;
        let free_gb = ((free as f64) / (1024.0 * 1024.0 * 1024.0) * 10.0).round() / 10.0;
        let free_pct = ((free as f64 / total as f64) * 1000.0).round() / 10.0;
        let letter = v.device_id.clone().unwrap_or_else(|| "?".into());

        let vol_sev = if free_pct < 8.0 {
            Severity::Warning
        } else if free_pct < 15.0 {
            Severity::Info
        } else {
            Severity::Optimal
        };

        if vol_sev == Severity::Warning {
            if status == Severity::Optimal {
                status = Severity::Warning;
            }
            findings.push(Finding {
                id: format!("storage-low-space-{}", letter.trim_end_matches(':')),
                severity: Severity::Warning,
                title: format!("Volume {letter} is nearly full ({free_pct:.1}% free)"),
                summary: format!(
                    "Only {free_gb:.1} GB free out of {total_gb:.1} GB. SSDs lose dynamic SLC write-cache speed and wear faster when below 10% free space."
                ),
                recommendation: "Run RigTune Cache Cleanup or free at least 10–15% capacity on this volume.".to_string(),
                impact: "Medium — restores full SSD write speeds and extends NAND lifespan".to_string(),
            });
        }

        volumes.push(VolumeSpace {
            drive_letter: letter,
            label: v.volume_name.clone().unwrap_or_default().trim().to_string(),
            total_gb,
            free_gb,
            free_percent: free_pct,
            status: vol_sev,
        });
    }

    if has_ssd && trim_ntfs == Some(false) {
        status = Severity::Critical;
        findings.push(Finding {
            id: "storage-trim-disabled".to_string(),
            severity: Severity::Critical,
            title: "SSD TRIM is disabled on NTFS".to_string(),
            summary: "DisableDeleteNotify is set to 1, preventing Windows from issuing TRIM commands to your SSDs.".to_string(),
            recommendation: "Enable NTFS TRIM in one click via RigTune (`fsutil behavior set DisableDeleteNotify 0`).".to_string(),
            impact: "High — prevents long-term SSD write slowdown and unnecessary flash wear".to_string(),
        });
    }

    if findings.is_empty() {
        findings.push(Finding {
            id: "storage-optimal".to_string(),
            severity: Severity::Optimal,
            title: "Storage health, TRIM, and free space look optimal".to_string(),
            summary: format!("{} physical drive(s) healthy with NTFS TRIM active.", drives.len()),
            recommendation: "No storage adjustments needed.".to_string(),
            impact: "Optimal".to_string(),
        });
    }

    StorageReport {
        drives,
        volumes,
        trim_ntfs_enabled: trim_ntfs,
        trim_refs_enabled: trim_refs,
        status,
        findings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_fsutil_trim_enabled_and_disabled() {
        let enabled = "NTFS DisableDeleteNotify = 0  (Disabled)\nReFS DisableDeleteNotify = 0  (Disabled)";
        assert_eq!(parse_trim_output(enabled), (Some(true), Some(true)));

        let disabled = "NTFS DisableDeleteNotify = 1  (Enabled)\nReFS DisableDeleteNotify = 0  (Disabled)";
        assert_eq!(parse_trim_output(disabled), (Some(false), Some(true)));
    }

    #[test]
    fn flags_disabled_trim_on_nvme() {
        let disks = vec![RawPhysicalDisk {
            friendly_name: Some("KINGSTON SFYRD2000G".into()),
            media_type: Some(4),
            bus_type: Some(17),
            health_status: Some(0),
            firmware_version: Some("EIFK31.7".into()),
            size: Some(2_000_000_000_000),
        }];
        let rep = analyze_storage(&disks, &[], &HashMap::new(), Some(false), Some(true));
        assert_eq!(rep.status, Severity::Critical);
        assert!(rep.findings.iter().any(|f| f.id == "storage-trim-disabled"));
    }

    #[test]
    fn flags_nvme_pcie_lane_bottleneck() {
        let disks = vec![RawPhysicalDisk {
            friendly_name: Some("KINGSTON SFYRD2000G".into()),
            media_type: Some(4),
            bus_type: Some(17),
            health_status: Some(0),
            firmware_version: Some("EIFK31.7".into()),
            size: Some(2_000_000_000_000),
        }];
        let mut map = HashMap::new();
        map.insert(
            "KINGSTON SFYRD2000G".to_string(),
            PcieLinkInfo {
                instance_id: "SCSI\\NVME".into(),
                current_speed: Some(4),
                max_speed: Some(4),
                current_width: Some(2),
                max_width: Some(4),
            },
        );
        let rep = analyze_storage(&disks, &[], &map, Some(true), Some(true));
        assert_eq!(rep.status, Severity::Warning);
        assert_eq!(rep.drives[0].pcie_current_gen, Some(4));
        assert_eq!(rep.drives[0].pcie_current_width, Some(2));
        assert!(rep.findings.iter().any(|f| f.id == "storage-nvme-lanes-0"));
    }

    #[test]
    fn ignores_parent_pcie_controller_for_sata_drives() {
        let disks = vec![RawPhysicalDisk {
            friendly_name: Some("Samsung SSD 860 EVO 1TB".into()),
            media_type: Some(4),
            bus_type: Some(11), // SATA
            health_status: Some(0),
            firmware_version: Some("RVT04B6Q".into()),
            size: Some(1_000_000_000_000),
        }];
        let mut map = HashMap::new();
        map.insert(
            "SAMSUNG SSD 860 EVO 1TB".to_string(),
            PcieLinkInfo {
                instance_id: "SCSI\\SATA".into(),
                current_speed: Some(2),
                max_speed: Some(2),
                current_width: Some(1),
                max_width: Some(1),
            },
        );
        let rep = analyze_storage(&disks, &[], &map, Some(true), Some(true));
        assert_eq!(rep.drives[0].bus_type, "SATA");
        assert_eq!(rep.drives[0].pcie_current_gen, None);
        assert_eq!(rep.drives[0].pcie_current_width, None);
    }
}
