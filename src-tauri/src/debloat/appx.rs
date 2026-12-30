use crate::models::{ActionResult, AppxPackageInfo, RiskLevel};
use crate::safety::append_audit_log;
use crate::shell::{ps_single_quote, run_powershell};
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawAppx {
    name: Option<String>,
    package_full_name: Option<String>,
    publisher: Option<String>,
    version: Option<String>,
}

struct BloatRule {
    pattern: &'static str,
    display_name: &'static str,
    category: &'static str,
    risk: RiskLevel,
    description: &'static str,
}

const PROTECTED_PATTERNS: &[&str] = &[
    "Microsoft.WindowsStore",
    "Microsoft.DesktopAppInstaller",
    "Microsoft.SecHealthUI",
    "Microsoft.WindowsTerminal",
    "Microsoft.VCLibs",
    "Microsoft.UI.Xaml",
    "Microsoft.NET.",
    "Microsoft.Services.Store",
    "Microsoft.StorePurchaseApp",
    "Microsoft.Edge",
    "Microsoft.WindowsCalculator",
    "Microsoft.WindowsNotepad",
    "Microsoft.Windows.Photos",
    "Microsoft.ScreenSketch",
    "Microsoft.Paint",
    "Microsoft.GamingServices",
    "Microsoft.XboxIdentityProvider",
    "Microsoft.HEIFImageExtension",
    "Microsoft.VP9VideoExtensions",
    "Microsoft.WebMediaExtensions",
    "Microsoft.WebpImageExtension",
    "Microsoft.AV1VideoExtension",
    "Microsoft.RawImageExtension",
    "NVIDIACorp.",
    "AdvancedMicroDevices",
    "AppUp.IntelGraphicsExperience",
    "RealtekSemiconductorCorp",
];

