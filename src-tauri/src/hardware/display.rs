use crate::models::{DisplayReport, Finding, Severity};

#[derive(Debug, Clone)]
pub struct RawDisplayMode {
    pub device_name: String,
    pub friendly_name: String,
    pub is_primary: bool,
    pub width: u32,
    pub height: u32,
    pub current_hz: u32,
    pub supported_rates_hz: Vec<u32>,
}

/// Enumerate every active Windows monitor and all supported refresh rates at its active resolution
/// directly via Win32 EnumDisplayDevicesW + EnumDisplaySettingsW.
#[cfg(windows)]
pub fn enumerate_displays() -> Vec<DisplayReport> {
    use windows::core::PCWSTR;
    use windows::Win32::Graphics::Gdi::{
        EnumDisplayDevicesW, EnumDisplaySettingsW, DEVMODEW, DISPLAY_DEVICEW,
        DISPLAY_DEVICE_ACTIVE, DISPLAY_DEVICE_PRIMARY_DEVICE, ENUM_CURRENT_SETTINGS,
    };

    let mut raw_displays = Vec::new();
    let mut adapter_idx = 0u32;

    loop {
        let mut device = DISPLAY_DEVICEW {
            cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };

        let ok = unsafe { EnumDisplayDevicesW(PCWSTR::null(), adapter_idx, &mut device, 0) };
        if !ok.as_bool() {
            break;
        }
        adapter_idx += 1;

        if (device.StateFlags & DISPLAY_DEVICE_ACTIVE) == 0 {
            continue;
        }

        let is_primary = (device.StateFlags & DISPLAY_DEVICE_PRIMARY_DEVICE) != 0;
        let device_name = utf16_slice_to_string(&device.DeviceName);

        // Try to resolve friendly monitor name via second EnumDisplayDevicesW call
        let mut monitor = DISPLAY_DEVICEW {
            cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        let dev_name_w: Vec<u16> = device_name.encode_utf16().chain(Some(0)).collect();
        let friendly_name = if unsafe {
            EnumDisplayDevicesW(PCWSTR(dev_name_w.as_ptr()), 0, &mut monitor, 0)
        }
        .as_bool()
        {
            let m = utf16_slice_to_string(&monitor.DeviceString);
            if m.is_empty() || m == "Generic PnP Monitor" {
                let adapter_str = utf16_slice_to_string(&device.DeviceString);
                format!("Display {} ({})", adapter_idx, adapter_str)
            } else {
                m
            }
        } else {
            utf16_slice_to_string(&device.DeviceString)
        };

        // Read current mode
        let mut current_mode = DEVMODEW {
            dmSize: std::mem::size_of::<DEVMODEW>() as u16,
            ..Default::default()
        };
        if !unsafe {
            EnumDisplaySettingsW(
                PCWSTR(dev_name_w.as_ptr()),
                ENUM_CURRENT_SETTINGS,
                &mut current_mode,
            )
        }
        .as_bool()
        {
            continue;
        }

        let width = current_mode.dmPelsWidth;
        let height = current_mode.dmPelsHeight;
        let current_hz = current_mode.dmDisplayFrequency;

        // Enumerate all modes matching the current resolution & bit depth to find max supported Hz
        let mut rates = vec![current_hz];
        let mut mode_idx = 0u32;
        loop {
            let mut mode = DEVMODEW {
                dmSize: std::mem::size_of::<DEVMODEW>() as u16,
                ..Default::default()
            };
            if !unsafe {
                EnumDisplaySettingsW(
                    PCWSTR(dev_name_w.as_ptr()),
                    windows::Win32::Graphics::Gdi::ENUM_DISPLAY_SETTINGS_MODE(mode_idx),
                    &mut mode,
                )
            }
            .as_bool()
            {
                break;
            }
            mode_idx += 1;

            if mode.dmPelsWidth == width
                && mode.dmPelsHeight == height
                && mode.dmBitsPerPel == current_mode.dmBitsPerPel
                && mode.dmDisplayFrequency > 1
            {
                rates.push(mode.dmDisplayFrequency);
            }
        }

        rates.sort_unstable();
        rates.dedup();

        raw_displays.push(RawDisplayMode {
            device_name,
            friendly_name,
            is_primary,
            width,
            height,
            current_hz,
            supported_rates_hz: rates,
        });
    }

    raw_displays.into_iter().map(analyze_display).collect()
}

#[cfg(not(windows))]
pub fn enumerate_displays() -> Vec<DisplayReport> {
    Vec::new()
}

/// Apply a verified refresh rate on a Windows display using ChangeDisplaySettingsExW
/// after testing validity with CDS_TEST first.
/// When `persist` is false, applies temporarily (flags = 0) so the UI can run a 15-second
/// "Keep Changes / Auto-Revert" safety confirmation before committing with CDS_UPDATEREGISTRY.
/// Returns `(message, previous_hz)`.
#[cfg(windows)]
pub fn apply_display_refresh_rate(
    device_name: &str,
    target_hz: u32,
    persist: bool,
    dry_run: bool,
) -> Result<(String, u32), String> {
    use windows::core::PCWSTR;
    use windows::Win32::Graphics::Gdi::{
        ChangeDisplaySettingsExW, EnumDisplaySettingsW, CDS_TEST, CDS_TYPE, CDS_UPDATEREGISTRY,
        DEVMODEW, DISP_CHANGE_SUCCESSFUL, DM_DISPLAYFREQUENCY, ENUM_CURRENT_SETTINGS,
    };

    let dev_name_w: Vec<u16> = device_name.encode_utf16().chain(Some(0)).collect();
    let mut mode = DEVMODEW {
        dmSize: std::mem::size_of::<DEVMODEW>() as u16,
        ..Default::default()
    };

    if !unsafe {
        EnumDisplaySettingsW(
            PCWSTR(dev_name_w.as_ptr()),
            ENUM_CURRENT_SETTINGS,
            &mut mode,
        )
    }
    .as_bool()
    {
        return Err(format!("Display '{device_name}' not found."));
    }

    let previous_hz = mode.dmDisplayFrequency;
    mode.dmDisplayFrequency = target_hz;
    mode.dmFields = DM_DISPLAYFREQUENCY;

    let test_res = unsafe {
        ChangeDisplaySettingsExW(
            PCWSTR(dev_name_w.as_ptr()),
            Some(&mode),
            None,
            CDS_TEST,
            None,
        )
    };

    if test_res != DISP_CHANGE_SUCCESSFUL {
        return Err(format!(
            "Windows rejected {}Hz on {} at {}x{} (CDS_TEST code: {}).",
            target_hz, device_name, mode.dmPelsWidth, mode.dmPelsHeight, test_res.0
        ));
    }

    if dry_run {
        return Ok((
            format!(
                "[Dry Run] Verified {} supports {}Hz (currently {}Hz) via Win32 CDS_TEST.",
                device_name, target_hz, previous_hz
            ),
            previous_hz,
        ));
    }

    let flags = if persist {
        CDS_UPDATEREGISTRY
    } else {
        CDS_TYPE(0)
    };

    let apply_res = unsafe {
        ChangeDisplaySettingsExW(
            PCWSTR(dev_name_w.as_ptr()),
            Some(&mode),
            None,
            flags,
            None,
        )
    };

    if apply_res != DISP_CHANGE_SUCCESSFUL {
        return Err(format!(
            "Failed to apply {}Hz on {} (code: {}).",
            target_hz, device_name, apply_res.0
        ));
    }

    let msg = if persist {
        format!("Saved {} at {}Hz to Windows registry.", device_name, target_hz)
    } else {
        format!(
            "Temporarily switched {} from {}Hz to {}Hz — confirm within 15s to keep.",
            device_name, previous_hz, target_hz
        )
    };

    Ok((msg, previous_hz))
}

#[cfg(not(windows))]
pub fn apply_display_refresh_rate(
    device_name: &str,
    target_hz: u32,
    _persist: bool,
    _dry_run: bool,
) -> Result<(String, u32), String> {
    Err(format!(
        "Cannot set {} to {}Hz on non-Windows host.",
        device_name, target_hz
    ))
}

#[cfg(windows)]
fn utf16_slice_to_string(slice: &[u16]) -> String {
    let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    String::from_utf16_lossy(&slice[..end]).trim().to_string()
}

pub fn analyze_display(raw: RawDisplayMode) -> DisplayReport {
    let max_supported_hz = raw
        .supported_rates_hz
        .iter()
        .copied()
        .max()
        .unwrap_or(raw.current_hz);

    let mut findings = Vec::new();
    let status;

    // Tolerance of 2 Hz (e.g. 59 vs 60, or 174 vs 175 due to integer truncation of 59.94/174.96)
    if max_supported_hz > raw.current_hz + 2 {
        status = Severity::Warning;
        findings.push(Finding {
            id: format!("display-hz-suboptimal-{}", raw.device_name),
            severity: Severity::Warning,
            title: format!(
                "{} running at {}Hz (supports up to {}Hz)",
                raw.friendly_name, raw.current_hz, max_supported_hz
            ),
            summary: format!(
                "Your {}x{} monitor is currently capped at {}Hz even though Windows reports native {}Hz support.",
                raw.width, raw.height, raw.current_hz, max_supported_hz
            ),
            recommendation: format!(
                "Apply {}Hz directly from RigTune or in Windows Settings -> System -> Display -> Advanced Display.",
                max_supported_hz
            ),
            impact: "High — dramatically smoother motion and lower input latency".to_string(),
        });
    } else {
        status = Severity::Optimal;
        findings.push(Finding {
            id: format!("display-hz-optimal-{}", raw.device_name),
            severity: Severity::Optimal,
            title: format!("{} running at max {}Hz", raw.friendly_name, raw.current_hz),
            summary: format!(
                "Active display mode {}x{} @ {}Hz matches maximum supported refresh rate ({}Hz).",
                raw.width, raw.height, raw.current_hz, max_supported_hz
            ),
            recommendation: "Display refresh rate is already optimal.".to_string(),
            impact: "Optimal".to_string(),
        });
    }

    DisplayReport {
        device_name: raw.device_name,
        friendly_name: raw.friendly_name,
        is_primary: raw.is_primary,
        width: raw.width,
        height: raw.height,
        current_hz: raw.current_hz,
        max_supported_hz,
        supported_rates_hz: raw.supported_rates_hz,
        status,
        findings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_60hz_on_165hz_monitor() {
        let rep = analyze_display(RawDisplayMode {
            device_name: r"\\.\DISPLAY1".into(),
            friendly_name: "LG UltraGear".into(),
            is_primary: true,
            width: 2560,
            height: 1440,
            current_hz: 60,
            supported_rates_hz: vec![60, 120, 144, 165],
        });
        assert_eq!(rep.status, Severity::Warning);
        assert_eq!(rep.max_supported_hz, 165);
    }

    #[test]
    fn treats_174_vs_175_rounding_as_optimal() {
        let rep = analyze_display(RawDisplayMode {
            device_name: r"\\.\DISPLAY1".into(),
            friendly_name: "AW3423DWF".into(),
            is_primary: true,
            width: 3440,
            height: 1440,
            current_hz: 174,
            supported_rates_hz: vec![60, 100, 174, 175],
        });
        assert_eq!(rep.status, Severity::Optimal);
    }
}
