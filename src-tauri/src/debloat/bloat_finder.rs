use crate::debloat::appx::{
    classify_appx, is_protected_package, parse_package_full_name, remove_appx_packages,
};
use crate::debloat::startup::scan_startup_items;
use crate::models::{
    ActionResult, BloatClassification, BloatFinderReport, InstalledSoftwareItem, RiskLevel,
    SoftwareSource, StartupItem,
};
use crate::safety::append_audit_log;
use crate::shell::run_powershell;
use chrono::Utc;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub struct RawWin32App {
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub scope: String,
    pub install_date: Option<String>,
    pub estimated_size_mb: f64,
    pub install_location: Option<String>,
    pub uninstall_command: Option<String>,
    pub quiet_uninstall_command: Option<String>,
}

#[derive(Debug, Clone)]
pub struct RawStoreApp {
    pub name: String,
    pub package_full_name: String,
    pub publisher: String,
    pub version: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct RawRunningService {
    pub name: Option<String>,
    pub display_name: Option<String>,
    pub path_name: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct RawRunningProcess {
    pub name: Option<String>,
    pub executable_path: Option<String>,
    pub working_set_size: Option<u64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LiveFootprintJson {
    #[serde(default)]
    services: Vec<RawRunningService>,
    #[serde(default)]
    processes: Vec<RawRunningProcess>,
}

#[derive(Debug, Clone, Default)]
pub struct LiveFootprint {
    pub services: Vec<RawRunningService>,
    pub processes: Vec<RawRunningProcess>,
}

struct SoftwareRule {
    name_patterns: &'static [&'static str],
    publisher_patterns: &'static [&'static str],
    service_hints: &'static [&'static str],
    process_hints: &'static [&'static str],
    classification: BloatClassification,
    category: &'static str,
    risk: RiskLevel,
    base_score: u8,
    reason: &'static str,
    description: &'static str,
}

const PROTECTED_WIN32_PATTERNS: &[&str] = &[
    "microsoft visual c++",
    "microsoft .net runtime",
    "microsoft windows desktop runtime",
    "microsoft asp.net core",
    "windows app runtime",
    "microsoft edge webview2",
    "vulkan run time",
    "vulkan runtime",
    "directx",
    "nvidia graphics driver",
    "nvidia hd audio driver",
    "nvidia physx",
    "nvidia usbc driver",
    "nvidia cuda",
    "amd chipset software",
    "amd software",
    "amd gpio",
    "amd psp",
    "amd ryzen master sdk",
    "intel(r) graphics",
    "intel(r) wireless",
    "intel(r) ethernet",
    "intel(r) chipset",
    "intel(r) management engine",
    "realtek high definition audio",
    "realtek audio driver",
    "realtek ethernet",
    "realtek pcie",
    "windows defender",
    "microsoft defender",
    "windows security",
    "rigtune",
];

const FRAMEWORK_STORE_PATTERNS: &[&str] = &[
    "microsoft.vclibs",
    "microsoft.ui.xaml",
    "microsoft.net.native",
    "microsoft.windowsappruntime",
    "microsoft.directxruntime",
    "microsoft.services.store.engagement",
    "microsoft.advertising.xaml",
    "microsoft.languageexperiencepack",
    "microsoft.winjs",
    "microsoftwindows.client",
    "microsoftwindows.undockeddevkit",
    "windows.cbs",
    "windows.printdialog",
    "microsoft.aad.brokerplugin",
    "microsoft.accounts",
    "microsoft.asynctextservice",
    "microsoft.bioenrollment",
    "microsoft.creddialoghost",
    "microsoft.ecapp",
    "microsoft.lockapp",
    "microsoft.microsoftedge.stable",
    "microsoft.microsoftedgedevtoolsclient",
    "microsoft.win32webviewhost",
    "microsoft.windows.apprep",
    "microsoft.windows.assignedaccesslockapp",
    "microsoft.windows.calling",
    "microsoft.windows.capturepicker",
    "microsoft.windows.cloudexperiencehost",
    "microsoft.windows.contentdeliverymanager",
    "microsoft.windows.narratorquickstart",
    "microsoft.windows.oob",
    "microsoft.windows.parentalcontrols",
    "microsoft.windows.peopleexperiencehost",
    "microsoft.windows.pinningconfirmationdialog",
    "microsoft.windows.printqueueactioncenter",
    "microsoft.windows.search",
    "microsoft.windows.sechealthui",
    "microsoft.windows.shellexperiencehost",
    "microsoft.windows.startmenuexperiencehost",
    "microsoft.windows.xgpuejectdialog",
    "microsoft.xboxgamecallableui",
    "nct.",
    "1527c705-839a-4832-9118-54d4bd6a0c89",
    "c5e2524a-ea46-4f67-841f-6a9465d9d515",
    "e2a4f912-2574-4a75-9bb0-0d023378592b",
    "f46d4000-fd22-4db4-ac8e-4e1ddde828fe",
];