const CURATED_BLOAT_RULES: &[BloatRule] = &[
    BloatRule {
        pattern: "Clipchamp.Clipchamp",
        display_name: "Microsoft Clipchamp",
        category: "Bundled Media",
        risk: RiskLevel::Safe,
        description: "Pre-installed cloud video editor; safe to remove if unused (reinstallable from Store).",
    },
    BloatRule {
        pattern: "Microsoft.BingNews",
        display_name: "Microsoft News",
        category: "MSN / News",
        risk: RiskLevel::Safe,
        description: "MSN News app with background tile/feed updates.",
    },
    BloatRule {
        pattern: "Microsoft.BingWeather",
        display_name: "MSN Weather",
        category: "MSN / News",
        risk: RiskLevel::Safe,
        description: "Pre-installed MSN Weather app.",
    },
    BloatRule {
        pattern: "Microsoft.BingFinance",
        display_name: "MSN Finance / Money",
        category: "MSN / News",
        risk: RiskLevel::Safe,
        description: "Pre-installed MSN Finance widget app.",
    },
    BloatRule {
        pattern: "Microsoft.BingSports",
        display_name: "MSN Sports",
        category: "MSN / News",
        risk: RiskLevel::Safe,
        description: "Pre-installed MSN Sports app.",
    },
    BloatRule {
        pattern: "Microsoft.MicrosoftSolitaireCollection",
        display_name: "Microsoft Solitaire Collection",
        category: "Bundled Games",
        risk: RiskLevel::Safe,
        description: "Ad-supported bundled card games.",
    },
    BloatRule {
        pattern: "Microsoft.MicrosoftOfficeHub",
        display_name: "Microsoft 365 / Office Hub",
        category: "Promoted Apps",
        risk: RiskLevel::Safe,
        description: "Web wrapper promoting Microsoft 365 subscriptions (does NOT remove installed desktop Office).",
    },
    BloatRule {
        pattern: "Microsoft.Getstarted",
        display_name: "Windows Tips / Get Started",
        category: "Bundled Utilities",
        risk: RiskLevel::Safe,
        description: "Onboarding tips app.",
    },
    BloatRule {
        pattern: "Microsoft.GetHelp",
        display_name: "Microsoft Get Help",
        category: "Bundled Utilities",
        risk: RiskLevel::Safe,
        description: "Windows automated support troubleshooter wrapper.",
    },
    BloatRule {
        pattern: "Microsoft.WindowsFeedbackHub",
        display_name: "Feedback Hub",
        category: "Telemetry / Feedback",
        risk: RiskLevel::Safe,
        description: "Microsoft feedback & telemetry submission app.",
    },
    BloatRule {
        pattern: "Microsoft.People",
        display_name: "Microsoft People",
        category: "Bundled Utilities",
        risk: RiskLevel::Safe,
        description: "Legacy Windows contacts companion.",
    },
    BloatRule {
        pattern: "Microsoft.Todos",
        display_name: "Microsoft To Do",
        category: "Productivity",
        risk: RiskLevel::Safe,
        description: "Pre-installed task list app.",
    },
    BloatRule {
        pattern: "Microsoft.PowerAutomateDesktop",
        display_name: "Power Automate Desktop",
        category: "Bundled Utilities",
        risk: RiskLevel::Safe,
        description: "Enterprise RPA automation tool pre-bundled in Windows 11.",
    },
    BloatRule {
        pattern: "Microsoft.WindowsMaps",
        display_name: "Windows Maps",
        category: "Bundled Utilities",
        risk: RiskLevel::Safe,
        description: "Offline maps app with background map update service.",
    },
    BloatRule {
        pattern: "Microsoft.ZuneVideo",
        display_name: "Movies & TV",
        category: "Bundled Media",
        risk: RiskLevel::Safe,
        description: "Legacy Microsoft video storefront player.",
    },
    BloatRule {
        pattern: "Microsoft.ZuneMusic",
        display_name: "Windows Media Player (Legacy Store)",
        category: "Bundled Media",
        risk: RiskLevel::Moderate,
        description: "Default Windows Media Player app — keep if you use it for local audio/video.",
    },
    BloatRule {
        pattern: "Microsoft.YourPhone",
        display_name: "Phone Link",
        category: "Optional Integration",
        risk: RiskLevel::Moderate,
        description: "Android/iPhone sync bridge. Remove only if you do not link your phone to Windows.",
    },
    BloatRule {
        pattern: "Microsoft.OutlookForWindows",
        display_name: "Outlook (New Web App)",
        category: "Promoted Apps",
        risk: RiskLevel::Safe,
        description: "Web-based new Outlook client bundled on Windows 11.",
    },
    BloatRule {
        pattern: "MicrosoftCorporationII.QuickAssist",
        display_name: "Quick Assist",
        category: "Bundled Utilities",
        risk: RiskLevel::Safe,
        description: "Remote screen-sharing helper app.",
    },
    BloatRule {
        pattern: "MicrosoftTeams",
        display_name: "Microsoft Teams (Personal)",
        category: "Promoted Apps",
        risk: RiskLevel::Safe,
        description: "Pre-installed personal chat client.",
    },
    BloatRule {
        pattern: "Microsoft.GamingApp",
        display_name: "Xbox App",
        category: "Gaming / Optional",
        risk: RiskLevel::Moderate,
        description: "Keep if you use PC Game Pass or Xbox Play Anywhere.",
    },
    BloatRule {
        pattern: "Microsoft.549981C3F5F10",
        display_name: "Cortana (Legacy)",
        category: "Deprecated",
        risk: RiskLevel::Safe,
        description: "Discontinued Cortana assistant package.",
    },
    BloatRule {
        pattern: "SpotifyAB.SpotifyMusic",
        display_name: "Spotify (Store Stub)",
        category: "Sponsored / 3rd Party",
        risk: RiskLevel::Moderate,
        description: "Store-installed Spotify package — keep if you use Spotify from Microsoft Store.",
    },
    BloatRule {
        pattern: "Disney.",
        display_name: "Disney+ (Sponsored)",
        category: "Sponsored / 3rd Party",
        risk: RiskLevel::Safe,
        description: "Pre-installed streaming web wrapper.",
    },
    BloatRule {
        pattern: "Microsoft.BingSearch",
        display_name: "Microsoft Bing Search Integration",
        category: "MSN / News",
        risk: RiskLevel::Safe,
        description: "Bing web search provider for Windows Search.",
    },
    BloatRule {
        pattern: "Microsoft.Edge.GameAssist",
        display_name: "Microsoft Edge Game Assist",
        category: "Promoted Apps",
        risk: RiskLevel::Safe,
        description: "In-game Edge overlay widget bundled on Windows 11.",
    },
    BloatRule {
        pattern: "Microsoft.Windows.DevHome",
        display_name: "Windows Dev Home",
        category: "Bundled Utilities",
        risk: RiskLevel::Safe,
        description: "Pre-installed Microsoft developer dashboard (safe to remove if unused).",
    },
    BloatRule {
        pattern: "MicrosoftCorporationII.MicrosoftFamily",
        display_name: "Microsoft Family Safety",
        category: "Bundled Utilities",
        risk: RiskLevel::Safe,
        description: "Parental control companion app; safe to remove if unused.",
    },
    BloatRule {
        pattern: "BytedancePte.Ltd.TikTok",
        display_name: "TikTok (Sponsored)",
        category: "Sponsored / 3rd Party",
        risk: RiskLevel::Safe,
        description: "Pre-installed sponsored app.",
    },
];

