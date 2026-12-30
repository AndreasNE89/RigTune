import React, { useState } from "react";
import { BookOpen, ExternalLink, Radio } from "lucide-react";
import { SeverityBadge } from "@/components/StatusBadge";
import { formatGhz, formatVramGb } from "@/lib/api";
import type { LiveTelemetrySnapshot, SystemScanReport } from "@/types/system";

interface HardwarePageProps {
  report: SystemScanReport;
  liveData: LiveTelemetrySnapshot | null;
  livePolling: boolean;
  onToggleLivePolling: () => void;
  isMutating: boolean;
  onSetPowerPlan: (guid: string) => void;
  onFixCpuThrottle: () => void;
  onRequestDisplayRefresh: (deviceName: string, friendlyName: string, targetHz: number) => void;
  onEnableTrim: () => void;
  onOpenBiosGuide: () => void;
  onOpenUrl: (url: string) => void;
}

export const HardwarePage: React.FC<HardwarePageProps> = ({
  report,
  liveData,
  livePolling,
  onToggleLivePolling,
  isMutating,
  onSetPowerPlan,
  onFixCpuThrottle,
  onRequestDisplayRefresh,
  onEnableTrim,
  onOpenBiosGuide,
  onOpenUrl,
}) => {
  const [selectedHz, setSelectedHz] = useState<Record<string, number>>({});

  const coreClocks = liveData?.coreClocksMhz.length
    ? liveData.coreClocksMhz
    : report.cpu.coreClocksMhz;
  const avgMhz = liveData?.cpuAverageMhz ?? report.cpu.liveAverageMhz;
  const peakMhz = liveData?.cpuPeakMhz ?? report.cpu.livePeakMhz;
  const maxCoreMhz = Math.max(report.cpu.maxReportedMhz, peakMhz, report.cpu.baseClockMhz, 1);

  const ramRatio =
    report.memory.estimatedRatedSpeedMt > 0
      ? Math.min(
          100,
          Math.round((report.memory.configuredSpeedMt / report.memory.estimatedRatedSpeedMt) * 100),
        )
      : 100;

  return (
    <div className="space-y-5">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-lg font-semibold text-white">Hardware &amp; Frequencies</h1>
          <p className="text-xs text-slate-500">
            {report.motherboard.manufacturer} {report.motherboard.product} · BIOS{" "}
            {report.motherboard.biosVersion}
          </p>
        </div>

        <button
          onClick={onToggleLivePolling}
          className={`inline-flex items-center gap-2 rounded-lg border px-3 py-1.5 text-xs font-medium transition ${
            livePolling
              ? "border-emerald-500/40 bg-emerald-500/10 text-emerald-300"
              : "border-white/10 bg-white/[0.03] text-slate-300 hover:bg-white/[0.07]"
          }`}
        >
          <Radio className={`h-3.5 w-3.5 ${livePolling ? "animate-pulse" : ""}`} />
          {livePolling ? "Live Polling (2s)" : "Live Clocks"}
        </button>
      </div>

      {/* 1. Processor */}
      <section className="surface-card rounded-2xl p-5">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div>
            <div className="flex flex-wrap items-center gap-2">
              <h2 className="text-sm font-semibold text-white">{report.cpu.name}</h2>
              {report.cpu.isDualCcdX3d && (
                <span className="rounded bg-white/6 px-1.5 py-0.5 text-[10px] font-medium text-slate-300">
                  Dual-CCD X3D
                </span>
              )}
            </div>
            <p className="mt-0.5 text-xs text-slate-500">
              {report.cpu.physicalCores} cores / {report.cpu.logicalProcessors} threads · Base{" "}
              <span className="font-mono-num">{report.cpu.baseClockMhz} MHz</span> · Power Plan:{" "}
              <span className="text-slate-300">{report.cpu.activePowerPlanName}</span>
            </p>
          </div>
          <SeverityBadge severity={report.cpu.status} />
        </div>

        <div className="mt-4 grid grid-cols-2 gap-4 border-y border-white/6 py-3.5 sm:grid-cols-4">
          <div>
            <div className="text-[11px] text-slate-500">Effective Avg</div>
            <div className="font-mono-num mt-0.5 text-base font-semibold text-white">
              {formatGhz(avgMhz)}
            </div>
          </div>
          <div>
            <div className="text-[11px] text-slate-500">Live Peak Core</div>
            <div className="font-mono-num mt-0.5 text-base font-semibold text-sky-400">
              {formatGhz(peakMhz)}
            </div>
          </div>
          <div>
            <div className="text-[11px] text-slate-500">AC Min / Max State</div>
            <div className="font-mono-num mt-0.5 text-base font-semibold text-white">
              {report.cpu.processorMinStatePct ?? "—"}% /{" "}
              <span
                className={
                  report.cpu.processorMaxStatePct != null && report.cpu.processorMaxStatePct < 100
                    ? "text-rose-400"
                    : "text-emerald-400"
                }
              >
                {report.cpu.processorMaxStatePct ?? "—"}%
              </span>
            </div>
          </div>
          <div>
            <div className="text-[11px] text-slate-500">Game Mode</div>
            <div className="mt-0.5 text-base font-semibold text-white">
              {report.cpu.gameModeEnabled ? "On" : "Off"}
            </div>
          </div>
        </div>

        {coreClocks.length > 0 && (
          <div className="mt-4">
            <div className="mb-1.5 flex items-center justify-between text-[11px] text-slate-500">
              <span>Per-Thread Effective Clocks</span>
              <span className="font-mono-num">{coreClocks.length} threads</span>
            </div>
            <div className="flex h-12 items-end gap-1 rounded-lg bg-[#0A0B0E] p-2">
              {coreClocks.map((mhz, idx) => {
                const pct = Math.max(12, Math.min(100, Math.round((mhz / maxCoreMhz) * 100)));
                return (
                  <div
                    key={idx}
                    className="flex-1 rounded-sm bg-sky-400/55 transition-all duration-300 hover:bg-sky-300"
                    style={{ height: `${pct}%` }}
                    title={`Thread ${idx}: ${mhz} MHz`}
                  />
                );
              })}
            </div>
          </div>
        )}

        <div className="mt-4 flex flex-wrap items-center justify-between gap-3">
          <div className="space-y-1">
            {report.cpu.findings.map((f) => (
              <p key={f.id} className="text-xs text-slate-400">
                <strong className="font-medium text-slate-200">{f.title}</strong> — {f.recommendation}
              </p>
            ))}
          </div>
          <div className="flex shrink-0 items-center gap-2">
            {report.cpu.processorMaxStatePct != null && report.cpu.processorMaxStatePct < 100 && (
              <button
                disabled={isMutating}
                onClick={onFixCpuThrottle}
                className="rounded-lg bg-rose-500 px-3 py-1.5 text-xs font-semibold text-white hover:bg-rose-400 disabled:opacity-40"
              >
                Restore 100% Max State
              </button>
            )}
            {report.cpu.activePowerPlanGuid !== report.cpu.recommendedPowerPlanGuid && (
              <button
                disabled={isMutating}
                onClick={() => onSetPowerPlan(report.cpu.recommendedPowerPlanGuid)}
                className="rounded-lg bg-white px-3.5 py-1.5 text-xs font-semibold text-slate-950 hover:bg-slate-200 disabled:opacity-40"
              >
                Switch to Recommended Plan
              </button>
            )}
          </div>
        </div>
      </section>

      {/* 2. Memory */}
      <section className="surface-card rounded-2xl p-5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 className="text-sm font-semibold text-white">
              Memory · {report.memory.totalGb} GB {report.memory.ddrGeneration}
            </h2>
            <p className="mt-0.5 text-xs text-slate-500">
              {report.memory.channelMode === "dualChannel"
                ? "Dual Channel"
                : report.memory.channelMode === "singleChannel"
                  ? "Single Channel"
                  : "Multi Channel"}{" "}
              · Configured{" "}
              <span className="font-mono-num text-slate-300">
                {report.memory.configuredSpeedMt} MT/s
              </span>{" "}
              of{" "}
              <span className="font-mono-num text-slate-300">
                {report.memory.estimatedRatedSpeedMt} MT/s
              </span>{" "}
              rated
            </p>
          </div>
          <div className="flex items-center gap-3">
            <SeverityBadge
              severity={report.memory.status}
              label={
                report.memory.xmpExpoStatus === "active"
                  ? "EXPO / XMP Active"
                  : report.memory.xmpExpoStatus === "inactive"
                    ? "XMP / EXPO Off"
                    : "JEDEC Native"
              }
            />
            <button
              onClick={onOpenBiosGuide}
              className="inline-flex items-center gap-1.5 rounded-lg border border-white/10 bg-white/[0.03] px-3 py-1.5 text-xs font-medium text-slate-200 hover:bg-white/10"
            >
              <BookOpen className="h-3.5 w-3.5" />
              {report.memory.biosGuide.brand} BIOS Guide
            </button>
          </div>
        </div>

        <div className="mt-4 h-1.5 w-full overflow-hidden rounded-full bg-white/8">
          <div
            className={`h-full rounded-full ${
              report.memory.xmpExpoStatus === "inactive" ? "bg-amber-400" : "bg-emerald-400"
            }`}
            style={{ width: `${ramRatio}%` }}
          />
        </div>

        <div className="mt-4 overflow-x-auto">
          <table className="w-full text-left text-xs">
            <thead>
              <tr className="border-b border-white/6 text-[11px] text-slate-500">
                <th className="py-2 pr-4 font-medium">Slot</th>
                <th className="py-2 pr-4 font-medium">Manufacturer</th>
                <th className="py-2 pr-4 font-medium">Part Number</th>
                <th className="py-2 pr-4 font-medium">Size</th>
                <th className="py-2 pr-4 font-medium">Running</th>
                <th className="py-2 font-medium">Rated</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-white/5">
              {report.memory.dimms.map((d, i) => (
                <tr key={i} className="text-slate-300">
                  <td className="font-mono-num py-2.5 pr-4 text-slate-400">{d.slot}</td>
                  <td className="py-2.5 pr-4 text-white">{d.manufacturer}</td>
                  <td className="font-mono-num py-2.5 pr-4 text-slate-300">{d.partNumber || "—"}</td>
                  <td className="font-mono-num py-2.5 pr-4">{d.capacityGb.toFixed(0)} GB</td>
                  <td className="font-mono-num py-2.5 pr-4 font-medium text-white">
                    {d.configuredSpeedMt} MT/s
                  </td>
                  <td className="font-mono-num py-2.5 text-slate-400">
                    {d.decodedRatedSpeedMt ?? d.jedecSpeedMt} MT/s
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>

      {/* 3. Graphics & PCIe */}
      <section className="surface-card rounded-2xl p-5">
        <h2 className="text-sm font-semibold text-white">Graphics &amp; PCIe Link</h2>
        <div className="mt-4 divide-y divide-white/6">
          {report.gpus.map((gpu, idx) => {
            const liveGpu = liveData?.gpus.find((lg) =>
              gpu.name.toLowerCase().includes(lg.name.toLowerCase()),
            );
            const coreClock = liveGpu?.currentCoreClockMhz ?? gpu.currentCoreClockMhz;
            const memClock = liveGpu?.currentMemClockMhz ?? gpu.currentMemClockMhz;
            const tempC = liveGpu?.temperatureC ?? gpu.temperatureC;
            const maxLanes = gpu.pcieMaxWidth ?? 16;
            const curLanes = gpu.pcieCurrentWidth ?? 0;

            return (
              <div key={idx} className={idx > 0 ? "pt-4" : "pb-4"}>
                <div className="flex flex-wrap items-start justify-between gap-3">
                  <div>
                    <div className="flex items-center gap-2">
                      <span className="text-sm font-medium text-white">{gpu.name}</span>
                      <span className="text-[11px] text-slate-500">
                        {gpu.isIntegrated ? "Integrated" : "Discrete"}
                      </span>
                    </div>
                    <p className="font-mono-num mt-0.5 text-xs text-slate-400">
                      {formatVramGb(gpu.vramMb)} · Driver {gpu.driverVersionFriendly}
                      {coreClock != null ? ` · ${coreClock} MHz` : ""}
                      {memClock != null ? ` / ${memClock} MHz VRAM` : ""}
                      {tempC != null ? ` · ${tempC.toFixed(0)}°C` : ""}
                    </p>
                  </div>
                  <div className="flex items-center gap-3">
                    <SeverityBadge severity={gpu.status} />
                    <button
                      onClick={() => onOpenUrl(gpu.vendorSupportUrl)}
                      className="inline-flex items-center gap-1 text-xs text-slate-400 hover:text-white"
                    >
                      Drivers
                      <ExternalLink className="h-3 w-3" />
                    </button>
                  </div>
                </div>

                {curLanes > 0 && (
                  <div className="mt-3">
                    <div className="mb-1.5 flex items-center justify-between text-[11px] text-slate-500">
                      <span>PCIe Negotiated Link</span>
                      <span className="font-mono-num text-slate-300">
                        PCIe {gpu.pcieCurrentGen ?? "?"}.0 x{curLanes} / x{maxLanes}
                      </span>
                    </div>
                    <div className="flex gap-1">
                      {Array.from({ length: maxLanes }).map((_, laneIdx) => (
                        <div
                          key={laneIdx}
                          className={`h-1.5 flex-1 rounded-full ${
                            laneIdx < curLanes
                              ? curLanes < maxLanes
                                ? "bg-amber-400"
                                : "bg-emerald-400"
                              : "bg-white/8"
                          }`}
                        />
                      ))}
                    </div>
                  </div>
                )}

                {gpu.findings
                  .filter((f) => f.severity !== "optimal")
                  .map((f) => (
                    <p key={f.id} className="mt-2.5 text-xs text-slate-400">
                      <strong className="font-medium text-amber-300">{f.title}:</strong>{" "}
                      {f.recommendation}
                    </p>
                  ))}
              </div>
            );
          })}
        </div>
      </section>

      {/* 4. Displays & 5. Storage */}
      <div className="grid grid-cols-1 gap-5 lg:grid-cols-2">
        <section className="surface-card rounded-2xl p-5">
          <h2 className="text-sm font-semibold text-white">Displays</h2>
          <div className="mt-4 space-y-4">
            {report.displays.map((disp) => {
              const chosen = selectedHz[disp.deviceName] ?? disp.maxSupportedHz;
              return (
                <div key={disp.deviceName} className="space-y-3">
                  <div className="flex items-start justify-between gap-2">
                    <div>
                      <div className="text-sm font-medium text-white">{disp.friendlyName}</div>
                      <div className="font-mono-num mt-0.5 text-xs text-slate-400">
                        {disp.width}×{disp.height} · Active {disp.currentHz} Hz · Max{" "}
                        {disp.maxSupportedHz} Hz
                      </div>
                    </div>
                    <SeverityBadge severity={disp.status} />
                  </div>
                  <div className="flex items-center gap-2">
                    <select
                      aria-label={`Select refresh rate for ${disp.friendlyName}`}
                      value={chosen}
                      onChange={(e) =>
                        setSelectedHz((prev) => ({
                          ...prev,
                          [disp.deviceName]: Number(e.target.value),
                        }))
                      }
                      className="font-mono-num rounded-lg border border-white/10 bg-[#0A0B0E] px-2.5 py-1.5 text-xs text-white focus:border-sky-400 focus:outline-none"
                    >
                      {disp.supportedRatesHz.map((hz) => (
                        <option key={hz} value={hz}>
                          {hz} Hz {hz === disp.maxSupportedHz ? "(Max)" : ""}
                        </option>
                      ))}
                    </select>
                    <button
                      disabled={isMutating || chosen === disp.currentHz}
                      onClick={() =>
                        onRequestDisplayRefresh(disp.deviceName, disp.friendlyName, chosen)
                      }
                      className="rounded-lg bg-white px-3 py-1.5 text-xs font-semibold text-slate-950 transition hover:bg-slate-200 disabled:opacity-35"
                    >
                      Apply {chosen} Hz
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        </section>

        <section className="surface-card rounded-2xl p-5">
          <div className="flex items-center justify-between gap-2">
            <h2 className="text-sm font-semibold text-white">Storage &amp; TRIM</h2>
            <div className="flex items-center gap-2">
              <SeverityBadge
                severity={report.storage.trimNtfsEnabled === false ? "critical" : "optimal"}
                label={
                  report.storage.trimNtfsEnabled === true
                    ? "TRIM Active"
                    : report.storage.trimNtfsEnabled === false
                      ? "TRIM Disabled"
                      : "TRIM Unknown"
                }
              />
              {report.storage.trimNtfsEnabled === false && (
                <button
                  disabled={isMutating}
                  onClick={onEnableTrim}
                  className="rounded-lg bg-rose-500 px-2.5 py-1 text-xs font-semibold text-white hover:bg-rose-400"
                >
                  Enable
                </button>
              )}
            </div>
          </div>

          <div className="mt-4 divide-y divide-white/6">
            {report.storage.drives.map((drv, i) => (
              <div key={i} className="flex items-center justify-between gap-3 py-2.5">
                <div className="min-w-0">
                  <div className="truncate text-xs font-medium text-white">{drv.model}</div>
                  <div className="font-mono-num text-[11px] text-slate-500">
                    {drv.busType} {drv.mediaType} · {drv.sizeGb.toFixed(0)} GB · FW {drv.firmwareVersion}
                    {drv.pcieCurrentGen && drv.pcieCurrentWidth
                      ? ` · PCIe ${drv.pcieCurrentGen}.0 x${drv.pcieCurrentWidth}`
                      : ""}
                  </div>
                </div>
                <SeverityBadge severity={drv.status} label={drv.healthStatus} />
              </div>
            ))}
          </div>

          {report.storage.volumes.length > 0 && (
            <div className="mt-3 space-y-2 border-t border-white/6 pt-3">
              {report.storage.volumes.map((v) => (
                <div key={v.driveLetter} className="space-y-1">
                  <div className="flex justify-between text-[11px]">
                    <span className="text-slate-300">
                      {v.driveLetter} {v.label}
                    </span>
                    <span className="font-mono-num text-slate-400">
                      {v.freeGb.toFixed(0)} GB free ({v.freePercent.toFixed(0)}%)
                    </span>
                  </div>
                  <div className="h-1 w-full overflow-hidden rounded-full bg-white/8">
                    <div
                      className={`h-full rounded-full ${
                        v.freePercent < 10 ? "bg-amber-400" : "bg-sky-400/80"
                      }`}
                      style={{ width: `${Math.max(0, Math.min(100, 100 - v.freePercent))}%` }}
                    />
                  </div>
                </div>
              ))}
            </div>
          )}
        </section>
      </div>
    </div>
  );
};