const WIN32_SOFTWARE_RULES: &[SoftwareRule] = &[
    // --- OEM Motherboard & Laptop Bloat Suites ---
    SoftwareRule {
        name_patterns: &[
            "armoury crate",
            "asus framework",
            "ai suite",
            "glidex",
            "myasus",
            "asus motherboard",
        ],
        publisher_patterns: &[],
        service_hints: &[
            "armourycrate",
            "ascomsvc",
            "asuscert",
            "asusfancontrol",
            "asusupdatecheck",
            "gamesdk",
            "asusappservice",
            "asuslink",
        ],
        process_hints: &["armourycrate", "asussystem", "acpowernotification"],
        classification: BloatClassification::Bloat,
        category: "OEM Suite",
        risk: RiskLevel::Moderate,
        base_score: 68,
        reason: "Known ASUS OEM suite with persistent services",
        description: "ASUS OEM utility suite; runs persistent background services even when closed. Fans and lighting can usually be configured in BIOS or lightweight open-source tools.",
    },
    SoftwareRule {
        name_patterns: &["aura creator", "aura service", "rog live service", "gamefirst", "sonic studio", "sonic radar"],
        publisher_patterns: &[],
        service_hints: &["roglive", "lightingservice", "aacambient", "gamefirst", "nahimic"],
        process_hints: &["rogliveservice", "lightingservice", "gamefirst"],
        classification: BloatClassification::Bloat,
        category: "OEM Suite",
        risk: RiskLevel::Moderate,
        base_score: 64,
        reason: "ASUS ROG / Aura OEM companion component",
        description: "ASUS bundled RGB, audio, or network-shaping companion utility.",
    },
    SoftwareRule {
        name_patterns: &["msi center", "dragon center", "mystic light", "msi true color", "msi sdk", "nahimic"],
        publisher_patterns: &[],
        service_hints: &["msicenter", "nahimic", "mysticlight", "lightkeeper"],
        process_hints: &["msicenter", "nahimic", "dragoncenter"],
        classification: BloatClassification::Bloat,
        category: "OEM Suite",
        risk: RiskLevel::Moderate,
        base_score: 68,
        reason: "Known MSI / Nahimic OEM bloat suite",
        description: "MSI motherboard/audio software known for persistent background telemetry and audio-processing overhead.",
    },
    SoftwareRule {
        name_patterns: &["gigabyte control center", "app center", "rgb fusion", "aorus engine"],
        publisher_patterns: &[],
        service_hints: &["gigabyte", "gbt", "rgbfusion"],
        process_hints: &["gcc.exe", "rgbfusion", "appcenter"],
        classification: BloatClassification::Bloat,
        category: "OEM Suite",
        risk: RiskLevel::Moderate,
        base_score: 65,
        reason: "Known Gigabyte OEM control suite",
        description: "Gigabyte bundled software suite with background polling services.",
    },
    SoftwareRule {
        name_patterns: &["asrock polychrome", "a-tuning", "asrock app shop"],
        publisher_patterns: &[],
        service_hints: &["asrock", "polychrome"],
        process_hints: &["asrpolychrome", "atuning"],
        classification: BloatClassification::Bloat,
        category: "OEM Suite",
        risk: RiskLevel::Moderate,
        base_score: 62,
        reason: "Known ASRock OEM utility",
        description: "ASRock bundled motherboard utility.",
    },
    SoftwareRule {
        name_patterns: &[
            "dell supportassist",
            "dell optimizer",
            "dell digital delivery",
            "dell update",
            "dell customer connect",
            "alienware command center",
        ],
        publisher_patterns: &[],
        service_hints: &["supportassist", "delltechhub", "dellclientmanagement", "awccservice"],
        process_hints: &["supportassist", "delloptimizer", "awcc"],
        classification: BloatClassification::Bloat,
        category: "OEM Suite",
        risk: RiskLevel::Safe,
        base_score: 70,
        reason: "Pre-installed Dell / Alienware telemetry & support bloat",
        description: "Dell pre-installed OEM suite that runs persistent background diagnostics and pop-up prompts.",
    },
    SoftwareRule {
        name_patterns: &[
            "hp wolf",
            "hp jumpstart",
            "hp support assistant",
            "hp documentation",
            "hp system event",
            "omen gaming hub",
            "hp connection optimizer",
        ],
        publisher_patterns: &[],
        service_hints: &["hpapphelper", "hpsysinfo", "hpnetworkcap", "omen"],
        process_hints: &["hpapphelper", "omencommandcenter", "hpjumpstart"],
        classification: BloatClassification::Bloat,
        category: "OEM Suite",
        risk: RiskLevel::Safe,
        base_score: 70,
        reason: "Pre-installed HP OEM bloatware",
        description: "HP bundled support, marketing, or telemetry software.",
    },
    SoftwareRule {
        name_patterns: &["lenovo vantage", "lenovo now", "lenovo service bridge", "lenovo welcome"],
        publisher_patterns: &[],
        service_hints: &["imcontrollerservice", "lenovovantage", "lsbsvc"],
        process_hints: &["lenovovantage", "lenovomodern"],
        classification: BloatClassification::Bloat,
        category: "OEM Suite",
        risk: RiskLevel::Moderate,
        base_score: 64,
        reason: "Pre-installed Lenovo OEM utility",
        description: "Lenovo pre-installed companion suite; Lenovo Legion Toolkit is a lighter open-source alternative on laptops.",
    },
    SoftwareRule {
        name_patterns: &["acer care center", "acer quick access", "acer jumpstart", "acer portal", "nitrosense"],
        publisher_patterns: &[],
        service_hints: &["accsvc", "qasvc", "nitrosense"],
        process_hints: &["accstd", "quickaccess"],
        classification: BloatClassification::Bloat,
        category: "OEM Suite",
        risk: RiskLevel::Safe,
        base_score: 68,
        reason: "Pre-installed Acer OEM bloatware",
        description: "Acer bundled OEM utility with background services and promotional notifications.",
    },
    SoftwareRule {
        name_patterns: &["killer performance suite", "killer intelligence center", "killer control center"],
        publisher_patterns: &[],
        service_hints: &["killernetwork", "kapsservice", "knldb"],
        process_hints: &["killernetwork", "killeranalytics"],
        classification: BloatClassification::Bloat,
        category: "OEM Suite",
        risk: RiskLevel::Moderate,
        base_score: 64,
        reason: "Network-shaping OEM suite known for memory leaks / latency overhead",
        description: "Optional Killer networking suite (standard Windows NIC driver works without the heavy control panel).",
    },
    // --- Trialware, Pre-installed AV & Nagware ---
    SoftwareRule {
        name_patterns: &["mcafee", "webadvisor"],
        publisher_patterns: &["mcafee"],
        service_hints: &["mcafee", "mfemms", "mfevtp", "mcshield"],
        process_hints: &["mcafee", "mcshield", "webadvisor"],
        classification: BloatClassification::Bloat,
        category: "Trialware / AV",
        risk: RiskLevel::Safe,
        base_score: 78,
        reason: "Pre-installed McAfee trialware / nagware",
        description: "Pre-bundled McAfee software that duplicates built-in Windows Defender with high CPU/RAM overhead and upsell prompts.",
    },
    SoftwareRule {
        name_patterns: &["norton 360", "norton security", "norton utilities", "norton lifelock", "norton antivirus", "norton driver"],
        publisher_patterns: &["nortonlifelock", "gen digital"],
        service_hints: &["norton", "n360", "nsservice"],
        process_hints: &["nortonsecurity", "n360"],
        classification: BloatClassification::Bloat,
        category: "Trialware / AV",
        risk: RiskLevel::Safe,
        base_score: 76,
        reason: "Pre-installed Norton trialware / heavy background suite",
        description: "Norton software suite known for persistent upsells and heavy background resource usage.",
    },
    SoftwareRule {
        name_patterns: &["avast cleanup", "avast secure browser", "avast driver updater", "avast free antivirus", "avast one"],
        publisher_patterns: &[],
        service_hints: &["avast", "aswbidsagent", "aswidsagent"],
        process_hints: &["avastui", "avastsvc", "avastbrowser"],
        classification: BloatClassification::Bloat,
        category: "Trialware / AV",
        risk: RiskLevel::Moderate,
        base_score: 72,
        reason: "Bundled Avast suite / browser / upsell scanner",
        description: "Avast bundled software with background services and promotional pop-ups (Windows Defender covers baseline protection).",
    },
    SoftwareRule {
        name_patterns: &["avg antivirus", "avg tuneup", "avg secure browser", "avg driver updater"],
        publisher_patterns: &[],
        service_hints: &["avgsvc", "avgtool"],
        process_hints: &["avgui", "avgsvc"],
        classification: BloatClassification::Bloat,
        category: "Trialware / AV",
        risk: RiskLevel::Moderate,
        base_score: 72,
        reason: "Bundled AVG software / upsell scanner",
        description: "AVG bundled suite with persistent background services and upgrade nags.",
    },
    SoftwareRule {
        name_patterns: &["wildtangent"],
        publisher_patterns: &["wildtangent"],
        service_hints: &["wildtangent"],
        process_hints: &["wildtangent"],
        classification: BloatClassification::Bloat,
        category: "Sponsored / 3rd Party",
        risk: RiskLevel::Safe,
        base_score: 78,
        reason: "Pre-installed OEM sponsored game portal",
        description: "Sponsored OEM game launcher bundled on consumer Windows PCs.",
    },
    SoftwareRule {
        name_patterns: &["waves maxxaudio", "dropbox promotion", "expressvpn", "booking.com"],
        publisher_patterns: &[],
        service_hints: &["waves", "maxxaudio"],
        process_hints: &["wavessyssvc", "maxxaudio"],
        classification: BloatClassification::Bloat,
        category: "Sponsored / 3rd Party",
        risk: RiskLevel::Safe,
        base_score: 65,
        reason: "Pre-installed OEM promotional or audio-bloat package",
        description: "Bundled promotional app or OEM audio overlay.",
    },
    // --- PUPs, Registry Cleaners & Driver Updaters ---
    SoftwareRule {
        name_patterns: &[
            "ccleaner",
            "driver booster",
            "advanced systemcare",
            "iobit",
            "driver easy",
            "drivermax",
            "outbyte",
            "restoro",
            "pc app store",
            "bytefence",
            "webcompanion",
            "lavasoft",
            "total av",
            "totalav",
            "glary utilities",
            "reimage",
        ],
        publisher_patterns: &["iobit", "outbyte", "piriform", "lavasoft"],
        service_hints: &["ccleaner", "iobit", "drivereasy", "webcompanion"],
        process_hints: &["ccleaner", "driverbooster", "asc.exe", "drivereasy"],
        classification: BloatClassification::Bloat,
        category: "PUP / Cleaner",
        risk: RiskLevel::Safe,
        base_score: 82,
        reason: "Known PUP / aggressive PC cleaner or third-party driver updater",
        description: "Third-party registry cleaners and driver updaters often run persistent nagware/telemetry and risk installing wrong drivers.",
    },
    SoftwareRule {
        name_patterns: &["adobe genuine service", "adobe genuine software"],
        publisher_patterns: &[],
        service_hints: &["agsservice", "agmservice"],
        process_hints: &["agsservice", "agmservice"],
        classification: BloatClassification::Bloat,
        category: "Background Updater",
        risk: RiskLevel::Safe,
        base_score: 70,
        reason: "Persistent Adobe background verification daemon",
        description: "Always-on Adobe telemetry/license scanner that runs even when no Adobe app is open.",
    },
    SoftwareRule {
        name_patterns: &["bonjour"],
        publisher_patterns: &[],
        service_hints: &["bonjour"],
        process_hints: &["mdnsresponder"],
        classification: BloatClassification::Bloat,
        category: "Background Updater",
        risk: RiskLevel::Safe,
        base_score: 58,
        reason: "Legacy Apple mDNS background network daemon",
        description: "Installed silently by older Apple/Adobe tools; safe to remove unless you use legacy local AirPrint/iTunes sharing.",
    },
    // --- Bundled Microsoft Desktop Apps ---
    SoftwareRule {
        name_patterns: &["microsoft onedrive"],
        publisher_patterns: &[],
        service_hints: &["onedrive"],
        process_hints: &["onedrive"],
        classification: BloatClassification::Bloat,
        category: "Bundled Windows App",
        risk: RiskLevel::Moderate,
        base_score: 56,
        reason: "Pre-installed Windows cloud sync client",
        description: "Microsoft OneDrive desktop sync client. Keep if you use OneDrive cloud storage; safe to uninstall otherwise.",
    },
    SoftwareRule {
        name_patterns: &["microsoft teams classic", "teams machine-wide installer", "skype"],
        publisher_patterns: &[],
        service_hints: &["teams"],
        process_hints: &["teams.exe", "skype"],
        classification: BloatClassification::Bloat,
        category: "Bundled Windows App",
        risk: RiskLevel::Safe,
        base_score: 60,
        reason: "Legacy pre-installed Microsoft chat client",
        description: "Deprecated or pre-bundled chat client; safe to remove if unused.",
    },
    // --- Heavy Background Suites / Peripheral Hubs / Launchers (Advisory) ---
    SoftwareRule {
        name_patterns: &["logitech g hub", "logi options+"],
        publisher_patterns: &[],
        service_hints: &["lghub", "logi_lamparray", "logioptionsplus"],
        process_hints: &["lghub", "logioptionsplus"],
        classification: BloatClassification::HeavyBackground,
        category: "Peripheral / RGB Suite",
        risk: RiskLevel::Moderate,
        base_score: 36,
        reason: "Peripheral suite running persistent updater/tray daemons",
        description: "Keep if you actively use macro profiles; mice with onboard memory can run without G HUB running 24/7.",
    },
    SoftwareRule {
        name_patterns: &["razer synapse", "razer cortex", "razer central", "razer chroma"],
        publisher_patterns: &[],
        service_hints: &["razer", "rzaction", "game manager service"],
        process_hints: &["razer", "synapse", "rzsynapse"],
        classification: BloatClassification::HeavyBackground,
        category: "Peripheral / RGB Suite",
        risk: RiskLevel::Moderate,
        base_score: 42,
        reason: "Razer suite with multiple background services & overlays",
        description: "Razer Synapse/Cortex spawns several persistent background processes; keep only if needed for device remapping.",
    },
    SoftwareRule {
        name_patterns: &["corsair icue", "steelseries gg", "nzxt cam"],
        publisher_patterns: &[],
        service_hints: &["corsair", "icue", "steelseries", "nzxt"],
        process_hints: &["icue", "steelseries", "nzxt"],
        classification: BloatClassification::HeavyBackground,
        category: "Peripheral / RGB Suite",
        risk: RiskLevel::Moderate,
        base_score: 40,
        reason: "RGB/peripheral hub with continuous sensor polling overhead",
        description: "Heavy background polling suite; consider disabling auto-start if hardware lighting profiles are saved onboard.",
    },
    SoftwareRule {
        name_patterns: &["overwolf", "curseforge"],
        publisher_patterns: &["overwolf"],
        service_hints: &["overwolf"],
        process_hints: &["overwolf"],
        classification: BloatClassification::HeavyBackground,
        category: "Game Overlay",
        risk: RiskLevel::Safe,
        base_score: 48,
        reason: "In-game overlay framework with ad/telemetry background process",
        description: "Runs background browser processes and overlays that can impact frame pacing if left running.",
    },
    SoftwareRule {
        name_patterns: &["ea app", "electronic arts"],
        publisher_patterns: &[],
        service_hints: &["eabackgroundservice"],
        process_hints: &["eabackgroundservice", "eadesktop"],
        classification: BloatClassification::HeavyBackground,
        category: "Game Launcher",
        risk: RiskLevel::Moderate,
        base_score: 34,
        reason: "Game launcher running persistent EABackgroundService",
        description: "Keeps a background service active even when not playing EA games.",
    },
    SoftwareRule {
        name_patterns: &["epic games launcher", "ubisoft connect", "battle.net"],
        publisher_patterns: &[],
        service_hints: &["epicgames", "ubisoft", "blizzard"],
        process_hints: &["epicgameslauncher", "upc.exe", "battle.net"],
        classification: BloatClassification::HeavyBackground,
        category: "Game Launcher",
        risk: RiskLevel::Moderate,
        base_score: 28,
        reason: "Game storefront launcher (check startup & background usage)",
        description: "Safe to keep if you play games from this store; disable auto-start to save RAM when not gaming.",
    },
    SoftwareRule {
        name_patterns: &["adobe creative cloud", "adobe acrobat"],
        publisher_patterns: &[],
        service_hints: &["adobeupdateservice", "armsvc", "adobearmservice", "ccxprocess"],
        process_hints: &["creative cloud", "adobeipc", "ccxprocess", "adobeupdateservice"],
        classification: BloatClassification::HeavyBackground,
        category: "Background Updater",
        risk: RiskLevel::Moderate,
        base_score: 38,
        reason: "Adobe suite with always-on updater & sync daemons",
        description: "Runs persistent Adobe updater and IPC services in the background even when Adobe apps are closed.",
    },
];

