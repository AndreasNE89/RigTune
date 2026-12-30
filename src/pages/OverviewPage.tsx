import React from "react";
import {
  ArrowRight,
  Cpu,
  Eye,
  Gauge,
  HardDrive,
  MemoryStick,
  Monitor,
  ShieldCheck,
  Sparkles,
  Wrench,
} from "lucide-react";
import { ScoreGauge } from "@/components/ScoreGauge";
import { SeverityBadge } from "@/components/StatusBadge";
import { formatGhz, formatVramGb, scoreColorClass } from "@/lib/api";
import type { NavTab, Recommendation, SystemScanReport } from "@/types/system";

interface OverviewPageProps {
  report: SystemScanReport;
  busyActionId: string | null;
  onExecuteRecommendation: (rec: Recommendation) => void;
  onInspectCommand: (title: string, command: string) => void;
  onNavigate: (tab: NavTab) => void;
  onOpenBiosGuide: () => void;
}

export const OverviewPage: React.FC<OverviewPageProps> = ({
  report,
  busyActionId,
  onExecuteRecommendation,
  onInspectCommand,
  onNavigate,
  onOpenBiosGuide,
}) => {
  const primaryGpu = report.gpus[0];
  const primaryDisplay = report.displays.find((d) => d.isPrimary) ?? report.displays[0];

  const subScores = [
    { label: "Frequencies", value: report.scores.frequencies, tab: "hardware" as NavTab },
    { label: "Drivers & BIOS", value: report.scores.drivers, tab: "drivers" as NavTab },
    { label: "Debloat & Privacy", value: report.scores.debloat, tab: "debloat" as NavTab },
    { label: "System & Storage", value: report.scores.system, tab: "hardware" as NavTab },
  ];

  const xmpLabel =
    report.memory.xmpExpoStatus === "active"
      ? "EXPO / XMP"
      : report.memory.xmpExpoStatus === "inactive"
        ? "XMP Off"
        : report.memory.xmpExpoStatus === "jedecNative"
          ? "JEDEC"
          : "Unknown";

  return (
    <div className="space-y-6">
      {/* Hero Score & Sub-scores */}
      <section className="glass-card rounded-2xl p-6">
        <div className="grid grid-cols-1 items-center gap-6 lg:grid-cols-12">
          <div className="flex flex-col items-center lg:col-span-3">
            <ScoreGauge score={report.scores.overall} size={164} label="Rig Score" />
          </div>

          <div className="space-y-4 lg:col-span-9">
            <div className="flex flex-wrap items-start justify-between gap-3">
              <div>
                <div className="inline-flex items-center gap-1.5 rounded-full border border-cyan-500/20 bg-cyan-500/10 px-2.5 py-0.5 text-[11px] font-medium text-cyan-300">
                  <Sparkles className="h-3 w-3" />
                  Live Hardware &amp; Windows Audit
                </div>
                <h1 className="mt-2 text-2xl font-bold tracking-tight text-white">
                  {report.motherboard.product !== "Unknown Board"
                    ? `${report.motherboard.biosGuideBrand} ${report.motherboard.product}`
                    : report.osName}
                </h1>
                <p className="mt-0.5 text-sm text-slate-400">
                  {report.osName} &middot; {report.osBuild} &middot; BIOS{" "}
                  <span className="font-mono-num text-slate-300">{report.motherboard.biosVersion}</span>
                </p>
              </div>
              <div className="flex items-center gap-2 text-xs text-slate-400">
                <span className="rounded-lg border border-white/10 bg-white/[0.03] px-3 py-1.5">
                  <strong className="font-mono-num text-white">{report.recommendations.length}</strong>{" "}
                  tuning item{report.recommendations.length === 1 ? "" : "s"}
                </span>
              </div>
            </div>

            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 xl:grid-cols-4">
              {subScores.map((s) => (
                <button
                  key={s.label}
                  onClick={() => onNavigate(s.tab)}
                  className="group rounded-xl border border-white/8 bg-white/[0.025] p-3.5 text-left transition hover:border-cyan-500/30 hover:bg-white/[0.045]"
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="truncate text-xs font-medium text-slate-400">{s.label}</span>
                    <span className={`font-mono-num shrink-0 text-sm font-bold ${scoreColorClass(s.value)}`}>
                      {s.value}
                    </span>
                  </div>
                  <div className="mt-2.5 h-1.5 w-full overflow-hidden rounded-full bg-slate-800">
                    <div
                      className="h-full rounded-full transition-all duration-500"
                      style={{
                        width: `${s.value}%`,
                        backgroundColor:
                          s.value >= 90
                            ? "#10B981"
                            : s.value >= 75
                              ? "#22D3EE"
                              : s.value >= 55
                                ? "#F59E0B"
                                : "#F43F5E",
                      }}
                    />
                  </div>
                </button>
              ))}
            </div>
          </div>
        </div>
      </section>

      {/* Hardware Telemetry Strip */}
      <section className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-4">
        {/* CPU Tile */}
        <div
          onClick={() => onNavigate("hardware")}
          className="glass-card glass-card-hover cursor-pointer rounded-2xl p-4"
        >
          <div className="flex items-center justify-between gap-2">
            <div className="flex min-w-0 items-center gap-1.5 text-xs font-medium text-slate-400">
              <Cpu className="h-4 w-4 shrink-0 text-cyan-400" />
              <span className="truncate">Processor</span>
            </div>
            <SeverityBadge severity={report.cpu.status} />
          </div>
          <p className="mt-2.5 truncate text-sm font-semibold text-white" title={report.cpu.name}>
            {report.cpu.name}
          </p>
          <div className="mt-2 flex items-baseline gap-2">
            <span className="font-mono-num text-xl font-bold text-cyan-300">
              {formatGhz(report.cpu.liveAverageMhz)}
            </span>
            <span className="font-mono-num text-xs text-slate-400">
              peak {formatGhz(report.cpu.livePeakMhz)}
            </span>
          </div>
          <div className="mt-2 flex items-center justify-between text-[11px] text-slate-400">
            <span>{report.cpu.physicalCores}C / {report.cpu.logicalProcessors}T</span>
            <span className="truncate max-w-[130px]">{report.cpu.activePowerPlanName}</span>
          </div>
        </div>

        {/* RAM Tile */}
        <div
          onClick={() =>
            report.memory.xmpExpoStatus === "inactive" ? onOpenBiosGuide() : onNavigate("hardware")
          }
          className="glass-card glass-card-hover cursor-pointer rounded-2xl p-4"
        >
          <div className="flex items-center justify-between gap-2">
            <div className="flex min-w-0 items-center gap-1.5 text-xs font-medium text-slate-400">
              <MemoryStick className="h-4 w-4 shrink-0 text-emerald-400" />
              <span className="truncate">Memory</span>
            </div>
            <SeverityBadge severity={report.memory.status} label={xmpLabel} />
          </div>
          <p className="mt-2.5 text-sm font-semibold text-white">
            {report.memory.totalGb} GB {report.memory.ddrGeneration} &middot; {report.memory.dimmCount} DIMM{report.memory.dimmCount === 1 ? "" : "s"}
          </p>
          <div className="mt-2 flex items-baseline gap-2">
            <span className="font-mono-num text-xl font-bold text-white">
              {report.memory.configuredSpeedMt} <span className="text-xs font-normal text-slate-400">MT/s</span>
            </span>
            <span className="font-mono-num text-xs text-slate-400">
              / {report.memory.estimatedRatedSpeedMt} rated
            </span>
          </div>
          <div className="mt-2 flex items-center justify-between text-[11px] text-slate-400">
            <span>
              {report.memory.channelMode === "dualChannel"
                ? "Dual Channel"
                : report.memory.channelMode === "singleChannel"
                  ? "Single Channel"
                  : "Multi Channel"}
            </span>
            <span className="text-cyan-400">BIOS Guide &rarr;</span>
          </div>
        </div>

        {/* GPU Tile */}
        <div
          onClick={() => onNavigate("hardware")}
          className="glass-card glass-card-hover cursor-pointer rounded-2xl p-4"
        >
          <div className="flex items-center justify-between gap-2">
            <div className="flex min-w-0 items-center gap-1.5 text-xs font-medium text-slate-400">
              <Gauge className="h-4 w-4 shrink-0 text-violet-400" />
              <span className="truncate">Graphics</span>
            </div>
            <SeverityBadge severity={primaryGpu?.status ?? "info"} />
          </div>
          <p className="mt-2.5 truncate text-sm font-semibold text-white" title={primaryGpu?.name}>
            {primaryGpu?.name ?? "No GPU Detected"}
          </p>
          <div className="mt-2 flex items-baseline gap-2">
            <span className="font-mono-num text-xl font-bold text-white">
              {primaryGpu ? formatVramGb(primaryGpu.vramMb) : "—"}
            </span>
            <span className="font-mono-num text-xs text-slate-400">
              Driver {primaryGpu?.driverVersionFriendly ?? "—"}
            </span>
          </div>
          <div className="mt-2 flex items-center justify-between text-[11px] text-slate-400">
            <span className="font-mono-num">
              {primaryGpu?.pcieCurrentGen && primaryGpu?.pcieCurrentWidth
                ? `PCIe ${primaryGpu.pcieCurrentGen}.0 x${primaryGpu.pcieCurrentWidth}${primaryGpu.pcieMaxWidth ? `/x${primaryGpu.pcieMaxWidth}` : ""}`
                : "PCIe N/A"}
            </span>
            {primaryGpu?.temperatureC != null && (
              <span className="font-mono-num">{primaryGpu.temperatureC.toFixed(0)}&deg;C</span>
            )}
          </div>
        </div>

        {/* Display & Storage Tile */}
        <div
          onClick={() => onNavigate("hardware")}
          className="glass-card glass-card-hover cursor-pointer rounded-2xl p-4"
        >
          <div className="flex items-center justify-between gap-2">
            <div className="flex min-w-0 items-center gap-1.5 text-xs font-medium text-slate-400">
              <Monitor className="h-4 w-4 shrink-0 text-amber-400" />
              <span className="truncate">Display</span>
            </div>
            <SeverityBadge severity={primaryDisplay?.status ?? "optimal"} />
          </div>
          <p className="mt-2.5 truncate text-sm font-semibold text-white" title={primaryDisplay?.friendlyName}>
            {primaryDisplay ? `${primaryDisplay.width}×${primaryDisplay.height}` : "Display"}
          </p>
          <div className="mt-2 flex items-baseline gap-2">
            <span className="font-mono-num text-xl font-bold text-white">
              {primaryDisplay ? `${primaryDisplay.currentHz} Hz` : "—"}
            </span>
            <span className="font-mono-num text-xs text-slate-400">
              {primaryDisplay ? `/ ${primaryDisplay.maxSupportedHz} Hz max` : ""}
            </span>
          </div>
          <div className="mt-2 flex items-center justify-between text-[11px] text-slate-400">
            <span className="flex items-center gap-1">
              <HardDrive className="h-3 w-3" />
              {report.storage.drives.length} drive{report.storage.drives.length === 1 ? "" : "s"}
            </span>
            <span>
              TRIM: {report.storage.trimNtfsEnabled === true ? "ON" : report.storage.trimNtfsEnabled === false ? "OFF" : "N/A"}
            </span>
          </div>
        </div>
      </section>

      {/* Guided Path to 100% */}
      <section className="glass-card rounded-2xl p-6">
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-white/8 pb-4">
          <div className="flex items-center gap-2.5">
            <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-cyan-500/12 text-cyan-300">
              <Wrench className="h-4 w-4" />
            </div>
            <div>
              <h2 className="text-base font-semibold text-white">Guided Path to Optimal Performance</h2>
              <p className="text-xs text-slate-400">
                Ranked highest-impact hardware frequency, driver, and debloat actions detected on your PC
              </p>
            </div>
          </div>
          <button
            onClick={() => onNavigate("safety")}
            className="inline-flex items-center gap-1.5 rounded-lg border border-white/10 bg-white/[0.03] px-3 py-1.5 text-xs font-medium text-slate-300 transition hover:border-cyan-500/30 hover:text-white"
          >
            <ShieldCheck className="h-3.5 w-3.5 text-emerald-400" />
            Backups &amp; Dry-Run
          </button>
        </div>

        {report.recommendations.length === 0 ? (
          <div className="mt-6 flex flex-col items-center justify-center rounded-xl border border-emerald-500/20 bg-emerald-500/5 py-10 text-center">
            <ShieldCheck className="h-10 w-10 text-emerald-400" />
            <h3 className="mt-3 text-base font-semibold text-white">Your PC is fully tuned!</h3>
            <p className="mt-1 max-w-md text-xs text-slate-400">
              Hardware clocks, RAM XMP/EXPO, display refresh rate, drivers, and safe debloat checks all look optimal.
            </p>
          </div>
        ) : (
          <div className="mt-4 space-y-3">
            {report.recommendations.map((rec) => {
              const isBusy = busyActionId === rec.id;
              return (
                <div
                  key={rec.id}
                  className="flex flex-col justify-between gap-4 rounded-xl border border-white/8 bg-white/[0.02] p-4 transition hover:border-white/15 md:flex-row md:items-center"
                >
                  <div className="min-w-0 flex-1 space-y-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <SeverityBadge severity={rec.severity} />
                      <span className="rounded-md bg-white/5 px-2 py-0.5 text-[11px] font-medium text-slate-300">
                        {rec.subsystem}
                      </span>
                      <span className="text-[11px] font-medium text-cyan-300">{rec.impactLabel}</span>
                      {rec.requiresAdmin && (
                        <span className="rounded-md border border-amber-500/30 bg-amber-500/10 px-1.5 py-0.5 text-[10px] font-semibold text-amber-300">
                          Admin
                        </span>
                      )}
                    </div>
                    <h3 className="text-sm font-semibold text-white">{rec.title}</h3>
                    <p className="text-xs leading-relaxed text-slate-400">{rec.detail}</p>
                  </div>

                  <div className="flex shrink-0 items-center gap-2">
                    <button
                      onClick={() => onInspectCommand(rec.title, rec.previewCommand)}
                      className="inline-flex items-center gap-1.5 rounded-lg border border-white/10 bg-white/[0.03] px-3 py-2 text-xs font-medium text-slate-300 transition hover:bg-white/10 hover:text-white"
                      title="Inspect exact system action before running"
                    >
                      <Eye className="h-3.5 w-3.5" />
                      Inspect
                    </button>
                    <button
                      disabled={isBusy}
                      onClick={() => onExecuteRecommendation(rec)}
                      className="inline-flex items-center gap-1.5 rounded-lg bg-cyan-500 px-3.5 py-2 text-xs font-semibold text-slate-950 transition hover:bg-cyan-400 disabled:opacity-50"
                    >
                      {isBusy ? "Working..." : rec.actionLabel}
                      <ArrowRight className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </section>
    </div>
  );
};
