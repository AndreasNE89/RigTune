use crate::models::{Finding, GpuReport, Severity};
use crate::shell::run_command_silent;
use chrono::{NaiveDate, Utc};
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct RawVideoController {
    pub name: Option<String>,
    pub driver_version: Option<String>,
    pub driver_date: Option<String>,
    #[serde(rename = "AdapterRAM")]
    pub adapter_ram: Option<u64>,
    #[serde(rename = "PNPDeviceID")]
    pub pnp_device_id: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct DxgiAdapterInfo {
    pub name: String,
    pub vendor_id: u32,
    pub dedicated_vram_mb: u64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PcieLinkInfo {
    pub instance_id: String,
    pub current_speed: Option<u32>,
    pub max_speed: Option<u32>,
    pub current_width: Option<u32>,
    pub max_width: Option<u32>,
}

#[derive(Debug, Clone, Default)]
pub struct NvidiaLiveInfo {
    pub name: String,
    pub driver_version: String,
    pub current_core_mhz: Option<u32>,
    pub max_core_mhz: Option<u32>,
    pub current_mem_mhz: Option<u32>,
    pub max_mem_mhz: Option<u32>,
    pub pcie_gen_cur: Option<u32>,
    pub pcie_gen_max: Option<u32>,
    pub pcie_width_cur: Option<u32>,
    pub pcie_width_max: Option<u32>,
    pub temperature_c: Option<f32>,
    pub vram_mb: Option<u64>,
}

/// Convert Windows WDDM NVIDIA driver version (e.g. "32.0.16.2147" or "32.0.15.6636")
/// into the user-facing NVIDIA release number ("621.47" or "566.36").
pub fn format_friendly_gpu_driver_version(vendor: &str, raw_version: &str) -> String {
    let trimmed = raw_version.trim();
    if vendor.eq_ignore_ascii_case("NVIDIA") {
        let parts: Vec<&str> = trimmed.split('.').collect();
        if parts.len() == 4 {
            let p2 = parts[2];
            let p3 = parts[3];
            if p3.len() == 4 && !p2.is_empty() {
                if let Some(last_digit) = p2.chars().last() {
                    if last_digit.is_ascii_digit() && p3.chars().all(|c| c.is_ascii_digit()) {
                        return format!("{}{}.{}", last_digit, &p3[..2], &p3[2..]);
                    }
                }
            }
        }
    }
    trimmed.to_string()
}

pub fn detect_gpu_vendor(name: &str, pnp_id: Option<&str>) -> String {
    let upper = name.to_uppercase();
    let pnp = pnp_id.unwrap_or("").to_uppercase();
    if upper.contains("NVIDIA") || pnp.contains("VEN_10DE") {
        "NVIDIA".to_string()
    } else if upper.contains("AMD") || upper.contains("RADEON") || pnp.contains("VEN_1002") {
        "AMD".to_string()
    } else if upper.contains("INTEL") || pnp.contains("VEN_8086") {
        "Intel".to_string()
    } else if upper.contains("MICROSOFT BASIC") {
        "Microsoft Basic".to_string()
    } else {
        "Unknown".to_string()
    }
}

pub fn is_likely_integrated_gpu(name: &str, vram_mb: u64, vendor: &str) -> bool {
    let upper = name.to_uppercase();
    if upper.contains("RTX") || upper.contains("GTX") || upper.contains("RX ") || upper.contains("ARC A") || upper.contains("ARC B") {
        return false;
    }
    if upper == "AMD RADEON(TM) GRAPHICS"
        || upper.contains("UHD GRAPHICS")
        || upper.contains("IRIS")
        || upper.contains("VEGA") && vram_mb <= 2048
        || (vendor == "AMD" && vram_mb <= 1024)
        || (vendor == "Intel" && vram_mb <= 1024)
    {
        return true;
    }
    false
}

pub fn vendor_gpu_support_url(vendor: &str) -> String {
    match vendor {
        "NVIDIA" => "https://www.nvidia.com/en-us/drivers/".to_string(),
        "AMD" => "https://www.amd.com/en/support/download/drivers.html".to_string(),
        "Intel" => "https://www.intel.com/content/www/us/en/support/detect.html".to_string(),
        _ => "ms-settings:windowsupdate".to_string(),
    }
}

/// Query negotiated & maximum PCIe Link Speed and Link Width directly from the Windows kernel
/// Plug & Play manager via CfgMgr32 (`CM_Locate_DevNodeW` + `CM_Get_DevNode_PropertyW`).
/// Zero WMI overhead, works for NVIDIA/AMD/Intel GPUs and NVMe controllers as a Standard User.
#[cfg(windows)]
pub fn query_pcie_link_native(instance_id: &str) -> Option<PcieLinkInfo> {
    use windows::core::{GUID, PWSTR};
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        CM_Get_DevNode_PropertyW, CM_Locate_DevNodeW, CM_LOCATE_DEVNODE_NORMAL, CR_SUCCESS,
    };
    use windows::Win32::Devices::Properties::{DEVPROPKEY, DEVPROPTYPE};

    // DEVPKEY_PciDevice_* GUID: {3AB22E31-8264-4B4E-9AF5-A8D2D8E33E62}
    const PCI_GUID: GUID = GUID::from_u128(0x3AB22E31_8264_4B4E_9AF5_A8D2D8E33E62);

    let mut id_w: Vec<u16> = instance_id.encode_utf16().chain(Some(0)).collect();
    let mut devinst: u32 = 0;

    let cr = unsafe {
        CM_Locate_DevNodeW(
            &mut devinst,
            PWSTR(id_w.as_mut_ptr()),
            CM_LOCATE_DEVNODE_NORMAL,
        )
    };
    if cr != CR_SUCCESS || devinst == 0 {
        return None;
    }

    let read_u32_prop = |pid: u32| -> Option<u32> {
        let key = DEVPROPKEY { fmtid: PCI_GUID, pid };
        let mut prop_type = DEVPROPTYPE(0);
        let mut buf = [0u8; 4];
        let mut buf_size = 4u32;
        let res = unsafe {
            CM_Get_DevNode_PropertyW(
                devinst,
                &key,
                &mut prop_type,
                Some(buf.as_mut_ptr()),
                &mut buf_size,
                0,
            )
        };
        if res == CR_SUCCESS && buf_size == 4 {
            Some(u32::from_le_bytes(buf))
        } else {
            None
        }
    };

    // Windows pciprop.h DEVPKEY_PciDevice_* PIDs:
    //  9 = CurrentLinkSpeed, 10 = CurrentLinkWidth, 11 = MaxLinkSpeed, 12 = MaxLinkWidth
    let current_speed = read_u32_prop(9);
    let current_width = read_u32_prop(10);
    let max_speed = read_u32_prop(11);
    let max_width = read_u32_prop(12);

    if current_speed.is_none() && current_width.is_none() {
        return None;
    }

    Some(PcieLinkInfo {
        instance_id: instance_id.to_string(),
        current_speed,
        max_speed,
        current_width,
        max_width,
    })
}

/// Resolve PCIe link speed/width of a child storage DevNode (e.g. `SCSI\DISK&VEN_NVME...`)
/// by walking up to its parent PCIe NVMe controller via `CM_Get_Parent`.
#[cfg(windows)]
pub fn query_parent_pcie_link_native(child_instance_id: &str) -> Option<PcieLinkInfo> {
    use windows::core::{GUID, PWSTR};
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        CM_Get_DevNode_PropertyW, CM_Get_Parent, CM_Locate_DevNodeW, CM_LOCATE_DEVNODE_NORMAL,
        CR_SUCCESS,
    };
    use windows::Win32::Devices::Properties::{DEVPROPKEY, DEVPROPTYPE};

    const PCI_GUID: GUID = GUID::from_u128(0x3AB22E31_8264_4B4E_9AF5_A8D2D8E33E62);

    let mut id_w: Vec<u16> = child_instance_id.encode_utf16().chain(Some(0)).collect();
    let mut devinst: u32 = 0;

    let cr = unsafe {
        CM_Locate_DevNodeW(
            &mut devinst,
            PWSTR(id_w.as_mut_ptr()),
            CM_LOCATE_DEVNODE_NORMAL,
        )
    };
    if cr != CR_SUCCESS || devinst == 0 {
        return None;
    }

    let mut parent: u32 = 0;
    if unsafe { CM_Get_Parent(&mut parent, devinst, 0) } != CR_SUCCESS || parent == 0 {
        return None;
    }

    let read_u32_prop = |pid: u32| -> Option<u32> {
        let key = DEVPROPKEY { fmtid: PCI_GUID, pid };
        let mut prop_type = DEVPROPTYPE(0);
        let mut buf = [0u8; 4];
        let mut buf_size = 4u32;
        let res = unsafe {
            CM_Get_DevNode_PropertyW(
                parent,
                &key,
                &mut prop_type,
                Some(buf.as_mut_ptr()),
                &mut buf_size,
                0,
            )
        };
        if res == CR_SUCCESS && buf_size == 4 {
            Some(u32::from_le_bytes(buf))
        } else {
            None
        }
    };

    let current_speed = read_u32_prop(9);
    let current_width = read_u32_prop(10);
    let max_speed = read_u32_prop(11);
    let max_width = read_u32_prop(12);

    if current_speed.is_none() && current_width.is_none() {
        return None;
    }

    Some(PcieLinkInfo {
        instance_id: child_instance_id.to_string(),
        current_speed,
        max_speed,
        current_width,
        max_width,
    })
}

