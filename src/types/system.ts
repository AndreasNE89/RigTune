export type Severity = "optimal" | "info" | "warning" | "critical";
export type RiskLevel = "safe" | "moderate" | "advanced";
export type XmpExpoStatus = "active" | "inactive" | "jedecNative" | "unknown";
export type MemoryChannelMode = "singleChannel" | "dualChannel" | "multiChannel" | "unknown";

export type NavTab = "overview" | "hardware" | "drivers" | "bloat-finder" | "debloat" | "safety";
export type SoftwareSource = "win32" | "store";
export type BloatClassification = "bloat" | "heavyBackground" | "normal" | "protected";

export interface Finding {
  id: string;
  severity: Severity;
  title: string;
  summary: string;
  recommendation: string;
  impact: string;
}

export interface MotherboardInfo {
  manufacturer: string;
  product: string;
  biosVendor: string;
  biosVersion: string;
  biosDate: string | null;
  biosAgeMonths: number | null;
  biosGuideBrand: string;
  supportUrl: string;
}

export interface CpuReport {
  name: string;
  vendor: string;
  physicalCores: number;
  logicalProcessors: number;
  baseClockMhz: number;
  liveAverageMhz: number;
  livePeakMhz: number;
  maxReportedMhz: number;
  coreClocksMhz: number[];
  activePowerPlanName: string;
  activePowerPlanGuid: string;
  recommendedPowerPlanName: string;
  recommendedPowerPlanGuid: string;
  processorMinStatePct: number | null;
  processorMaxStatePct: number | null;
  isOnBattery: boolean;
  isDualCcdX3d: boolean;
  isX3d: boolean;
  vcacheServiceRunning: boolean | null;
  gameModeEnabled: boolean;
  status: Severity;
  findings: Finding[];
}

export interface MemoryDimm {
  slot: string;
  manufacturer: string;
  partNumber: string;
  capacityGb: number;
  ddrGeneration: string;
  configuredSpeedMt: number;
  jedecSpeedMt: number;
  decodedRatedSpeedMt: number | null;
  ratedSpeedSource: string;
}

export interface BiosMemoryGuide {
  brand: string;
  biosKey: string;
  profileName: string;
  steps: string[];
}

export interface MemoryReport {
  totalGb: number;
  ddrGeneration: string;
  configuredSpeedMt: number;
  jedecSpeedMt: number;
  estimatedRatedSpeedMt: number;
  xmpExpoStatus: XmpExpoStatus;
  channelMode: MemoryChannelMode;
  dimmCount: number;
  dimms: MemoryDimm[];
  biosGuide: BiosMemoryGuide;
  status: Severity;
  findings: Finding[];
}

export interface GpuReport {
  name: string;
  vendor: string;
  vramMb: number;
  driverVersionRaw: string;
  driverVersionFriendly: string;
  driverDate: string | null;
  driverAgeDays: number | null;
  currentCoreClockMhz: number | null;
  maxCoreClockMhz: number | null;
  currentMemClockMhz: number | null;
  maxMemClockMhz: number | null;
  temperatureC: number | null;
  pcieCurrentGen: number | null;
  pcieMaxGen: number | null;
  pcieCurrentWidth: number | null;
  pcieMaxWidth: number | null;
  hagsEnabled: boolean | null;
  isIntegrated: boolean;
  pnpInstanceId: string | null;
  vendorSupportUrl: string;
  status: Severity;
  findings: Finding[];
}

export interface DisplayReport {
  deviceName: string;
  friendlyName: string;
  isPrimary: boolean;
  width: number;
  height: number;
  currentHz: number;
  maxSupportedHz: number;
  supportedRatesHz: number[];
  status: Severity;
  findings: Finding[];
}

export interface StorageDrive {
  model: string;
  busType: string;
  mediaType: string;
  sizeGb: number;
  healthStatus: string;
  firmwareVersion: string;
  pcieCurrentGen: number | null;
  pcieMaxGen: number | null;
  pcieCurrentWidth: number | null;
  pcieMaxWidth: number | null;
  status: Severity;
}

export interface VolumeSpace {
  driveLetter: string;
  label: string;
  totalGb: number;
  freeGb: number;
  freePercent: number;
  status: Severity;
}

export interface StorageReport {
  drives: StorageDrive[];
  volumes: VolumeSpace[];
  trimNtfsEnabled: boolean | null;
  trimRefsEnabled: boolean | null;
  status: Severity;
  findings: Finding[];
}

export interface ProblemDevice {
  name: string;
  class: string;
  instanceId: string;
  errorCode: number;
  errorDescription: string;
}

export interface DriverEntry {
  category: string;
  deviceName: string;
  provider: string;
  versionRaw: string;
  versionFriendly: string;
  date: string | null;
  ageDays: number | null;
  isGenericMicrosoft: boolean;
  status: Severity;
  statusLabel: string;
  supportUrl: string;
}

export interface VendorLink {
  category: string;
  label: string;
  url: string;
  reason: string;
}

export interface DriverReport {
  totalSignedDrivers: number;
  problemDevices: ProblemDevice[];
  criticalDrivers: DriverEntry[];
  outdatedCount: number;
  agingCount: number;
  problemCount: number;
  vendorLinks: VendorLink[];
  status: Severity;
  findings: Finding[];
}