pub fn is_protected_package(name: &str) -> bool {
    let lower = name.to_lowercase();
    PROTECTED_PATTERNS
        .iter()
        .any(|p| lower.contains(&p.to_lowercase()))
}

pub fn classify_appx(name: &str, full_name: &str, publisher: &str, version: &str) -> Option<AppxPackageInfo> {
    if is_protected_package(name) {
        return None;
    }

    for rule in CURATED_BLOAT_RULES {
        if name.eq_ignore_ascii_case(rule.pattern) || name.to_lowercase().contains(&rule.pattern.to_lowercase()) {
            return Some(AppxPackageInfo {
                name: name.to_string(),
                package_full_name: full_name.to_string(),
                display_name: rule.display_name.to_string(),
                publisher: publisher.to_string(),
                version: version.to_string(),
                category: rule.category.to_string(),
                risk: rule.risk,
                protected: false,
                description: rule.description.to_string(),
            });
        }
    }

    None
}

/// Parse a Windows AppX PackageFullName (`<Name>_<Version>_<Arch>_<ResourceId>_<PublisherId>`)
/// into `(name, version)`.
pub fn parse_package_full_name(full_name: &str) -> Option<(String, String)> {
    let mut parts = full_name.split('_');
    let name = parts.next()?.trim();
    let version = parts.next()?.trim();
    if name.is_empty() || version.is_empty() {
        return None;
    }
    Some((name.to_string(), version.to_string()))
}

/// Fast native HKCU AppModel registry scan (takes ~2ms, works cleanly as Standard User with zero COM/WMI quirks).
#[cfg(windows)]
fn scan_appx_from_registry() -> Vec<AppxPackageInfo> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let path = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";
    let Ok(root) = hkcu.open_subkey(path) else {
        return Vec::new();
    };

    let mut seen = std::collections::HashSet::new();
    let mut matched = Vec::new();

    for full_name in root.enum_keys().flatten() {
        let Some((name, version)) = parse_package_full_name(&full_name) else {
            continue;
        };
        if !seen.insert(name.to_lowercase()) {
            continue;
        }
        let publisher = root
            .open_subkey(&full_name)
            .ok()
            .and_then(|k| k.get_value::<String, _>("Publisher").ok())
            .unwrap_or_else(|| "Microsoft / Store".to_string());

        if let Some(info) = classify_appx(&name, &full_name, &publisher, &version) {
            matched.push(info);
        }
    }

    matched.sort_by(|a, b| a.display_name.cmp(&b.display_name));
    matched
}

#[cfg(not(windows))]
fn scan_appx_from_registry() -> Vec<AppxPackageInfo> {
    Vec::new()
}

