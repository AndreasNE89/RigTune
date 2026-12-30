import React, { useCallback, useEffect, useRef, useState } from "react";
import {
  Activity,
  Cpu,
  FlaskConical,
  LayoutDashboard,
  RefreshCw,
  ScanSearch,
  Shield,
  SlidersHorizontal,
  Wrench,
} from "lucide-react";
import { ActionToast } from "@/components/ActionToast";
import { BiosGuideModal } from "@/components/BiosGuideModal";
import { CommandPreviewModal } from "@/components/CommandPreviewModal";
import { DisplayConfirmModal } from "@/components/DisplayConfirmModal";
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
  openBackupFolder,
  openExternalUrl,
  pollLiveTelemetry,
  removeAppxPackages,
  requestElevation,
  rollbackBackup,
  scanBloatSoftware,
  scanSystem,
  setDisplayRefresh,
  setPowerPlan,
  toggleStartupItem,
  uninstallSoftware,
} from "@/lib/api";
import { BloatFinderPage } from "@/pages/BloatFinderPage";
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
  LiveTelemetrySnapshot,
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
  const [pendingDisplay, setPendingDisplay] = useState<{
    deviceName: string;
    friendlyName: string;
    targetHz: number;
    previousHz: number;
  } | null>(null);
  const [backups, setBackups] = useState<BackupSnapshot[]>([]);
  const [auditLog, setAuditLog] = useState<AuditLogEntry[]>([]);
  const [driverUpdates, setDriverUpdates] = useState<DriverUpdateCheckResult | null>(null);
  const [checkingUpdates, setCheckingUpdates] = useState(false);
  const [scanningSoftware, setScanningSoftware] = useState(false);
  const [livePolling, setLivePolling] = useState(false);
  const [liveData, setLiveData] = useState<LiveTelemetrySnapshot | null>(null);
  const mainScrollRef = useRef<HTMLElement | null>(null);

  const inTauri = isTauriRuntime();
  const isMutating = busyKey !== null;

  useEffect(() => {
    mainScrollRef.current?.scrollTo({ top: 0 });
  }, [activeTab]);

  // Lightweight 2-second live telemetry polling while toggled ON in Hardware view
  useEffect(() => {
    if (!livePolling || activeTab !== "hardware" || !report) {
      return;
    }
    let cancelled = false;
    const sample = async () => {
      try {
        const snap = await pollLiveTelemetry(
          report.cpu.baseClockMhz,
          report.cpu.logicalProcessors,
        );
        if (!cancelled) setLiveData(snap);
      } catch {
        // ignore transient poll failures
      }
    };
    void sample();
    const timer = window.setInterval(() => {
      void sample();
    }, 2000);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [livePolling, activeTab, report]);

  const showErrorToast = useCallback((err: unknown) => {
    const msg = err instanceof Error ? err.message : String(err);
    setToast({
      success: false,
      dryRun: false,
      message: msg,
      details: [],
      errors: [msg],
      backupId: null,
      requiresReboot: false,
      requiresAdmin: false,
      previousHz: null,
    });
  }, []);

  const refreshSafetyData = useCallback(async () => {
    try {
      const [b, a] = await Promise.all([listBackups(), getAuditLog(100)]);
      setBackups(b);
      setAuditLog(a);
    } catch {
      // non-fatal
    }
  }, []);

  const runScan = useCallback(async () => {
    setLoading(true);
    setScanError(null);
    try {
      const data = await scanSystem();
      setReport(data);
      setLiveData(null);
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
      if (busyKey !== null) return;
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
        showErrorToast(err);
      } finally {
        setBusyKey(null);
      }
    },
    [busyKey, refreshSafetyData, runScan, showErrorToast],
  );

  // Two-step safe display refresh rate: temporary test apply -> 15s Keep/Revert confirmation
  const handleRequestDisplayRefresh = useCallback(
    async (deviceName: string, friendlyName: string, targetHz: number) => {
      if (busyKey !== null) return;
      setBusyKey(`disp-${deviceName}`);
      try {
        const res = await setDisplayRefresh(deviceName, targetHz, false, dryRun);
        if (dryRun || !res.success) {
          setToast(res);
        } else {
          setPendingDisplay({
            deviceName,
            friendlyName,
            targetHz,
            previousHz: res.previousHz ?? 60,
          });
        }
      } catch (err) {
        showErrorToast(err);
      } finally {
        setBusyKey(null);
      }
    },
    [busyKey, dryRun, showErrorToast],
  );

  const handleKeepDisplay = useCallback(async () => {
    if (!pendingDisplay) return;
    const { deviceName, targetHz } = pendingDisplay;
    setPendingDisplay(null);
    await handleAction(`disp-keep-${deviceName}`, () =>
      setDisplayRefresh(deviceName, targetHz, true, false),
    );
  }, [pendingDisplay, handleAction]);

  const handleRevertDisplay = useCallback(async () => {
    if (!pendingDisplay) return;
    const { deviceName, previousHz } = pendingDisplay;
    setPendingDisplay(null);
    await handleAction(
      `disp-revert-${deviceName}`,
      () => setDisplayRefresh(deviceName, previousHz, true, false),
      true,
    );
  }, [pendingDisplay, handleAction]);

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
        const disp = report?.displays.find((d) => d.deviceName === dev);
        if (dev && hz > 0) {
          void handleRequestDisplayRefresh(dev, disp?.friendlyName ?? dev, hz);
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
      showErrorToast(err);
    } finally {
      setCheckingUpdates(false);
    }
  };

  const handleRescanBloatSoftware = async () => {
    setScanningSoftware(true);
    try {
      const bf = await scanBloatSoftware();
      setReport((prev) =>
        prev
          ? {
              ...prev,
              debloat: {
                ...prev.debloat,
                bloatFinder: bf,
              },
            }
          : prev,
      );
    } catch (err) {
      showErrorToast(err);
    } finally {
      setScanningSoftware(false);
    }
  };

  const handleSafeOpenUrl = (url: string) => {
    void openExternalUrl(url).catch(showErrorToast);
  };

  const handleSafeElevate = () => {
    void requestElevation().catch(showErrorToast);
  };

  const handleSafeOpenBackups = () => {
    void openBackupFolder().catch(showErrorToast);
  };

  const handleExportMarkdown = async () => {
    if (!report) return;
    try {
      const md = await exportReportMarkdown(report);
      downloadTextFile(
        `rigtune-report-${new Date().toISOString().slice(0, 10)}.md`,
        md,
        "text/markdown",
      );
      setToast({
        success: true,
        dryRun: false,
        message: "Exported Markdown diagnostic report.",
        details: [],
        errors: [],
        backupId: null,
        requiresReboot: false,
        requiresAdmin: false,
        previousHz: null,
      });
    } catch (err) {
      showErrorToast(err);
    }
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
      errors: [],
      backupId: null,
      requiresReboot: false,
      requiresAdmin: false,
      previousHz: null,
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
  const bloatAlerts = report ? report.debloat.bloatFinder.bloatCount : 0;

  const navItems: Array<{ id: NavTab; label: string; icon: React.ReactNode; dot?: boolean }> = [
    { id: "overview", label: "Overview", icon: <LayoutDashboard className="h-4 w-4" /> },
    {
      id: "hardware",
      label: "Hardware",
      icon: <Cpu className="h-4 w-4" />,
      dot: hardwareAlerts > 0,
    },
    {
      id: "drivers",
      label: "Drivers",
      icon: <Wrench className="h-4 w-4" />,
      dot: driverAlerts > 0,
    },
    {
      id: "bloat-finder",
      label: "Bloat Finder",
      icon: <ScanSearch className="h-4 w-4" />,
      dot: bloatAlerts > 0,
    },
    { id: "debloat", label: "Debloat", icon: <SlidersHorizontal className="h-4 w-4" /> },
    { id: "safety", label: "Safety", icon: <Shield className="h-4 w-4" /> },
  ];

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-[#0A0B0E] text-slate-100">
      {/* Quiet Minimal Sidebar */}
      <aside className="flex w-56 shrink-0 flex-col justify-between border-r border-white/6 bg-[#0D0F13] p-3.5">
        <div>
          <div className="flex items-center gap-2.5 px-2 py-1.5">
            <div className="flex h-7 w-7 items-center justify-center rounded-lg bg-white text-slate-950">
              <Activity className="h-4 w-4 stroke-[2.5]" />
            </div>
            <span className="text-sm font-semibold tracking-tight text-white">RigTune</span>
            <span className="font-mono-num ml-auto text-[10px] text-slate-500">0.2</span>
          </div>

          <nav className="mt-5 space-y-0.5" aria-label="Main navigation">
            {navItems.map((item) => {
              const active = activeTab === item.id;
              return (
                <button
                  key={item.id}
                  onClick={() => setActiveTab(item.id)}
                  className={`flex w-full items-center justify-between rounded-lg px-2.5 py-2 text-xs font-medium transition ${
                    active
                      ? "bg-white/10 text-white"
                      : "text-slate-400 hover:bg-white/[0.04] hover:text-slate-200"
                  }`}
                >
                  <span className="flex items-center gap-2.5">
                    <span className={active ? "text-white" : "text-slate-500"}>{item.icon}</span>
                    {item.label}
                  </span>
                  {item.dot && <span className="h-1.5 w-1.5 rounded-full bg-amber-400" />}
                </button>
              );
            })}
          </nav>
        </div>

        <div className="space-y-2 border-t border-white/6 pt-3">
          <button
            onClick={() => setDryRun((v) => !v)}
            className={`flex w-full items-center justify-between rounded-lg px-2.5 py-1.5 text-xs transition ${
              dryRun
                ? "bg-sky-500/15 text-sky-300"
                : "text-slate-400 hover:bg-white/[0.04] hover:text-slate-200"
            }`}
          >
            <span className="flex items-center gap-2">
              <FlaskConical className="h-3.5 w-3.5" />
              Dry-Run
            </span>
            <span className="font-mono-num text-[10px] font-semibold uppercase">
              {dryRun ? "ON" : "OFF"}
            </span>
          </button>

          <div className="px-2.5 py-1 text-[11px] text-slate-500">
            <div className="flex items-center justify-between">
              <span>{report?.isElevated ? "Administrator" : "Standard User"}</span>
              {!report?.isElevated && inTauri && (
                <button
                  onClick={handleSafeElevate}
                  className="text-sky-400 transition hover:text-sky-300"
                >
                  Elevate
                </button>
              )}
            </div>
            {!inTauri && <div className="mt-1 text-[10px] text-slate-600">Preview Mode</div>}
          </div>
        </div>
      </aside>

      {/* Main Content */}
      <div className="flex min-w-0 flex-1 flex-col">
        <header className="flex h-12 shrink-0 items-center justify-between border-b border-white/6 px-6">
          <div className="flex items-center gap-2 text-xs text-slate-500">
            {report ? (
              <>
                <span className="h-1.5 w-1.5 rounded-full bg-emerald-400" />
                <span className="font-mono-num">
                  {new Date(report.scannedAt).toLocaleTimeString()}
                </span>
                <span className="hidden sm:inline">·</span>
                <span className="hidden truncate text-slate-400 sm:inline">{report.cpu.name}</span>
              </>
            ) : (
              <span>Scanning hardware...</span>
            )}
          </div>

          <button
            disabled={loading || isMutating}
            onClick={() => void runScan()}
            className="inline-flex items-center gap-1.5 rounded-lg border border-white/10 bg-white/[0.03] px-3 py-1 text-xs font-medium text-slate-300 transition hover:bg-white/[0.08] hover:text-white disabled:opacity-40"
          >
            <RefreshCw className={`h-3 w-3 ${loading ? "animate-spin" : ""}`} />
            {loading ? "Scanning" : "Rescan"}
          </button>
        </header>

        <main ref={mainScrollRef} className="flex-1 overflow-y-auto px-6 py-6">
          <div className="mx-auto max-w-5xl">
            {loading && !report ? (
              <div className="flex min-h-[60vh] flex-col items-center justify-center gap-3 text-center">
                <RefreshCw className="h-6 w-6 animate-spin text-slate-400" />
                <p className="text-sm font-medium text-white">Scanning hardware &amp; drivers...</p>
                <p className="text-xs text-slate-500">
                  Reading boost clocks, RAM timings, DXGI VRAM, PCIe lanes, display Hz, and drivers
                </p>
              </div>
            ) : scanError && !report ? (
              <div className="surface-card rounded-2xl p-6 text-center">
                <h2 className="text-sm font-semibold text-rose-300">Hardware Scan Failed</h2>
                <p className="font-mono-num mt-2 text-xs text-slate-400">{scanError}</p>
                <button
                  onClick={() => void runScan()}
                  className="mt-4 rounded-lg bg-white px-4 py-1.5 text-xs font-semibold text-slate-950"
                >
                  Retry
                </button>
              </div>
            ) : report ? (
              <>
                {activeTab === "overview" && (
                  <OverviewPage
                    report={report}
                    busyActionId={busyKey}
                    isMutating={isMutating}
                    onExecuteRecommendation={handleExecuteRecommendation}
                    onInspectCommand={(title, command) => setPreviewModal({ title, command })}
                    onNavigate={setActiveTab}
                    onOpenBiosGuide={() => setBiosModalOpen(true)}
                  />
                )}
                {activeTab === "hardware" && (
                  <HardwarePage
                    report={report}
                    liveData={liveData}
                    livePolling={livePolling}
                    onToggleLivePolling={() => setLivePolling((v) => !v)}
                    isMutating={isMutating}
                    onSetPowerPlan={(guid) =>
                      void handleAction("power-plan", () => setPowerPlan(guid, dryRun))
                    }
                    onFixCpuThrottle={() =>
                      void handleAction("cpu-throttle", () => fixCpuThrottle(dryRun))
                    }
                    onRequestDisplayRefresh={(dev, name, hz) =>
                      void handleRequestDisplayRefresh(dev, name, hz)
                    }
                    onEnableTrim={() => void handleAction("trim", () => enableNtfsTrim(dryRun))}
                    onOpenBiosGuide={() => setBiosModalOpen(true)}
                    onOpenUrl={handleSafeOpenUrl}
                  />
                )}
                {activeTab === "drivers" && (
                  <DriversPage
                    report={report}
                    updateResult={driverUpdates}
                    checkingUpdates={checkingUpdates}
                    onCheckDriverUpdates={() => void handleCheckDriverUpdates()}
                    onOpenUrl={handleSafeOpenUrl}
                  />
                )}
                {activeTab === "bloat-finder" && (
                  <BloatFinderPage
                    report={report.debloat.bloatFinder}
                    dryRun={dryRun}
                    isMutating={isMutating}
                    scanning={scanningSoftware}
                    onRescanSoftware={() => void handleRescanBloatSoftware()}
                    onUninstallSoftware={(item) =>
                      void handleAction(
                        `uninstall-${item.id}`,
                        () => uninstallSoftware(item.id, dryRun),
                        item.source === "store",
                      )
                    }
                    onRemoveStoreBatch={(fullNames) =>
                      void handleAction("remove-appx-batch", () =>
                        removeAppxPackages(fullNames, dryRun),
                      )
                    }
                    onInspectCommand={(title, command) => setPreviewModal({ title, command })}
                    onOpenWindowsAppsSettings={() => handleSafeOpenUrl("ms-settings:appsfeatures")}
                  />
                )}
                {activeTab === "debloat" && (
                  <DebloatPage
                    report={report}
                    dryRun={dryRun}
                    isMutating={isMutating}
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
                    isMutating={isMutating}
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
                    onOpenBackupFolder={handleSafeOpenBackups}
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
      <DisplayConfirmModal
        pending={pendingDisplay}
        onKeep={() => void handleKeepDisplay()}
        onRevert={() => void handleRevertDisplay()}
      />
      <ActionToast
        result={toast}
        onDismiss={() => setToast(null)}
        onElevate={handleSafeElevate}
      />
    </div>
  );
}

export default App;
