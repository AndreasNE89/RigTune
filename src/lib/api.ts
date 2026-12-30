import { invoke } from "@tauri-apps/api/core";
import {
  createBrowserPreviewReport,
  PREVIEW_AUDIT,
  PREVIEW_BACKUPS,
  PREVIEW_DRIVER_UPDATES,
} from "@/lib/demoSnapshot";
import type {
  ActionResult,
  AuditLogEntry,
  BackupSnapshot,
  BloatFinderReport,
  DriverUpdateCheckResult,
  LiveTelemetrySnapshot,
  Severity,
  SystemScanReport,
} from "@/types/system";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

let previewReport: SystemScanReport | null = null;
let previewBackups: BackupSnapshot[] = [...PREVIEW_BACKUPS];
let previewAudit: AuditLogEntry[] = [...PREVIEW_AUDIT];

function ensurePreviewReport(): SystemScanReport {
  if (!previewReport) {
    previewReport = createBrowserPreviewReport();
  }
  return previewReport;
}

export async function scanSystem(): Promise<SystemScanReport> {
  if (isTauriRuntime()) {
    return invoke<SystemScanReport>("scan_system");
  }
  return structuredClone(ensurePreviewReport());
}

export async function pollLiveTelemetry(
  baseClockMhz: number,
  logicalProcessors: number,
): Promise<LiveTelemetrySnapshot> {
  if (isTauriRuntime()) {
    return invoke<LiveTelemetrySnapshot>("poll_live_telemetry", {
      baseClockMhz,
      logicalProcessors,
    });
  }
  const rep = ensurePreviewReport();
  const jitter = () => Math.round((Math.random() - 0.5) * 180);
  const clocks = rep.cpu.coreClocksMhz.map((c) => Math.max(2400, c + jitter()));
  const avg = Math.round(clocks.reduce((a, b) => a + b, 0) / Math.max(1, clocks.length));
  const peak = Math.max(...clocks, baseClockMhz);
  return {
    sampledAt: new Date().toISOString(),
    cpuAverageMhz: avg,
    cpuPeakMhz: peak,
    coreClocksMhz: clocks,
    gpus: rep.gpus
      .filter((g) => g.currentCoreClockMhz != null)
      .map((g) => ({
        name: g.name,
        currentCoreClockMhz: (g.currentCoreClockMhz ?? 2600) + Math.round((Math.random() - 0.5) * 45),
        currentMemClockMhz: g.currentMemClockMhz,
        temperatureC: g.temperatureC != null ? Number((g.temperatureC + (Math.random() - 0.5)).toFixed(1)) : null,
      })),
  };
}

export async function checkDriverUpdates(): Promise<DriverUpdateCheckResult> {
  if (isTauriRuntime()) {
    return invoke<DriverUpdateCheckResult>("check_driver_updates");
  }
  return structuredClone(PREVIEW_DRIVER_UPDATES);
}

export async function applyTweaks(
  tweakIds: string[],
  apply: boolean,
  dryRun: boolean,
): Promise<ActionResult> {
  if (isTauriRuntime()) {
    return invoke<ActionResult>("apply_tweaks", { tweakIds, apply, dryRun });
  }
  const rep = ensurePreviewReport();
  if (!dryRun) {
    for (const t of rep.debloat.tweaks) {
      if (tweakIds.includes(t.id)) {
        t.isApplied = apply;
        t.currentStateLabel = apply ? t.targetStateLabel : "Default";
      }
    }
    rep.debloat.appliedTweakCount = rep.debloat.tweaks.filter((t) => t.isApplied).length;
    previewBackups.unshift({
      id: `snap-${Date.now()}`,
      createdAt: new Date().toISOString(),
      label: `${apply ? "Apply" : "Revert"} ${tweakIds.length} tweak(s)`,
      registryEntries: [],
      previousPowerPlanGuid: null,
      tweakIds,
    });
  }
  const msg = dryRun
    ? `[Dry Run] Simulated ${apply ? "applying" : "reverting"} ${tweakIds.length} tweak(s).`
    : `${apply ? "Applied" : "Reverted"} ${tweakIds.length} tweak(s) with backup snapshot.`;
  previewAudit.unshift({
    timestamp: new Date().toISOString(),
    action: apply ? "apply_tweaks" : "revert_tweaks",
    target: tweakIds.join(","),
    dryRun,
    success: true,
    summary: msg,
  });
  return {
    success: true,
    dryRun,
    message: msg,
    details: tweakIds.map((id) => `${dryRun ? "[Dry Run] " : ""}${apply ? "Set" : "Revert"} ${id}`),
    errors: [],
    backupId: dryRun ? null : previewBackups[0]?.id ?? null,
    requiresReboot: false,
    requiresAdmin: false,
    previousHz: null,
  };
}