/// Scan currently installed Appx packages and return only curated removable bloatware (never protected core apps).
pub fn scan_installed_bloatware() -> Vec<AppxPackageInfo> {
    let reg_results = scan_appx_from_registry();
    if !reg_results.is_empty() {
        return reg_results;
    }

    let script = r#"
@(Get-AppxPackage | Where-Object { -not $_.IsFramework -and -not $_.NonRemovable } | ForEach-Object {
    [PSCustomObject]@{
        Name = $_.Name
        PackageFullName = $_.PackageFullName
        Publisher = $_.Publisher
        Version = $_.Version
    }
}) | ConvertTo-Json -Compress -Depth 3
"#;

    let Ok(raw_out) = run_powershell(script) else {
        return Vec::new();
    };
    let json = raw_out
        .find(['[', '{'])
        .map(|idx| raw_out[idx..].trim())
        .unwrap_or("");
    if json.is_empty() {
        return Vec::new();
    }

    let raw_list: Vec<RawAppx> = serde_json::from_str(json)
        .or_else(|_| serde_json::from_str::<RawAppx>(json).map(|single| vec![single]))
        .unwrap_or_default();

    let mut matched = Vec::new();
    for raw in raw_list {
        let name = raw.name.unwrap_or_default();
        let full = raw.package_full_name.unwrap_or_default();
        if name.is_empty() || full.is_empty() {
            continue;
        }
        let pub_name = raw.publisher.unwrap_or_else(|| "Microsoft".into());
        let ver = raw.version.unwrap_or_else(|| "0.0".into());
        if let Some(info) = classify_appx(&name, &full, &pub_name, &ver) {
            matched.push(info);
        }
    }

    matched.sort_by(|a, b| a.display_name.cmp(&b.display_name));
    matched
}

/// Remove selected Appx packages safely (blocks any protected core Windows package).
pub fn remove_appx_packages(package_full_names: &[String], dry_run: bool) -> ActionResult {
    if package_full_names.is_empty() {
        return ActionResult {
            success: false,
            dry_run,
            message: "No packages selected for removal.".into(),
            details: vec![],
            errors: vec!["Select at least one package first.".into()],
            backup_id: None,
            requires_reboot: false,
            requires_admin: false,
            previous_hz: None,
        };
    }

    let mut details = Vec::new();
    let mut errors = Vec::new();

    for full_name in package_full_names {
        if is_protected_package(full_name) {
            errors.push(format!("Blocked removal of protected Windows core package: {full_name}"));
            continue;
        }

        if dry_run {
            details.push(format!(
                "[Dry Run] Remove-AppxPackage -Package {}",
                ps_single_quote(full_name)
            ));
        } else {
            let script = format!(
                "Remove-AppxPackage -Package {} -ErrorAction Stop",
                ps_single_quote(full_name)
            );
            match run_powershell(&script) {
                Ok(_) => details.push(format!("Removed package: {full_name}")),
                Err(e) => errors.push(format!("Failed to remove {full_name}: {e}")),
            }
        }
    }

    let success = errors.is_empty();
    let message = if success {
        if dry_run {
            format!("[Dry Run] Simulated removal of {} Appx package(s).", details.len())
        } else {
            format!("Removed {} pre-installed app(s). You can reinstall any app from Microsoft Store anytime.", details.len())
        }
    } else {
        format!("Package removal completed with {} error(s).", errors.len())
    };

    append_audit_log("remove_appx", &package_full_names.join(","), dry_run, success, &message);

    ActionResult {
        success,
        dry_run,
        message,
        details,
        errors,
        backup_id: None,
        requires_reboot: false,
        requires_admin: false,
        previous_hz: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protects_critical_windows_apps() {
        assert!(is_protected_package("Microsoft.WindowsStore_22401.1401.0.0_x64"));
        assert!(is_protected_package("Microsoft.DesktopAppInstaller_1.24.0"));
        assert!(is_protected_package("Microsoft.SecHealthUI"));
        assert!(classify_appx("Microsoft.WindowsStore", "full", "MS", "1.0").is_none());
    }

    #[test]
    fn classifies_known_bloatware() {
        let item = classify_appx("Clipchamp.Clipchamp", "Clipchamp.Clipchamp_3.0_x64", "Clipchamp", "3.0").unwrap();
        assert_eq!(item.display_name, "Microsoft Clipchamp");
        assert_eq!(item.risk, RiskLevel::Safe);
        assert!(!item.protected);
    }

    #[test]
    fn parses_appx_package_full_name() {
        let (name, ver) =
            parse_package_full_name("Clipchamp.Clipchamp_4.8.10320.0_x64__yxz26nhyzhsrt").unwrap();
        assert_eq!(name, "Clipchamp.Clipchamp");
        assert_eq!(ver, "4.8.10320.0");
    }

    #[test]
    fn dry_run_blocks_protected_package() {
        let res = remove_appx_packages(&["Microsoft.WindowsStore_123".into()], true);
        assert!(!res.success);
    }
}
