import React from "react";
import { ArrowRight, CheckCircle2, Eye } from "lucide-react";
import { ScoreGauge } from "@/components/ScoreGauge";
import { SeverityBadge } from "@/components/StatusBadge";
import { formatGhz, formatVramGb, scoreColorClass } from "@/lib/api";
import type { NavTab, Recommendation, SystemScanReport } from "@/types/system";

interface OverviewPageProps {
  report: SystemScanReport;
  busyActionId: string | null;
  isMutating: boolean;
  onExecuteRecommendation: (rec: Recommendation) => void;
  onInspectCommand: (title: string, command: string) => void;
  onNavigate: (tab: NavTab) => void;
  onOpenBiosGuide: () => void;
}

export const OverviewPage: React.FC<OverviewPageProps> = ({
  report,
  busyActionId,
  isMutating,
  onExecuteRecommendation,
  onInspectCommand,
  onNavigate,
  onOpenBiosGuide,
}) => {
  const primaryGpu = report.gpus[0];
  const primaryDisplay = report.displays.find((d) => d.isPrimary) ?? report.displays[0];

  const subScores = [
    { label: "Frequencies", value: report.scores.frequencies, tab: "hardware" as NavTab },
    { label: "Drivers", value: report.scores.drivers, tab: "drivers" as NavTab },
    { label: "Debloat", value: report.scores.debloat, tab: "debloat" as NavTab },
    { label: "Storage", value: report.scores.system, tab: "hardware" as NavTab },
  ];

  const xmpLabel =
    report.memory.xmpExpoStatus === "active"
      ? "EXPO / XMP"
      : report.memory.xmpExpoStatus === "inactive"
        ? "XMP Off"
        : "JEDEC";

  return (
    <div className="space-y-6">
      {/* Clean Hero Summary */}
      <section className="surface-card flex flex-col gap-6 rounded-2xl p-6 sm:flex-row sm:items-center">
        <ScoreGauge score={report.scores.overall} size={108} />

        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-baseline justify-between gap-2">
            <h1 className="truncate text-lg font-semibold tracking-tight text-white">
              {report.motherboard.product !== "Unknown Board"
                ? `${report.motherboard.biosGuideBrand} ${report.motherboard.product}`
                : report.osName}
            </h1>
            <span className="text-xs text-slate-400">
              {report.recommendations.length === 0
                ? "All checks optimal"
                : `${report.recommendations.length} optimization${report.recommendations.length === 1 ? "" : "s"} available`}
            </span>
          </div>
          <p className="mt-0.5 text-xs text-slate-500">
            {report.osName} · {report.osBuild} · BIOS{" "}
            <span className="font-mono-num text-slate-400">{report.motherboard.biosVersion}</span>
          </p>

          <div className="mt-5 grid grid-cols-4 divide-x divide-white/8">
            {subScores.map((s, idx) => (
              <button
                key={s.label}
                onClick={() => onNavigate(s.tab)}
                className={`group text-left transition ${idx > 0 ? "pl-4" : ""} pr-2`}
              >
                <div className="text-[11px] text-slate-500 group-hover:text-slate-300">
                  {s.label}
                </div>
                <div className={`font-mono-num mt-0.5 text-lg font-semibold ${scoreColorClass(s.value)}`}>
                  {s.value}
                </div>
              </button>
            ))}
          </div>
        </div>
      </section>

      {/* 4 Clean Hardware Tiles */}
      <section className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
        <button
          onClick={() => onNavigate("hardware")}
          className="surface-card-interactive rounded-xl p-4 text-left"
        >
          <div className="flex items-center justify-between gap-2">
            <span className="text-xs text-slate-400">CPU</span>
            <SeverityBadge severity={report.cpu.status} />
          </div>
          <div className="font-mono-num mt-2 text-xl font-semibold text-white">
            {formatGhz(report.cpu.liveAverageMhz)}
          </div>
          <p className="mt-1 truncate text-[11px] text-slate-500" title={report.cpu.name}>
            {report.cpu.activePowerPlanName} · {report.cpu.physicalCores}C/{report.cpu.logicalProcessors}T
          </p>
        </button>

        <button
          onClick={() =>
            report.memory.xmpExpoStatus === "inactive" ? onOpenBiosGuide() : onNavigate("hardware")
          }
          className="surface-card-interactive rounded-xl p-4 text-left"
        >
          <div className="flex items-center justify-between gap-2">
            <span className="text-xs text-slate-400">Memory</span>
            <SeverityBadge severity={report.memory.status} label={xmpLabel} />
          </div>
          <div className="font-mono-num mt-2 text-xl font-semibold text-white">
            {report.memory.configuredSpeedMt}{" "}
            <span className="text-xs font-normal text-slate-500">MT/s</span>
          </div>
          <p className="mt-1 truncate text-[11px] text-slate-500">
            {report.memory.totalGb} GB {report.memory.ddrGeneration} · Rated {report.memory.estimatedRatedSpeedMt}
          </p>
        </button>

        <button
          onClick={() => onNavigate("hardware")}
          className="surface-card-interactive rounded-xl p-4 text-left"
        >
          <div className="flex items-center justify-between gap-2">
            <span className="text-xs text-slate-400">Graphics</span>
            <SeverityBadge severity={primaryGpu?.status ?? "info"} />
          </div>
          <div className="font-mono-num mt-2 text-xl font-semibold text-white">
            {primaryGpu ? formatVramGb(primaryGpu.vramMb) : "—"}
          </div>
          <p className="font-mono-num mt-1 truncate text-[11px] text-slate-500" title={primaryGpu?.name}>
            {primaryGpu?.pcieCurrentGen && primaryGpu?.pcieCurrentWidth
              ? `PCIe ${primaryGpu.pcieCurrentGen}.0 x${primaryGpu.pcieCurrentWidth}${primaryGpu.pcieMaxWidth ? `/${primaryGpu.pcieMaxWidth}` : ""}`
              : primaryGpu?.name ?? "No GPU"}{" "}
            · {primaryGpu?.driverVersionFriendly ?? "—"}
          </p>
        </button>

        <button
          onClick={() => onNavigate("hardware")}
          className="surface-card-interactive rounded-xl p-4 text-left"
        >
          <div className="flex items-center justify-between gap-2">
            <span className="text-xs text-slate-400">Display</span>
            <SeverityBadge severity={primaryDisplay?.status ?? "optimal"} />
          </div>
          <div className="font-mono-num mt-2 text-xl font-semibold text-white">
            {primaryDisplay ? `${primaryDisplay.currentHz} Hz` : "—"}
          </div>
          <p className="font-mono-num mt-1 truncate text-[11px] text-slate-500">
            {primaryDisplay
              ? `${primaryDisplay.width}×${primaryDisplay.height} · Max ${primaryDisplay.maxSupportedHz}Hz`
              : "No active display"}
          </p>
        </button>
      </section>

      {/* Clean Action Queue */}
      <section className="surface-card overflow-hidden rounded-2xl">
        <div className="flex items-center justify-between border-b border-white/6 px-5 py-3.5">
          <h2 className="text-sm font-medium text-white">Recommended Optimizations</h2>
          <span className="text-xs text-slate-500">
            Sorted by performance &amp; stability impact
          </span>
        </div>

        {report.recommendations.length === 0 ? (
          <div className="flex flex-col items-center justify-center py-12 text-center">
            <CheckCircle2 className="h-7 w-7 text-emerald-400" />
            <p className="mt-2 text-sm font-medium text-white">Everything looks optimal</p>
            <p className="mt-1 text-xs text-slate-500">
              Frequencies, drivers, storage, and safe debloat checks are clean.
            </p>
          </div>
        ) : (
          <div className="divide-y divide-white/6">
            {report.recommendations.map((rec) => {
              const isBusy = busyActionId === rec.id;
              return (
                <div
                  key={rec.id}
                  className="flex flex-col justify-between gap-4 px-5 py-4 transition hover:bg-white/[0.02] md:flex-row md:items-center"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex flex-wrap items-center gap-2.5">
                      <SeverityBadge severity={rec.severity} label={rec.subsystem} />
                      <span className="text-[11px] text-slate-500">{rec.impactLabel}</span>
                      {rec.requiresAdmin && (
                        <span className="text-[11px] text-amber-400/90">Admin</span>
                      )}
                    </div>
                    <h3 className="mt-1 text-sm font-medium text-white">{rec.title}</h3>
                    <p className="mt-0.5 text-xs text-slate-400">{rec.detail}</p>
                  </div>

                  <div className="flex shrink-0 items-center gap-2">
                    <button
                      onClick={() => onInspectCommand(rec.title, rec.previewCommand)}
                      className="rounded-lg p-2 text-slate-400 transition hover:bg-white/8 hover:text-white"
                      title="Inspect exact command"
                      aria-label={`Inspect ${rec.title}`}
                    >
                      <Eye className="h-4 w-4" />
                    </button>
                    <button
                      disabled={isMutating}
                      onClick={() => onExecuteRecommendation(rec)}
                      className="inline-flex items-center gap-1.5 whitespace-nowrap rounded-lg bg-white px-3.5 py-1.5 text-xs font-semibold text-slate-950 transition hover:bg-slate-200 disabled:opacity-40"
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
