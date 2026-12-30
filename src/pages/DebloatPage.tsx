import React, { useMemo, useState } from "react";
import {
  CheckSquare,
  Eye,
  Flame,
  PackageMinus,
  Power,
  Shield,
  SlidersHorizontal,
  Sparkles,
  Trash2,
} from "lucide-react";
import { RiskBadge } from "@/components/StatusBadge";
import type { SystemScanReport } from "@/types/system";

interface DebloatPageProps {
  report: SystemScanReport;
  dryRun: boolean;
  busyKey: string | null;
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
  busyKey,
  onApplyPreset,
  onToggleTweak,
  onRemoveAppx,
  onToggleStartup,
  onCleanCaches,
  onInspectCommand,
}) => {
  const [subTab, setSubTab] = useState<DebloatSubTab>("tweaks");
  const [categoryFilter, setCategoryFilter] = useState("All");
  const [selectedAppx, setSelectedAppx] = useState<Set<string>>(new Set());

  const filteredTweaks = useMemo(() => {
    if (categoryFilter === "All") return report.debloat.tweaks;
    return report.debloat.tweaks.filter((t) => t.category === categoryFilter);
  }, [report.debloat.tweaks, categoryFilter]);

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
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-xl font-bold text-white">Windows Debloat, Privacy &amp; Cleanup</h1>
          <p className="text-xs text-slate-400">
            Transparent, reversible tweaks with automatic JSON rollback snapshots — Microsoft Store, Defender, and core apps are strictly protected
          </p>
        </div>
        {dryRun && (
          <span className="rounded-lg border border-cyan-500/35 bg-cyan-500/12 px-3 py-1 text-xs font-semibold text-cyan-200">
            Dry-Run Active: Changes Simulated Only
          </span>
        )}
      </div>

      {/* One-Click Presets */}
      <section className="grid grid-cols-1 gap-3 md:grid-cols-3">
        <div className="glass-card glass-card-hover flex flex-col justify-between rounded-xl p-4">
          <div>
            <div className="flex items-center gap-2 text-emerald-300">
              <Sparkles className="h-4 w-4" />
              <span className="text-xs font-semibold uppercase tracking-wider">Preset</span>
            </div>
            <h3 className="mt-1 text-sm font-semibold text-white">Recommended Safe</h3>
            <p className="mt-1 text-xs text-slate-400">
              Disables Windows ads, Bing Start search, advertising ID, widgets clutter, and ensures Game Mode is ON. Zero breakage risk.
            </p>
          </div>
          <button
            disabled={busyKey === "preset-recommended"}
            onClick={() => onApplyPreset("recommended")}
            className="mt-4 w-full rounded-lg bg-emerald-500 py-2 text-xs font-semibold text-slate-950 transition hover:bg-emerald-400 disabled:opacity-50"
          >
            {dryRun ? "Simulate Recommended Preset" : "Apply Recommended Safe"}
          </button>
        </div>

        <div className="glass-card glass-card-hover flex flex-col justify-between rounded-xl p-4">
          <div>
            <div className="flex items-center gap-2 text-cyan-300">
              <Flame className="h-4 w-4" />
              <span className="text-xs font-semibold uppercase tracking-wider">Preset</span>
            </div>
            <h3 className="mt-1 text-sm font-semibold text-white">Gaming &amp; Low Latency</h3>
            <p className="mt-1 text-xs text-slate-400">
              Enables Game Mode &amp; HAGS, disables mouse acceleration (raw 1:1 aim), lowers menu latency, and clears Bing/Widgets noise.
            </p>
          </div>
          <button
            disabled={busyKey === "preset-gaming"}
            onClick={() => onApplyPreset("gaming")}
            className="mt-4 w-full rounded-lg bg-cyan-500 py-2 text-xs font-semibold text-slate-950 transition hover:bg-cyan-400 disabled:opacity-50"
          >
            {dryRun ? "Simulate Gaming Preset" : "Apply Gaming Profile"}
          </button>
        </div>

        <div className="glass-card glass-card-hover flex flex-col justify-between rounded-xl p-4">
          <div>
            <div className="flex items-center gap-2 text-violet-300">
              <Shield className="h-4 w-4" />
              <span className="text-xs font-semibold uppercase tracking-wider">Preset</span>
            </div>
            <h3 className="mt-1 text-sm font-semibold text-white">Privacy Hardened</h3>
            <p className="mt-1 text-xs text-slate-400">
              Minimizes telemetry policies, blocks silent consumer app downloads, disables activity upload, and hides Copilot/ads.
            </p>
          </div>
          <button
            disabled={busyKey === "preset-privacy"}
            onClick={() => onApplyPreset("privacy")}
            className="mt-4 w-full rounded-lg border border-violet-400/40 bg-violet-500/20 py-2 text-xs font-semibold text-violet-200 transition hover:bg-violet-500/30 disabled:opacity-50"
          >
            {dryRun ? "Simulate Privacy Preset" : "Apply Privacy Profile"}
          </button>
        </div>
      </section>

      {/* Sub-tab bar */}
      <div className="flex flex-wrap gap-2 border-b border-white/10 pb-2">
        {[
          {
            id: "tweaks" as DebloatSubTab,
            label: `Privacy & Performance Tweaks (${report.debloat.appliedTweakCount}/${report.debloat.totalTweakCount})`,
            icon: <SlidersHorizontal className="h-3.5 w-3.5" />,
          },
          {
            id: "appx" as DebloatSubTab,
            label: `Bloatware Apps (${report.debloat.appxPackages.length})`,
            icon: <PackageMinus className="h-3.5 w-3.5" />,
          },
          {
            id: "startup" as DebloatSubTab,
            label: `Startup Apps (${report.debloat.startupItems.length})`,
            icon: <Power className="h-3.5 w-3.5" />,
          },
          {
            id: "cache" as DebloatSubTab,
            label: `Cache Cleanup (${report.debloat.cacheSummary.totalReclaimableMb.toFixed(0)} MB)`,
            icon: <Trash2 className="h-3.5 w-3.5" />,
          },
        ].map((tab) => (
          <button
            key={tab.id}
            onClick={() => setSubTab(tab.id)}
            className={`inline-flex items-center gap-2 rounded-xl px-3.5 py-2 text-xs font-semibold transition ${
              subTab === tab.id
                ? "bg-cyan-500/18 text-cyan-200 ring-1 ring-cyan-500/35"
                : "text-slate-400 hover:bg-white/5 hover:text-white"
            }`}
          >
            {tab.icon}
            {tab.label}
          </button>
        ))}
      </div>

      {/* Sub-tab 1: Registry Tweaks */}
      {subTab === "tweaks" && (
        <section className="space-y-3">
          <div className="flex items-center gap-1.5">
            {["All", "Privacy", "Debloat", "Performance"].map((c) => (
              <button
                key={c}
                onClick={() => setCategoryFilter(c)}
                className={`rounded-lg px-3 py-1 text-xs font-medium transition ${
                  categoryFilter === c
                    ? "bg-white/12 text-white"
                    : "bg-white/[0.03] text-slate-400 hover:text-white"
                }`}
              >
                {c}
              </button>
            ))}
          </div>

          <div className="grid grid-cols-1 gap-3 lg:grid-cols-2">
            {filteredTweaks.map((t) => {
              const busy = busyKey === `tweak-${t.id}`;
              return (
                <div
                  key={t.id}
                  className="glass-card flex flex-col justify-between gap-3 rounded-xl p-4"
                >
                  <div>
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div className="flex items-center gap-2">
                        <RiskBadge risk={t.risk} />
                        <span className="rounded bg-white/6 px-2 py-0.5 text-[10px] font-medium text-slate-300">
                          {t.category}
                        </span>
                        {t.requiresAdmin && (
                          <span className="rounded border border-amber-500/30 bg-amber-500/10 px-1.5 py-0.5 text-[10px] font-semibold text-amber-300">
                            Admin
                          </span>
                        )}
                      </div>
                      <span
                        className={`text-[11px] font-semibold ${
                          t.isApplied ? "text-emerald-400" : "text-slate-400"
                        }`}
                      >
                        {t.currentStateLabel}
                      </span>
                    </div>
                    <h3 className="mt-2 text-sm font-semibold text-white">{t.name}</h3>
                    <p className="mt-1 text-xs leading-relaxed text-slate-400">{t.description}</p>
                  </div>

                  <div className="flex items-center justify-between border-t border-white/8 pt-3">
                    <button
                      onClick={() => onInspectCommand(t.name, t.technicalPreview)}
                      className="inline-flex items-center gap-1 text-xs text-slate-400 transition hover:text-cyan-300"
                    >
                      <Eye className="h-3.5 w-3.5" />
                      Inspect Registry
                    </button>
                    <button
                      disabled={busy}
                      onClick={() => onToggleTweak(t.id, !t.isApplied)}
                      className={`rounded-lg px-3.5 py-1.5 text-xs font-semibold transition disabled:opacity-50 ${
                        t.isApplied
                          ? "border border-white/15 bg-white/5 text-slate-200 hover:bg-white/10"
                          : "bg-cyan-500 text-slate-950 hover:bg-cyan-400"
                      }`}
                    >
                      {busy ? "Applying..." : t.isApplied ? "Revert Default" : "Apply Tweak"}
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        </section>
      )}

      {/* Sub-tab 2: Installed Bloatware (Appx) */}
      {subTab === "appx" && (
        <section className="glass-card rounded-2xl p-5">
          <div className="flex flex-wrap items-center justify-between gap-3 border-b border-white/8 pb-4">
            <div>
              <h2 className="text-sm font-semibold text-white">Detected Pre-Installed Windows Apps</h2>
              <p className="text-xs text-slate-400">
                Core system apps (Microsoft Store, Defender, WebView2, Terminal, Calculator, Photos, Codecs) are automatically excluded and blocked from removal.
              </p>
            </div>
            <div className="flex items-center gap-2">
              <button
                onClick={selectAllSafeAppx}
                className="inline-flex items-center gap-1.5 rounded-lg border border-white/12 bg-white/5 px-3 py-1.5 text-xs font-medium text-slate-200 hover:bg-white/10"
              >
                <CheckSquare className="h-3.5 w-3.5" />
                Select All Safe
              </button>
              <button
                disabled={selectedAppx.size === 0 || busyKey === "remove-appx"}
                onClick={() => {
                  onRemoveAppx(Array.from(selectedAppx));
                  setSelectedAppx(new Set());
                }}
                className="inline-flex items-center gap-1.5 rounded-lg bg-rose-500 px-3.5 py-1.5 text-xs font-semibold text-white transition hover:bg-rose-400 disabled:opacity-40"
              >
                <PackageMinus className="h-3.5 w-3.5" />
                {dryRun ? `Simulate Removal (${selectedAppx.size})` : `Remove Selected (${selectedAppx.size})`}
              </button>
            </div>
          </div>

          {report.debloat.appxPackages.length === 0 ? (
            <p className="py-8 text-center text-xs text-emerald-300">
              No curated bloatware packages found installed on this user profile!
            </p>
          ) : (
            <div className="mt-3 space-y-2">
              {report.debloat.appxPackages.map((pkg) => {
                const checked = selectedAppx.has(pkg.packageFullName);
                return (
                  <label
                    key={pkg.packageFullName}
                    className={`flex cursor-pointer items-start justify-between gap-3 rounded-xl border p-3.5 transition ${
                      checked
                        ? "border-rose-500/40 bg-rose-500/8"
                        : "border-white/8 bg-white/[0.02] hover:border-white/15"
                    }`}
                  >
                    <div className="flex items-start gap-3">
                      <input
                        type="checkbox"
                        checked={checked}
                        onChange={() => toggleAppxSelection(pkg.packageFullName)}
                        className="mt-0.5 h-4 w-4 rounded accent-rose-500"
                      />
                      <div>
                        <div className="flex flex-wrap items-center gap-2">
                          <span className="text-sm font-semibold text-white">{pkg.displayName}</span>
                          <RiskBadge risk={pkg.risk} />
                          <span className="rounded bg-white/6 px-2 py-0.5 text-[10px] text-slate-300">
                            {pkg.category}
                          </span>
                        </div>
                        <p className="mt-0.5 text-xs text-slate-400">{pkg.description}</p>
                        <p className="font-mono-num mt-0.5 text-[10px] text-slate-500">{pkg.name} v{pkg.version}</p>
                      </div>
                    </div>
                  </label>
                );
              })}
            </div>
          )}
        </section>
      )}

      {/* Sub-tab 3: Startup Apps */}
      {subTab === "startup" && (
        <section className="glass-card rounded-2xl p-5">
          <div className="border-b border-white/8 pb-3">
            <h2 className="text-sm font-semibold text-white">Windows Login Startup Entries</h2>
            <p className="text-xs text-slate-400">
              Non-destructive toggles using Windows StartupApproved (mirrors Task Manager — nothing is deleted)
            </p>
          </div>
          {report.debloat.startupItems.length === 0 ? (
            <p className="py-8 text-center text-xs text-slate-400">No Registry Run startup entries detected.</p>
          ) : (
            <div className="mt-3 space-y-2">
              {report.debloat.startupItems.map((item) => (
                <div
                  key={item.id}
                  className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-white/8 bg-white/[0.02] p-3.5"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <span className="text-sm font-semibold text-white">{item.name}</span>
                      <span
                        className={`rounded px-1.5 py-0.5 text-[10px] font-semibold ${
                          item.impact === "High"
                            ? "bg-amber-500/15 text-amber-300"
                            : "bg-slate-700/60 text-slate-300"
                        }`}
                      >
                        {item.impact} Impact
                      </span>
                      <span className="text-[11px] text-slate-500">{item.scope}</span>
                    </div>
                    <p className="font-mono-num mt-0.5 truncate text-[11px] text-slate-400" title={item.command}>
                      {item.command}
                    </p>
                  </div>
                  <button
                    disabled={busyKey === `startup-${item.id}`}
                    onClick={() => onToggleStartup(item.id, !item.enabled)}
                    className={`rounded-lg px-3.5 py-1.5 text-xs font-semibold transition ${
                      item.enabled
                        ? "border border-emerald-500/30 bg-emerald-500/15 text-emerald-300 hover:bg-emerald-500/25"
                        : "border border-white/10 bg-white/5 text-slate-400 hover:text-white"
                    }`}
                  >
                    {item.enabled ? "Enabled (Click to Disable)" : "Disabled (Click to Enable)"}
                  </button>
                </div>
              ))}
            </div>
          )}
        </section>
      )}

      {/* Sub-tab 4: Safe Cache Cleanup */}
      {subTab === "cache" && (
        <section className="glass-card rounded-2xl p-5">
          <div className="flex flex-wrap items-center justify-between gap-3 border-b border-white/8 pb-4">
            <div>
              <h2 className="text-sm font-semibold text-white">Temporary &amp; Shader Cache Cleanup</h2>
              <p className="text-xs text-slate-400">
                In-use locked files are safely skipped. Total reclaimable:{" "}
                <strong className="font-mono-num text-cyan-300">
                  {report.debloat.cacheSummary.totalReclaimableMb.toFixed(1)} MB
                </strong>
              </p>
            </div>
            <button
              disabled={busyKey === "clean-cache"}
              onClick={() => onCleanCaches(["safe"])}
              className="inline-flex items-center gap-1.5 rounded-lg bg-cyan-500 px-4 py-2 text-xs font-semibold text-slate-950 hover:bg-cyan-400 disabled:opacity-50"
            >
              <Trash2 className="h-3.5 w-3.5" />
              {dryRun ? "Simulate Cleanup" : "Clean All Safe Caches"}
            </button>
          </div>
          <div className="mt-4 space-y-2.5">
            {report.debloat.cacheSummary.locations.map((loc) => (
              <div
                key={loc.id}
                className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-white/8 bg-white/[0.02] p-3.5"
              >
                <div>
                  <div className="text-sm font-semibold text-white">{loc.name}</div>
                  <div className="font-mono-num text-[11px] text-slate-400">
                    {loc.path} &middot; {loc.fileCount.toLocaleString()} files
                  </div>
                </div>
                <div className="flex items-center gap-3">
                  <span className="font-mono-num text-sm font-bold text-cyan-300">
                    {loc.sizeMb.toFixed(1)} MB
                  </span>
                  <button
                    disabled={busyKey === `clean-${loc.id}` || loc.sizeMb <= 0}
                    onClick={() => onCleanCaches([loc.id])}
                    className="rounded-lg border border-white/12 bg-white/5 px-3 py-1.5 text-xs font-medium text-slate-200 hover:bg-white/10 disabled:opacity-40"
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
