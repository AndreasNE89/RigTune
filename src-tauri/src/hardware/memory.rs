use crate::models::{
    BiosMemoryGuide, Finding, MemoryChannelMode, MemoryDimm, MemoryReport, Severity, XmpExpoStatus,
};
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct RawDimm {
    pub manufacturer: Option<String>,
    pub part_number: Option<String>,
    pub capacity: Option<u64>,
    pub speed: Option<u32>,
    pub configured_clock_speed: Option<u32>,
    #[serde(rename = "SMBIOSMemoryType")]
    pub smbios_memory_type: Option<u32>,
    pub device_locator: Option<String>,
    pub bank_label: Option<String>,
}

/// Map SMBIOSMemoryType integer to human-readable DDR generation.
pub fn decode_ddr_generation(smbios_type: Option<u32>, speed_hint: u32) -> String {
    match smbios_type.unwrap_or(0) {
        24 => "DDR3".to_string(),
        26 => "DDR4".to_string(),
        27 => "LPDDR".to_string(),
        28 => "LPDDR2".to_string(),
        29 => "LPDDR3".to_string(),
        30 => "LPDDR4".to_string(),
        34 => "DDR5".to_string(),
        35 => "LPDDR5".to_string(),
        _ => {
            if speed_hint >= 4400 {
                "DDR5".to_string()
            } else if speed_hint >= 2000 {
                "DDR4".to_string()
            } else if speed_hint >= 1000 {
                "DDR3".to_string()
            } else {
                "Unknown".to_string()
            }
        }
    }
}

/// Standard JEDEC baseline transfer rate (MT/s) where XMP/EXPO is typically NOT active.
pub fn jedec_baseline_mt(ddr_gen: &str) -> u32 {
    match ddr_gen {
        "DDR5" => 4800,
        "DDR4" => 2666,
        "DDR3" => 1600,
        _ => 0,
    }
}