#[cfg(not(windows))]
pub fn query_parent_pcie_link_native(_child_instance_id: &str) -> Option<PcieLinkInfo> {
    None
}

#[cfg(not(windows))]
pub fn query_pcie_link_native(_instance_id: &str) -> Option<PcieLinkInfo> {
    None
}

/// Enumerate real DXGI adapters directly via Win32 to obtain accurate >4GB dedicated VRAM.
#[cfg(windows)]
pub fn enumerate_dxgi_adapters() -> Vec<DxgiAdapterInfo> {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE};

    let mut adapters = Vec::new();
    let factory: Result<IDXGIFactory1, _> = unsafe { CreateDXGIFactory1() };
    let Ok(factory) = factory else {
        return adapters;
    };

    let mut idx = 0u32;
    while let Ok(adapter) = unsafe { factory.EnumAdapters1(idx) } {
        idx += 1;
        if let Ok(desc) = unsafe { adapter.GetDesc1() } {
            if (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0 {
                continue;
            }
            let end = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
            let name = String::from_utf16_lossy(&desc.Description[..end]).trim().to_string();
            adapters.push(DxgiAdapterInfo {
                name,
                vendor_id: desc.VendorId,
                dedicated_vram_mb: (desc.DedicatedVideoMemory as u64) / (1024 * 1024),
            });
        }
    }
    adapters
}

