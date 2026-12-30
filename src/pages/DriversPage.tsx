import React, { useMemo, useState } from "react";
import { AlertCircle, ExternalLink, RefreshCw, Search } from "lucide-react";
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
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-lg font-semibold text-white">Drivers &amp; BIOS</h1>
          <p className="text-xs text-slate-500">
            {report.drivers.totalSignedDrivers} signed drivers scanned ·{" "}
            {report.drivers.outdatedCount} outdated · {report.drivers.problemCount} Device Manager
            errors
          </p>
        </div>
        <button
          disabled={checkingUpdates}
          onClick={onCheckDriverUpdates}
          className="inline-flex items-center gap-2 rounded-lg bg-white px-3.5 py-2 text-xs font-semibold text-slate-950 transition hover:bg-slate-200 disabled:opacity-45"
        >
          <RefreshCw className={`h-3.5 w-3.5 ${checkingUpdates ? "animate-spin" : ""}`} />
          {checkingUpdates ? "Checking Updates..." : "Check Online Updates"}
        </button>
      </div>

      {/* Problem Devices Alert */}
      {report.drivers.problemDevices.length > 0 && (
        <section className="rounded-xl border border-rose-500/35 bg-rose-950/20 p-4">
          <div className="flex items-center gap-2 text-sm font-medium text-rose-300">
            <AlertCircle className="h-4 w-4" />
            Device Manager Errors ({report.drivers.problemDevices.length})
          </div>
          <div className="mt-2.5 space-y-1.5">
            {report.drivers.problemDevices.map((p, i) => (
              <div key={i} className="flex items-center justify-between gap-3 text-xs">
                <span className="text-slate-200">
                  {p.name} <span className="text-slate-500">— {p.errorDescription}</span>
                </span>
                <span className="font-mono-num shrink-0 text-rose-300">Code {p.errorCode}</span>
              </div>
            ))}
          </div>
        </section>
      )}

      {/* Online Update Scan Output */}
      {updateResult && (
        <section className="surface-card rounded-2xl p-5">
          <div className="flex items-center justify-between border-b border-white/6 pb-3">
            <h2 className="text-sm font-medium text-white">Online Update Results</h2>
            <button
              onClick={() => onOpenUrl("ms-settings:windowsupdate-optionalupdates")}
              className="inline-flex items-center gap-1 text-xs text-slate-400 hover:text-white"
            >
              Windows Optional Updates
              <ExternalLink className="h-3 w-3" />
            </button>
          </div>
          <div className="mt-3 grid grid-cols-1 gap-4 md:grid-cols-2">
            <div>
              <div className="text-xs font-medium text-slate-400">
                Windows Update Drivers ({updateResult.windowsUpdateDrivers.length})
              </div>
              {updateResult.windowsUpdateDrivers.length === 0 ? (
                <p className="mt-1.5 text-xs text-emerald-400">0 pending driver packages.</p>
              ) : (
                <ul className="mt-2 space-y-1.5">
                  {updateResult.windowsUpdateDrivers.map((u, i) => (
                    <li key={i} className="text-xs text-slate-200">
                      {u.title} <span className="text-slate-500">({u.driverManufacturer})</span>
                    </li>
                  ))}
                </ul>
              )}
            </div>
            <div>
              <div className="text-xs font-medium text-slate-400">
                Winget Upgrades ({updateResult.wingetUpgrades.length})
              </div>
              {updateResult.wingetUpgrades.length === 0 ? (
                <p className="mt-1.5 text-xs text-slate-500">All packages up to date.</p>
              ) : (
                <div className="mt-2 max-h-36 space-y-1.5 overflow-y-auto pr-1">
                  {updateResult.wingetUpgrades.slice(0, 10).map((w) => (
                    <div key={w.id} className="flex items-center justify-between gap-2 text-xs">
                      <span className="truncate text-slate-200">{w.name}</span>
                      <span className="font-mono-num shrink-0 text-emerald-400">
                        {w.currentVersion} → {w.availableVersion}
                      </span>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </div>
        </section>
      )}

      {/* Critical Drivers Table */}
      <section className="surface-card overflow-hidden rounded-2xl">
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-white/6 px-5 py-3.5">
          <div className="flex flex-wrap items-center gap-1">
            {categories.map((cat) => (
              <button
                key={cat}
                onClick={() => setCategoryFilter(cat)}
                className={`rounded-lg px-2.5 py-1 text-xs font-medium transition ${
                  categoryFilter === cat
                    ? "bg-white/10 text-white"
                    : "text-slate-400 hover:bg-white/[0.04] hover:text-slate-200"
                }`}
              >
                {cat}
              </button>
            ))}
          </div>

          <div className="relative w-full sm:w-56">
            <Search className="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-slate-500" />
            <input
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Search drivers..."
              className="w-full rounded-lg border border-white/8 bg-[#0A0B0E] py-1.5 pr-3 pl-8 text-xs text-white placeholder-slate-500 focus:border-white/25 focus:outline-none"
            />
          </div>
        </div>

        <div className="overflow-x-auto">
          <table className="w-full text-left text-xs">
            <thead>
              <tr className="border-b border-white/6 text-[11px] text-slate-500">
                <th className="py-2.5 pr-3 pl-5 font-medium">Component</th>
                <th className="py-2.5 pr-3 font-medium">Category</th>
                <th className="py-2.5 pr-3 font-medium">Version</th>
                <th className="py-2.5 pr-3 font-medium">Date</th>
                <th className="py-2.5 pr-3 font-medium">Status</th>
                <th className="py-2.5 pr-5 text-right font-medium">Vendor</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-white/5">
              {filtered.map((drv, i) => (
                <tr key={i} className="hover:bg-white/[0.02]">
                  <td className="py-3 pr-3 pl-5">
                    <div className="font-medium text-white">{drv.deviceName}</div>
                    <div className="text-[11px] text-slate-500">{drv.provider}</div>
                  </td>
                  <td className="py-3 pr-3 whitespace-nowrap text-slate-400">{drv.category}</td>
                  <td className="font-mono-num py-3 pr-3 whitespace-nowrap text-slate-200">
                    {drv.versionFriendly}
                  </td>
                  <td className="font-mono-num py-3 pr-3 whitespace-nowrap text-slate-400">
                    {drv.date ?? "—"}
                  </td>
                  <td className="py-3 pr-3 whitespace-nowrap">
                    <SeverityBadge severity={drv.status} label={drv.statusLabel} />
                  </td>
                  <td className="py-3 pr-5 text-right whitespace-nowrap">
                    <button
                      onClick={() => onOpenUrl(drv.supportUrl)}
                      className="inline-flex items-center gap-1 text-slate-400 transition hover:text-white"
                    >
                      Portal
                      <ExternalLink className="h-3 w-3" />
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>

      {/* Official Vendor Links */}
      <section className="grid grid-cols-1 gap-3 md:grid-cols-3">
        {report.drivers.vendorLinks.map((v, i) => (
          <button
            key={i}
            onClick={() => onOpenUrl(v.url)}
            className="surface-card-interactive flex items-center justify-between gap-3 rounded-xl px-4 py-3 text-left"
          >
            <div className="min-w-0">
              <div className="truncate text-xs font-medium text-white">{v.label}</div>
              <div className="truncate text-[11px] text-slate-500">{v.reason}</div>
            </div>
            <ExternalLink className="h-3.5 w-3.5 shrink-0 text-slate-500" />
          </button>
        ))}
      </section>
    </div>
  );
};
