import React, { useMemo, useState } from "react";
import { AlertTriangle, Eye, Search, Trash2 } from "lucide-react";
import { RiskBadge } from "@/components/StatusBadge";
import type { SystemScanReport } from "@/types/system";

interface DebloatPageProps {
  report: SystemScanReport;
  dryRun: boolean;
  isMutating: boolean;
  onApplyPreset: (preset: string) => void;
  onToggleTweak: (tweakId: string, apply: boolean) => void;
  onRemoveAppx: (fullNames: string[]) => void;
  onToggleStartup: (itemId: string, enable: boolean) => void;
  onCleanCaches: (locationIds: string[]) => void;
  onInspectCommand: (title: string, command: string) => void;
}

type DebloatSubTab = "tweaks" | "appx" | "startup" | "cache";

export const DebloatPage: React.FC<DebloatPageProps> = ({
  report,
  dryRun,
  isMutating,
  onApplyPreset,
  onToggleTweak,
  onRemoveAppx,
  onToggleStartup,
  onCleanCaches,
  onInspectCommand,
}) => {
  const [subTab, setSubTab] = useState<DebloatSubTab>("tweaks");
  const [categoryFilter, setCategoryFilter] = useState("All");
  const [appxSearch, setAppxSearch] = useState("");
  const [selectedAppx, setSelectedAppx] = useState<Set<string>>(new Set());

  const filteredTweaks = useMemo(() => {
    if (categoryFilter === "All") return report.debloat.tweaks;
    return report.debloat.tweaks.filter((t) => t.category === categoryFilter);
  }, [report.debloat.tweaks, categoryFilter]);

  const filteredAppx = useMemo(() => {
    const q = appxSearch.trim().toLowerCase();
    if (!q) return report.debloat.appxPackages;
    return report.debloat.appxPackages.filter(
      (p) =>
        p.displayName.toLowerCase().includes(q) ||
        p.name.toLowerCase().includes(q) ||
        p.category.toLowerCase().includes(q),
    );
  }, [report.debloat.appxPackages, appxSearch]);

  const toggleAppxSelection = (fullName: string) => {
    setSelectedAppx((prev) => {
      const next = new Set(prev);
      if (next.has(fullName)) next.delete(fullName);
      else next.add(fullName);
      return next;
    });
  };

  const selectAllSafeAppx = () => {
    const safeIds = report.debloat.appxPackages
      .filter((p) => p.risk === "safe" && !p.protected)
      .map((p) => p.packageFullName);
    setSelectedAppx(new Set(safeIds));
  };

  return (
    <div className="space-y-5">
      {/* Clean Header + Inline Preset Bar */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-lg font-semibold text-white">Debloat &amp; Cleanup</h1>
          <p className="text-xs text-slate-500">
            Reversible tweaks with automatic JSON backups · Core Windows apps stay protected
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          <span className="mr-1 text-[11px] text-slate-500">
            {dryRun ? "Simulate preset:" : "Quick presets:"}
          </span>
          {[
            { id: "recommended", label: "Safe" },
            { id: "gaming", label: "Gaming" },
            { id: "privacy", label: "Privacy" },
          ].map((p) => (
            <button
              key={p.id}
              disabled={isMutating}
              onClick={() => onApplyPreset(p.id)}
              className="rounded-lg border border-white/10 bg-white/[0.04] px-3 py-1.5 text-xs font-medium text-slate-200 transition hover:bg-white/10 hover:text-white disabled:opacity-40"
            >
              {p.label}
            </button>
          ))}
        </div>
      </div>

      {/* Segmented Control */}
      <div className="inline-flex rounded-xl border border-white/8 bg-[#111318] p-1">
        {[
          {
            id: "tweaks" as DebloatSubTab,
            label: `Tweaks (${report.debloat.appliedTweakCount}/${report.debloat.totalTweakCount})`,
          },
          { id: "appx" as DebloatSubTab, label: `Apps (${report.debloat.appxPackages.length})` },
          { id: "startup" as DebloatSubTab, label: `Startup (${report.debloat.startupItems.length})` },
          {
            id: "cache" as DebloatSubTab,
            label: `Cache (${report.debloat.cacheSummary.totalReclaimableMb.toFixed(0)} MB)`,
          },
        ].map((tab) => (
          <button
            key={tab.id}
            onClick={() => setSubTab(tab.id)}
            className={`rounded-lg px-3.5 py-1.5 text-xs font-medium transition ${
              subTab === tab.id ? "bg-white/10 text-white" : "text-slate-400 hover:text-slate-200"
            }`}
          >
            {tab.label}
          </button>
        ))}
      </div>

      {/* Tab 1: Clean Settings-Style Tweaks List */}
      {subTab === "tweaks" && (
        <section className="surface-card overflow-hidden rounded-2xl">
          <div className="flex items-center gap-1 border-b border-white/6 px-5 py-3">
            {["All", "Privacy", "Debloat", "Performance"].map((c) => (
              <button
                key={c}
                onClick={() => setCategoryFilter(c)}
                className={`rounded-md px-2.5 py-1 text-xs font-medium transition ${
                  categoryFilter === c
                    ? "bg-white/10 text-white"
                    : "text-slate-400 hover:text-slate-200"
                }`}
              >
                {c}
              </button>
            ))}
          </div>

          <div className="divide-y divide-white/6">
            {filteredTweaks.map((t) => (
              <div
                key={t.id}
                className="flex items-center justify-between gap-4 px-5 py-3.5 transition hover:bg-white/[0.02]"
              >
                <div className="min-w-0 flex-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="text-sm font-medium text-white">{t.name}</span>
                    <RiskBadge risk={t.risk} />
                    {t.requiresAdmin && (
                      <span className="text-[11px] text-amber-400/90">Admin</span>
                    )}
                    {t.requiresReboot && (
                      <span className="text-[11px] text-slate-500">Reboot</span>
                    )}
                    {t.requiresExplorerRestart && (
                      <span className="text-[11px] text-slate-500">Shell refresh</span>
                    )}
                  </div>
                  <p className="mt-0.5 text-xs text-slate-400">{t.description}</p>
                </div>

                <div className="flex shrink-0 items-center gap-3">
                  <button
                    onClick={() => onInspectCommand(t.name, t.technicalPreview)}
                    className="rounded-lg p-1.5 text-slate-500 transition hover:bg-white/8 hover:text-slate-200"
                    title="Inspect registry keys"
                    aria-label={`Inspect ${t.name}`}
                  >
                    <Eye className="h-4 w-4" />
                  </button>
                  <button
                    role="switch"
                    aria-checked={t.isApplied}
                    aria-label={t.name}
                    disabled={isMutating}
                    onClick={() => onToggleTweak(t.id, !t.isApplied)}
                    className={`relative h-5 w-9 rounded-full transition disabled:opacity-40 ${
                      t.isApplied ? "bg-emerald-500" : "bg-white/15"
                    }`}
                  >
                    <span
                      className={`absolute top-0.5 left-0.5 h-4 w-4 rounded-full bg-white transition-transform ${
                        t.isApplied ? "translate-x-4" : "translate-x-0"
                      }`}
                    />
                  </button>
                </div>
              </div>
            ))}
          </div>
        </section>
      )}

      {/* Tab 2: Bloatware Apps with Search */}
      {subTab === "appx" && (
        <section className="surface-card overflow-hidden rounded-2xl">
          <div className="flex flex-wrap items-center justify-between gap-3 border-b border-white/6 px-5 py-3.5">
            <div className="relative w-full sm:w-64">
              <Search className="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-slate-500" />
              <input
                value={appxSearch}
                onChange={(e) => setAppxSearch(e.target.value)}
                placeholder="Search installed apps..."
                className="w-full rounded-lg border border-white/8 bg-[#0A0B0E] py-1.5 pr-3 pl-8 text-xs text-white placeholder-slate-500 focus:border-white/25 focus:outline-none"
              />
            </div>
            <div className="flex items-center gap-2">
              <button
                onClick={selectAllSafeAppx}
                className="rounded-lg border border-white/10 bg-white/[0.03] px-3 py-1.5 text-xs font-medium text-slate-300 hover:bg-white/10"
              >
                Select Safe
              </button>
              <button
                disabled={selectedAppx.size === 0 || isMutating}
                onClick={() => {
                  onRemoveAppx(Array.from(selectedAppx));
                  setSelectedAppx(new Set());
                }}
                className="rounded-lg bg-rose-500 px-3.5 py-1.5 text-xs font-semibold text-white transition hover:bg-rose-400 disabled:opacity-35"
              >
                {dryRun ? `Simulate (${selectedAppx.size})` : `Remove (${selectedAppx.size})`}
              </button>
            </div>
          </div>

          {filteredAppx.length === 0 ? (
            <p className="py-10 text-center text-xs text-slate-400">
              No matching bloatware packages found.
            </p>
          ) : (
            <div className="divide-y divide-white/6">
              {filteredAppx.map((pkg) => {
                const checked = selectedAppx.has(pkg.packageFullName);
                return (
                  <label
                    key={pkg.packageFullName}
                    className="flex cursor-pointer items-center justify-between gap-4 px-5 py-3 transition hover:bg-white/[0.02]"
                  >
                    <div className="flex items-start gap-3">
                      <input
                        type="checkbox"
                        checked={checked}
                        onChange={() => toggleAppxSelection(pkg.packageFullName)}
                        className="mt-1 h-4 w-4 rounded accent-rose-500"
                      />
                      <div>
                        <div className="flex items-center gap-2">
                          <span className="text-sm font-medium text-white">{pkg.displayName}</span>
                          <RiskBadge risk={pkg.risk} />
                          <span className="text-[11px] text-slate-500">{pkg.category}</span>
                        </div>
                        <p className="mt-0.5 text-xs text-slate-400">{pkg.description}</p>
                      </div>
                    </div>
                    <span className="font-mono-num hidden shrink-0 text-[11px] text-slate-500 md:inline">
                      v{pkg.version}
                    </span>
                  </label>
                );
              })}
            </div>
          )}
        </section>
      )}

      {/* Tab 3: Startup Apps */}
      {subTab === "startup" && (
        <section className="surface-card overflow-hidden rounded-2xl">
          {report.debloat.startupItems.length === 0 ? (
            <p className="py-10 text-center text-xs text-slate-400">
              No Registry Run startup entries detected.
            </p>
          ) : (
            <div className="divide-y divide-white/6">
              {report.debloat.startupItems.map((item) => (
                <div
                  key={item.id}
                  className="flex items-center justify-between gap-4 px-5 py-3.5 hover:bg-white/[0.02]"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <span className="text-sm font-medium text-white">{item.name}</span>
                      <span
                        className={`text-[11px] ${
                          item.impact === "High"
                            ? "text-amber-400"
                            : item.impact === "System Security"
                              ? "text-emerald-400"
                              : "text-slate-500"
                        }`}
                      >
                        {item.impact}
                      </span>
                      <span className="text-[11px] text-slate-500">{item.scope}</span>
                    </div>
                    <p
                      className="font-mono-num mt-0.5 truncate text-[11px] text-slate-500"
                      title={item.command}
                    >
                      {item.command}
                    </p>
                  </div>
                  <button
                    role="switch"
                    aria-checked={item.enabled}
                    aria-label={item.name}
                    disabled={isMutating}
                    onClick={() => onToggleStartup(item.id, !item.enabled)}
                    className={`relative h-5 w-9 shrink-0 rounded-full transition disabled:opacity-40 ${
                      item.enabled ? "bg-emerald-500" : "bg-white/15"
                    }`}
                  >
                    <span
                      className={`absolute top-0.5 left-0.5 h-4 w-4 rounded-full bg-white transition-transform ${
                        item.enabled ? "translate-x-4" : "translate-x-0"
                      }`}
                    />
                  </button>
                </div>
              ))}
            </div>
          )}
        </section>
      )}

      {/* Tab 4: Safe Cache Cleanup */}
      {subTab === "cache" && (
        <section className="surface-card overflow-hidden rounded-2xl">
          <div className="flex flex-wrap items-center justify-between gap-3 border-b border-white/6 px-5 py-3.5">
            <span className="text-xs text-slate-400">
              Safe temp &amp; crash dump cleanup:{" "}
              <strong className="font-mono-num text-white">
                {report.debloat.cacheSummary.totalReclaimableMb.toFixed(1)} MB
              </strong>
            </span>
            <button
              disabled={isMutating}
              onClick={() => onCleanCaches(["safe"])}
              className="inline-flex items-center gap-1.5 rounded-lg bg-white px-3.5 py-1.5 text-xs font-semibold text-slate-950 hover:bg-slate-200 disabled:opacity-40"
            >
              <Trash2 className="h-3.5 w-3.5" />
              {dryRun ? "Simulate Safe Clean" : "Clean Safe Caches"}
            </button>
          </div>
          <div className="divide-y divide-white/6">
            {report.debloat.cacheSummary.locations.map((loc) => (
              <div
                key={loc.id}
                className="flex flex-wrap items-center justify-between gap-3 px-5 py-3.5"
              >
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2">
                    <span className="text-sm font-medium text-white">{loc.name}</span>
                    {!loc.safeToClean && (
                      <span className="text-[11px] text-amber-400">Opt-in</span>
                    )}
                    {loc.requiresAdmin && (
                      <span className="text-[11px] text-slate-500">Admin</span>
                    )}
                  </div>
                  <div className="font-mono-num mt-0.5 text-[11px] text-slate-500">
                    {loc.path}
                    {loc.accessDenied ? " · Admin required to scan" : ` · ${loc.fileCount.toLocaleString()} files`}
                  </div>
                  {loc.cautionNote && (
                    <div className="mt-1 flex items-center gap-1.5 text-[11px] text-amber-300/90">
                      <AlertTriangle className="h-3 w-3 shrink-0" />
                      {loc.cautionNote}
                    </div>
                  )}
                </div>
                <div className="flex items-center gap-3">
                  <span className="font-mono-num text-xs font-medium text-slate-200">
                    {loc.accessDenied ? "Admin" : `${loc.sizeMb.toFixed(1)} MB`}
                  </span>
                  <button
                    disabled={isMutating || (!loc.accessDenied && loc.sizeMb <= 0)}
                    onClick={() => onCleanCaches([loc.id])}
                    className="rounded-lg border border-white/10 bg-white/[0.04] px-3 py-1.5 text-xs font-medium text-slate-200 hover:bg-white/10 disabled:opacity-35"
                  >
                    Clean
                  </button>
                </div>
              </div>
            ))}
          </div>
        </section>
      )}
    </div>
  );
};
