import React, { useCallback, useEffect, useRef, useState } from "react";
import {
  Activity,
  Cpu,
  FlaskConical,
  LayoutDashboard,
  RefreshCw,
  Shield,
  ShieldAlert,
  ShieldCheck,
  Sparkles,
  Wrench,
} from "lucide-react";
import { ActionToast } from "@/components/ActionToast";
import { BiosGuideModal } from "@/components/BiosGuideModal";
import { CommandPreviewModal } from "@/components/CommandPreviewModal";
import {
  applyPreset,
  applyTweaks,
  checkDriverUpdates,
  cleanCaches,
  createRestorePoint,
  enableNtfsTrim,
  exportReportMarkdown,
  fixCpuThrottle,
  getAuditLog,
  isTauriRuntime,
  listBackups,
  openExternalUrl,
  removeAppxPackages,
  requestElevation,
  rollbackBackup,
  scanSystem,
  setDisplayRefresh,
  setPowerPlan,
  toggleStartupItem,
} from "@/lib/api";
import { DebloatPage } from "@/pages/DebloatPage";
import { DriversPage } from "@/pages/DriversPage";
import { HardwarePage } from "@/pages/HardwarePage";
import { OverviewPage } from "@/pages/OverviewPage";
import { SafetyPage } from "@/pages/SafetyPage";
import type {
  ActionResult,
  AuditLogEntry,
  BackupSnapshot,
  DriverUpdateCheckResult,
  NavTab,
  Recommendation,
  SystemScanReport,
} from "@/types/system";

function downloadTextFile(filename: string, content: string, mime = "text/plain;charset=utf-8") {
  const blob = new Blob([content], { type: mime });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
  URL.revokeObjectURL(url);
}