export interface WindowsUpdateDriver {
  title: string;
  driverClass: string;
  driverManufacturer: string;
  driverVerDate: string | null;
  isDownloaded: boolean;
}

export interface WingetUpgradeItem {
  name: string;
  id: string;
  currentVersion: string;
  availableVersion: string;
  isHardwareRelated: boolean;
}

export interface DriverUpdateCheckResult {
  checkedAt: string;
  windowsUpdateDrivers: WindowsUpdateDriver[];
  wingetUpgrades: WingetUpgradeItem[];
  notes: string[];
}

export interface TweakStatus {
  id: string;
  name: string;
  category: string;
  description: string;
  risk: RiskLevel;
  requiresAdmin: boolean;
  requiresReboot: boolean;
  requiresExplorerRestart: boolean;
  isApplied: boolean;
  currentStateLabel: string;
  targetStateLabel: string;
  technicalPreview: string;
  reversible: boolean;
  presets: string[];
}

export interface AppxPackageInfo {
  name: string;
  packageFullName: string;
  displayName: string;
  publisher: string;
  version: string;
  category: string;
  risk: RiskLevel;
  protected: boolean;
  description: string;
}

export interface StartupItem {
  id: string;
  name: string;
  command: string;
  location: string;
  scope: string;
  enabled: boolean;
  impact: string;
  requiresAdmin: boolean;
}

export interface CacheLocation {
  id: string;
  name: string;
  path: string;
  sizeMb: number;
  fileCount: number;
  safeToClean: boolean;
  requiresAdmin: boolean;
  accessDenied: boolean;
  cautionNote: string | null;
}

export interface CacheSummary {
  totalReclaimableMb: number;
  locations: CacheLocation[];
}

export interface InstalledSoftwareItem {
  id: string;
  name: string;
  publisher: string;
  version: string;
  source: SoftwareSource;
  scope: string;
  installDate: string | null;
  estimatedSizeMb: number;
  installLocation: string | null;
  uninstallCommand: string | null;
  hasQuietUninstall: boolean;
  classification: BloatClassification;
  category: string;
  risk: RiskLevel;
  protected: boolean;
  bloatScore: number;
  reasons: string[];
  runningServices: string[];
  runningProcessCount: number;
  runningRamMb: number;
  startupEntries: string[];
  description: string;
}

export interface BloatFinderReport {
  scannedAt: string;
  totalInstalled: number;
  bloatCount: number;
  heavyBackgroundCount: number;
  reclaimableBloatMb: number;
  bloatBackgroundRamMb: number;
  items: InstalledSoftwareItem[];
}

export interface DebloatStateReport {
  tweaks: TweakStatus[];
  appxPackages: AppxPackageInfo[];
  startupItems: StartupItem[];
  cacheSummary: CacheSummary;
  bloatFinder: BloatFinderReport;
  appliedTweakCount: number;
  totalTweakCount: number;
  removableBloatCount: number;
}

export interface ScoreBreakdown {
  overall: number;
  frequencies: number;
  drivers: number;
  debloat: number;
  system: number;
}

export interface Recommendation {
  id: string;
  subsystem: string;
  severity: Severity;
  title: string;
  detail: string;
  impactLabel: string;
  actionType: string;
  actionTarget: string;
  actionLabel: string;
  requiresAdmin: boolean;
  previewCommand: string;
}

export interface SystemScanReport {
  scannedAt: string;
  isElevated: boolean;
  backupDir: string;
  osName: string;
  osBuild: string;
  architecture: string;
  motherboard: MotherboardInfo;
  cpu: CpuReport;
  memory: MemoryReport;
  gpus: GpuReport[];
  displays: DisplayReport[];
  storage: StorageReport;
  drivers: DriverReport;
  debloat: DebloatStateReport;
  scores: ScoreBreakdown;
  recommendations: Recommendation[];
}

export interface LiveGpuSample {
  name: string;
  currentCoreClockMhz: number | null;
  currentMemClockMhz: number | null;
  temperatureC: number | null;
}

export interface LiveTelemetrySnapshot {
  sampledAt: string;
  cpuAverageMhz: number;
  cpuPeakMhz: number;
  coreClocksMhz: number[];
  gpus: LiveGpuSample[];
}

export interface ActionResult {
  success: boolean;
  dryRun: boolean;
  message: string;
  details: string[];
  errors: string[];
  backupId: string | null;
  requiresReboot: boolean;
  requiresAdmin: boolean;
  previousHz: number | null;
}

export interface RegistryBackupEntry {
  hive: string;
  subkey: string;
  valueName: string;
  existed: boolean;
  valueType: string | null;
  dwordValue: number | null;
  stringValue: string | null;
}

export interface BackupSnapshot {
  id: string;
  createdAt: string;
  label: string;
  registryEntries: RegistryBackupEntry[];
  previousPowerPlanGuid: string | null;
  tweakIds: string[];
}

export interface AuditLogEntry {
  timestamp: string;
  action: string;
  target: string;
  dryRun: boolean;
  success: boolean;
  summary: string;
}