#[cfg(not(windows))]
pub fn enumerate_dxgi_adapters() -> Vec<DxgiAdapterInfo> {
    Vec::new()
}

/// Query live NVIDIA GPU clocks, boost limits, temperature, PCIe link, and VRAM via nvidia-smi if present.
pub fn query_nvidia_smi() -> Vec<NvidiaLiveInfo> {
    let out = match run_command_silent(
        "nvidia-smi",
        &[
            "--query-gpu=name,driver_version,clocks.gr,clocks.max.gr,clocks.mem,clocks.max.mem,pcie.link.gen.current,pcie.link.gen.max,pcie.link.width.current,pcie.link.width.max,temperature.gpu,memory.total",
            "--format=csv,noheader,nounits",
        ],
    ) {
        Ok(s) if !s.is_empty() => s,
        _ => return Vec::new(),
    };

    let mut result = Vec::new();
    for line in out.lines() {
        let cols: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
        if cols.len() < 12 {
            continue;
        }
        result.push(NvidiaLiveInfo {
            name: cols[0].to_string(),
            driver_version: cols[1].to_string(),
            current_core_mhz: cols[2].parse::<u32>().ok(),
            max_core_mhz: cols[3].parse::<u32>().ok(),
            current_mem_mhz: cols[4].parse::<u32>().ok(),
            max_mem_mhz: cols[5].parse::<u32>().ok(),
            pcie_gen_cur: cols[6].parse::<u32>().ok(),
            pcie_gen_max: cols[7].parse::<u32>().ok(),
            pcie_width_cur: cols[8].parse::<u32>().ok(),
            pcie_width_max: cols[9].parse::<u32>().ok(),
            temperature_c: cols[10].parse::<f32>().ok(),
            vram_mb: cols[11].parse::<u64>().ok(),
        });
    }
    result
}