pub fn is_protected_win32_app(name: &str, publisher: &str) -> bool {
    let n = name.to_lowercase();
    let p = publisher.to_lowercase();
    if PROTECTED_WIN32_PATTERNS.iter().any(|pat| n.contains(pat)) {
        return true;
    }
    if p.contains("microsoft") && (n.contains("redistributable") || n.contains("runtime")) {
        return true;
    }
    false
}

fn is_framework_store_package(name: &str) -> bool {
    let lower = name.to_lowercase();
    FRAMEWORK_STORE_PATTERNS.iter().any(|p| lower.contains(p))
}

fn normalize_install_date(raw: Option<&str>) -> Option<String> {
    let s = raw?.trim();
    if s.len() == 8 && s.chars().all(|c| c.is_ascii_digit()) {
        return Some(format!("{}-{}-{}", &s[0..4], &s[4..6], &s[6..8]));
    }
    if s.len() >= 10 && s.as_bytes()[4] == b'-' && s.as_bytes()[7] == b'-' {
        return Some(s[0..10].to_string());
    }
    None
}

fn normalized_install_dir(loc: Option<&str>) -> Option<String> {
    let raw = loc?.trim().trim_matches('"');
    if raw.is_empty() {
        return None;
    }
    let lower = raw.replace('/', "\\").trim_end_matches('\\').to_lowercase();
    // Guard against overly broad system root paths (e.g. `c:\program files`)
    let depth = lower.split('\\').filter(|seg| !seg.is_empty()).count();
    if depth < 3 {
        return None;
    }
    if lower == r"c:\program files"
        || lower == r"c:\program files (x86)"
        || lower == r"c:\windows"
        || lower == r"c:\windows\system32"
    {
        return None;
    }
    Some(lower)
}

