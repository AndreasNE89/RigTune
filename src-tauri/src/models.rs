use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Severity {
    Optimal,
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RiskLevel {
    Safe,
    Moderate,
    Advanced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum XmpExpoStatus {
    Active,
    Inactive,
    JedecNative,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MemoryChannelMode {
    SingleChannel,
    DualChannel,
    MultiChannel,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub id: String,
    pub severity: Severity,
    pub title: String,
    pub summary: String,
    pub recommendation: String,
    pub impact: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MotherboardInfo {
    pub manufacturer: String,
    pub product: String,
    pub bios_vendor: String,
    pub bios_version: String,
    pub bios_date: Option<String>,
    pub bios_age_months: Option<i64>,
    pub bios_guide_brand: String,
    pub support_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CpuReport {
    pub name: String,
    pub vendor: String,
    pub physical_cores: u32,
    pub logical_processors: u32,
    pub base_clock_mhz: u32,
    pub live_average_mhz: u32,
    pub live_peak_mhz: u32,
    pub max_reported_mhz: u32,
    pub core_clocks_mhz: Vec<u32>,
    pub active_power_plan_name: String,
    pub active_power_plan_guid: String,
    pub recommended_power_plan_name: String,
    pub recommended_power_plan_guid: String,
    pub processor_min_state_pct: Option<u32>,
    pub processor_max_state_pct: Option<u32>,
    pub is_on_battery: bool,
    pub is_dual_ccd_x3d: bool,
    pub is_x3d: bool,
    pub vcache_service_running: Option<bool>,
    pub game_mode_enabled: bool,
    pub status: Severity,
    pub findings: Vec<Finding>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryDimm {
    pub slot: String,
    pub manufacturer: String,
    pub part_number: String,
    pub capacity_gb: f64,
    pub ddr_generation: String,
    pub configured_speed_mt: u32,
    pub jedec_speed_mt: u32,
    pub decoded_rated_speed_mt: Option<u32>,
    pub rated_speed_source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BiosMemoryGuide {
    pub brand: String,
    pub bios_key: String,
    pub profile_name: String,
    pub steps: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryReport {
    pub total_gb: f64,
    pub ddr_generation: String,
    pub configured_speed_mt: u32,
    pub jedec_speed_mt: u32,
    pub estimated_rated_speed_mt: u32,
    pub xmp_expo_status: XmpExpoStatus,
    pub channel_mode: MemoryChannelMode,
    pub dimm_count: usize,
    pub dimms: Vec<MemoryDimm>,
    pub bios_guide: BiosMemoryGuide,
    pub status: Severity,
    pub findings: Vec<Finding>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuReport {
    pub name: String,
    pub vendor: String,
    pub vram_mb: u64,
    pub driver_version_raw: String,
    pub driver_version_friendly: String,
    pub driver_date: Option<String>,
    pub driver_age_days: Option<i64>,
    pub current_core_clock_mhz: Option<u32>,
    pub max_core_clock_mhz: Option<u32>,
    pub current_mem_clock_mhz: Option<u32>,
    pub max_mem_clock_mhz: Option<u32>,
    pub temperature_c: Option<f32>,
    pub pcie_current_gen: Option<u32>,
    pub pcie_max_gen: Option<u32>,
    pub pcie_current_width: Option<u32>,
    pub pcie_max_width: Option<u32>,
    pub hags_enabled: Option<bool>,
    pub is_integrated: bool,
    pub pnp_instance_id: Option<String>,
    pub vendor_support_url: String,
    pub status: Severity,
    pub findings: Vec<Finding>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayReport {
    pub device_name: String,
    pub friendly_name: String,
    pub is_primary: bool,
    pub width: u32,
    pub height: u32,
    pub current_hz: u32,
    pub max_supported_hz: u32,
    pub supported_rates_hz: Vec<u32>,
    pub status: Severity,
    pub findings: Vec<Finding>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageDrive {
    pub model: String,
    pub bus_type: String,
    pub media_type: String,
    pub size_gb: f64,
    pub health_status: String,
    pub firmware_version: String,
    pub pcie_current_gen: Option<u32>,
    pub pcie_max_gen: Option<u32>,
    pub pcie_current_width: Option<u32>,
    pub pcie_max_width: Option<u32>,
    pub status: Severity,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VolumeSpace {
    pub drive_letter: String,
    pub label: String,
    pub total_gb: f64,
    pub free_gb: f64,
    pub free_percent: f64,
    pub status: Severity,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageReport {
    pub drives: Vec<StorageDrive>,
    pub volumes: Vec<VolumeSpace>,
    pub trim_ntfs_enabled: Option<bool>,
    pub trim_refs_enabled: Option<bool>,
    pub status: Severity,
    pub findings: Vec<Finding>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProblemDevice {
    pub name: String,
    pub class: String,
    pub instance_id: String,
    pub error_code: u32,
    pub error_description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriverEntry {
    pub category: String,
    pub device_name: String,
    pub provider: String,
    pub version_raw: String,
    pub version_friendly: String,
    pub date: Option<String>,
    pub age_days: Option<i64>,
    pub is_generic_microsoft: bool,
    pub status: Severity,
    pub status_label: String,
    pub support_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VendorLink {
    pub category: String,
    pub label: String,
    pub url: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriverReport {
    pub total_signed_drivers: usize,
    pub problem_devices: Vec<ProblemDevice>,
    pub critical_drivers: Vec<DriverEntry>,
    pub outdated_count: usize,
    pub aging_count: usize,
    pub problem_count: usize,
    pub vendor_links: Vec<VendorLink>,
    pub status: Severity,
    pub findings: Vec<Finding>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowsUpdateDriver {
    pub title: String,
    pub driver_class: String,
    pub driver_manufacturer: String,
    pub driver_ver_date: Option<String>,
    pub is_downloaded: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WingetUpgradeItem {
    pub name: String,
    pub id: String,
    pub current_version: String,
    pub available_version: String,
    pub is_hardware_related: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriverUpdateCheckResult {
    pub checked_at: String,
    pub windows_update_drivers: Vec<WindowsUpdateDriver>,
    pub winget_upgrades: Vec<WingetUpgradeItem>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TweakStatus {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub risk: RiskLevel,
    pub requires_admin: bool,
    pub requires_reboot: bool,
    pub requires_explorer_restart: bool,
    pub is_applied: bool,
    pub current_state_label: String,
    pub target_state_label: String,
    pub technical_preview: String,
    pub reversible: bool,
    pub presets: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppxPackageInfo {
    pub name: String,
    pub package_full_name: String,
    pub display_name: String,
    pub publisher: String,
    pub version: String,
    pub category: String,
    pub risk: RiskLevel,
    pub protected: bool,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupItem {
    pub id: String,
    pub name: String,
    pub command: String,
    pub location: String,
    pub scope: String,
    pub enabled: bool,
    pub impact: String,
    pub requires_admin: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheLocation {
    pub id: String,
    pub name: String,
    pub path: String,
    pub size_mb: f64,
    pub file_count: u64,
    pub safe_to_clean: bool,
    pub requires_admin: bool,
    pub access_denied: bool,
    pub caution_note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheSummary {
    pub total_reclaimable_mb: f64,
    pub locations: Vec<CacheLocation>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SoftwareSource {
    Win32,
    Store,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BloatClassification {
    Bloat,
    HeavyBackground,
    Normal,
    Protected,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledSoftwareItem {
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub source: SoftwareSource,
    pub scope: String,
    pub install_date: Option<String>,
    pub estimated_size_mb: f64,
    pub install_location: Option<String>,
    pub uninstall_command: Option<String>,
    pub has_quiet_uninstall: bool,
    pub classification: BloatClassification,
    pub category: String,
    pub risk: RiskLevel,
    pub protected: bool,
    pub bloat_score: u8,
    pub reasons: Vec<String>,
    pub running_services: Vec<String>,
    pub running_process_count: usize,
    pub running_ram_mb: f64,
    pub startup_entries: Vec<String>,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BloatFinderReport {
    pub scanned_at: String,
    pub total_installed: usize,
    pub bloat_count: usize,
    pub heavy_background_count: usize,
    pub reclaimable_bloat_mb: f64,
    pub bloat_background_ram_mb: f64,
    pub items: Vec<InstalledSoftwareItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebloatStateReport {
    pub tweaks: Vec<TweakStatus>,
    pub appx_packages: Vec<AppxPackageInfo>,
    pub startup_items: Vec<StartupItem>,
    pub cache_summary: CacheSummary,
    pub bloat_finder: BloatFinderReport,
    pub applied_tweak_count: usize,
    pub total_tweak_count: usize,
    pub removable_bloat_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoreBreakdown {
    pub overall: u8,
    pub frequencies: u8,
    pub drivers: u8,
    pub debloat: u8,
    pub system: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Recommendation {
    pub id: String,
    pub subsystem: String,
    pub severity: Severity,
    pub title: String,
    pub detail: String,
    pub impact_label: String,
    pub action_type: String,
    pub action_target: String,
    pub action_label: String,
    pub requires_admin: bool,
    pub preview_command: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemScanReport {
    pub scanned_at: String,
    pub is_elevated: bool,
    pub backup_dir: String,
    pub os_name: String,
    pub os_build: String,
    pub architecture: String,
    pub motherboard: MotherboardInfo,
    pub cpu: CpuReport,
    pub memory: MemoryReport,
    pub gpus: Vec<GpuReport>,
    pub displays: Vec<DisplayReport>,
    pub storage: StorageReport,
    pub drivers: DriverReport,
    pub debloat: DebloatStateReport,
    pub scores: ScoreBreakdown,
    pub recommendations: Vec<Recommendation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveGpuSample {
    pub name: String,
    pub current_core_clock_mhz: Option<u32>,
    pub current_mem_clock_mhz: Option<u32>,
    pub temperature_c: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveTelemetrySnapshot {
    pub sampled_at: String,
    pub cpu_average_mhz: u32,
    pub cpu_peak_mhz: u32,
    pub core_clocks_mhz: Vec<u32>,
    pub gpus: Vec<LiveGpuSample>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionResult {
    pub success: bool,
    pub dry_run: bool,
    pub message: String,
    pub details: Vec<String>,
    #[serde(default)]
    pub errors: Vec<String>,
    pub backup_id: Option<String>,
    pub requires_reboot: bool,
    pub requires_admin: bool,
    #[serde(default)]
    pub previous_hz: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryBackupEntry {
    pub hive: String,
    pub subkey: String,
    pub value_name: String,
    pub existed: bool,
    pub value_type: Option<String>,
    pub dword_value: Option<u32>,
    pub string_value: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupSnapshot {
    pub id: String,
    pub created_at: String,
    pub label: String,
    pub registry_entries: Vec<RegistryBackupEntry>,
    pub previous_power_plan_guid: Option<String>,
    pub tweak_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditLogEntry {
    pub timestamp: String,
    pub action: String,
    pub target: String,
    pub dry_run: bool,
    pub success: bool,
    pub summary: String,
}