export function App() {
  const [activeTab, setActiveTab] = useState<NavTab>("overview");
  const [report, setReport] = useState<SystemScanReport | null>(null);
  const [loading, setLoading] = useState(true);
  const [scanError, setScanError] = useState<string | null>(null);
  const [dryRun, setDryRun] = useState(false);
  const [busyKey, setBusyKey] = useState<string | null>(null);
  const [toast, setToast] = useState<ActionResult | null>(null);
  const [biosModalOpen, setBiosModalOpen] = useState(false);
  const [previewModal, setPreviewModal] = useState<{ title: string; command: string } | null>(null);
  const [backups, setBackups] = useState<BackupSnapshot[]>([]);
  const [auditLog, setAuditLog] = useState<AuditLogEntry[]>([]);
  const [driverUpdates, setDriverUpdates] = useState<DriverUpdateCheckResult | null>(null);
  const [checkingUpdates, setCheckingUpdates] = useState(false);
  const mainScrollRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    mainScrollRef.current?.scrollTo({ top: 0 });
  }, [activeTab]);

  const inTauri = isTauriRuntime();

  const refreshSafetyData = useCallback(async () => {
    try {
      const [b, a] = await Promise.all([listBackups(), getAuditLog(100)]);
      setBackups(b);
      setAuditLog(a);
    } catch {
      // ignore non-fatal safety history read errors
    }
  }, []);

  const runScan = useCallback(async () => {
    setLoading(true);
    setScanError(null);
    try {
      const data = await scanSystem();
      setReport(data);
      await refreshSafetyData();
    } catch (err) {
      setScanError(err instanceof Error ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, [refreshSafetyData]);

  useEffect(() => {
    void runScan();
  }, [runScan]);

  const handleAction = useCallback(
    async (key: string, fn: () => Promise<ActionResult>, rescanAfter = true) => {
      setBusyKey(key);
      try {
        const res = await fn();
        setToast(res);
        if (rescanAfter && !res.dryRun && res.success) {
          await runScan();
        } else {
          await refreshSafetyData();
        }
      } catch (err) {
        setToast({
          success: false,
          dryRun,
          message: err instanceof Error ? err.message : String(err),
          details: [],
          backupId: null,
          requiresReboot: false,
          requiresAdmin: false,
        });
      } finally {
        setBusyKey(null);
      }
    },
    [dryRun, refreshSafetyData, runScan],
  );

  const handleExecuteRecommendation = (rec: Recommendation) => {
    switch (rec.actionType) {
      case "open_bios_guide":
        setBiosModalOpen(true);
        return;
      case "navigate":
        setActiveTab(rec.actionTarget as NavTab);
        return;
      case "set_power_plan":
        void handleAction(rec.id, () => setPowerPlan(rec.actionTarget, dryRun));
        return;
      case "fix_cpu_throttle":
        void handleAction(rec.id, () => fixCpuThrottle(dryRun));
        return;
      case "enable_trim":
        void handleAction(rec.id, () => enableNtfsTrim(dryRun));
        return;
      case "apply_preset":
        void handleAction(rec.id, () => applyPreset(rec.actionTarget, dryRun));
        return;
      case "clean_cache":
        void handleAction(rec.id, () => cleanCaches([rec.actionTarget], dryRun));
        return;
      case "set_display_refresh": {
        const [dev, hzStr] = rec.actionTarget.split("|");
        const hz = Number(hzStr);
        if (dev && hz > 0) {
          void handleAction(rec.id, () => setDisplayRefresh(dev, hz, dryRun));
        }
        return;
      }
      default:
        setActiveTab("hardware");
    }
  };

  const handleCheckDriverUpdates = async () => {
    setCheckingUpdates(true);
    try {
      const res = await checkDriverUpdates();
      setDriverUpdates(res);
    } catch (err) {
      setToast({
        success: false,
        dryRun: false,
        message: err instanceof Error ? err.message : String(err),
        details: [],
        backupId: null,
        requiresReboot: false,
        requiresAdmin: false,
      });
    } finally {
      setCheckingUpdates(false);
    }
  };

  const handleExportMarkdown = async () => {
    if (!report) return;
    const md = await exportReportMarkdown(report);
    downloadTextFile(`rigtune-report-${new Date().toISOString().slice(0, 10)}.md`, md, "text/markdown");
    setToast({
      success: true,
      dryRun: false,
      message: "Exported Markdown diagnostic report.",
      details: [],
      backupId: null,
      requiresReboot: false,
      requiresAdmin: false,
    });
  };

  const handleExportJson = () => {
    if (!report) return;
    downloadTextFile(
      `rigtune-report-${new Date().toISOString().slice(0, 10)}.json`,
      JSON.stringify(report, null, 2),
      "application/json",
    );
    setToast({
      success: true,
      dryRun: false,
      message: "Exported full JSON telemetry snapshot.",
      details: [],
      backupId: null,
      requiresReboot: false,
      requiresAdmin: false,
    });
  };

  const hardwareAlerts = report
    ? [
        report.cpu.status,
        report.memory.status,
        ...report.gpus.map((g) => g.status),
        ...report.displays.map((d) => d.status),
        report.storage.status,
      ].filter((s) => s === "warning" || s === "critical").length
    : 0;

  const driverAlerts = report ? report.drivers.problemCount + report.drivers.outdatedCount : 0;
  const debloatPending = report
    ? report.debloat.tweaks.filter((t) => !t.isApplied && t.presets.includes("recommended")).length +
      report.debloat.removableBloatCount
    : 0;

  const navItems: Array<{ id: NavTab; label: string; icon: React.ReactNode; badge?: number }> = [
    { id: "overview", label: "Overview", icon: <LayoutDashboard className="h-4 w-4" /> },
    {
      id: "hardware",
      label: "Hardware & Clocks",
      icon: <Cpu className="h-4 w-4" />,
      badge: hardwareAlerts || undefined,
    },
    {
      id: "drivers",
      label: "Drivers & BIOS",
      icon: <Wrench className="h-4 w-4" />,
      badge: driverAlerts || undefined,
    },
    {
      id: "debloat",
      label: "Debloat & Tweaks",
      icon: <Sparkles className="h-4 w-4" />,
      badge: debloatPending || undefined,
    },
    {
      id: "safety",
      label: "Safety & Rollback",
      icon: <Shield className="h-4 w-4" />,
      badge: backups.length || undefined,
    },
  ];

  return (
    <div className="app-surface-glow flex h-screen w-screen overflow-hidden bg-[#090B10] text-slate-100">
      {/* Left Sidebar Navigation */}
      <aside className="flex w-64 shrink-0 flex-col justify-between border-r border-white/8 bg-[#0B0E16]/90 p-4">
        <div>
          {/* Brand Header */}
          <div className="flex items-center gap-3 px-2 py-1">
            <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-gradient-to-br from-cyan-400 to-emerald-400 text-slate-950 shadow-lg shadow-cyan-500/20">
              <Activity className="h-5 w-5 stroke-[2.4]" />
            </div>
            <div>
              <div className="text-base font-bold tracking-tight text-white">RigTune</div>
              <div className="text-[10px] font-medium uppercase tracking-widest text-cyan-400/90">
                Open-Source Optimizer
              </div>
            </div>
          </div>

          {/* Navigation */}
          <nav className="mt-6 space-y-1" aria-label="Main navigation">
            {navItems.map((item) => {
              const active = activeTab === item.id;
              return (
                <button
                  key={item.id}
                  onClick={() => setActiveTab(item.id)}
                  className={`flex w-full items-center justify-between rounded-xl px-3 py-2.5 text-sm font-medium transition ${
                    active
                      ? "bg-cyan-500/15 text-white ring-1 ring-cyan-500/30"
                      : "text-slate-400 hover:bg-white/[0.04] hover:text-slate-100"
                  }`}
                >
                  <span className="flex items-center gap-2.5">
                    <span className={active ? "text-cyan-300" : "text-slate-400"}>{item.icon}</span>
                    {item.label}
                  </span>
                  {item.badge !== undefined && (
                    <span
                      className={`font-mono-num rounded-full px-2 py-0.5 text-[10px] font-semibold ${
                        item.id === "safety"
                          ? "bg-white/10 text-slate-300"
                          : "bg-amber-500/20 text-amber-300"
                      }`}
                    >
                      {item.badge}
                    </span>
                  )}
                </button>
              );
            })}
          </nav>
        </div>

        {/* Sidebar Footer: Safety & Elevation */}
        <div className="space-y-2.5 border-t border-white/8 pt-4">
          <button
            onClick={() => setDryRun((v) => !v)}
            className={`flex w-full items-center justify-between rounded-xl border px-3 py-2 text-xs font-medium transition ${
              dryRun
                ? "border-cyan-500/40 bg-cyan-500/12 text-cyan-200"
                : "border-white/8 bg-white/[0.02] text-slate-400 hover:text-white"
            }`}
          >
            <span className="flex items-center gap-2">
              <FlaskConical className="h-3.5 w-3.5" />
              Dry-Run Mode
            </span>
            <span className="font-mono-num text-[10px] font-bold uppercase">
              {dryRun ? "ON" : "OFF"}
            </span>
          </button>

          <div className="rounded-xl border border-white/8 bg-white/[0.02] p-3 text-xs">
            <div className="flex items-center justify-between">
              <span className="flex items-center gap-1.5 font-medium text-slate-300">
                {report?.isElevated ? (
                  <>
                    <ShieldCheck className="h-3.5 w-3.5 text-emerald-400" />
                    Administrator
                  </>
                ) : (
                  <>
                    <ShieldAlert className="h-3.5 w-3.5 text-amber-400" />
                    Standard User
                  </>
                )}
              </span>
              <span className="font-mono-num text-[10px] text-slate-500">v0.1.0</span>
            </div>
            {!report?.isElevated && inTauri && (
              <button
                onClick={() => void requestElevation()}
                className="mt-2 w-full rounded-lg border border-amber-500/30 bg-amber-500/10 py-1.5 text-[11px] font-semibold text-amber-200 transition hover:bg-amber-500/20"
              >
                Relaunch as Admin
              </button>
            )}
            {!inTauri && (
              <div className="mt-1.5 text-[10px] text-cyan-300/80">
                Browser Preview Mode (Simulated IPC)
              </div>
            )}
          </div>
        </div>
      </aside>

      {/* Main Content Area */}
      <div className="flex min-w-0 flex-1 flex-col">
        {/* Top Bar */}
        <header className="flex h-14 shrink-0 items-center justify-between border-b border-white/8 bg-[#0B0E16]/60 px-6 backdrop-blur-md">
          <div className="flex items-center gap-3 text-xs text-slate-400">
            {report ? (
              <>
                <span className="flex items-center gap-1.5">
                  <span className="h-2 w-2 rounded-full bg-emerald-400" />
                  Last scan:{" "}
                  <span className="font-mono-num text-slate-200">
                    {new Date(report.scannedAt).toLocaleTimeString()}
                  </span>
                </span>
                <span className="hidden text-slate-600 sm:inline">|</span>
                <span className="hidden truncate sm:inline">{report.cpu.name}</span>
              </>
            ) : (
              <span>Scanning Windows hardware, clocks, drivers, and registry state...</span>
            )}
          </div>

          <div className="flex items-center gap-2">
            <button
              disabled={loading}
              onClick={() => void runScan()}
              className="inline-flex items-center gap-1.5 rounded-lg border border-white/12 bg-white/[0.04] px-3 py-1.5 text-xs font-medium text-slate-200 transition hover:border-cyan-500/40 hover:text-white disabled:opacity-50"
            >
              <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin text-cyan-400" : ""}`} />
              {loading ? "Scanning..." : "Rescan Hardware"}
            </button>
          </div>
        </header>

        {/* Scrollable Workspace */}
        <main ref={mainScrollRef} className="flex-1 overflow-y-auto p-6">
          <div className="mx-auto max-w-6xl">
            {loading && !report ? (
              <div className="flex min-h-[60vh] flex-col items-center justify-center gap-4 text-center">
                <div className="flex h-14 w-14 items-center justify-center rounded-2xl border border-cyan-500/30 bg-cyan-500/10 text-cyan-300">
                  <RefreshCw className="h-7 w-7 animate-spin" />
                </div>
                <div>
                  <h2 className="text-lg font-semibold text-white">Auditing Your PC Hardware...</h2>
                  <p className="mt-1 text-xs text-slate-400">
                    Reading live CPU clocks, SMBIOS RAM timings, DXGI VRAM, PCIe bus lanes, display Hz, signed drivers, and Windows tweaks
                  </p>
                </div>
              </div>
            ) : scanError && !report ? (
              <div className="rounded-2xl border border-rose-500/35 bg-rose-500/10 p-6 text-center">
                <h2 className="text-base font-semibold text-rose-200">Hardware Scan Failed</h2>
                <p className="font-mono-num mt-2 text-xs text-rose-300">{scanError}</p>
                <button
                  onClick={() => void runScan()}
                  className="mt-4 rounded-lg bg-rose-500 px-4 py-2 text-xs font-semibold text-white hover:bg-rose-400"
                >
                  Retry Scan
                </button>
              </div>
            ) : report ? (
              <>
                {activeTab === "overview" && (
                  <OverviewPage
                    report={report}
                    busyActionId={busyKey}
                    onExecuteRecommendation={handleExecuteRecommendation}
                    onInspectCommand={(title, command) => setPreviewModal({ title, command })}
                    onNavigate={setActiveTab}
                    onOpenBiosGuide={() => setBiosModalOpen(true)}
                  />
                )}
                {activeTab === "hardware" && (
                  <HardwarePage
                    report={report}
                    busyKey={busyKey}
                    onSetPowerPlan={(guid) =>
                      void handleAction("power-plan", () => setPowerPlan(guid, dryRun))
                    }
                    onFixCpuThrottle={() =>
                      void handleAction("cpu-throttle", () => fixCpuThrottle(dryRun))
                    }
                    onSetDisplayRefresh={(dev, hz) =>
                      void handleAction(`disp-${dev}`, () => setDisplayRefresh(dev, hz, dryRun))
                    }
                    onEnableTrim={() => void handleAction("trim", () => enableNtfsTrim(dryRun))}
                    onOpenBiosGuide={() => setBiosModalOpen(true)}
                    onOpenUrl={(url) => void openExternalUrl(url)}
                  />
                )}
                {activeTab === "drivers" && (
                  <DriversPage
                    report={report}
                    updateResult={driverUpdates}
                    checkingUpdates={checkingUpdates}
                    onCheckDriverUpdates={() => void handleCheckDriverUpdates()}
                    onOpenUrl={(url) => void openExternalUrl(url)}
                  />
                )}
                {activeTab === "debloat" && (
                  <DebloatPage
                    report={report}
                    dryRun={dryRun}
                    busyKey={busyKey}
                    onApplyPreset={(preset) =>
                      void handleAction(`preset-${preset}`, () => applyPreset(preset, dryRun))
                    }
                    onToggleTweak={(id, apply) =>
                      void handleAction(`tweak-${id}`, () => applyTweaks([id], apply, dryRun))
                    }
                    onRemoveAppx={(names) =>
                      void handleAction("remove-appx", () => removeAppxPackages(names, dryRun))
                    }
                    onToggleStartup={(id, enable) =>
                      void handleAction(`startup-${id}`, () => toggleStartupItem(id, enable, dryRun))
                    }
                    onCleanCaches={(locs) =>
                      void handleAction("clean-cache", () => cleanCaches(locs, dryRun))
                    }
                    onInspectCommand={(title, command) => setPreviewModal({ title, command })}
                  />
                )}
                {activeTab === "safety" && (
                  <SafetyPage
                    report={report}
                    dryRun={dryRun}
                    onToggleDryRun={setDryRun}
                    backups={backups}
                    auditLog={auditLog}
                    busyKey={busyKey}
                    onCreateRestorePoint={() =>
                      void handleAction(
                        "restore-point",
                        () => createRestorePoint("RigTune Pre-Optimization Checkpoint", dryRun),
                        false,
                      )
                    }
                    onRollback={(id) =>
                      void handleAction(`rollback-${id}`, () => rollbackBackup(id, dryRun))
                    }
                    onExportMarkdown={() => void handleExportMarkdown()}
                    onExportJson={handleExportJson}
                  />
                )}
              </>
            ) : null}
          </div>
        </main>
      </div>

      {/* Modals & Toasts */}
      {report && (
        <BiosGuideModal
          open={biosModalOpen}
          onClose={() => setBiosModalOpen(false)}
          memory={report.memory}
          motherboard={report.motherboard}
        />
      )}
      <CommandPreviewModal
        title={previewModal?.title ?? null}
        command={previewModal?.command ?? null}
        onClose={() => setPreviewModal(null)}
      />
      <ActionToast
        result={toast}
        onDismiss={() => setToast(null)}
        onElevate={() => void requestElevation()}
      />
    </div>
  );
}

export default App;