fn extract_distinctive_tokens(name: &str) -> Vec<String> {
    const STOP_WORDS: &[&str] = &[
        "microsoft",
        "windows",
        "system",
        "software",
        "update",
        "updater",
        "service",
        "services",
        "client",
        "helper",
        "driver",
        "drivers",
        "runtime",
        "studio",
        "desktop",
        "edition",
        "installer",
        "setup",
        "manager",
        "center",
        "control",
        "security",
        "player",
        "browser",
        "launcher",
        "framework",
        "toolkit",
        "package",
        "server",
        "engine",
        "utility",
        "utilities",
    ];
    name.split(|c: char| !c.is_alphanumeric())
        .map(|t| t.to_lowercase())
        .filter(|t| t.len() >= 5 && !STOP_WORDS.contains(&t.as_str()) && !t.chars().all(|c| c.is_ascii_digit()))
        .collect()
}

fn match_win32_rule(name: &str, publisher: &str) -> Option<&'static SoftwareRule> {
    let n = name.to_lowercase();
    let p = publisher.to_lowercase();
    WIN32_SOFTWARE_RULES.iter().find(|r| {
        r.name_patterns.iter().any(|pat| n.contains(pat))
            || (!r.publisher_patterns.is_empty()
                && r.publisher_patterns.iter().any(|pat| p.contains(pat)))
    })
}

fn prettify_store_name(raw_name: &str) -> String {
    let cleaned = raw_name
        .split('.')
        .next_back()
        .unwrap_or(raw_name)
        .trim();
    if cleaned.is_empty() {
        raw_name.to_string()
    } else {
        cleaned.to_string()
    }
}

/// Read classic Win32 installed programs from HKLM (64-bit & 32-bit WOW6432Node) and HKCU Uninstall hives.
#[cfg(windows)]
pub fn scan_win32_uninstall_registry() -> Vec<RawWin32App> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;

    let sources = [
        (
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
            "System",
            "HKLM64",
        ),
        (
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
            "System",
            "HKLM32",
        ),
        (
            HKEY_CURRENT_USER,
            r"Software\Microsoft\Windows\CurrentVersion\Uninstall",
            "User",
            "HKCU",
        ),
    ];

    let mut dedup: HashMap<String, RawWin32App> = HashMap::new();

    for (hive, subkey_path, scope, tag) in sources {
        let root = RegKey::predef(hive);
        let Ok(uninstall_root) = root.open_subkey(subkey_path) else {
            continue;
        };

        for key_name in uninstall_root.enum_keys().flatten() {
            let Ok(entry) = uninstall_root.open_subkey(&key_name) else {
                continue;
            };

            let sys_comp: u32 = entry.get_value("SystemComponent").unwrap_or(0);
            if sys_comp == 1 {
                continue;
            }
            if entry
                .get_value::<String, _>("ParentKeyName")
                .is_ok_and(|v| !v.trim().is_empty())
            {
                continue;
            }
            if let Ok(rel_type) = entry.get_value::<String, _>("ReleaseType") {
                let lower_rt = rel_type.to_lowercase();
                if lower_rt.contains("update") || lower_rt.contains("hotfix") {
                    continue;
                }
            }

            let Ok(display_name) = entry.get_value::<String, _>("DisplayName") else {
                continue;
            };
            let display_name = display_name.trim().to_string();
            if display_name.is_empty() {
                continue;
            }

            let publisher = entry
                .get_value::<String, _>("Publisher")
                .unwrap_or_else(|_| "Unknown Publisher".into())
                .trim()
                .to_string();
            let version = entry
                .get_value::<String, _>("DisplayVersion")
                .unwrap_or_default()
                .trim()
                .to_string();
            let install_date = normalize_install_date(
                entry
                    .get_value::<String, _>("InstallDate")
                    .ok()
                    .as_deref(),
            );
            let estimated_kb: u32 = entry.get_value("EstimatedSize").unwrap_or(0);
            let estimated_size_mb = ((estimated_kb as f64 / 1024.0) * 10.0).round() / 10.0;
            let install_location = entry
                .get_value::<String, _>("InstallLocation")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let uninstall_command = entry
                .get_value::<String, _>("UninstallString")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let quiet_uninstall_command = entry
                .get_value::<String, _>("QuietUninstallString")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());

            let candidate = RawWin32App {
                id: format!("win32:{tag}:{key_name}"),
                name: display_name,
                publisher: if publisher.is_empty() {
                    "Unknown Publisher".into()
                } else {
                    publisher
                },
                version,
                scope: scope.to_string(),
                install_date,
                estimated_size_mb,
                install_location,
                uninstall_command,
                quiet_uninstall_command,
            };

            let dedup_key = candidate.name.to_lowercase();
            match dedup.get_mut(&dedup_key) {
                Some(existing) => merge_win32_candidate(existing, candidate),
                None => {
                    dedup.insert(dedup_key, candidate);
                }
            }
        }
    }

    dedup.into_values().collect()
}

#[cfg(not(windows))]
pub fn scan_win32_uninstall_registry() -> Vec<RawWin32App> {
    Vec::new()
}

/// Read installed Microsoft Store / AppX packages (excluding internal WinUI/VCLibs frameworks).
#[cfg(windows)]
pub fn scan_all_store_packages() -> Vec<RawStoreApp> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let path = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";
    let Ok(root) = hkcu.open_subkey(path) else {
        return Vec::new();
    };

    let mut seen = HashSet::new();
    let mut apps = Vec::new();

    for full_name in root.enum_keys().flatten() {
        let Some((name, version)) = parse_package_full_name(&full_name) else {
            continue;
        };
        if is_framework_store_package(&name) {
            continue;
        }
        if !seen.insert(name.to_lowercase()) {
            continue;
        }
        let publisher = root
            .open_subkey(&full_name)
            .ok()
            .and_then(|k| k.get_value::<String, _>("Publisher").ok())
            .unwrap_or_else(|| "Microsoft Store".to_string());

        apps.push(RawStoreApp {
            name,
            package_full_name: full_name,
            publisher,
            version,
        });
    }

    apps
}

#[cfg(not(windows))]
pub fn scan_all_store_packages() -> Vec<RawStoreApp> {
    Vec::new()
}

/// Collect live third-party running services and running process paths/RAM in one fast PowerShell query.
pub fn collect_live_footprint() -> LiveFootprint {
    let script = r#"
$ErrorActionPreference = 'SilentlyContinue'
$svcs = @(Get-CimInstance Win32_Service -Filter "State='Running'" | Where-Object {
    $_.PathName -and ($_.PathName -notlike '*\Windows\System32\*') -and ($_.PathName -notlike '*\Windows\SysWOW64\*')
} | ForEach-Object {
    [PSCustomObject]@{
        Name = $_.Name
        DisplayName = $_.DisplayName
        PathName = $_.PathName
    }
})
$procs = @(Get-CimInstance Win32_Process | Where-Object {
    $_.ExecutablePath -and ($_.ExecutablePath -notlike '*\Windows\System32\*') -and ($_.ExecutablePath -notlike '*\Windows\SysWOW64\*')
} | ForEach-Object {
    [PSCustomObject]@{
        Name = $_.Name
        ExecutablePath = $_.ExecutablePath
        WorkingSetSize = [uint64]$_.WorkingSetSize
    }
})
[PSCustomObject]@{
    services = $svcs
    processes = $procs
} | ConvertTo-Json -Compress -Depth 4
"#;

    let Ok(raw) = run_powershell(script) else {
        return LiveFootprint::default();
    };
    let json = raw
        .find(['{', '['])
        .map(|idx| raw[idx..].trim())
        .unwrap_or("");
    if json.is_empty() {
        return LiveFootprint::default();
    }
    let parsed: LiveFootprintJson = serde_json::from_str(json).unwrap_or_default();
    LiveFootprint {
        services: parsed.services,
        processes: parsed.processes,
    }
}