export async function applyPreset(preset: string, dryRun: boolean): Promise<ActionResult> {
  if (isTauriRuntime()) {
    return invoke<ActionResult>("apply_preset", { preset, dryRun });
  }
  const rep = ensurePreviewReport();
  const ids = rep.debloat.tweaks.filter((t) => t.presets.includes(preset)).map((t) => t.id);
  return applyTweaks(ids, true, dryRun);
}

export async function removeAppxPackages(
  packageFullNames: string[],
  dryRun: boolean,
): Promise<ActionResult> {
  if (isTauriRuntime()) {
    return invoke<ActionResult>("remove_appx_packages", { packageFullNames, dryRun });
  }
  const rep = ensurePreviewReport();
  if (!dryRun) {
    rep.debloat.appxPackages = rep.debloat.appxPackages.filter(
      (p) => !packageFullNames.includes(p.packageFullName),
    );
    rep.debloat.removableBloatCount = rep.debloat.appxPackages.length;
    const storeIds = new Set(packageFullNames.map((n) => `store:${n}`));
    rep.debloat.bloatFinder.items = rep.debloat.bloatFinder.items.filter(
      (i) => !storeIds.has(i.id),
    );
    recomputePreviewBloatCounts(rep);
  }
  return {
    success: true,
    dryRun,
    message: dryRun
      ? `[Dry Run] Would remove ${packageFullNames.length} package(s).`
      : `Removed ${packageFullNames.length} package(s).`,
    details: packageFullNames,
    errors: [],
    backupId: null,
    requiresReboot: false,
    requiresAdmin: false,
    previousHz: null,
  };
}

function recomputePreviewBloatCounts(rep: SystemScanReport): void {
  const items = rep.debloat.bloatFinder.items;
  rep.debloat.bloatFinder.totalInstalled = items.length;
  rep.debloat.bloatFinder.bloatCount = items.filter((i) => i.classification === "bloat").length;
  rep.debloat.bloatFinder.heavyBackgroundCount = items.filter(
    (i) => i.classification === "heavyBackground",
  ).length;
  rep.debloat.bloatFinder.reclaimableBloatMb = Number(
    items
      .filter((i) => i.classification === "bloat")
      .reduce((acc, i) => acc + i.estimatedSizeMb, 0)
      .toFixed(1),
  );
  rep.debloat.bloatFinder.bloatBackgroundRamMb = Number(
    items
      .filter((i) => i.classification === "bloat" || i.classification === "heavyBackground")
      .reduce((acc, i) => acc + i.runningRamMb, 0)
      .toFixed(1),
  );
}

export async function scanBloatSoftware(): Promise<BloatFinderReport> {
  if (isTauriRuntime()) {
    return invoke<BloatFinderReport>("scan_bloat_software");
  }
  const rep = ensurePreviewReport();
  rep.debloat.bloatFinder.scannedAt = new Date().toISOString();
  return structuredClone(rep.debloat.bloatFinder);
}

export async function uninstallSoftware(
  softwareId: string,
  dryRun: boolean,
): Promise<ActionResult> {
  if (isTauriRuntime()) {
    return invoke<ActionResult>("uninstall_software", { softwareId, dryRun });
  }
  const rep = ensurePreviewReport();
  const item = rep.debloat.bloatFinder.items.find((i) => i.id === softwareId);
  if (!item) {
    return {
      success: false,
      dryRun,
      message: "Software entry not found.",
      details: [],
      errors: ["Software entry not found."],
      backupId: null,
      requiresReboot: false,
      requiresAdmin: false,
      previousHz: null,
    };
  }
  if (item.protected) {
    return {
      success: false,
      dryRun,
      message: `Blocked uninstall of protected core component: ${item.name}.`,
      details: [],
      errors: [`Blocked uninstall of protected core component: ${item.name}.`],
      backupId: null,
      requiresReboot: false,
      requiresAdmin: false,
      previousHz: null,
    };
  }
  if (!dryRun) {
    rep.debloat.bloatFinder.items = rep.debloat.bloatFinder.items.filter(
      (i) => i.id !== softwareId,
    );
    recomputePreviewBloatCounts(rep);
  }
  return {
    success: true,
    dryRun,
    message: dryRun
      ? `[Dry Run] Would uninstall ${item.name}.`
      : item.source === "store"
        ? `Removed ${item.name}.`
        : `Launched official uninstaller for ${item.name}.`,
    details: item.uninstallCommand ? [`Command: ${item.uninstallCommand}`] : [],
    errors: [],
    backupId: null,
    requiresReboot: false,
    requiresAdmin: false,
    previousHz: null,
  };
}

