import React, { useState } from "react";
import {
  BookOpen,
  Cpu,
  ExternalLink,
  Gauge,
  HardDrive,
  MemoryStick,
  Monitor,
  Zap,
} from "lucide-react";
import { SeverityBadge } from "@/components/StatusBadge";
import { formatGhz, formatVramGb } from "@/lib/api";
import type { SystemScanReport } from "@/types/system";

interface HardwarePageProps {
  report: SystemScanReport;
  busyKey: string | null;
  onSetPowerPlan: (guid: string) => void;
  onFixCpuThrottle: () => void;
  onSetDisplayRefresh: (deviceName: string, hz: number) => void;
  onEnableTrim: () => void;
  onOpenBiosGuide: () => void;
  onOpenUrl: (url: string) => void;
}

export const HardwarePage: React.FC<HardwarePageProps> = ({
  report,
  busyKey,
  onSetPowerPlan,
  onFixCpuThrottle,
  onSetDisplayRefresh,
  onEnableTrim,
  onOpenBiosGuide,
  onOpenUrl,
}) => {
  const [selectedHz, setSelectedHz] = useState<Record<string, number>>({});

  const maxCoreMhz = Math.max(
    report.cpu.maxReportedMhz,
    report.cpu.livePeakMhz,
    report.cpu.baseClockMhz,
    1,
  );

  const ramRatio =
    report.memory.estimatedRatedSpeedMt > 0
      ? Math.min(100, Math.round((report.memory.configuredSpeedMt / report.memory.estimatedRatedSpeedMt) * 100))
      : 100;

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-end justify-between gap-2">
        <div>
          <h1 className="text-xl font-bold text-white">Hardware &amp; Frequency Diagnostics</h1>
          <p className="text-xs text-slate-400">
            Real-time Win32, DXGI, SMBIOS, and PCIe bus link checks comparing actual clocks against hardware capability
          </p>
        </div>
        <span className="font-mono-num rounded-lg border border-white/10 bg-white/[0.03] px-3 py-1 text-xs text-slate-300">
          {report.motherboard.manufacturer} {report.motherboard.product}
        </span>
      </div>

      {/* 1. CPU & Power Policy */}
      <section className="glass-card rounded-2xl p-5">
        <div className="flex flex-wrap items-start justify-between gap-3 border-b border-white/8 pb-4">
          <div className="flex items-center gap-3">
            <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-cyan-500/12 text-cyan-300">
              <Cpu className="h-5 w-5" />
            </div>
            <div>
              <div className="flex items-center gap-2">
                <h2 className="text-base font-semibold text-white">{report.cpu.name}</h2>
                {report.cpu.isDualCcdX3d && (
                  <span className="rounded-md border border-violet-500/30 bg-violet-500/15 px-2 py-0.5 text-[10px] font-semibold text-violet-300">
                    Dual-CCD 3D V-Cache
                  </span>
                )}
              </div>
              <p className="text-xs text-slate-400">
                {report.cpu.physicalCores} Physical Cores &middot; {report.cpu.logicalProcessors} Logical Threads &middot; Base{" "}
                <span className="font-mono-num text-slate-300">{report.cpu.baseClockMhz} MHz</span>
              </p>
            </div>
          </div>
          <SeverityBadge severity={report.cpu.status} />
        </div>

        <div className="mt-4 grid grid-cols-2 gap-3 md:grid-cols-4">
          <div className="rounded-xl border border-white/8 bg-white/[0.02] p-3">
            <div className="text-[11px] text-slate-400">Live Avg Clock</div>
            <div className="font-mono-num mt-1 text-lg font-bold text-cyan-300">
              {formatGhz(report.cpu.liveAverageMhz)}
            </div>
            <div className="font-mono-num text-[11px] text-slate-500">{report.cpu.liveAverageMhz} MHz</div>
          </div>
          <div className="rounded-xl border border-white/8 bg-white/[0.02] p-3">
            <div className="text-[11px] text-slate-400">Live Peak Core</div>
            <div className="font-mono-num mt-1 text-lg font-bold text-white">
              {formatGhz(report.cpu.livePeakMhz)}
            </div>
            <div className="font-mono-num text-[11px] text-slate-500">{report.cpu.livePeakMhz} MHz</div>
          </div>
          <div className="rounded-xl border border-white/8 bg-white/[0.02] p-3">
            <div className="text-[11px] text-slate-400">Max Processor State (AC)</div>
            <div
              className={`font-mono-num mt-1 text-lg font-bold ${
                report.cpu.processorMaxStatePct != null && report.cpu.processorMaxStatePct < 100
                  ? "text-rose-400"
                  : "text-emerald-400"
              }`}
            >
              {report.cpu.processorMaxStatePct != null ? `${report.cpu.processorMaxStatePct}%` : "N/A"}
            </div>
            <div className="text-[11px] text-slate-500">Min: {report.cpu.processorMinStatePct ?? "—"}%</div>
          </div>
          <div className="rounded-xl border border-white/8 bg-white/[0.02] p-3">
            <div className="text-[11px] text-slate-400">Active Power Plan</div>
            <div className="mt-1 truncate text-sm font-semibold text-white" title={report.cpu.activePowerPlanName}>
              {report.cpu.activePowerPlanName}
            </div>
            <div className="mt-0.5 text-[11px] text-slate-400">
              Game Mode: {report.cpu.gameModeEnabled ? "ON" : "OFF"}
            </div>
          </div>
        </div>

        {/* Live per-core bar chart */}
        {report.cpu.coreClocksMhz.length > 0 && (
          <div className="mt-4 rounded-xl border border-white/8 bg-[#080B12] p-3.5">
            <div className="mb-2 flex items-center justify-between text-[11px] text-slate-400">
              <span>Live Logical Core Frequencies (Win32 CallNtPowerInformation)</span>
              <span className="font-mono-num">{report.cpu.coreClocksMhz.length} threads sampled</span>
            </div>
            <div className="flex h-16 items-end gap-1">
              {report.cpu.coreClocksMhz.map((mhz, idx) => {
                const pct = Math.max(12, Math.min(100, Math.round((mhz / maxCoreMhz) * 100)));
                return (
                  <div
                    key={idx}
                    className="group relative flex-1 rounded-t bg-cyan-500/40 transition-all hover:bg-cyan-400"
                    style={{ height: `${pct}%` }}
                    title={`Thread ${idx}: ${mhz} MHz`}
                  />
                );
              })}
            </div>
          </div>
        )}

        {/* CPU findings & quick actions */}
        <div className="mt-4 flex flex-wrap items-center justify-between gap-3">
          <div className="space-y-1.5">
            {report.cpu.findings.map((f) => (
              <div key={f.id} className="text-xs text-slate-300">
                <span className="font-semibold text-white">{f.title}:</span>{" "}
                <span className="text-slate-400">{f.summary}</span>
              </div>
            ))}
          </div>
          <div className="flex shrink-0 items-center gap-2">
            {report.cpu.processorMaxStatePct != null && report.cpu.processorMaxStatePct < 100 && (
              <button
                disabled={busyKey === "cpu-throttle"}
                onClick={onFixCpuThrottle}
                className="inline-flex items-center gap-1.5 rounded-lg bg-rose-500 px-3 py-1.5 text-xs font-semibold text-white hover:bg-rose-400 disabled:opacity-50"
              >
                <Zap className="h-3.5 w-3.5" />
                Unlock 100% Max State
              </button>
            )}
            {report.cpu.activePowerPlanGuid !== report.cpu.recommendedPowerPlanGuid && (
              <button
                disabled={busyKey === "power-plan"}
                onClick={() => onSetPowerPlan(report.cpu.recommendedPowerPlanGuid)}
                className="inline-flex items-center gap-1.5 rounded-lg bg-cyan-500 px-3.5 py-1.5 text-xs font-semibold text-slate-950 hover:bg-cyan-400 disabled:opacity-50"
              >
                <Zap className="h-3.5 w-3.5" />
                Apply Recommended Plan
              </button>
            )}
          </div>
        </div>
      </section>

      {/* 2. Memory & XMP / EXPO */}
      <section className="glass-card rounded-2xl p-5">
        <div className="flex flex-wrap items-start justify-between gap-3 border-b border-white/8 pb-4">
          <div className="flex items-center gap-3">
            <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-emerald-500/12 text-emerald-300">
              <MemoryStick className="h-5 w-5" />
            </div>
            <div>
              <h2 className="text-base font-semibold text-white">
                System Memory &mdash; {report.memory.totalGb} GB {report.memory.ddrGeneration}
              </h2>
              <p className="text-xs text-slate-400">
                XMP / EXPO frequency verification via SMBIOS + Part-Number Rated Spec Decoder
              </p>
            </div>
          </div>
          <div className="flex items-center gap-2">
            <SeverityBadge
              severity={report.memory.status}
              label={
                report.memory.xmpExpoStatus === "active"
                  ? "EXPO / XMP Active"
                  : report.memory.xmpExpoStatus === "inactive"
                    ? "XMP / EXPO Disabled"
                    : "JEDEC Native"
              }
            />
            <button
              onClick={onOpenBiosGuide}
              className="inline-flex items-center gap-1.5 rounded-lg border border-cyan-500/30 bg-cyan-500/10 px-3 py-1 text-xs font-medium text-cyan-300 transition hover:bg-cyan-500/20"
            >
              <BookOpen className="h-3.5 w-3.5" />
              {report.memory.biosGuide.brand} BIOS Guide
            </button>
          </div>
        </div>

        {/* Speed bar */}
        <div className="mt-4 rounded-xl border border-white/8 bg-white/[0.02] p-4">
          <div className="flex items-center justify-between text-xs">
            <span className="text-slate-400">Configured Transfer Rate vs Rated Kit Spec</span>
            <span className="font-mono-num font-semibold text-white">
              {report.memory.configuredSpeedMt} MT/s / {report.memory.estimatedRatedSpeedMt} MT/s ({ramRatio}%)
            </span>
          </div>
          <div className="mt-2 h-2.5 w-full overflow-hidden rounded-full bg-slate-800">
            <div
              className={`h-full rounded-full transition-all duration-500 ${
                report.memory.xmpExpoStatus === "inactive" ? "bg-amber-400" : "bg-emerald-400"
              }`}
              style={{ width: `${ramRatio}%` }}
            />
          </div>
          <div className="mt-2 flex justify-between text-[11px] text-slate-500">
            <span>JEDEC Base: {report.memory.jedecSpeedMt} MT/s</span>
            <span>
              Channel Mode:{" "}
              <strong className="text-slate-300">
                {report.memory.channelMode === "dualChannel"
                  ? "Dual Channel"
                  : report.memory.channelMode === "singleChannel"
                    ? "Single Channel (Bottleneck)"
                    : "Multi Channel"}
              </strong>
            </span>
          </div>
        </div>

        {/* DIMM table */}
        <div className="mt-4 overflow-x-auto">
          <table className="w-full text-left text-xs">
            <thead>
              <tr className="border-b border-white/8 text-[11px] uppercase tracking-wider text-slate-400">
                <th className="py-2 pr-4">Slot</th>
                <th className="py-2 pr-4">Manufacturer</th>
                <th className="py-2 pr-4">Part Number</th>
                <th className="py-2 pr-4">Capacity</th>
                <th className="py-2 pr-4">Configured</th>
                <th className="py-2 pr-4">Decoded Rated Spec</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-white/5">
              {report.memory.dimms.map((d, i) => (
                <tr key={i} className="text-slate-200">
                  <td className="font-mono-num py-2.5 pr-4 text-slate-400">{d.slot}</td>
                  <td className="py-2.5 pr-4 font-medium text-white">{d.manufacturer}</td>
                  <td className="font-mono-num py-2.5 pr-4 text-cyan-300">{d.partNumber || "—"}</td>
                  <td className="font-mono-num py-2.5 pr-4">{d.capacityGb.toFixed(0)} GB</td>
                  <td className="font-mono-num py-2.5 pr-4 font-semibold text-white">
                    {d.configuredSpeedMt} MT/s
                  </td>
                  <td className="font-mono-num py-2.5 pr-4 text-slate-300">
                    {d.decodedRatedSpeedMt ? `${d.decodedRatedSpeedMt} MT/s` : `${d.jedecSpeedMt} MT/s`}{" "}
                    <span className="font-sans text-[10px] text-slate-500">({d.ratedSpeedSource})</span>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>

      {/* 3. GPUs & PCIe Bus */}
      <section className="glass-card rounded-2xl p-5">
        <div className="flex items-center gap-3 border-b border-white/8 pb-4">
          <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-violet-500/12 text-violet-300">
            <Gauge className="h-5 w-5" />
          </div>
          <div>
            <h2 className="text-base font-semibold text-white">Graphics Adapters &amp; PCIe Link Bandwidth</h2>
            <p className="text-xs text-slate-400">
              DXGI dedicated VRAM, live GPU boost clocks, HAGS status, and negotiated PCIe generation/lanes
            </p>
          </div>
        </div>

        <div className="mt-4 space-y-4">
          {report.gpus.map((gpu, idx) => {
            const maxLanes = gpu.pcieMaxWidth ?? 16;
            const curLanes = gpu.pcieCurrentWidth ?? 0;
            return (
              <div key={idx} className="rounded-xl border border-white/8 bg-white/[0.02] p-4">
                <div className="flex flex-wrap items-start justify-between gap-3">
                  <div>
                    <div className="flex items-center gap-2">
                      <h3 className="text-sm font-semibold text-white">{gpu.name}</h3>
                      <span className="rounded-md bg-white/8 px-2 py-0.5 text-[10px] font-medium text-slate-300">
                        {gpu.isIntegrated ? "Integrated" : "Discrete"}
                      </span>
                    </div>
                    <p className="font-mono-num mt-0.5 text-xs text-slate-400">
                      VRAM: {formatVramGb(gpu.vramMb)} &middot; Driver: {gpu.driverVersionFriendly}
                      {gpu.driverDate ? ` (${gpu.driverDate})` : ""}
                      {gpu.temperatureC != null ? ` · ${gpu.temperatureC.toFixed(1)}°C` : ""}
                    </p>
                  </div>
                  <div className="flex items-center gap-2">
                    <SeverityBadge severity={gpu.status} />
                    <button
                      onClick={() => onOpenUrl(gpu.vendorSupportUrl)}
                      className="inline-flex items-center gap-1 rounded-lg border border-white/10 bg-white/5 px-2.5 py-1 text-xs text-slate-200 hover:bg-white/10"
                    >
                      {gpu.vendor} Drivers
                      <ExternalLink className="h-3 w-3" />
                    </button>
                  </div>
                </div>

                {/* Live clocks + PCIe visual lane matrix */}
                <div className="mt-3 grid grid-cols-1 gap-3 md:grid-cols-3">
                  <div className="rounded-lg border border-white/6 bg-[#080B12] p-3">
                    <div className="text-[11px] text-slate-400">Core / Memory Clocks</div>
                    <div className="font-mono-num mt-1 text-sm font-semibold text-cyan-300">
                      {gpu.currentCoreClockMhz != null
                        ? `${gpu.currentCoreClockMhz} / ${gpu.maxCoreClockMhz ?? "?"} MHz`
                        : "Driver Idle / WDDM"}
                    </div>
                    {gpu.currentMemClockMhz != null && (
                      <div className="font-mono-num text-[11px] text-slate-400">
                        VRAM: {gpu.currentMemClockMhz} MHz
                      </div>
                    )}
                  </div>

                  <div className="rounded-lg border border-white/6 bg-[#080B12] p-3 md:col-span-2">
                    <div className="flex items-center justify-between text-[11px]">
                      <span className="text-slate-400">Negotiated PCIe Bus Link</span>
                      <span className="font-mono-num font-semibold text-white">
                        {gpu.pcieCurrentGen && gpu.pcieCurrentWidth
                          ? `PCIe ${gpu.pcieCurrentGen}.0 x${gpu.pcieCurrentWidth} (Max Gen ${gpu.pcieMaxGen ?? gpu.pcieCurrentGen}.0 x${maxLanes})`
                          : "N/A"}
                      </span>
                    </div>
                    {curLanes > 0 && (
                      <div className="mt-2 flex gap-1">
                        {Array.from({ length: maxLanes }).map((_, laneIdx) => (
                          <div
                            key={laneIdx}
                            className={`h-2.5 flex-1 rounded-sm ${
                              laneIdx < curLanes
                                ? curLanes < maxLanes
                                  ? "bg-amber-400"
                                  : "bg-emerald-400"
                                : "bg-slate-800"
                            }`}
                            title={`Lane ${laneIdx + 1}: ${laneIdx < curLanes ? "Active" : "Inactive"}`}
                          />
                        ))}
                      </div>
                    )}
                  </div>
                </div>

                {gpu.findings.length > 0 && (
                  <div className="mt-3 space-y-1">
                    {gpu.findings.map((f) => (
                      <p key={f.id} className="text-xs text-slate-300">
                        <strong className="text-white">{f.title}:</strong>{" "}
                        <span className="text-slate-400">{f.recommendation}</span>
                      </p>
                    ))}
                  </div>
                )}
              </div>
            );
          })}
        </div>
      </section>

      {/* 4. Displays & Refresh Rates + 5. Storage */}
      <div className="grid grid-cols-1 gap-6 xl:grid-cols-2">
        {/* Displays */}
        <section className="glass-card rounded-2xl p-5">
          <div className="flex items-center gap-3 border-b border-white/8 pb-4">
            <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-amber-500/12 text-amber-300">
              <Monitor className="h-5 w-5" />
            </div>
            <div>
              <h2 className="text-base font-semibold text-white">Displays &amp; Refresh Rates</h2>
              <p className="text-xs text-slate-400">Win32 EnumDisplaySettings mode audit with 1-click Hz apply</p>
            </div>
          </div>

          <div className="mt-4 space-y-3">
            {report.displays.map((disp) => {
              const chosen = selectedHz[disp.deviceName] ?? disp.maxSupportedHz;
              const isOptimal = disp.status === "optimal";
              return (
                <div key={disp.deviceName} className="rounded-xl border border-white/8 bg-white/[0.02] p-4">
                  <div className="flex items-start justify-between gap-2">
                    <div>
                      <div className="flex items-center gap-2">
                        <span className="text-sm font-semibold text-white">{disp.friendlyName}</span>
                        {disp.isPrimary && (
                          <span className="rounded bg-cyan-500/15 px-1.5 py-0.5 text-[10px] font-medium text-cyan-300">
                            Primary
                          </span>
                        )}
                      </div>
                      <p className="font-mono-num mt-1 text-xs text-slate-400">
                        {disp.width}&times;{disp.height} &middot; Active:{" "}
                        <strong className="text-white">{disp.currentHz} Hz</strong> &middot; Max Supported:{" "}
                        <strong className="text-emerald-300">{disp.maxSupportedHz} Hz</strong>
                      </p>
                    </div>
                    <SeverityBadge severity={disp.status} />
                  </div>

                  <div className="mt-3 flex flex-wrap items-center gap-2">
                    <select
                      aria-label={`Select refresh rate for ${disp.friendlyName}`}
                      value={chosen}
                      onChange={(e) =>
                        setSelectedHz((prev) => ({
                          ...prev,
                          [disp.deviceName]: Number(e.target.value),
                        }))
                      }
                      className="font-mono-num rounded-lg border border-white/12 bg-[#090C14] px-2.5 py-1.5 text-xs text-white focus:border-cyan-400 focus:outline-none"
                    >
                      {disp.supportedRatesHz.map((hz) => (
                        <option key={hz} value={hz}>
                          {hz} Hz {hz === disp.maxSupportedHz ? "(Max)" : ""}
                        </option>
                      ))}
                    </select>
                    <button
                      disabled={busyKey === `disp-${disp.deviceName}` || chosen === disp.currentHz}
                      onClick={() => onSetDisplayRefresh(disp.deviceName, chosen)}
                      className={`rounded-lg px-3 py-1.5 text-xs font-semibold transition disabled:opacity-40 ${
                        isOptimal
                          ? "border border-white/15 bg-white/5 text-white hover:bg-white/10"
                          : "bg-cyan-500 text-slate-950 hover:bg-cyan-400"
                      }`}
                    >
                      Apply {chosen} Hz
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        </section>

        {/* Storage & TRIM */}
        <section className="glass-card rounded-2xl p-5">
          <div className="flex items-center justify-between gap-3 border-b border-white/8 pb-4">
            <div className="flex items-center gap-3">
              <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-sky-500/12 text-sky-300">
                <HardDrive className="h-5 w-5" />
              </div>
              <div>
                <h2 className="text-base font-semibold text-white">Storage Drives &amp; SSD TRIM</h2>
                <p className="text-xs text-slate-400">Bus type, firmware, health, and SLC free-space margin</p>
              </div>
            </div>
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
                  disabled={busyKey === "trim"}
                  onClick={onEnableTrim}
                  className="rounded-lg bg-rose-500 px-3 py-1 text-xs font-semibold text-white hover:bg-rose-400"
                >
                  Enable TRIM
                </button>
              )}
            </div>
          </div>

          <div className="mt-4 space-y-2.5">
            {report.storage.drives.map((drv, i) => (
              <div
                key={i}
                className="flex items-center justify-between gap-3 rounded-xl border border-white/8 bg-white/[0.02] px-3.5 py-2.5"
              >
                <div className="min-w-0">
                  <div className="truncate text-xs font-semibold text-white">{drv.model}</div>
                  <div className="font-mono-num text-[11px] text-slate-400">
                    {drv.busType} {drv.mediaType} &middot; {drv.sizeGb.toFixed(0)} GB &middot; FW {drv.firmwareVersion}
                  </div>
                </div>
                <SeverityBadge severity={drv.status} label={drv.healthStatus} />
              </div>
            ))}
          </div>

          {report.storage.volumes.length > 0 && (
            <div className="mt-4 space-y-2 border-t border-white/8 pt-3">
              <div className="text-[11px] font-medium uppercase tracking-wider text-slate-400">
                Volume Free Space
              </div>
              {report.storage.volumes.map((v) => {
                const usedPct = Math.max(0, Math.min(100, 100 - v.freePercent));
                return (
                  <div key={v.driveLetter} className="space-y-1">
                    <div className="flex justify-between text-xs">
                      <span className="font-medium text-slate-200">
                        {v.driveLetter} {v.label && <span className="text-slate-400">({v.label})</span>}
                      </span>
                      <span className="font-mono-num text-slate-300">
                        {v.freeGb.toFixed(1)} GB free / {v.totalGb.toFixed(0)} GB ({v.freePercent.toFixed(1)}%)
                      </span>
                    </div>
                    <div className="h-1.5 w-full overflow-hidden rounded-full bg-slate-800">
                      <div
                        className={`h-full rounded-full ${
                          v.freePercent < 10 ? "bg-amber-400" : "bg-cyan-400"
                        }`}
                        style={{ width: `${usedPct}%` }}
                      />
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </section>
      </div>
    </div>
  );
};