/// Decode rated XMP/EXPO transfer rate (MT/s) from real-world DIMM part numbers.
/// Handles Kingston Fury/HyperX, Corsair Vengeance/Dominator, G.Skill Trident/Ripjaws/Flare,
/// Crucial Pro/Ballistix, TeamGroup T-Force, Patriot Viper, ADATA XPG, Lexar, and generic DDR4/5 suffixes.
pub fn decode_part_number_speed(part_number: &str, ddr_gen: &str) -> Option<u32> {
    let raw = part_number.trim().to_uppercase();
    if raw.is_empty() {
        return None;
    }

    // 1. Kingston Fury / HyperX: e.g. KF560C36-16 (DDR5 6000), KF432C16BB/16 (DDR4 3200), HX432C16FB3/8
    if let Some(rest) = raw.strip_prefix("KF5").or_else(|| raw.strip_prefix("KVR5")) {
        if rest.len() >= 2 && rest.as_bytes()[0].is_ascii_digit() && rest.as_bytes()[1].is_ascii_digit() {
            if let Ok(code) = rest[..2].parse::<u32>() {
                let mt = code * 100;
                if (4400..=9600).contains(&mt) {
                    return Some(mt);
                }
            }
        }
    }
    if let Some(rest) = raw.strip_prefix("KF4").or_else(|| raw.strip_prefix("HX4")) {
        if rest.len() >= 2 && rest.as_bytes()[0].is_ascii_digit() && rest.as_bytes()[1].is_ascii_digit() {
            if let Ok(code) = rest[..2].parse::<u32>() {
                let mt = code * 100;
                if (2100..=5400).contains(&mt) {
                    return Some(mt);
                }
            }
        }
    }

    // 2. G.Skill: F5-6000J3038F16G, F4-3600C16D-32GTZN
    if let Some(rest) = raw.strip_prefix("F5-").or_else(|| raw.strip_prefix("F4-")) {
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(mt) = digits.parse::<u32>() {
            if (2133..=9600).contains(&mt) {
                return Some(mt);
            }
        }
    }

    // 3. Crucial Pro DDR5: CP2K16G60C36U5B / CP16G64C38U5B -> "G60C" => 6000
    if raw.starts_with("CP") {
        if let Some(g_idx) = raw.find('G') {
            let after_g = &raw[g_idx + 1..];
            if after_g.len() >= 3
                && after_g.as_bytes()[0].is_ascii_digit()
                && after_g.as_bytes()[1].is_ascii_digit()
                && after_g.as_bytes()[2] == b'C'
            {
                if let Ok(code) = after_g[..2].parse::<u32>() {
                    let mt = code * 100;
                    if (4400..=9000).contains(&mt) {
                        return Some(mt);
                    }
                }
            }
        }
    }

    // 4. Generic embedded 4-digit DDR speed token matching known standard XMP/EXPO bins
    // Covers Corsair (CMK32GX5M2B6000C30), TeamGroup (FF3D532G6000HC30DC01), Patriot (PVV532G6000C36K),
    // ADATA (AX5U6000C3016G), Lexar (LD5BU016G-R6000GDLA), Crucial Ballistix (BL2K8G36C16U4B -> handled below).
    let known_ddr5: &[u32] = &[
        9600, 9200, 8800, 8400, 8200, 8000, 7800, 7600, 7400, 7200, 7000, 6800, 6600, 6400, 6200,
        6000, 5800, 5600, 5400, 5200, 4800,
    ];
    let known_ddr4: &[u32] = &[
        5333, 5066, 4800, 4600, 4400, 4266, 4133, 4000, 3866, 3800, 3733, 3600, 3466, 3333, 3200,
        3000, 2933, 2800, 2666, 2400, 2133,
    ];
    let known_ddr3: &[u32] = &[2400, 2133, 1866, 1600, 1333];

    let candidates = match ddr_gen {
        "DDR5" | "LPDDR5" => known_ddr5,
        "DDR4" | "LPDDR4" => known_ddr4,
        "DDR3" => known_ddr3,
        _ => known_ddr5,
    };

    for &speed in candidates {
        let token = speed.to_string();
        if let Some(pos) = raw.find(&token) {
            // Ensure token isn't part of a longer number (like 16000 or 32000)
            let before_digit = pos > 0 && raw.as_bytes()[pos - 1].is_ascii_digit();
            let after_pos = pos + token.len();
            let after_digit = after_pos < raw.len() && raw.as_bytes()[after_pos].is_ascii_digit();
            // Exception: TeamGroup/Corsair/ADATA often put "G6000" or "B6000" or "U6000" or "M2B6000"
            // where the char before is a letter, not a digit.
            if !before_digit && !after_digit {
                return Some(speed);
            }
        }
    }

    // 5. Patriot / Ballistix 2-digit shorthand like "G36C16" or "G600C36"
    if let Some(c_idx) = raw.find('C') {
        if c_idx >= 3 {
            let prefix = &raw[..c_idx];
            let digits_rev: String = prefix.chars().rev().take_while(|c| c.is_ascii_digit()).collect();
            let digits: String = digits_rev.chars().rev().collect();
            if digits.len() == 2 {
                if let Ok(code) = digits.parse::<u32>() {
                    let mt = code * 100;
                    let valid = match ddr_gen {
                        "DDR5" => (4800..=9000).contains(&mt),
                        "DDR4" => (2400..=5000).contains(&mt),
                        _ => false,
                    };
                    if valid {
                        return Some(mt);
                    }
                }
            } else if digits.len() == 3 && ddr_gen == "DDR5" {
                if let Ok(code) = digits.parse::<u32>() {
                    let mt = code * 10;
                    if (4800..=9000).contains(&mt) {
                        return Some(mt);
                    }
                }
            }
        }
    }

    None
}

