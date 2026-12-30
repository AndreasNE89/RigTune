use crate::hardware::gpu::{format_friendly_gpu_driver_version, parse_iso_or_wmi_date_age_days};
use crate::models::{
    DriverEntry, DriverReport, DriverUpdateCheckResult, Finding, MotherboardInfo, ProblemDevice,
    Severity, VendorLink, WindowsUpdateDriver, WingetUpgradeItem,
};
use crate::shell::{run_command_silent, run_powershell};
use chrono::Utc;
use serde::Deserialize;
use std::collections::HashSet;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct RawSignedDriver {
    pub device_name: Option<String>,
    pub device_class: Option<String>,
    pub driver_provider_name: Option<String>,
    pub driver_version: Option<String>,
    pub driver_date: Option<String>,
    pub manufacturer: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct RawProblemDevice {
    pub name: Option<String>,
    #[serde(rename = "PNPClass")]
    pub pnp_class: Option<String>,
    #[serde(rename = "PNPDeviceID")]
    pub pnp_device_id: Option<String>,
    pub config_manager_error_code: Option<u32>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct RawBios {
    pub manufacturer: Option<String>,
    #[serde(rename = "SMBIOSBIOSVersion")]
    pub smbios_bios_version: Option<String>,
    pub release_date: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct RawBaseBoard {
    pub manufacturer: Option<String>,
    pub product: Option<String>,
}

pub fn describe_cm_error_code(code: u32) -> &'static str {
    match code {
        1 => "Device is not configured correctly (driver missing or corrupt)",
        10 => "Device cannot start (driver or hardware error)",
        12 => "Cannot find enough free resources for this device",
        18 => "Reinstall the drivers for this device",
        22 => "Device is disabled",
        28 => "Drivers for this device are not installed",
        31 => "Device is not working properly because Windows cannot load required drivers",
        43 => "Windows stopped this device because it reported problems",
        45 => "Hardware device is not currently connected",
        52 => "Windows cannot verify the digital signature for the drivers",
        _ => "Windows Device Manager reported a hardware/driver error",
    }
}

pub fn resolve_motherboard_support_url(manufacturer: &str, product: &str) -> (String, String) {
    let mfr = manufacturer.to_uppercase();
    let encoded_query = product
        .trim()
        .replace(' ', "+")
        .replace('&', "%26");

    if mfr.contains("ASUS") || mfr.contains("ASUSTEK") {
        (
            "ASUS".into(),
            format!("https://www.asus.com/support/download-center/?search={encoded_query}"),
        )
    } else if mfr.contains("MSI") || mfr.contains("MICRO-STAR") {
        (
            "MSI".into(),
            format!("https://www.msi.com/search/{encoded_query}"),
        )
    } else if mfr.contains("GIGABYTE") || mfr.contains("AORUS") {
        (
            "Gigabyte".into(),
            format!("https://www.gigabyte.com/Support?kw={encoded_query}"),
        )
    } else if mfr.contains("ASROCK") {
        (
            "ASRock".into(),
            "https://www.asrock.com/support/index.asp".into(),
        )
    } else if mfr.contains("DELL") || mfr.contains("ALIENWARE") {
        (
            "Dell".into(),
            "https://www.dell.com/support/home/en-us/products".into(),
        )
    } else if mfr.contains("LENOVO") {
        (
            "Lenovo".into(),
            "https://pcsupport.lenovo.com/".into(),
        )
    } else if mfr.contains("HP") || mfr.contains("HEWLETT") {
        (
            "HP".into(),
            "https://support.hp.com/us-en/drivers".into(),
        )
    } else {
        (
            manufacturer.trim().to_string(),
            format!("https://www.google.com/search?q={encoded_query}+bios+drivers"),
        )
    }
}

pub fn analyze_motherboard(raw_board: Option<&RawBaseBoard>, raw_bios: Option<&RawBios>) -> MotherboardInfo {
    let manufacturer = raw_board
        .and_then(|b| b.manufacturer.clone())
        .unwrap_or_else(|| "Unknown".into())
        .trim()
        .to_string();
    let product = raw_board
        .and_then(|b| b.product.clone())
        .unwrap_or_else(|| "Unknown Board".into())
        .trim()
        .to_string();
    let bios_vendor = raw_bios
        .and_then(|b| b.manufacturer.clone())
        .unwrap_or_else(|| "Unknown".into())
        .trim()
        .to_string();
    let bios_version = raw_bios
        .and_then(|b| b.smbios_bios_version.clone())
        .unwrap_or_else(|| "Unknown".into())
        .trim()
        .to_string();

    let (bios_date, age_days) =
        parse_iso_or_wmi_date_age_days(raw_bios.and_then(|b| b.release_date.as_deref()));
    let bios_age_months = age_days.map(|d| (d / 30).max(0));
    let (bios_guide_brand, support_url) = resolve_motherboard_support_url(&manufacturer, &product);

    MotherboardInfo {
        manufacturer,
        product,
        bios_vendor,
        bios_version,
        bios_date,
        bios_age_months,
        bios_guide_brand,
        support_url,
    }
}

fn classify_driver_category(class: &str, device_name: &str, provider: &str) -> Option<&'static str> {
    let c = class.to_uppercase();
    let n = device_name.to_uppercase();
    let p = provider.to_uppercase();

    // Filter out noisy software/virtual pseudo-devices
    if n.contains("WAN MINIPORT")
        || n.contains("KERNEL DEBUG")
        || n.contains("VIRTUAL ADAPTER")
        || n.contains("VIRTUAL AUDIO")
        || n.contains("STREAMING AUDIO")
        || n.contains("HANDS-FREE AUDIO")
        || n.contains("STEAM STREAMING")
        || n.contains("OCULUS VIRTUAL")
        || n.contains("LOOPBACK")
        || n.contains("REMOTE NDIS")
        || n.contains("MICROSOFT WI-FI DIRECT")
        || n.contains("BLUETOOTH DEVICE (RFCOMM")
        || n.contains("ROOT ENUMERATOR")
    {
        return None;
    }

    if c == "DISPLAY" {
        return Some("GPU / Display");
    }
    if c == "NET" {
        if n.contains("ETHERNET")
            || n.contains("WI-FI")
            || n.contains("WIFI")
            || n.contains("WIRELESS")
            || n.contains("REALTEK")
            || n.contains("INTEL")
            || n.contains("MEDIATEK")
            || n.contains("QUALCOMM")
            || n.contains("KILLER")
            || n.contains("BROADCOM")
            || n.contains("MARVELL")
        {
            return Some("Network");
        }
        return None;
    }
    if c == "MEDIA" {
        if n.contains("AUDIO") || n.contains("SOUND") || n.contains("REALTEK") || n.contains("NVIDIA") || n.contains("AMD") {
            return Some("Audio");
        }
        return None;
    }
    if c == "SCSIADAPTER" || c == "HDC" {
        if n.contains("NVM") || n.contains("AHCI") || n.contains("SATA") || n.contains("RAID") || n.contains("STOR") {
            return Some("Storage");
        }
        return None;
    }
    if c == "BLUETOOTH" {
        if n.contains("ADAPTER") || n.contains("RADIO") || n.contains("INTEL") || n.contains("REALTEK") || n.contains("MEDIATEK") || n.contains("QUALCOMM") {
            return Some("Bluetooth");
        }
        return None;
    }
    if c == "SYSTEM"
        && (n.contains("CHIPSET")
            || n.contains("SMBUS")
            || n.contains("PSP")
            || n.contains("3D V-CACHE")
            || n.contains("PPM")
            || n.contains("MANAGEMENT ENGINE")
            || n.contains("THUNDERBOLT")
            || (n.contains("GPIO") && (p.contains("AMD") || p.contains("INTEL"))))
        && !p.contains("MICROSOFT")
    {
        return Some("Chipset");
    }
    None
}

fn driver_support_url(category: &str, provider: &str, device_name: &str, mobo_url: &str) -> String {
    let p = provider.to_uppercase();
    let n = device_name.to_uppercase();
    if p.contains("NVIDIA") || n.contains("NVIDIA") {
        "https://www.nvidia.com/en-us/drivers/".into()
    } else if p.contains("AMD") || p.contains("ADVANCED MICRO") || n.contains("RADEON") || n.contains("AMD") {
        "https://www.amd.com/en/support/download/drivers.html".into()
    } else if p.contains("INTEL") || n.contains("INTEL") {
        "https://www.intel.com/content/www/us/en/support/detect.html".into()
    } else if category == "Chipset" || category == "Audio" || category == "Network" || category == "Bluetooth" {
        mobo_url.to_string()
    } else {
        "ms-settings:windowsupdate".into()
    }
}

/// Evaluate driver freshness with category-aware thresholds and Windows Inbox driver recognition.
/// Note: Microsoft intentionally stamps current Windows 10/11 inbox drivers (version 10.0.xxxxx)
/// with the synthetic date 2006-06-21 so vendor drivers always win PnP ranking.
pub fn evaluate_driver_freshness(
    category: &str,
    age_days: Option<i64>,
    is_generic_microsoft: bool,
    device_name: &str,
    version_raw: &str,
    date_str: Option<&str>,
) -> (Severity, String) {
    if device_name.to_uppercase().contains("MICROSOFT BASIC DISPLAY") {
        return (Severity::Critical, "Generic Basic Driver".into());
    }
    if is_generic_microsoft && category == "GPU / Display" {
        return (Severity::Critical, "Missing Vendor Driver".into());
    }

    // Current Windows 10/11 inbox drivers (e.g., Standard NVM Express / AHCI / Storage Spaces)
    // carry version 10.0.xxxxx and Microsoft's synthetic 2006-06-21 timestamp.
    if is_generic_microsoft
        && version_raw.starts_with("10.0.")
        && date_str.is_some_and(|d| d.starts_with("2006-"))
    {
        return (Severity::Optimal, "Windows Inbox".into());
    }

    let Some(days) = age_days else {
        return (Severity::Info, "Unknown Date".into());
    };

    let (warn_days, info_days) = match category {
        "GPU / Display" => (240, 120),
        "Chipset" => (600, 365),
        "Network" | "Bluetooth" => (540, 300),
        "Audio" | "Storage" => (730, 365),
        _ => (540, 300),
    };

    if days > warn_days {
        (Severity::Warning, format!("Outdated ({} mo)", days / 30))
    } else if days > info_days {
        (Severity::Info, format!("Aging ({} mo)", days / 30))
    } else {
        (Severity::Optimal, "Up to date".into())
    }
}

pub fn analyze_drivers(
    raw_drivers: &[RawSignedDriver],
    raw_problems: &[RawProblemDevice],
    motherboard: &MotherboardInfo,
    cpu_vendor: &str,
) -> DriverReport {
    let mut problem_devices = Vec::new();
    for p in raw_problems {
        let code = p.config_manager_error_code.unwrap_or(0);
        // Ignore code 22 (user intentionally disabled device) or 0 (OK)
        if code == 0 || code == 22 {
            continue;
        }
        problem_devices.push(ProblemDevice {
            name: p.name.clone().unwrap_or_else(|| "Unknown Device".into()),
            class: p.pnp_class.clone().unwrap_or_else(|| "Unknown".into()),
            instance_id: p.pnp_device_id.clone().unwrap_or_default(),
            error_code: code,
            error_description: describe_cm_error_code(code).to_string(),
        });
    }

    let mut seen = HashSet::new();
    let mut critical_drivers = Vec::new();

    for d in raw_drivers {
        let device_name = d.device_name.clone().unwrap_or_default().trim().to_string();
        if device_name.is_empty() {
            continue;
        }
        let class = d.device_class.clone().unwrap_or_default();
        let provider = d
            .driver_provider_name
            .clone()
            .or_else(|| d.manufacturer.clone())
            .unwrap_or_else(|| "Unknown".into())
            .trim()
            .to_string();

        let Some(category) = classify_driver_category(&class, &device_name, &provider) else {
            continue;
        };

        let dedup_key = format!("{}::{}", category, device_name.to_lowercase());
        if !seen.insert(dedup_key) {
            continue;
        }

        let version_raw = d.driver_version.clone().unwrap_or_else(|| "N/A".into()).trim().to_string();
        let vendor_hint = if provider.to_uppercase().contains("NVIDIA") {
            "NVIDIA"
        } else if provider.to_uppercase().contains("AMD") {
            "AMD"
        } else {
            &provider
        };
        let version_friendly = if category == "GPU / Display" {
            format_friendly_gpu_driver_version(vendor_hint, &version_raw)
        } else {
            version_raw.clone()
        };

        let (date, age_days) = parse_iso_or_wmi_date_age_days(d.driver_date.as_deref());
        let is_generic_microsoft = provider.eq_ignore_ascii_case("Microsoft");
        let (sev, label) = evaluate_driver_freshness(
            category,
            age_days,
            is_generic_microsoft,
            &device_name,
            &version_raw,
            date.as_deref(),
        );
        let support_url = driver_support_url(category, &provider, &device_name, &motherboard.support_url);

        critical_drivers.push(DriverEntry {
            category: category.to_string(),
            device_name,
            provider,
            version_raw,
            version_friendly,
            date,
            age_days,
            is_generic_microsoft,
            status: sev,
            status_label: label,
            support_url,
        });
    }

    // Add UEFI / BIOS firmware entry so users see BIOS freshness in one unified Drivers & Firmware screen
    let bios_age_days = motherboard.bios_age_months.map(|m| m * 30);
    let (bios_sev, bios_label) = match motherboard.bios_age_months {
        Some(m) if m >= 18 => (Severity::Warning, format!("Aging BIOS ({m} mo)")),
        Some(m) if m >= 10 => (Severity::Info, format!("{m} months old")),
        Some(_) => (Severity::Optimal, "Recent BIOS".into()),
        None => (Severity::Info, "Date Unknown".into()),
    };
    critical_drivers.push(DriverEntry {
        category: "BIOS / UEFI".into(),
        device_name: format!("{} {}", motherboard.manufacturer, motherboard.product),
        provider: motherboard.bios_vendor.clone(),
        version_raw: motherboard.bios_version.clone(),
        version_friendly: format!("BIOS {}", motherboard.bios_version),
        date: motherboard.bios_date.clone(),
        age_days: bios_age_days,
        is_generic_microsoft: false,
        status: bios_sev,
        status_label: bios_label,
        support_url: motherboard.support_url.clone(),
    });

    // Order by severity (Critical -> Warning -> Info -> Optimal), then category
    critical_drivers.sort_by_key(|e| {
        let sev_rank = match e.status {
            Severity::Critical => 0,
            Severity::Warning => 1,
            Severity::Info => 2,
            Severity::Optimal => 3,
        };
        (sev_rank, e.category.clone(), e.device_name.clone())
    });

    let outdated_count = critical_drivers
        .iter()
        .filter(|d| d.status == Severity::Warning || d.status == Severity::Critical)
        .count();
    let aging_count = critical_drivers
        .iter()
        .filter(|d| d.status == Severity::Info)
        .count();
    let problem_count = problem_devices.len();

    // Build tailored official vendor portal links based on detected hardware
    let mut vendor_links = Vec::new();
    if critical_drivers.iter().any(|d| d.provider.to_uppercase().contains("NVIDIA")) {
        vendor_links.push(VendorLink {
            category: "GPU".into(),
            label: "NVIDIA Official Drivers".into(),
            url: "https://www.nvidia.com/en-us/drivers/".into(),
            reason: "Latest Game Ready / Studio drivers for your NVIDIA GPU".into(),
        });
    }
    if cpu_vendor.to_uppercase().contains("AMD")
        || critical_drivers.iter().any(|d| d.provider.to_uppercase().contains("AMD"))
    {
        vendor_links.push(VendorLink {
            category: "Chipset / GPU".into(),
            label: "AMD Chipset & Radeon Drivers".into(),
            url: "https://www.amd.com/en/support/download/drivers.html".into(),
            reason: "Official AMD Chipset, 3D V-Cache Optimizer, and Adrenalin GPU drivers".into(),
        });
    }
    if cpu_vendor.to_uppercase().contains("INTEL")
        || critical_drivers.iter().any(|d| d.provider.to_uppercase().contains("INTEL"))
    {
        vendor_links.push(VendorLink {
            category: "Chipset / Network".into(),
            label: "Intel Driver & Support Assistant".into(),
            url: "https://www.intel.com/content/www/us/en/support/detect.html".into(),
            reason: "Official Intel Chipset, Wi-Fi, Ethernet, Bluetooth, and Arc GPU updates".into(),
        });
    }
    vendor_links.push(VendorLink {
        category: "Motherboard & BIOS".into(),
        label: format!("{} Support ({})", motherboard.bios_guide_brand, motherboard.product),
        url: motherboard.support_url.clone(),
        reason: "Motherboard BIOS updates (AGESA/microcode), LAN, Wi-Fi, and Audio drivers".into(),
    });

    let mut findings = Vec::new();
    let mut status = Severity::Optimal;

    if problem_count > 0 {
        status = Severity::Critical;
        findings.push(Finding {
            id: "drivers-problem-devices".to_string(),
            severity: Severity::Critical,
            title: format!("{problem_count} Device Manager error(s) detected"),
            summary: format!(
                "Devices with missing or failing drivers: {}",
                problem_devices
                    .iter()
                    .take(3)
                    .map(|p| format!("{} (Code {})", p.name, p.error_code))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            recommendation: "Install missing chipset/peripheral drivers from your motherboard or hardware vendor, or run Windows Update Driver Scan.".to_string(),
            impact: "Critical — restores missing hardware acceleration, USB/PCIe devices, or power management".to_string(),
        });
    }

    if outdated_count > 0 {
        if status != Severity::Critical {
            status = Severity::Warning;
        }
        findings.push(Finding {
            id: "drivers-outdated".to_string(),
            severity: Severity::Warning,
            title: format!("{outdated_count} core hardware driver/firmware component(s) are outdated"),
            summary: "Keeping GPU, chipset, LAN/Wi-Fi, and BIOS current improves clock boosting, memory stability, and security.".to_string(),
            recommendation: "Use the Drivers & Firmware tab to check Windows Update drivers or jump directly to your vendor's official driver portal.".to_string(),
            impact: "Medium–High — performance, stability, and security fixes".to_string(),
        });
    }

    if findings.is_empty() {
        findings.push(Finding {
            id: "drivers-healthy".to_string(),
            severity: Severity::Optimal,
            title: "All critical hardware drivers healthy and current".to_string(),
            summary: format!(
                "Scanned {} signed drivers ({} core hardware components monitored) with 0 Device Manager errors.",
                raw_drivers.len(),
                critical_drivers.len()
            ),
            recommendation: "Run an on-demand Windows Update driver scan periodically to stay current.".to_string(),
            impact: "Optimal".to_string(),
        });
    }

    DriverReport {
        total_signed_drivers: raw_drivers.len(),
        problem_devices,
        critical_drivers,
        outdated_count,
        aging_count,
        problem_count,
        vendor_links,
        status,
        findings,
    }
}

/// On-demand read-only scan of Windows Update Agent for available Driver updates + `winget upgrade` for hardware tools.
pub fn check_online_driver_updates() -> DriverUpdateCheckResult {
    let mut notes = Vec::new();

    // 1. Read-only Windows Update Agent COM query for pending Driver updates
    let wu_script = r#"
try {
    $session = New-Object -ComObject Microsoft.Update.Session
    $searcher = $session.CreateUpdateSearcher()
    $res = $searcher.Search("IsInstalled=0 and Type='Driver'")
    $items = @()
    foreach ($u in $res.Updates) {
        $items += [PSCustomObject]@{
            title = $u.Title
            driverClass = if ($u.DriverClass) { $u.DriverClass } else { 'Driver' }
            driverManufacturer = if ($u.DriverManufacturer) { $u.DriverManufacturer } else { 'Microsoft / OEM' }
            driverVerDate = if ($u.DriverVerDate) { $u.DriverVerDate.ToString('yyyy-MM-dd') } else { $null }
            isDownloaded = [bool]$u.IsDownloaded
        }
    }
    $items | ConvertTo-Json -Compress -Depth 3
} catch {
    "[]"
}
"#;

    let mut windows_update_drivers = Vec::new();
    match run_powershell(wu_script) {
        Ok(json) if !json.is_empty() => {
            if let Ok(list) = serde_json::from_str::<Vec<WindowsUpdateDriver>>(&json) {
                windows_update_drivers = list;
            } else if let Ok(single) = serde_json::from_str::<WindowsUpdateDriver>(&json) {
                windows_update_drivers.push(single);
            }
        }
        Err(e) => notes.push(format!("Windows Update driver query skipped: {e}")),
        _ => {}
    }

    // 2. Winget upgrade scan (read-only) filtering hardware/runtime companions
    let mut winget_upgrades = Vec::new();
    match run_command_silent(
        "winget",
        &[
            "upgrade",
            "--accept-source-agreements",
            "--disable-interactivity",
        ],
    ) {
        Ok(out) => {
            winget_upgrades = parse_winget_upgrade_output(&out);
        }
        Err(e) => notes.push(format!("Winget check unavailable: {e}")),
    }

    if windows_update_drivers.is_empty() {
        notes.push("Windows Update reports 0 pending driver packages.".to_string());
    }

    DriverUpdateCheckResult {
        checked_at: Utc::now().to_rfc3339(),
        windows_update_drivers,
        winget_upgrades,
        notes,
    }
}

pub fn parse_winget_upgrade_output(output: &str) -> Vec<WingetUpgradeItem> {
    let mut items = Vec::new();
    let mut in_table = false;

    let hw_keywords = [
        "nvidia", "amd", "intel", "realtek", "asus", "msi", "gigabyte", "corsair", "logitech",
        "razer", "steelseries", "directx", "vcredist", "vulkan", "opencl", "cpu-z", "hwinfo",
        "msi afterburner", "samsung magician", "kingston", "western digital", "crucial",
    ];

    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("---") {
            in_table = true;
            continue;
        }
        if !in_table || trimmed.is_empty() || trimmed.contains("upgrades available") || trimmed.contains("package(s) have version") {
            continue;
        }

        // Winget columns are separated by 2+ spaces
        let cols: Vec<&str> = split_multi_space(trimmed);
        if cols.len() >= 4 {
            let name = cols[0].to_string();
            let id = cols[1].to_string();
            let current_version = cols[2].to_string();
            let available_version = cols[3].to_string();
            let combined = format!("{} {}", name.to_lowercase(), id.to_lowercase());
            let is_hardware_related = hw_keywords.iter().any(|kw| combined.contains(kw));
            items.push(WingetUpgradeItem {
                name,
                id,
                current_version,
                available_version,
                is_hardware_related,
            });
        }
    }

    // Put hardware-related upgrades first
    items.sort_by_key(|i| !i.is_hardware_related);
    items
}

fn split_multi_space(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = line.as_bytes();
    let mut start = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b' ' {
            let mut j = i;
            while j < bytes.len() && bytes[j] == b' ' {
                j += 1;
            }
            if j - i >= 2 {
                let seg = line[start..i].trim();
                if !seg.is_empty() {
                    out.push(seg);
                }
                start = j;
            }
            i = j;
        } else {
            i += 1;
        }
    }
    if start < line.len() {
        let seg = line[start..].trim();
        if !seg.is_empty() {
            out.push(seg);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_out_virtual_streaming_audio_pseudo_devices() {
        assert_eq!(
            classify_driver_category("MEDIA", "AMD Streaming Audio Device", "AMD"),
            None
        );
        assert_eq!(
            classify_driver_category(
                "MEDIA",
                "NVIDIA Virtual Audio Device (Wave Extensible) (WDM)",
                "NVIDIA"
            ),
            None
        );
        assert_eq!(
            classify_driver_category("MEDIA", "Realtek USB Audio", "Realtek"),
            Some("Audio")
        );
    }

    #[test]
    fn resolves_asus_support_url() {
        let (brand, url) = resolve_motherboard_support_url("ASUSTeK COMPUTER INC.", "ROG STRIX B850-E GAMING WIFI");
        assert_eq!(brand, "ASUS");
        assert!(url.contains("asus.com"));
        assert!(url.contains("ROG+STRIX+B850-E"));
    }

    #[test]
    fn flags_device_manager_error_devices() {
        let mobo = analyze_motherboard(None, None);
        let problems = vec![RawProblemDevice {
            name: Some("PCI Encryption/Decryption Controller".into()),
            pnp_class: Some("System".into()),
            pnp_device_id: Some("PCI\\VEN_1022&DEV_1649".into()),
            config_manager_error_code: Some(28),
        }];
        let rep = analyze_drivers(&[], &problems, &mobo, "AuthenticAMD");
        assert_eq!(rep.problem_count, 1);
        assert_eq!(rep.status, Severity::Critical);
        assert!(rep.problem_devices[0].error_description.contains("not installed"));
    }

    #[test]
    fn recognizes_windows_2006_inbox_nvme_driver_as_optimal() {
        let (sev, label) = evaluate_driver_freshness(
            "Storage",
            Some(7490),
            true,
            "Standard NVM Express Controller",
            "10.0.26100.10248",
            Some("2006-06-21"),
        );
        assert_eq!(sev, Severity::Optimal);
        assert_eq!(label, "Windows Inbox");

        // Genuine 2015 non-inbox Realtek driver should still flag as Warning
        let (sev2, _) = evaluate_driver_freshness(
            "Network",
            Some(4200),
            true,
            "Realtek(R) PCI(e) Ethernet Controller",
            "9.1.412.2015",
            Some("2015-04-12"),
        );
        assert_eq!(sev2, Severity::Warning);
    }

    #[test]
    fn parses_winget_upgrade_table() {
        let sample = "Name                         Id                         Version   Available Source\n----------------------------------------------------------------------------------\nNVIDIA App                   Nvidia.NvidiaApp           10.0.1    11.0.2    winget\n7-Zip                        7zip.7zip                  24.08     24.09     winget\n2 upgrades available.";
        let parsed = parse_winget_upgrade_output(sample);
        assert_eq!(parsed.len(), 2);
        assert!(parsed[0].is_hardware_related);
        assert_eq!(parsed[0].id, "Nvidia.NvidiaApp");
    }
}