/// Read Hardware-Accelerated GPU Scheduling (HAGS) state from HKLM\SYSTEM\CurrentControlSet\Control\GraphicsDrivers.
/// Returns Some(true) when HwSchMode == 2, Some(false) when 1, None when system default.
pub fn read_hags_enabled() -> Option<bool> {
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_LOCAL_MACHINE;
        use winreg::RegKey;
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        if let Ok(key) = hklm.open_subkey("SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers") {
            if let Ok(val) = key.get_value::<u32, _>("HwSchMode") {
                return Some(val == 2);
            }
        }
        // On Windows 11 22H2+, HAGS is enabled by default on supported GPUs when key is absent
        Some(true)
    }
    #[cfg(not(windows))]
    {
        None
    }
}

pub fn parse_iso_or_wmi_date_age_days(date_str: Option<&str>) -> (Option<String>, Option<i64>) {
    let Some(s) = date_str else {
        return (None, None);
    };
    let trimmed = s.trim();
    if trimmed.len() >= 10 {
        if let Ok(parsed) = NaiveDate::parse_from_str(&trimmed[..10], "%Y-%m-%d") {
            let today = Utc::now().date_naive();
            let days = (today - parsed).num_days();
            return (Some(parsed.format("%Y-%m-%d").to_string()), Some(days));
        }
    }
    (None, None)
}