/// Build motherboard-brand-specific BIOS guide for enabling XMP/EXPO/DOCP.
pub fn build_bios_memory_guide(board_manufacturer: &str, cpu_vendor: &str, ddr_gen: &str) -> BiosMemoryGuide {
    let mfr = board_manufacturer.to_uppercase();
    let is_amd = cpu_vendor.to_uppercase().contains("AMD");
    let profile_name = if is_amd && ddr_gen == "DDR5" {
        "AMD EXPO"
    } else if is_amd {
        "DOCP / EXPO / A-XMP"
    } else {
        "Intel XMP"
    };

    if mfr.contains("ASUS") || mfr.contains("ASUSTEK") {
        BiosMemoryGuide {
            brand: "ASUS".to_string(),
            bios_key: "F2 or Delete".to_string(),
            profile_name: format!("Ai Overclock Tuner ({profile_name})"),
            steps: vec![
                "Restart PC and tap Delete or F2 repeatedly to enter ASUS UEFI BIOS.".to_string(),
                "On EZ Mode, locate the D.O.C.P. / EXPO / XMP dropdown — or press F7 for Advanced Mode.".to_string(),
                "In Advanced Mode, open Ai Tweaker -> Ai Overclock Tuner.".to_string(),
                format!("Select {profile_name} I (or EXPO Tweaked on AM5) to load your kit's rated frequency & timings."),
                "Press F10 to Save & Reset. First boot may take 30–60 seconds for DDR5 memory training.".to_string(),
            ],
        }
    } else if mfr.contains("MSI") || mfr.contains("MICRO-STAR") {
        BiosMemoryGuide {
            brand: "MSI".to_string(),
            bios_key: "Delete".to_string(),
            profile_name: format!("A-XMP / {profile_name}"),
            steps: vec![
                "Restart PC and tap Delete repeatedly to enter MSI Click BIOS.".to_string(),
                "In EZ Mode, click the large EXPO / A-XMP Profile 1 button near the top-left.".to_string(),
                "Or switch to Advanced (F7) -> OC -> Extreme Memory Profile (XMP) / AMD EXPO -> Profile 1.".to_string(),
                "Press F10 to Save Changes and Reboot.".to_string(),
            ],
        }
    } else if mfr.contains("GIGABYTE") || mfr.contains("AORUS") {
        BiosMemoryGuide {
            brand: "Gigabyte / AORUS".to_string(),
            bios_key: "Delete".to_string(),
            profile_name: format!("Extreme Memory Profile ({profile_name})"),
            steps: vec![
                "Restart PC and tap Delete repeatedly to enter Gigabyte UEFI BIOS.".to_string(),
                "Press F2 for Advanced Mode, then navigate to the Tweaker tab.".to_string(),
                "Select Extreme Memory Profile (X.M.P.) / EXPO Profile and choose Profile 1.".to_string(),
                "Press F10 to Save & Exit.".to_string(),
            ],
        }
    } else if mfr.contains("ASROCK") {
        BiosMemoryGuide {
            brand: "ASRock".to_string(),
            bios_key: "F2 or Delete".to_string(),
            profile_name: format!("DRAM Profile ({profile_name})"),
            steps: vec![
                "Restart PC and tap F2 or Delete repeatedly to enter ASRock UEFI.".to_string(),
                "Press F6 for Advanced Mode, then open the OC Tweaker tab.".to_string(),
                "Open DRAM Configuration -> Load XMP / EXPO Setting -> select Profile 1.".to_string(),
                "Press F10 to Save Changes and Exit.".to_string(),
            ],
        }
    } else {
        BiosMemoryGuide {
            brand: if board_manufacturer.trim().is_empty() {
                "UEFI / BIOS".to_string()
            } else {
                board_manufacturer.trim().to_string()
            },
            bios_key: "Delete, F2, or F10".to_string(),
            profile_name: profile_name.to_string(),
            steps: vec![
                "Restart PC and press your motherboard's BIOS key (usually Delete or F2) during POST.".to_string(),
                "Look for Memory, Overclocking, or Performance settings in Advanced Mode.".to_string(),
                format!("Enable {profile_name} (Profile 1) to run your RAM at its rated speed instead of JEDEC fallback."),
                "Save settings and exit (usually F10).".to_string(),
            ],
        }
    }
}

