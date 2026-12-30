import React, { useMemo, useState } from "react";
import {
  AlertOctagon,
  CloudDownload,
  ExternalLink,
  RefreshCw,
  Search,
  Wrench,
} from "lucide-react";
import { SeverityBadge } from "@/components/StatusBadge";
import type { DriverUpdateCheckResult, SystemScanReport } from "@/types/system";

interface DriversPageProps {
  report: SystemScanReport;
  updateResult: DriverUpdateCheckResult | null;
  checkingUpdates: boolean;
  onCheckDriverUpdates: () => void;
  onOpenUrl: (url: string) => void;
}

export const DriversPage: React.FC<DriversPageProps> = ({
  report,
  updateResult,
  checkingUpdates,
  onCheckDriverUpdates,
  onOpenUrl,
}) => {
  const [categoryFilter, setCategoryFilter] = useState<string>("All");
  const [search, setSearch] = useState("");

  const categories = useMemo(() => {
    const set = new Set<string>(["All"]);
    report.drivers.criticalDrivers.forEach((d) => set.add(d.category));
    return Array.from(set);
  }, [report.drivers.criticalDrivers]);

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    return report.drivers.criticalDrivers.filter((d) => {
      if (categoryFilter !== "All" && d.category !== categoryFilter) return false;
      if (!q) return true;
      return (
        d.deviceName.toLowerCase().includes(q) ||
        d.provider.toLowerCase().includes(q) ||
        d.versionFriendly.toLowerCase().includes(q) ||
        d.category.toLowerCase().includes(q)
      );
    });
  }, [report.drivers.criticalDrivers, categoryFilter, search]);

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-xl font-bold text-white">Drivers &amp; UEFI Firmware</h1>
          <p className="text-xs text-slate-400">
            Audits signed hardware drivers, Device Manager error codes, BIOS age, Windows Update drivers, and official vendor portals
          </p>
        </div>
        <button
          disabled={checkingUpdates}
          onClick={onCheckDriverUpdates}
          className="inline-flex items-center gap-2 rounded-xl bg-cyan-500 px-4 py-2 text-xs font-semibold text-slate-950 transition hover:bg-cyan-400 disabled:opacity-50"
        >
          <RefreshCw className={`h-3.5 w-3.5 ${checkingUpdates ? "animate-spin" : ""}`} />
          {checkingUpdates ? "Scanning Windows Update & Winget..." : "Scan Online Driver Updates"}
        </button>
      </div>

      {/* Summary metrics */}
      <div className="grid grid-cols-2 gap-3 md:grid-cols-4">
        <div className="glass-card rounded-xl p-4">
          <div className="text-[11px] text-slate-400">Signed Drivers Scanned</div>
          <div className="font-mono-num mt-1 text-2xl font-bold text-white">
            {report.drivers.totalSignedDrivers}
          </div>
        </div>
        <div className="glass-card rounded-xl p-4">
          <div className="text-[11px] text-slate-400">Core Components Audited</div>
          <div className="font-mono-num mt-1 text-2xl font-bold text-cyan-300">
            {report.drivers.criticalDrivers.length}
          </div>
        </div>
        <div className="glass-card rounded-xl p-4">
          <div className="text-[11px] text-slate-400">Outdated / Attention</div>
          <div
            className={`font-mono-num mt-1 text-2xl font-bold ${
              report.drivers.outdatedCount > 0 ? "text-amber-400" : "text-emerald-400"
            }`}
          >
            {report.drivers.outdatedCount}
          </div>
        </div>
        <div className="glass-card rounded-xl p-4">
          <div className="text-[11px] text-slate-400">Device Manager Errors</div>
          <div
            className={`font-mono-num mt-1 text-2xl font-bold ${
              report.drivers.problemCount > 0 ? "text-rose-400" : "text-emerald-400"
            }`}
          >
            {report.drivers.problemCount}
          </div>
        </div>
      </div>

      {/* Problem Devices Banner */}
      {report.drivers.problemDevices.length > 0 && (
        <section className="rounded-2xl border border-rose-500/35 bg-rose-500/8 p-5">
          <div className="flex items-center gap-2 text-rose-300">
            <AlertOctagon className="h-5 w-5" />
            <h2 className="text-sm font-semibold">
              Device Manager Errors Detected ({report.drivers.problemDevices.length})
            </h2>
          </div>
          <div className="mt-3 space-y-2">
            {report.drivers.problemDevices.map((p, i) => (
              <div
                key={i}
                className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-rose-500/20 bg-black/25 px-3.5 py-2.5 text-xs"
              >
                <div>
                  <span className="font-semibold text-white">{p.name}</span>{" "}
                  <span className="text-slate-400">({p.class})</span>
                  <p className="text-rose-200/85">{p.errorDescription}</p>
                </div>
                <span className="font-mono-num rounded bg-rose-500/20 px-2 py-0.5 text-[11px] font-semibold text-rose-300">
                  Error Code {p.errorCode}
                </span>
              </div>
            ))}
          </div>
        </section>
      )}

      {/* Online Update Check Results */}
      {updateResult && (
        <section className="glass-card rounded-2xl border-cyan-500/25 p-5">
          <div className="flex items-center justify-between gap-2 border-b border-white/8 pb-3">
            <div className="flex items-center gap-2">
              <CloudDownload className="h-4 w-4 text-cyan-400" />
              <h2 className="text-sm font-semibold text-white">Online Driver &amp; Companion Update Scan</h2>
            </div>
            <span className="font-mono-num text-[11px] text-slate-400">
              {new Date(updateResult.checkedAt).toLocaleTimeString()}
            </span>
          </div>

          <div className="mt-3 grid grid-cols-1 gap-4 lg:grid-cols-2">
            <div>
              <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-400">
                Windows Update Drivers ({updateResult.windowsUpdateDrivers.length})
              </h3>
              {updateResult.windowsUpdateDrivers.length === 0 ? (
                <p className="mt-2 text-xs text-emerald-300">
                  Windows Update reports 0 pending driver packages.
                </p>
              ) : (
                <ul className="mt-2 space-y-2">
                  {updateResult.windowsUpdateDrivers.map((u, i) => (
                    <li
                      key={i}
                      className="rounded-lg border border-white/8 bg-white/[0.03] p-2.5 text-xs"
                    >
                      <div className="font-semibold text-white">{u.title}</div>
                      <div className="text-slate-400">
                        {u.driverManufacturer} &middot; {u.driverClass} {u.driverVerDate ? `· ${u.driverVerDate}` : ""}
                      </div>
                    </li>
                  ))}
                </ul>
              )}
              <button
                onClick={() => onOpenUrl("ms-settings:windowsupdate-optionalupdates")}
                className="mt-3 inline-flex items-center gap-1.5 rounded-lg border border-white/10 bg-white/5 px-3 py-1.5 text-xs text-slate-200 hover:bg-white/10"
              >
                Open Windows Optional Driver Updates
                <ExternalLink className="h-3 w-3" />
              </button>
            </div>

            <div>
              <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-400">
                Winget Hardware / Software Upgrades ({updateResult.wingetUpgrades.length})
              </h3>
              {updateResult.wingetUpgrades.length === 0 ? (
                <p className="mt-2 text-xs text-slate-400">No pending Winget upgrades detected.</p>
              ) : (
                <div className="mt-2 max-h-48 space-y-1.5 overflow-y-auto pr-1">
                  {updateResult.wingetUpgrades.slice(0, 12).map((w) => (
                    <div
                      key={w.id}
                      className="flex items-center justify-between gap-2 rounded-lg border border-white/8 bg-white/[0.02] px-3 py-2 text-xs"
                    >
                      <div className="min-w-0">
                        <div className="flex items-center gap-1.5">
                          <span className="truncate font-medium text-white">{w.name}</span>
                          {w.isHardwareRelated && (
                            <span className="rounded bg-cyan-500/15 px-1.5 py-0.5 text-[10px] font-semibold text-cyan-300">
                              Hardware
                            </span>
                          )}
                        </div>
                        <div className="font-mono-num text-[11px] text-slate-500">{w.id}</div>
                      </div>
                      <span className="font-mono-num shrink-0 text-[11px] text-emerald-300">
                        {w.currentVersion} &rarr; {w.availableVersion}
                      </span>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </div>
        </section>
      )}

      {/* Tailored Official Vendor Portals */}
      <section className="grid grid-cols-1 gap-3 md:grid-cols-3">
        {report.drivers.vendorLinks.map((v, i) => (
          <button
            key={i}
            onClick={() => onOpenUrl(v.url)}
            className="glass-card glass-card-hover flex items-start justify-between gap-3 rounded-xl p-4 text-left"
          >
            <div>
              <span className="text-[10px] font-semibold uppercase tracking-wider text-cyan-400">
                {v.category}
              </span>
              <h3 className="mt-0.5 text-sm font-semibold text-white">{v.label}</h3>
              <p className="mt-1 text-xs text-slate-400">{v.reason}</p>
            </div>
            <ExternalLink className="mt-1 h-4 w-4 shrink-0 text-slate-400" />
          </button>
        ))}
      </section>

      {/* Critical Drivers & BIOS Table */}
      <section className="glass-card rounded-2xl p-5">
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-white/8 pb-4">
          <div className="flex flex-wrap items-center gap-1.5">
            {categories.map((cat) => (
              <button
                key={cat}
                onClick={() => setCategoryFilter(cat)}
                className={`rounded-lg px-3 py-1.5 text-xs font-medium transition ${
                  categoryFilter === cat
                    ? "bg-cyan-500/20 text-cyan-200 ring-1 ring-cyan-500/40"
                    : "bg-white/[0.03] text-slate-400 hover:bg-white/8 hover:text-white"
                }`}
              >
                {cat}
              </button>
            ))}
          </div>

          <div className="relative w-full sm:w-64">
            <Search className="pointer-events-none absolute top-1/2 left-3 h-3.5 w-3.5 -translate-y-1/2 text-slate-400" />
            <input
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Filter devices or providers..."
              className="w-full rounded-lg border border-white/10 bg-[#080B12] py-1.5 pr-3 pl-8 text-xs text-white placeholder-slate-500 focus:border-cyan-400 focus:outline-none"
            />
          </div>
        </div>

        <div className="mt-3 overflow-x-auto">
          <table className="w-full text-left text-xs">
            <thead>
              <tr className="border-b border-white/8 text-[11px] uppercase tracking-wider text-slate-400">
                <th className="py-2.5 pr-3">Category</th>
                <th className="py-2.5 pr-3">Hardware Component</th>
                <th className="py-2.5 pr-3">Provider</th>
                <th className="py-2.5 pr-3">Version</th>
                <th className="py-2.5 pr-3">Date</th>
                <th className="py-2.5 pr-3">Status</th>
                <th className="py-2.5 text-right">Official Portal</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-white/5">
              {filtered.map((drv, i) => (
                <tr key={i} className="hover:bg-white/[0.02]">
                  <td className="py-3 pr-3 whitespace-nowrap">
                    <span className="inline-block whitespace-nowrap rounded bg-white/6 px-2 py-0.5 text-[11px] text-slate-300">
                      {drv.category}
                    </span>
                  </td>
                  <td className="py-3 pr-3 font-medium text-white">{drv.deviceName}</td>
                  <td className="py-3 pr-3 text-slate-400">{drv.provider}</td>
                  <td className="font-mono-num py-3 pr-3 whitespace-nowrap text-cyan-300">{drv.versionFriendly}</td>
                  <td className="font-mono-num py-3 pr-3 whitespace-nowrap text-slate-400">{drv.date ?? "—"}</td>
                  <td className="py-3 pr-3 whitespace-nowrap">
                    <SeverityBadge severity={drv.status} label={drv.statusLabel} />
                  </td>
                  <td className="py-3 text-right whitespace-nowrap">
                    <button
                      onClick={() => onOpenUrl(drv.supportUrl)}
                      className="inline-flex items-center gap-1 whitespace-nowrap rounded-md border border-white/10 bg-white/5 px-2.5 py-1 text-[11px] text-slate-200 hover:bg-white/10"
                    >
                      <Wrench className="h-3 w-3" />
                      Get Driver
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>
    </div>
  );
};