/// Core pure analysis engine: combines Win32 + Store inventory with live services, processes, and startup hooks
/// to produce deterministic bloat scores and transparent "why flagged" explanations.
pub fn analyze_installed_software(
    win32_apps: &[RawWin32App],
    store_apps: &[RawStoreApp],
    footprint: &LiveFootprint,
    startup_items: &[StartupItem],
) -> BloatFinderReport {
    let mut items: Vec<InstalledSoftwareItem> = Vec::new();
    let mut seen_names: HashSet<String> = HashSet::new();
    let mut flagged_proc_indices: HashSet<usize> = HashSet::new();

    // 1. Analyze all classic Win32 desktop applications
    for app in win32_apps {
        let protected = is_protected_win32_app(&app.name, &app.publisher);
        let rule = if protected {
            None
        } else {
            match_win32_rule(&app.name, &app.publisher)
        };

        let install_dir = normalized_install_dir(app.install_location.as_deref());
        let tokens = extract_distinctive_tokens(&app.name);

        // Correlate running background services
        let mut matched_services: Vec<String> = Vec::new();
        for svc in &footprint.services {
            let svc_name = svc.name.as_deref().unwrap_or("");
            let svc_disp = svc.display_name.as_deref().unwrap_or(svc_name);
            let svc_path = svc.path_name.as_deref().unwrap_or("").to_lowercase();
            let svc_name_l = svc_name.to_lowercase();
            let svc_disp_l = svc_disp.to_lowercase();

            let path_hit = install_dir
                .as_ref()
                .is_some_and(|dir| svc_path.contains(dir.as_str()));
            let hint_hit = rule.is_some_and(|r| {
                r.service_hints
                    .iter()
                    .any(|h| svc_name_l.contains(h) || svc_disp_l.contains(h) || svc_path.contains(h))
            });

            if path_hit || hint_hit {
                let label = if !svc_disp.is_empty() {
                    svc_disp.to_string()
                } else {
                    svc_name.to_string()
                };
                if !matched_services.contains(&label) {
                    matched_services.push(label);
                }
            }
        }

        // Correlate running processes & live RAM
        let mut proc_count = 0usize;
        let mut ram_bytes = 0u64;
        let mut matched_proc_idxs: Vec<usize> = Vec::new();
        for (idx, proc_item) in footprint.processes.iter().enumerate() {
            let p_name = proc_item.name.as_deref().unwrap_or("").to_lowercase();
            let p_path = proc_item
                .executable_path
                .as_deref()
                .unwrap_or("")
                .replace('/', "\\")
                .to_lowercase();

            let path_hit = install_dir
                .as_ref()
                .is_some_and(|dir| p_path.starts_with(dir.as_str()));
            let hint_hit = rule.is_some_and(|r| {
                r.process_hints
                    .iter()
                    .any(|h| p_name.contains(h) || p_path.contains(h))
            });

            if path_hit || hint_hit {
                proc_count += 1;
                ram_bytes = ram_bytes.saturating_add(proc_item.working_set_size.unwrap_or(0));
                matched_proc_idxs.push(idx);
            }
        }
        let running_ram_mb = ((ram_bytes as f64 / (1024.0 * 1024.0)) * 10.0).round() / 10.0;

        // Correlate Windows Startup Run entries
        let mut matched_startup: Vec<String> = Vec::new();
        for st in startup_items.iter().filter(|s| s.enabled) {
            let st_name_l = st.name.to_lowercase();
            let st_cmd_l = st.command.replace('/', "\\").to_lowercase();
            let path_hit = install_dir
                .as_ref()
                .is_some_and(|dir| st_cmd_l.contains(dir.as_str()));
            let hint_hit = rule.is_some_and(|r| {
                r.process_hints
                    .iter()
                    .any(|h| st_name_l.contains(h) || st_cmd_l.contains(h))
            });
            let token_hit = tokens
                .first()
                .is_some_and(|tok| st_name_l.contains(tok) || st_cmd_l.contains(tok));

            if (path_hit || hint_hit || token_hit) && !matched_startup.contains(&st.name) {
                matched_startup.push(st.name.clone());
            }
        }

        // Compute transparent score & explicit reasons
        let mut score: i32 = 0;
        let mut reasons: Vec<String> = Vec::new();

        if protected {
            reasons.push("Protected Windows runtime or hardware driver".to_string());
        } else {
            if let Some(r) = rule {
                score += r.base_score as i32;
                reasons.push(r.reason.to_string());
            }
            if !matched_services.is_empty() {
                score += if matched_services.len() >= 2 { 24 } else { 16 };
                reasons.push(format!(
                    "{} background service{} running",
                    matched_services.len(),
                    if matched_services.len() == 1 { "" } else { "s" }
                ));
            }
            if !matched_startup.is_empty() {
                score += 14;
                reasons.push("Auto-starts at Windows login".to_string());
            }
            if running_ram_mb >= 500.0 {
                score += 20;
                reasons.push(format!("High live RAM usage ({running_ram_mb:.0} MB)"));
            } else if running_ram_mb >= 180.0 {
                score += 14;
                reasons.push(format!("Active background RAM ({running_ram_mb:.0} MB)"));
            } else if running_ram_mb >= 40.0 {
                score += 6;
                reasons.push(format!("Running in background ({running_ram_mb:.0} MB RAM)"));
            }
            if app.estimated_size_mb >= 2000.0 {
                score += 8;
                reasons.push(format!(
                    "Large disk footprint ({:.1} GB)",
                    app.estimated_size_mb / 1024.0
                ));
            } else if app.estimated_size_mb >= 500.0 {
                score += 4;
                reasons.push(format!("Disk footprint ({:.0} MB)", app.estimated_size_mb));
            }
        }

        let bloat_score = if protected {
            0
        } else {
            score.clamp(0, 100) as u8
        };

        let classification = if protected {
            BloatClassification::Protected
        } else if let Some(r) = rule {
            r.classification
        } else if !matched_services.is_empty()
            || (!matched_startup.is_empty() && running_ram_mb >= 80.0)
        {
            BloatClassification::HeavyBackground
        } else {
            BloatClassification::Normal
        };

        let (category, risk, description) = if protected {
            (
                "Protected Core".to_string(),
                RiskLevel::Advanced,
                "Core system runtime, driver, or RigTune component — uninstall blocked for safety."
                    .to_string(),
            )
        } else if let Some(r) = rule {
            (r.category.to_string(), r.risk, r.description.to_string())
        } else if classification == BloatClassification::HeavyBackground {
            (
                "Background App".to_string(),
                RiskLevel::Moderate,
                "Installed desktop application with active background services or startup footprint."
                    .to_string(),
            )
        } else {
            (
                "Installed App".to_string(),
                RiskLevel::Moderate,
                "Standard desktop application installed on Windows.".to_string(),
            )
        };

        if matches!(
            classification,
            BloatClassification::Bloat | BloatClassification::HeavyBackground
        ) {
            flagged_proc_indices.extend(matched_proc_idxs);
        }

        seen_names.insert(app.name.to_lowercase());

        items.push(InstalledSoftwareItem {
            id: app.id.clone(),
            name: app.name.clone(),
            publisher: app.publisher.clone(),
            version: app.version.clone(),
            source: SoftwareSource::Win32,
            scope: app.scope.clone(),
            install_date: app.install_date.clone(),
            estimated_size_mb: app.estimated_size_mb,
            install_location: app.install_location.clone(),
            uninstall_command: app.uninstall_command.clone(),
            has_quiet_uninstall: app.quiet_uninstall_command.is_some(),
            classification,
            category,
            risk,
            protected,
            bloat_score,
            reasons,
            running_services: matched_services,
            running_process_count: proc_count,
            running_ram_mb,
            startup_entries: matched_startup,
            description,
        });
    }

    // 2. Analyze Microsoft Store / AppX packages
    for pkg in store_apps {
        let protected = is_protected_package(&pkg.name);
        if let Some(bloat_info) = classify_appx(&pkg.name, &pkg.package_full_name, &pkg.publisher, &pkg.version) {
            let base_score: u8 = match bloat_info.risk {
                RiskLevel::Safe => 64,
                RiskLevel::Moderate => 44,
                RiskLevel::Advanced => 25,
            };
            let reason = format!(
                "Pre-installed Microsoft Store package ({})",
                bloat_info.category
            );
            seen_names.insert(bloat_info.display_name.to_lowercase());
            items.push(InstalledSoftwareItem {
                id: format!("store:{}", pkg.package_full_name),
                name: bloat_info.display_name,
                publisher: clean_store_publisher(&pkg.publisher),
                version: pkg.version.clone(),
                source: SoftwareSource::Store,
                scope: "Store".to_string(),
                install_date: None,
                estimated_size_mb: 0.0,
                install_location: None,
                uninstall_command: Some(format!("Remove-AppxPackage -Package '{}'", pkg.package_full_name)),
                has_quiet_uninstall: true,
                classification: BloatClassification::Bloat,
                category: bloat_info.category,
                risk: bloat_info.risk,
                protected: false,
                bloat_score: base_score,
                reasons: vec![reason],
                running_services: vec![],
                running_process_count: 0,
                running_ram_mb: 0.0,
                startup_entries: vec![],
                description: bloat_info.description,
            });
        } else {
            let display = prettify_store_name(&pkg.name);
            if seen_names.contains(&display.to_lowercase()) {
                continue;
            }
            items.push(InstalledSoftwareItem {
                id: format!("store:{}", pkg.package_full_name),
                name: display,
                publisher: clean_store_publisher(&pkg.publisher),
                version: pkg.version.clone(),
                source: SoftwareSource::Store,
                scope: "Store".to_string(),
                install_date: None,
                estimated_size_mb: 0.0,
                install_location: None,
                uninstall_command: if protected {
                    None
                } else {
                    Some(format!("Remove-AppxPackage -Package '{}'", pkg.package_full_name))
                },
                has_quiet_uninstall: !protected,
                classification: if protected {
                    BloatClassification::Protected
                } else {
                    BloatClassification::Normal
                },
                category: if protected {
                    "Protected Core".to_string()
                } else {
                    "Microsoft Store App".to_string()
                },
                risk: if protected {
                    RiskLevel::Advanced
                } else {
                    RiskLevel::Moderate
                },
                protected,
                bloat_score: 0,
                reasons: if protected {
                    vec!["Protected Windows Store core app".to_string()]
                } else {
                    vec![]
                },
                running_services: vec![],
                running_process_count: 0,
                running_ram_mb: 0.0,
                startup_entries: vec![],
                description: if protected {
                    "Protected Windows Store component or codec — uninstall blocked for safety."
                        .to_string()
                } else {
                    "Installed Microsoft Store application.".to_string()
                },
            });
        }
    }

    // Sort: Bloat first (highest score), then HeavyBackground, then Normal (largest first), then Protected
    items.sort_by(|a, b| {
        let rank = |c: BloatClassification| match c {
            BloatClassification::Bloat => 0u8,
            BloatClassification::HeavyBackground => 1u8,
            BloatClassification::Normal => 2u8,
            BloatClassification::Protected => 3u8,
        };
        rank(a.classification)
            .cmp(&rank(b.classification))
            .then_with(|| b.bloat_score.cmp(&a.bloat_score))
            .then_with(|| {
                b.estimated_size_mb
                    .partial_cmp(&a.estimated_size_mb)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    let bloat_count = items
        .iter()
        .filter(|i| i.classification == BloatClassification::Bloat)
        .count();
    let heavy_background_count = items
        .iter()
        .filter(|i| i.classification == BloatClassification::HeavyBackground)
        .count();
    let reclaimable_bloat_mb: f64 = ((items
        .iter()
        .filter(|i| i.classification == BloatClassification::Bloat)
        .map(|i| i.estimated_size_mb)
        .sum::<f64>())
        * 10.0)
        .round()
        / 10.0;
    let unique_flagged_ram_bytes: u64 = flagged_proc_indices
        .into_iter()
        .filter_map(|idx| footprint.processes.get(idx))
        .map(|p| p.working_set_size.unwrap_or(0))
        .sum();
    let bloat_background_ram_mb: f64 =
        ((unique_flagged_ram_bytes as f64 / (1024.0 * 1024.0)) * 10.0).round() / 10.0;

    BloatFinderReport {
        scanned_at: Utc::now().to_rfc3339(),
        total_installed: items.len(),
        bloat_count,
        heavy_background_count,
        reclaimable_bloat_mb,
        bloat_background_ram_mb,
        items,
    }
}

fn clean_store_publisher(raw: &str) -> String {
    if let Some(rest) = raw.strip_prefix("CN=") {
        if let Some(first) = rest.split(',').next() {
            return first.trim().to_string();
        }
    }
    raw.trim().to_string()
}

/// Merge two duplicate Win32 Uninstall registry entries for the same application name,
/// keeping the richest metadata (uninstall string, install dir, version, date, max disk size).
pub fn merge_win32_candidate(existing: &mut RawWin32App, candidate: RawWin32App) {
    if candidate.estimated_size_mb > existing.estimated_size_mb {
        existing.estimated_size_mb = candidate.estimated_size_mb;
    }
    if existing.uninstall_command.is_none() && candidate.uninstall_command.is_some() {
        existing.id = candidate.id;
        existing.uninstall_command = candidate.uninstall_command;
    }
    if existing.quiet_uninstall_command.is_none() && candidate.quiet_uninstall_command.is_some() {
        existing.quiet_uninstall_command = candidate.quiet_uninstall_command;
    }
    if existing.install_location.is_none() && candidate.install_location.is_some() {
        existing.install_location = candidate.install_location;
    }
    if existing.version.is_empty() && !candidate.version.is_empty() {
        existing.version = candidate.version;
    }
    if existing.install_date.is_none() && candidate.install_date.is_some() {
        existing.install_date = candidate.install_date;
    }
    if existing.publisher == "Unknown Publisher" && candidate.publisher != "Unknown Publisher" {
        existing.publisher = candidate.publisher;
    }
}

/// Expand Windows `%ENV_VAR%` tokens (case-insensitive) in registry `UninstallString` values
/// such as `%SystemRoot%\System32\msiexec.exe` or `%LocalAppData%\Microsoft\OneDrive\...`.
pub fn expand_windows_env_vars(input: &str) -> String {
    let env_map: HashMap<String, String> = std::env::vars()
        .map(|(k, v)| (k.to_uppercase(), v))
        .collect();
    expand_windows_env_vars_with(input, &env_map)
}

fn expand_windows_env_vars_with(input: &str, env_map: &HashMap<String, String>) -> String {
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '%' {
            if let Some(rel_end) = chars[i + 1..].iter().position(|&c| c == '%') {
                let end = i + 1 + rel_end;
                let var_name: String = chars[i + 1..end].iter().collect();
                if !var_name.is_empty() {
                    if let Some(val) = env_map.get(&var_name.to_uppercase()) {
                        out.push_str(val);
                        i = end + 1;
                        continue;
                    }
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// Run a complete live Bloat Software Finder scan (Win32 Uninstall + Store AppX + running services/RAM + startup).
pub fn scan_bloat_software(startup_items_opt: Option<&[StartupItem]>) -> BloatFinderReport {
    let footprint_handle = std::thread::spawn(collect_live_footprint);
    let win32_apps = scan_win32_uninstall_registry();
    let store_apps = scan_all_store_packages();
    let owned_startup;
    let startup_slice = match startup_items_opt {
        Some(s) => s,
        None => {
            owned_startup = scan_startup_items();
            &owned_startup
        }
    };
    let footprint = footprint_handle.join().unwrap_or_default();
    analyze_installed_software(&win32_apps, &store_apps, &footprint, startup_slice)
}

/// Parse a Windows Registry `UninstallString` into `(executable, args)` without invoking a shell.
/// Normalizes `msiexec /I{GUID}` to `/X{GUID}` so MSI installers run Uninstall instead of Repair.
pub fn parse_uninstall_command(raw: &str) -> Result<(String, Vec<String>), String> {
    let expanded = expand_windows_env_vars(raw);
    let trimmed = expanded.trim();
    if trimmed.is_empty() {
        return Err("Empty uninstall command.".to_string());
    }

    let (exe, rest) = if let Some(after_quote) = trimmed.strip_prefix('"') {
        let Some(end_quote) = after_quote.find('"') else {
            return Err("Malformed quoted uninstall command.".to_string());
        };
        (
            after_quote[..end_quote].trim().to_string(),
            after_quote[end_quote + 1..].trim(),
        )
    } else if let Some(exe_idx) = trimmed.to_lowercase().find(".exe") {
        let split_at = exe_idx + 4;
        (
            trimmed[..split_at].trim().to_string(),
            trimmed[split_at..].trim(),
        )
    } else {
        let mut parts = trimmed.splitn(2, char::is_whitespace);
        let first = parts.next().unwrap_or("").trim().to_string();
        let tail = parts.next().unwrap_or("").trim();
        (first, tail)
    };

    if exe.is_empty() {
        return Err("Could not locate uninstaller executable.".to_string());
    }

    let mut args = split_windows_args(rest);

    // Normalize `msiexec /I{GUID}` -> `/X{GUID}` so MSI triggers uninstall instead of repair
    if exe.to_lowercase().ends_with("msiexec.exe") || exe.eq_ignore_ascii_case("msiexec") {
        for arg in &mut args {
            if arg.eq_ignore_ascii_case("/i") || arg.eq_ignore_ascii_case("-i") {
                *arg = "/x".to_string();
            } else if arg.len() > 2
                && (arg.starts_with("/I")
                    || arg.starts_with("/i")
                    || arg.starts_with("-I")
                    || arg.starts_with("-i"))
                && arg.as_bytes()[2] == b'{'
            {
                *arg = format!("/x{}", &arg[2..]);
            }
        }
    }

    Ok((exe, args))
}

fn split_windows_args(input: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;

    for ch in input.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            c if c.is_whitespace() && !in_quotes => {
                if !current.is_empty() {
                    args.push(std::mem::take(&mut current));
                }
            }
            _ => current.push(ch),
        }
    }
    if !current.is_empty() {
        args.push(current);
    }
    args
}

/// Safely uninstall a Win32 or Microsoft Store app identified by its live scanned `software_id`.
/// Never accepts raw shell commands from the frontend — resolves authoritative UninstallString from Windows directly.
pub fn uninstall_software(software_id: &str, dry_run: bool) -> ActionResult {
    // 1. Store / AppX package path
    if let Some(full_name) = software_id.strip_prefix("store:") {
        return remove_appx_packages(&[full_name.to_string()], dry_run);
    }

    // 2. Classic Win32 Uninstall registry path
    if !software_id.starts_with("win32:") {
        let msg = format!("Unsupported software identifier: {software_id}");
        return ActionResult {
            success: false,
            dry_run,
            message: msg.clone(),
            details: vec![],
            errors: vec![msg],
            backup_id: None,
            requires_reboot: false,
            requires_admin: false,
            previous_hz: None,
        };
    }

    let win32_apps = scan_win32_uninstall_registry();
    let Some(app) = win32_apps.into_iter().find(|a| a.id == software_id) else {
        let msg = "Software entry was not found in Windows Registry (it may already be uninstalled).".to_string();
        return ActionResult {
            success: false,
            dry_run,
            message: msg.clone(),
            details: vec![],
            errors: vec![msg],
            backup_id: None,
            requires_reboot: false,
            requires_admin: false,
            previous_hz: None,
        };
    };

    if is_protected_win32_app(&app.name, &app.publisher) {
        let msg = format!(
            "Blocked uninstall of protected core component: {}.",
            app.name
        );
        return ActionResult {
            success: false,
            dry_run,
            message: msg.clone(),
            details: vec![],
            errors: vec![msg],
            backup_id: None,
            requires_reboot: false,
            requires_admin: false,
            previous_hz: None,
        };
    }

    let Some(raw_cmd) = app.uninstall_command.as_deref() else {
        let msg = format!(
            "{} does not register a standalone UninstallString. Remove it via Windows Settings -> Installed Apps.",
            app.name
        );
        return ActionResult {
            success: false,
            dry_run,
            message: msg.clone(),
            details: vec![],
            errors: vec![msg],
            backup_id: None,
            requires_reboot: false,
            requires_admin: false,
            previous_hz: None,
        };
    };

    let (exe, args) = match parse_uninstall_command(raw_cmd) {
        Ok(parsed) => parsed,
        Err(e) => {
            let msg = format!("Could not parse uninstaller for {}: {e}", app.name);
            return ActionResult {
                success: false,
                dry_run,
                message: msg.clone(),
                details: vec![raw_cmd.to_string()],
                errors: vec![msg],
                backup_id: None,
                requires_reboot: false,
                requires_admin: false,
                previous_hz: None,
            };
        }
    };

    let formatted_cmd = if args.is_empty() {
        exe.clone()
    } else {
        format!("\"{exe}\" {}", args.join(" "))
    };

    if dry_run {
        let msg = format!(
            "[Dry Run] Would launch official uninstaller for {}.",
            app.name
        );
        append_audit_log("uninstall_software", &app.name, true, true, &msg);
        return ActionResult {
            success: true,
            dry_run: true,
            message: msg,
            details: vec![format!("Command: {formatted_cmd}")],
            errors: vec![],
            backup_id: None,
            requires_reboot: false,
            requires_admin: false,
            previous_hz: None,
        };
    }

    match std::process::Command::new(&exe).args(&args).spawn() {
        Ok(child) => {
            let msg = format!(
                "Launched official uninstaller for {} (PID {}). Finish the uninstall prompt, then click Rescan Software.",
                app.name,
                child.id()
            );
            append_audit_log("uninstall_software", &app.name, false, true, &msg);
            ActionResult {
                success: true,
                dry_run: false,
                message: msg,
                details: vec![format!("Started: {formatted_cmd}")],
                errors: vec![],
                backup_id: None,
                requires_reboot: false,
                requires_admin: false,
                previous_hz: None,
            }
        }
        Err(err) => {
            if err.raw_os_error() == Some(740) {
                // Vendor uninstaller manifest requests elevation; trigger native Windows UAC directly
                match crate::shell::launch_with_uac(&exe, &args) {
                    Ok(()) => {
                        let msg = format!(
                            "Launched elevated official uninstaller for {}. Finish the uninstall prompt, then click Rescan Software.",
                            app.name
                        );
                        append_audit_log("uninstall_software", &app.name, false, true, &msg);
                        return ActionResult {
                            success: true,
                            dry_run: false,
                            message: msg,
                            details: vec![format!("Started (UAC): {formatted_cmd}")],
                            errors: vec![],
                            backup_id: None,
                            requires_reboot: false,
                            requires_admin: false,
                            previous_hz: None,
                        };
                    }
                    Err(uac_err) => {
                        let msg = format!("Could not elevate uninstaller for {}: {uac_err}", app.name);
                        append_audit_log("uninstall_software", &app.name, false, false, &msg);
                        return ActionResult {
                            success: false,
                            dry_run: false,
                            message: msg.clone(),
                            details: vec![format!("Command: {formatted_cmd}")],
                            errors: vec![msg],
                            backup_id: None,
                            requires_reboot: false,
                            requires_admin: true,
                            previous_hz: None,
                        };
                    }
                }
            }
            let msg = format!("Failed to launch uninstaller for {}: {err}", app.name);
            append_audit_log("uninstall_software", &app.name, false, false, &msg);
            ActionResult {
                success: false,
                dry_run: false,
                message: msg.clone(),
                details: vec![format!("Command: {formatted_cmd}")],
                errors: vec![msg],
                backup_id: None,
                requires_reboot: false,
                requires_admin: false,
                previous_hz: None,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_asus_armoury_crate_with_running_services_and_ram() {
        let apps = vec![RawWin32App {
            id: "win32:HKLM64:ArmouryCrate".into(),
            name: "ASUS Armoury Crate".into(),
            publisher: "ASUSTeK Computer Inc.".into(),
            version: "5.9.9.0".into(),
            scope: "System".into(),
            install_date: Some("2026-01-10".into()),
            estimated_size_mb: 640.0,
            install_location: Some(r"C:\Program Files\ASUS\Armoury Crate".into()),
            uninstall_command: Some(r#""C:\Program Files\ASUS\Armoury Crate\Uninstall.exe""#.into()),
            quiet_uninstall_command: None,
        }];
        let footprint = LiveFootprint {
            services: vec![
                RawRunningService {
                    name: Some("ArmouryCrateService".into()),
                    display_name: Some("Armoury Crate Service".into()),
                    path_name: Some(r"C:\Program Files\ASUS\Armoury Crate\Service.exe".into()),
                },
                RawRunningService {
                    name: Some("asComSvc".into()),
                    display_name: Some("ASUS Com Service".into()),
                    path_name: Some(r"C:\Program Files (x86)\ASUS\AXSP\asComSvc.exe".into()),
                },
            ],
            processes: vec![RawRunningProcess {
                name: Some("ArmouryCrate.UserSessionHelper.exe".into()),
                executable_path: Some(r"C:\Program Files\ASUS\Armoury Crate\Helper.exe".into()),
                working_set_size: Some(250 * 1024 * 1024),
            }],
        };

        let report = analyze_installed_software(&apps, &[], &footprint, &[]);
        assert_eq!(report.bloat_count, 1);
        assert_eq!(report.items[0].classification, BloatClassification::Bloat);
        assert!(report.items[0].bloat_score >= 90);
        assert_eq!(report.items[0].running_services.len(), 2);
        assert!(report.items[0].running_ram_mb >= 249.0);
    }

    #[test]
    fn protects_nvidia_driver_and_vc_redistributable() {
        let apps = vec![
            RawWin32App {
                id: "win32:HKLM64:NV".into(),
                name: "NVIDIA Graphics Driver 621.47".into(),
                publisher: "NVIDIA Corporation".into(),
                version: "621.47".into(),
                scope: "System".into(),
                install_date: None,
                estimated_size_mb: 1200.0,
                install_location: None,
                uninstall_command: Some("msiexec /x {123}".into()),
                quiet_uninstall_command: None,
            },
            RawWin32App {
                id: "win32:HKLM64:VC".into(),
                name: "Microsoft Visual C++ 2015-2022 Redistributable (x64)".into(),
                publisher: "Microsoft Corporation".into(),
                version: "14.42".into(),
                scope: "System".into(),
                install_date: None,
                estimated_size_mb: 25.0,
                install_location: None,
                uninstall_command: Some("vc_redist.exe /uninstall".into()),
                quiet_uninstall_command: None,
            },
        ];

        let report = analyze_installed_software(&apps, &[], &LiveFootprint::default(), &[]);
        assert_eq!(report.bloat_count, 0);
        assert!(report.items.iter().all(|i| i.protected));
        assert!(report
            .items
            .iter()
            .all(|i| i.classification == BloatClassification::Protected && i.bloat_score == 0));
    }

    #[test]
    fn parses_quoted_and_msiexec_uninstall_commands() {
        let (exe1, args1) =
            parse_uninstall_command(r#""C:\Program Files\My App\unins000.exe" /SILENT /NORESTART"#)
                .unwrap();
        assert_eq!(exe1, r"C:\Program Files\My App\unins000.exe");
        assert_eq!(args1, vec!["/SILENT", "/NORESTART"]);

        let (exe2, args2) =
            parse_uninstall_command("MsiExec.exe /I{ABCDEF12-3456-7890-ABCD-EF1234567890}")
                .unwrap();
        assert_eq!(exe2, "MsiExec.exe");
        assert_eq!(args2, vec!["/x{ABCDEF12-3456-7890-ABCD-EF1234567890}"]);

        let (exe3, args3) =
            parse_uninstall_command(r"C:\Program Files (x86)\Vendor Tool\Uninstall.exe /S")
                .unwrap();
        assert_eq!(exe3, r"C:\Program Files (x86)\Vendor Tool\Uninstall.exe");
        assert_eq!(args3, vec!["/S"]);
    }

    #[test]
    fn classifies_store_bloat_and_blocks_protected_store_apps() {
        let store = vec![
            RawStoreApp {
                name: "Clipchamp.Clipchamp".into(),
                package_full_name: "Clipchamp.Clipchamp_4.0_x64__abc".into(),
                publisher: "CN=Clipchamp".into(),
                version: "4.0".into(),
            },
            RawStoreApp {
                name: "Microsoft.WindowsStore".into(),
                package_full_name: "Microsoft.WindowsStore_22401.0_x64__abc".into(),
                publisher: "CN=Microsoft Corporation".into(),
                version: "22401.0".into(),
            },
        ];

        let report = analyze_installed_software(&[], &store, &LiveFootprint::default(), &[]);
        assert_eq!(report.bloat_count, 1);
        let clip = report.items.iter().find(|i| i.name.contains("Clipchamp")).unwrap();
        assert_eq!(clip.classification, BloatClassification::Bloat);
        let ms_store = report.items.iter().find(|i| i.id.contains("WindowsStore")).unwrap();
        assert!(ms_store.protected);
        assert_eq!(ms_store.classification, BloatClassification::Protected);
    }

    #[test]
    fn uninstall_rejects_invalid_and_protected_store_ids() {
        let bad = uninstall_software("cmd:calc.exe", true);
        assert!(!bad.success);

        let prot = uninstall_software("store:Microsoft.WindowsStore_123", true);
        assert!(!prot.success);
    }

    #[test]
    fn apple_icloud_does_not_false_positive_as_bonjour() {
        let apps = vec![RawWin32App {
            id: "win32:HKLM64:iCloudOutlook".into(),
            name: "iCloud Outlook".into(),
            publisher: "Apple Inc.".into(),
            version: "7.21".into(),
            scope: "System".into(),
            install_date: None,
            estimated_size_mb: 4.0,
            install_location: None,
            uninstall_command: Some("msiexec /x {AAA}".into()),
            quiet_uninstall_command: None,
        }];
        let report = analyze_installed_software(&apps, &[], &LiveFootprint::default(), &[]);
        assert_eq!(report.bloat_count, 0);
        assert_eq!(report.items[0].classification, BloatClassification::Normal);
    }

    #[test]
    fn expands_windows_env_vars_in_uninstall_strings() {
        let mut map = HashMap::new();
        map.insert("SYSTEMROOT".to_string(), r"C:\Windows".to_string());
        map.insert("LOCALAPPDATA".to_string(), r"C:\Users\Alex\AppData\Local".to_string());

        let expanded = expand_windows_env_vars_with(
            r#""%LocalAppData%\Microsoft\OneDrive\OneDriveSetup.exe" /uninstall"#,
            &map,
        );
        assert_eq!(
            expanded,
            r#""C:\Users\Alex\AppData\Local\Microsoft\OneDrive\OneDriveSetup.exe" /uninstall"#
        );

        let sys_expanded = expand_windows_env_vars_with(
            r"%SystemRoot%\System32\msiexec.exe /I{11111111-2222-3333-4444-555555555555}",
            &map,
        );
        let (exe, args) = parse_uninstall_command(&sys_expanded).unwrap();
        assert_eq!(exe, r"C:\Windows\System32\msiexec.exe");
        assert_eq!(args, vec!["/x{11111111-2222-3333-4444-555555555555}"]);
    }

    #[test]
    fn merge_dedup_preserves_uninstall_command_and_largest_size() {
        let mut a = RawWin32App {
            id: "win32:HKLM64:GameFirst".into(),
            name: "GameFirst".into(),
            publisher: "Unknown Publisher".into(),
            version: "".into(),
            scope: "System".into(),
            install_date: None,
            estimated_size_mb: 0.0,
            install_location: None,
            uninstall_command: Some("msiexec /x {ABC}".into()),
            quiet_uninstall_command: None,
        };
        let b = RawWin32App {
            id: "win32:HKLM32:GameFirst".into(),
            name: "GameFirst".into(),
            publisher: "ASUSTeK".into(),
            version: "6.1.0".into(),
            scope: "System".into(),
            install_date: Some("2026-01-01".into()),
            estimated_size_mb: 47.0,
            install_location: Some(r"C:\Program Files\ASUS\GameFirst".into()),
            uninstall_command: None,
            quiet_uninstall_command: None,
        };
        merge_win32_candidate(&mut a, b);
        assert_eq!(a.estimated_size_mb, 47.0);
        assert_eq!(a.uninstall_command.as_deref(), Some("msiexec /x {ABC}"));
        assert_eq!(a.publisher, "ASUSTeK");
        assert_eq!(a.version, "6.1.0");
    }
}