/// Pure analyzer converting raw WMI DIMMs into a full MemoryReport with XMP/EXPO verdict.
pub fn analyze_memory(raw_dimms: &[RawDimm], board_manufacturer: &str, cpu_vendor: &str) -> MemoryReport {
    let mut dimms = Vec::new();
    let mut total_bytes: u64 = 0;
    let mut distinct_channels = std::collections::HashSet::new();

    for raw in raw_dimms {
        let cap = raw.capacity.unwrap_or(0);
        if cap == 0 {
            continue;
        }
        total_bytes += cap;
        let jedec = raw.speed.unwrap_or(0);
        let configured = raw.configured_clock_speed.unwrap_or(jedec);
        let ddr_gen = decode_ddr_generation(raw.smbios_memory_type, configured.max(jedec));
        let part = raw.part_number.clone().unwrap_or_default().trim().to_string();
        let decoded = decode_part_number_speed(&part, &ddr_gen);

        let (rated_source, decoded_val) = match decoded {
            Some(v) => ("Decoded from Part Number".to_string(), Some(v)),
            None if jedec > configured && jedec > 0 => ("SMBIOS Rated Speed".to_string(), Some(jedec)),
            None => ("SMBIOS / JEDEC".to_string(), None),
        };

        let dev_loc = raw
            .device_locator
            .clone()
            .unwrap_or_else(|| "DIMM".to_string())
            .trim()
            .to_string();
        let bank = raw
            .bank_label
            .clone()
            .unwrap_or_default()
            .trim()
            .to_string();

        if !bank.is_empty() {
            distinct_channels.insert(bank.to_uppercase());
        }

        let slot = if !bank.is_empty() && !dev_loc.to_uppercase().contains(&bank.to_uppercase()) {
            let clean_bank = bank.strip_prefix("P0 ").unwrap_or(&bank);
            format!("{clean_bank} / {dev_loc}")
        } else {
            dev_loc
        };

        dimms.push(MemoryDimm {
            slot,
            manufacturer: raw
                .manufacturer
                .clone()
                .unwrap_or_else(|| "Unknown".to_string())
                .trim()
                .to_string(),
            part_number: part,
            capacity_gb: (cap as f64) / (1024.0 * 1024.0 * 1024.0),
            ddr_generation: ddr_gen,
            configured_speed_mt: configured,
            jedec_speed_mt: jedec,
            decoded_rated_speed_mt: decoded_val,
            rated_speed_source: rated_source,
        });
    }

    let total_gb = ((total_bytes as f64) / (1024.0 * 1024.0 * 1024.0) * 10.0).round() / 10.0;
    let ddr_generation = dimms
        .first()
        .map(|d| d.ddr_generation.clone())
        .unwrap_or_else(|| "Unknown".to_string());

    let configured_speed_mt = dimms
        .iter()
        .map(|d| d.configured_speed_mt)
        .filter(|&s| s > 0)
        .min()
        .unwrap_or(0);

    let jedec_speed_mt = dimms
        .iter()
        .map(|d| d.jedec_speed_mt)
        .filter(|&s| s > 0)
        .max()
        .unwrap_or(0);

    let decoded_rated_max = dimms
        .iter()
        .filter_map(|d| d.decoded_rated_speed_mt)
        .max()
        .unwrap_or(0);

    let estimated_rated_speed_mt = decoded_rated_max.max(jedec_speed_mt).max(configured_speed_mt);
    let baseline = jedec_baseline_mt(&ddr_generation);

    let xmp_expo_status = if configured_speed_mt == 0 {
        XmpExpoStatus::Unknown
    } else if estimated_rated_speed_mt > configured_speed_mt + 100 {
        XmpExpoStatus::Inactive
    } else if baseline > 0 && configured_speed_mt > baseline {
        XmpExpoStatus::Active
    } else if decoded_rated_max > 0 && configured_speed_mt + 100 >= decoded_rated_max {
        XmpExpoStatus::JedecNative
    } else if ddr_generation == "DDR4" && configured_speed_mt <= 2400 {
        // DDR4 at 2133/2400 is almost always default JEDEC fallback when XMP is off
        XmpExpoStatus::Inactive
    } else {
        XmpExpoStatus::JedecNative
    };

    let dimm_count = dimms.len();
    let same_channel_mislotted = dimm_count >= 2 && distinct_channels.len() == 1;
    let channel_mode = match dimm_count {
        0 => MemoryChannelMode::Unknown,
        1 => MemoryChannelMode::SingleChannel,
        _ if same_channel_mislotted => MemoryChannelMode::SingleChannel,
        2 => MemoryChannelMode::DualChannel,
        _ => MemoryChannelMode::MultiChannel,
    };

    let bios_guide = build_bios_memory_guide(board_manufacturer, cpu_vendor, &ddr_generation);

    let mut findings = Vec::new();
    let mut status = Severity::Optimal;

    match xmp_expo_status {
        XmpExpoStatus::Inactive => {
            status = Severity::Warning;
            findings.push(Finding {
                id: "ram-xmp-disabled".to_string(),
                severity: Severity::Warning,
                title: format!(
                    "RAM running at {} MT/s instead of rated {} MT/s",
                    configured_speed_mt, estimated_rated_speed_mt
                ),
                summary: format!(
                    "Your {} modules are currently running at {} MT/s (JEDEC fallback), leaving {} MT/s of rated bandwidth unused.",
                    ddr_generation,
                    configured_speed_mt,
                    estimated_rated_speed_mt.saturating_sub(configured_speed_mt)
                ),
                recommendation: format!(
                    "Enter {} BIOS ({}) and enable {} Profile 1.",
                    bios_guide.brand, bios_guide.bios_key, bios_guide.profile_name
                ),
                impact: "High — +5% to +15% CPU/gaming 1% low FPS and lower memory latency".to_string(),
            });
        }
        XmpExpoStatus::Active => {
            findings.push(Finding {
                id: "ram-xmp-active".to_string(),
                severity: Severity::Optimal,
                title: format!(
                    "{} running at optimal {} MT/s (EXPO/XMP Active)",
                    ddr_generation, configured_speed_mt
                ),
                summary: format!(
                    "Configured memory frequency ({} MT/s) matches rated kit capability ({} MT/s), exceeding the {} MT/s JEDEC baseline.",
                    configured_speed_mt, estimated_rated_speed_mt, baseline
                ),
                recommendation: "No BIOS memory frequency changes needed.".to_string(),
                impact: "Optimal".to_string(),
            });
        }
        _ => {}
    }

    if channel_mode == MemoryChannelMode::SingleChannel && total_gb > 0.0 {
        if status == Severity::Optimal {
            status = Severity::Warning;
        }
        if same_channel_mislotted {
            findings.push(Finding {
                id: "ram-same-channel-mislotted".to_string(),
                severity: Severity::Warning,
                title: format!(
                    "All {dimm_count} RAM sticks installed in the same memory channel (Single Channel)"
                ),
                summary: "SMBIOS BankLabel reports all populated DIMMs share one memory channel, halving effective memory bandwidth.".to_string(),
                recommendation: "Move one DIMM to the alternating channel slot (typically slots A2 + B2 per motherboard manual) to enable Dual Channel.".to_string(),
                impact: "High — doubles memory bandwidth and significantly improves gaming frame-times".to_string(),
            });
        } else {
            findings.push(Finding {
                id: "ram-single-channel".to_string(),
                severity: Severity::Warning,
                title: "Single-channel memory detected (1 DIMM installed)".to_string(),
                summary: "Only one memory module is populated, cutting memory bandwidth roughly in half compared to dual-channel.".to_string(),
                recommendation: "Install a matched second DIMM in the recommended dual-channel slot (typically A2 + B2) if your board supports dual channel.".to_string(),
                impact: "High — major memory bandwidth and frame-time improvement".to_string(),
            });
        }
    }

    // Check mismatched speeds across DIMMs
    let distinct_speeds: Vec<u32> = {
        let mut s: Vec<u32> = dimms.iter().map(|d| d.configured_speed_mt).filter(|&x| x > 0).collect();
        s.sort_unstable();
        s.dedup();
        s
    };
    if distinct_speeds.len() > 1 {
        if status == Severity::Optimal {
            status = Severity::Info;
        }
        findings.push(Finding {
            id: "ram-speed-mismatch".to_string(),
            severity: Severity::Info,
            title: "Mixed RAM module speeds detected".to_string(),
            summary: format!("Modules report different configured clocks: {:?} MT/s.", distinct_speeds),
            recommendation: "Match identical RAM kits for maximum XMP/EXPO stability.".to_string(),
            impact: "Medium — stability and latency".to_string(),
        });
    }

    MemoryReport {
        total_gb,
        ddr_generation,
        configured_speed_mt,
        jedec_speed_mt,
        estimated_rated_speed_mt,
        xmp_expo_status,
        channel_mode,
        dimm_count,
        dimms,
        bios_guide,
        status,
        findings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_kingston_fury_ddr5_6000() {
        assert_eq!(decode_part_number_speed("KF560C36-16", "DDR5"), Some(6000));
        assert_eq!(decode_part_number_speed("KF564C32RSK2-32", "DDR5"), Some(6400));
        assert_eq!(decode_part_number_speed("KF432C16BB/16", "DDR4"), Some(3200));
    }

    #[test]
    fn decodes_corsair_gskill_crucial_teamgroup() {
        assert_eq!(decode_part_number_speed("CMK32GX5M2B6000C30", "DDR5"), Some(6000));
        assert_eq!(decode_part_number_speed("F5-6000J3038F16G", "DDR5"), Some(6000));
        assert_eq!(decode_part_number_speed("F4-3600C16D-32GTZN", "DDR4"), Some(3600));
        assert_eq!(decode_part_number_speed("CP2K16G60C36U5B", "DDR5"), Some(6000));
        assert_eq!(decode_part_number_speed("FF3D532G6000HC30DC01", "DDR5"), Some(6000));
        assert_eq!(decode_part_number_speed("AX5U6400C3216G", "DDR5"), Some(6400));
    }

    #[test]
    fn detects_active_expo_on_kingston_6000_kit() {
        let dimms = vec![
            RawDimm {
                manufacturer: Some("Kingston".into()),
                part_number: Some("KF560C36-16".into()),
                capacity: Some(17179869184),
                speed: Some(4800),
                configured_clock_speed: Some(6000),
                smbios_memory_type: Some(34),
                device_locator: Some("DIMM_A2".into()),
                bank_label: Some("P0 CHANNEL A".into()),
            },
            RawDimm {
                manufacturer: Some("Kingston".into()),
                part_number: Some("KF560C36-16".into()),
                capacity: Some(17179869184),
                speed: Some(4800),
                configured_clock_speed: Some(6000),
                smbios_memory_type: Some(34),
                device_locator: Some("DIMM_B2".into()),
                bank_label: Some("P0 CHANNEL B".into()),
            },
        ];

        let report = analyze_memory(&dimms, "ASUSTeK COMPUTER INC.", "AuthenticAMD");
        assert_eq!(report.ddr_generation, "DDR5");
        assert_eq!(report.total_gb, 32.0);
        assert_eq!(report.configured_speed_mt, 6000);
        assert_eq!(report.estimated_rated_speed_mt, 6000);
        assert_eq!(report.xmp_expo_status, XmpExpoStatus::Active);
        assert_eq!(report.channel_mode, MemoryChannelMode::DualChannel);
        assert_eq!(report.status, Severity::Optimal);
        assert_eq!(report.bios_guide.brand, "ASUS");
    }

    #[test]
    fn detects_disabled_xmp_when_running_at_jedec_4800() {
        let dimms = vec![
            RawDimm {
                manufacturer: Some("Corsair".into()),
                part_number: Some("CMK32GX5M2B6000C30".into()),
                capacity: Some(17179869184),
                speed: Some(4800),
                configured_clock_speed: Some(4800),
                smbios_memory_type: Some(34),
                device_locator: Some("DIMM 1".into()),
                bank_label: Some("P0 CHANNEL A".into()),
            },
            RawDimm {
                manufacturer: Some("Corsair".into()),
                part_number: Some("CMK32GX5M2B6000C30".into()),
                capacity: Some(17179869184),
                speed: Some(4800),
                configured_clock_speed: Some(4800),
                smbios_memory_type: Some(34),
                device_locator: Some("DIMM 2".into()),
                bank_label: Some("P0 CHANNEL B".into()),
            },
        ];

        let report = analyze_memory(&dimms, "Micro-Star International Co., Ltd.", "GenuineIntel");
        assert_eq!(report.xmp_expo_status, XmpExpoStatus::Inactive);
        assert_eq!(report.status, Severity::Warning);
        assert_eq!(report.estimated_rated_speed_mt, 6000);
        assert_eq!(report.bios_guide.brand, "MSI");
        assert!(report.findings.iter().any(|f| f.id == "ram-xmp-disabled"));
    }

    #[test]
    fn detects_same_channel_mislotted_dimms() {
        let dimms = vec![
            RawDimm {
                manufacturer: Some("Kingston".into()),
                part_number: Some("KF560C36-16".into()),
                capacity: Some(17179869184),
                speed: Some(4800),
                configured_clock_speed: Some(6000),
                smbios_memory_type: Some(34),
                device_locator: Some("DIMM 1".into()),
                bank_label: Some("P0 CHANNEL A".into()),
            },
            RawDimm {
                manufacturer: Some("Kingston".into()),
                part_number: Some("KF560C36-16".into()),
                capacity: Some(17179869184),
                speed: Some(4800),
                configured_clock_speed: Some(6000),
                smbios_memory_type: Some(34),
                device_locator: Some("DIMM 2".into()),
                bank_label: Some("P0 CHANNEL A".into()),
            },
        ];
        let report = analyze_memory(&dimms, "ASUS", "AuthenticAMD");
        assert_eq!(report.channel_mode, MemoryChannelMode::SingleChannel);
        assert_eq!(report.status, Severity::Warning);
        assert!(report
            .findings
            .iter()
            .any(|f| f.id == "ram-same-channel-mislotted"));
    }
}