export async function toggleStartupItem(
  itemId: string,
  enable: boolean,
  dryRun: boolean,
): Promise<ActionResult> {
  if (isTauriRuntime()) {
    return invoke<ActionResult>("toggle_startup_item", { itemId, enable, dryRun });
  }
  const rep = ensurePreviewReport();
  if (!dryRun) {
    const found = rep.debloat.startupItems.find((s) => s.id === itemId);
    if (found) found.enabled = enable;
  }
  return {
    success: true,
    dryRun,
    message: `${dryRun ? "[Dry Run] " : ""}${enable ? "Enabled" : "Disabled"} startup entry.`,
    details: [itemId],
    errors: [],
    backupId: null,
    requiresReboot: false,
    requiresAdmin: false,
    previousHz: null,
  };
}

export async function cleanCaches(locationIds: string[], dryRun: boolean): Promise<ActionResult> {
  if (isTauriRuntime()) {
    return invoke<ActionResult>("clean_caches", { locationIds, dryRun });
  }
  const rep = ensurePreviewReport();
  const freed = rep.debloat.cacheSummary.totalReclaimableMb;
  if (!dryRun) {
    rep.debloat.cacheSummary.totalReclaimableMb = 0;
    rep.debloat.cacheSummary.locations = rep.debloat.cacheSummary.locations.map((l) =>
      locationIds.includes("safe") && !l.safeToClean ? l : { ...l, sizeMb: 0, fileCount: 0 },
    );
  }
  return {
    success: true,
    dryRun,
    message: `${dryRun ? "[Dry Run] Would reclaim" : "Reclaimed"} ${freed.toFixed(1)} MB.`,
    details: locationIds,
    errors: [],
    backupId: null,
    requiresReboot: false,
    requiresAdmin: false,
    previousHz: null,
  };
}

export async function setDisplayRefresh(
  deviceName: string,
  targetHz: number,
  persist: boolean,
  dryRun: boolean,
): Promise<ActionResult> {
  if (isTauriRuntime()) {
    return invoke<ActionResult>("set_display_refresh", { deviceName, targetHz, persist, dryRun });
  }
  const rep = ensurePreviewReport();
  const d = rep.displays.find((x) => x.deviceName === deviceName);
  const previousHz = d?.currentHz ?? 60;
  if (!dryRun && d) {
    d.currentHz = targetHz;
    d.status = targetHz + 2 >= d.maxSupportedHz ? "optimal" : "warning";
    if (d.status === "optimal") {
      rep.recommendations = rep.recommendations.filter((r) => r.actionType !== "set_display_refresh");
    }
  }
  return {
    success: true,
    dryRun,
    message: dryRun
      ? `[Dry Run] Verified ${deviceName} supports ${targetHz}Hz.`
      : persist
        ? `Saved ${deviceName} at ${targetHz}Hz.`
        : `Temporarily switched ${deviceName} from ${previousHz}Hz to ${targetHz}Hz.`,
    details: [],
    errors: [],
    backupId: null,
    requiresReboot: false,
    requiresAdmin: false,
    previousHz,
  };
}

export async function setPowerPlan(guid: string, dryRun: boolean): Promise<ActionResult> {
  if (isTauriRuntime()) {
    return invoke<ActionResult>("set_power_plan", { guid, dryRun });
  }
  const rep = ensurePreviewReport();
  if (!dryRun) {
    rep.cpu.activePowerPlanGuid = guid;
    rep.cpu.activePowerPlanName =
      guid === "381b4222-f694-41f0-9685-ff5bb260df2e" ? "Balanced" : "High performance";
    rep.cpu.status = "optimal";
    rep.recommendations = rep.recommendations.filter((r) => r.actionType !== "set_power_plan");
  }
  return {
    success: true,
    dryRun,
    message: `${dryRun ? "[Dry Run] Would switch" : "Switched"} power plan to ${guid}.`,
    details: [`powercfg /setactive ${guid}`],
    errors: [],
    backupId: null,
    requiresReboot: false,
    requiresAdmin: false,
    previousHz: null,
  };
}