pub fn analyze_gpus(
    raw_controllers: &[RawVideoController],
    dxgi: &[DxgiAdapterInfo],
    pcie_map: &HashMap<String, PcieLinkInfo>,
    nv_list: &[NvidiaLiveInfo],
    hags_enabled: Option<bool>,
) -> Vec<GpuReport> {
    let mut reports = Vec::new();

    for ctrl in raw_controllers {
        let name = ctrl
            .name
            .clone()
            .unwrap_or_else(|| "Unknown Display Adapter".to_string())
            .trim()
            .to_string();
        if name.is_empty() {
            continue;
        }
        let pnp = ctrl.pnp_device_id.clone();
        let vendor = detect_gpu_vendor(&name, pnp.as_deref());
        let raw_ver = ctrl.driver_version.clone().unwrap_or_default().trim().to_string();

        let nv = nv_list.iter().find(|n| {
            n.name.eq_ignore_ascii_case(&name)
                || name.to_uppercase().contains(&n.name.to_uppercase())
                || (vendor == "NVIDIA" && nv_list.len() == 1)
        });

        let dxgi_match = dxgi.iter().find(|d| {
            d.name.eq_ignore_ascii_case(&name) || name.to_uppercase().contains(&d.name.to_uppercase())
        });

        let vram_mb = nv
            .and_then(|n| n.vram_mb)
            .or_else(|| dxgi_match.map(|d| d.dedicated_vram_mb))
            .unwrap_or_else(|| ctrl.adapter_ram.unwrap_or(0) / (1024 * 1024));

        let is_integrated = is_likely_integrated_gpu(&name, vram_mb, &vendor);
        let friendly_ver = nv
            .map(|n| n.driver_version.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format_friendly_gpu_driver_version(&vendor, &raw_ver));

        let (driver_date, driver_age_days) = parse_iso_or_wmi_date_age_days(ctrl.driver_date.as_deref());

        let pcie = pnp
            .as_deref()
            .and_then(|id| pcie_map.get(&id.to_uppercase()));

        // Prefer CfgMgr32 PCIe info (reflects negotiated link speed/width even at GPU idle,
        // avoiding false positives from idle PCIe Gen power-saving in nvidia-smi), fallback to nvidia-smi.
        let pcie_current_gen = pcie.and_then(|p| p.current_speed).or_else(|| nv.and_then(|n| n.pcie_gen_cur));
        let pcie_max_gen = pcie.and_then(|p| p.max_speed).or_else(|| nv.and_then(|n| n.pcie_gen_max));
        let pcie_current_width = pcie.and_then(|p| p.current_width).or_else(|| nv.and_then(|n| n.pcie_width_cur));
        let pcie_max_width = pcie.and_then(|p| p.max_width).or_else(|| nv.and_then(|n| n.pcie_width_max));

        let mut findings = Vec::new();
        let mut status = Severity::Optimal;

        // 1. Microsoft Basic Display Adapter check
        if vendor == "Microsoft Basic" {
            status = Severity::Critical;
            findings.push(Finding {
                id: "gpu-basic-driver".to_string(),
                severity: Severity::Critical,
                title: "Generic Microsoft Basic Display Adapter active".to_string(),
                summary: "No dedicated GPU driver is installed. Hardware acceleration, high refresh rates, and 3D clocks are disabled.".to_string(),
                recommendation: "Download and install the official NVIDIA, AMD, or Intel GPU driver.".to_string(),
                impact: "Critical — unlocks full GPU performance and native display refresh rates".to_string(),
            });
        }

        // 2. PCIe Link Width bottleneck check (e.g. x8 instead of x16 on discrete GPU)
        if !is_integrated {
            if let (Some(cur_w), Some(max_w)) = (pcie_current_width, pcie_max_width) {
                if cur_w > 0 && max_w > cur_w {
                    let sev = if cur_w <= 4 { Severity::Critical } else { Severity::Warning };
                    if status != Severity::Critical {
                        status = sev;
                    }
                    let gen_label = pcie_current_gen.map(|g| format!("PCIe {g}.0")).unwrap_or_else(|| "PCIe".to_string());
                    findings.push(Finding {
                        id: format!("gpu-pcie-width-{}", vendor.to_lowercase()),
                        severity: sev,
                        title: format!("{name} running at {gen_label} x{cur_w} instead of x{max_w}"),
                        summary: format!(
                            "Your GPU supports {max_w} PCIe lanes but is currently linked at x{cur_w}. Common causes: M.2 NVMe slot sharing lanes with the primary PCIe x16 slot, GPU seated in a secondary slot, or BIOS PCIe bifurcation."
                        ),
                        recommendation: "Check your motherboard manual's M.2 lane-sharing table (moving an NVMe drive off a shared M.2 slot restores full x16), or confirm the GPU is in the top reinforced x16 slot.".to_string(),
                        impact: if cur_w <= 4 {
                            "Critical — severe PCIe bandwidth bottleneck"
                        } else {
                            "Medium — 1% to 5% bandwidth impact (larger in VRAM-heavy or PCIe 3.0 workloads)"
                        }
                        .to_string(),
                    });
                }
            }

            // 3. PCIe Generation mismatch (only if CfgMgr32 negotiated max link speed is lower than card max — note idle ASPM may lower Gen temporarily in nvidia-smi, so flag carefully)
            if let (Some(cur_g), Some(max_g)) = (pcie_current_gen, pcie_max_gen) {
                if cur_g > 0 && max_g > cur_g && pcie.is_some() {
                    if status == Severity::Optimal {
                        status = Severity::Info;
                    }
                    findings.push(Finding {
                        id: format!("gpu-pcie-gen-{}", vendor.to_lowercase()),
                        severity: Severity::Info,
                        title: format!("{name} negotiated PCIe Gen {cur_g} (card supports Gen {max_g})"),
                        summary: format!(
                            "Current PCIe link generation is {cur_g}.0 while the GPU supports up to Gen {max_g}.0. Note: GPUs drop link generation at idle to save power, or your motherboard/riser cable may be set to Gen {cur_g}."
                        ),
                        recommendation: "Verify BIOS PCIe Link Speed is set to Auto or the highest generation supported by your motherboard/riser.".to_string(),
                        impact: "Low–Medium — check under GPU load to distinguish idle power-saving from a BIOS/riser limit".to_string(),
                    });
                }
            }

            // 4. Driver freshness check (> 120 days aging, > 240 days outdated for discrete GPUs)
            if let Some(days) = driver_age_days {
                if days > 240 {
                    if status == Severity::Optimal {
                        status = Severity::Warning;
                    }
                    findings.push(Finding {
                        id: format!("gpu-driver-outdated-{}", vendor.to_lowercase()),
                        severity: Severity::Warning,
                        title: format!("{vendor} GPU driver {friendly_ver} is {} months old", days / 30),
                        summary: "Older graphics drivers miss game optimizations, shader compiler fixes, and security updates.".to_string(),
                        recommendation: format!("Download the latest WHQL driver from {}.", vendor_gpu_support_url(&vendor)),
                        impact: "High — game performance, stability, and security fixes".to_string(),
                    });
                } else if days > 120 {
                    if status == Severity::Optimal {
                        status = Severity::Info;
                    }
                    findings.push(Finding {
                        id: format!("gpu-driver-aging-{}", vendor.to_lowercase()),
                        severity: Severity::Info,
                        title: format!("{vendor} GPU driver {friendly_ver} is {} months old", days / 30),
                        summary: "A newer driver release is likely available with recent game and stability improvements.".to_string(),
                        recommendation: format!("Check {} for the latest driver.", vendor_gpu_support_url(&vendor)),
                        impact: "Low–Medium".to_string(),
                    });
                }
            }

            // 5. HAGS disabled advisory
            if hags_enabled == Some(false) {
                if status == Severity::Optimal {
                    status = Severity::Info;
                }
                findings.push(Finding {
                    id: "gpu-hags-disabled".to_string(),
                    severity: Severity::Info,
                    title: "Hardware-Accelerated GPU Scheduling (HAGS) is disabled".to_string(),
                    summary: "HAGS offloads GPU scheduling work from the CPU and is required for NVIDIA DLSS Frame Generation.".to_string(),
                    recommendation: "Enable HAGS from RigTune Performance Tweaks (requires reboot).".to_string(),
                    impact: "Medium — required for Frame Generation & lowers CPU scheduling overhead".to_string(),
                });
            }
        }

        if findings.is_empty() {
            findings.push(Finding {
                id: format!("gpu-optimal-{}", reports.len()),
                severity: Severity::Optimal,
                title: format!("{name} link and driver look healthy"),
                summary: format!("Driver {friendly_ver} installed with no PCIe or driver bottlenecks detected."),
                recommendation: "No immediate GPU tuning needed.".to_string(),
                impact: "Optimal".to_string(),
            });
        }

        reports.push(GpuReport {
            name,
            vendor: vendor.clone(),
            vram_mb,
            driver_version_raw: raw_ver,
            driver_version_friendly: friendly_ver,
            driver_date,
            driver_age_days,
            current_core_clock_mhz: nv.and_then(|n| n.current_core_mhz),
            max_core_clock_mhz: nv.and_then(|n| n.max_core_mhz),
            current_mem_clock_mhz: nv.and_then(|n| n.current_mem_mhz),
            max_mem_clock_mhz: nv.and_then(|n| n.max_mem_mhz),
            temperature_c: nv.and_then(|n| n.temperature_c),
            pcie_current_gen,
            pcie_max_gen,
            pcie_current_width,
            pcie_max_width,
            hags_enabled,
            is_integrated,
            pnp_instance_id: pnp,
            vendor_support_url: vendor_gpu_support_url(&vendor),
            status,
            findings,
        });
    }

    // Sort discrete GPUs first so primary GPU is highlighted at top
    reports.sort_by_key(|g| g.is_integrated);
    reports
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_nvidia_wddm_version_correctly() {
        assert_eq!(format_friendly_gpu_driver_version("NVIDIA", "32.0.16.2147"), "621.47");
        assert_eq!(format_friendly_gpu_driver_version("NVIDIA", "32.0.15.6636"), "566.36");
        assert_eq!(format_friendly_gpu_driver_version("AMD", "32.0.21044.64"), "32.0.21044.64");
    }

    #[test]
    fn flags_pcie_x8_bottleneck_on_rtx_5080() {
        let raw = vec![RawVideoController {
            name: Some("NVIDIA GeForce RTX 5080".into()),
            driver_version: Some("32.0.16.2147".into()),
            driver_date: Some("2026-11-28".into()),
            adapter_ram: Some(4293918720),
            pnp_device_id: Some("PCI\\VEN_10DE&DEV_2C02\\1".into()),
        }];
        let mut pcie_map = HashMap::new();
        pcie_map.insert(
            "PCI\\VEN_10DE&DEV_2C02\\1".to_string(),
            PcieLinkInfo {
                instance_id: "PCI\\VEN_10DE&DEV_2C02\\1".into(),
                current_speed: Some(5),
                max_speed: Some(5),
                current_width: Some(8),
                max_width: Some(16),
            },
        );
        let dxgi = vec![DxgiAdapterInfo {
            name: "NVIDIA GeForce RTX 5080".into(),
            vendor_id: 0x10DE,
            dedicated_vram_mb: 16303,
        }];
        let gpus = analyze_gpus(&raw, &dxgi, &pcie_map, &[], Some(true));
        assert_eq!(gpus.len(), 1);
        assert_eq!(gpus[0].vram_mb, 16303);
        assert_eq!(gpus[0].driver_version_friendly, "621.47");
        assert_eq!(gpus[0].status, Severity::Warning);
        assert!(gpus[0].findings.iter().any(|f| f.id == "gpu-pcie-width-nvidia"));
    }
}