export async function fixCpuThrottle(dryRun: boolean): Promise<ActionResult> {
  if (isTauriRuntime()) {
    return invoke<ActionResult>("fix_cpu_throttle", { dryRun });
  }
  return {
    success: true,
    dryRun,
    message: `${dryRun ? "[Dry Run] Would restore" : "Restored"} AC Maximum Processor State to 100%.`,
    details: [],
    errors: [],
    backupId: null,
    requiresReboot: false,
    requiresAdmin: false,
    previousHz: null,
  };
}

export async function enableNtfsTrim(dryRun: boolean): Promise<ActionResult> {
  if (isTauriRuntime()) {
    return invoke<ActionResult>("enable_ntfs_trim", { dryRun });
  }
  return {
    success: true,
    dryRun,
    message: `${dryRun ? "[Dry Run] Would enable" : "Enabled"} NTFS SSD TRIM.`,
    details: [],
    errors: [],
    backupId: null,
    requiresReboot: false,
    requiresAdmin: false,
    previousHz: null,
  };
}

export async function listBackups(): Promise<BackupSnapshot[]> {
  if (isTauriRuntime()) {
    return invoke<BackupSnapshot[]>("list_backups");
  }
  return structuredClone(previewBackups);
}

export async function rollbackBackup(snapshotId: string, dryRun: boolean): Promise<ActionResult> {
  if (isTauriRuntime()) {
    return invoke<ActionResult>("rollback_backup", { snapshotId, dryRun });
  }
  return {
    success: true,
    dryRun,
    message: `${dryRun ? "[Dry Run] Verified rollback for" : "Rolled back"} ${snapshotId}.`,
    details: [],
    errors: [],
    backupId: snapshotId,
    requiresReboot: false,
    requiresAdmin: false,
    previousHz: null,
  };
}

export async function getAuditLog(limit = 100): Promise<AuditLogEntry[]> {
  if (isTauriRuntime()) {
    return invoke<AuditLogEntry[]>("get_audit_log", { limit });
  }
  return structuredClone(previewAudit.slice(0, limit));
}

export async function createRestorePoint(
  description: string,
  dryRun: boolean,
): Promise<ActionResult> {
  if (isTauriRuntime()) {
    return invoke<ActionResult>("create_restore_point", { description, dryRun });
  }
  return {
    success: true,
    dryRun,
    message: `${dryRun ? "[Dry Run] Would create" : "Created"} Restore Point: ${description}`,
    details: [],
    errors: [],
    backupId: null,
    requiresReboot: false,
    requiresAdmin: false,
    previousHz: null,
  };
}

export async function exportReportMarkdown(report: SystemScanReport): Promise<string> {
  if (isTauriRuntime()) {
    return invoke<string>("export_report_markdown", { report });
  }
  return `# RigTune Report\n\n- Overall Score: ${report.scores.overall}/100\n- CPU: ${report.cpu.name}\n- RAM: ${report.memory.totalGb} GB ${report.memory.ddrGeneration} @ ${report.memory.configuredSpeedMt} MT/s\n`;
}

export async function openExternalUrl(url: string): Promise<void> {
  if (isTauriRuntime()) {
    await invoke("open_external_url", { url });
  } else {
    window.open(url, "_blank", "noopener,noreferrer");
  }
}

export async function openBackupFolder(): Promise<void> {
  if (isTauriRuntime()) {
    await invoke("open_backup_folder");
  }
}

export async function requestElevation(): Promise<void> {
  if (isTauriRuntime()) {
    await invoke("request_elevation");
  }
}

export function formatVramGb(vramMb: number): string {
  if (vramMb >= 1024) {
    return `${(vramMb / 1024).toFixed(1)} GB`;
  }
  return `${vramMb} MB`;
}

export function formatDiskSize(mb: number): string {
  if (mb <= 0) return "—";
  if (mb >= 1024) {
    return `${(mb / 1024).toFixed(1)} GB`;
  }
  return `${Math.round(mb)} MB`;
}

export function formatGhz(mhz: number): string {
  if (mhz <= 0) return "—";
  return `${(mhz / 1000).toFixed(2)} GHz`;
}

export function severityRank(sev: Severity): number {
  switch (sev) {
    case "critical":
      return 0;
    case "warning":
      return 1;
    case "info":
      return 2;
    case "optimal":
      return 3;
  }
}

export function scoreColorClass(score: number): string {
  if (score >= 90) return "text-emerald-400";
  if (score >= 75) return "text-sky-400";
  if (score >= 55) return "text-amber-400";
  return "text-rose-400";
}
