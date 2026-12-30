import React, { useMemo, useState } from "react";
import {
  Activity,
  ExternalLink,
  Eye,
  HardDrive,
  Lock,
  RefreshCw,
  Search,
  Server,
  Trash2,
} from "lucide-react";
import { RiskBadge } from "@/components/StatusBadge";
import { formatDiskSize } from "@/lib/api";
import type { BloatFinderReport, InstalledSoftwareItem, SoftwareSource } from "@/types/system";

interface BloatFinderPageProps {
  report: BloatFinderReport;
  dryRun: boolean;
  isMutating: boolean;
  scanning: boolean;
  onRescanSoftware: () => void;
  onUninstallSoftware: (item: InstalledSoftwareItem) => void;
  onRemoveStoreBatch: (packageFullNames: string[]) => void;
  onInspectCommand: (title: string, command: string) => void;
  onOpenWindowsAppsSettings: () => void;
}

type ViewFilter = "bloat" | "heavy" | "largest" | "all";
type SourceFilter = "all" | SoftwareSource;
type SortBy = "score" | "size" | "ram" | "name";

function scoreBadgeTone(score: number): string {
  if (score >= 70) return "border-rose-500/30 bg-rose-500/10 text-rose-300";
  if (score >= 45) return "border-amber-500/30 bg-amber-500/10 text-amber-300";
  if (score >= 20) return "border-sky-500/30 bg-sky-500/10 text-sky-300";
  return "border-white/8 bg-white/[0.03] text-slate-400";
}

function buildInspectDetails(item: InstalledSoftwareItem): string {
  const lines: string[] = [
    `Name: ${item.name}${item.version ? ` (${item.version})` : ""}`,
    `Publisher: ${item.publisher}`,
    `Source: ${item.source === "win32" ? `Win32 (${item.scope})` : "Microsoft Store (AppX)"}`,
    `Bloat Score: ${item.bloatScore}/100 (${item.classification})`,
  ];
  if (item.installLocation) {
    lines.push(`Install Dir: ${item.installLocation}`);
  }
  if (item.runningServices.length > 0) {
    lines.push(`Running Services: ${item.runningServices.join(", ")}`);
  }
  if (item.startupEntries.length > 0) {
    lines.push(`Startup Entries: ${item.startupEntries.join(", ")}`);
  }
  lines.push(
    `Uninstall Command: ${item.uninstallCommand ?? "(No standalone UninstallString — use Windows Settings -> Installed Apps)"}`,
  );
  return lines.join("\n");
}

export const BloatFinderPage: React.FC<BloatFinderPageProps> = ({
  report,
  dryRun,
  isMutating,
  scanning,
  onRescanSoftware,
  onUninstallSoftware,
  onRemoveStoreBatch,
  onInspectCommand,
  onOpenWindowsAppsSettings,
}) => {
  const [view, setView] = useState<ViewFilter>("bloat");
  const [sourceFilter, setSourceFilter] = useState<SourceFilter>("all");
  const [sortBy, setSortBy] = useState<SortBy>("score");
  const [search, setSearch] = useState("");
  const [selectedStore, setSelectedStore] = useState<Set<string>>(new Set());

  const safeStorePackages = useMemo(
    () =>
      report.items.filter(
        (i) =>
          i.source === "store" &&
          i.classification === "bloat" &&
          i.risk === "safe" &&
          !i.protected,
      ),
    [report.items],
  );

  const visibleItems = useMemo(() => {
    const q = search.trim().toLowerCase();
    let list = report.items.filter((item) => {
      if (sourceFilter !== "all" && item.source !== sourceFilter) return false;
      if (view === "bloat" && item.classification !== "bloat") return false;
      if (view === "heavy" && item.classification !== "heavyBackground") return false;
      if (view === "largest" && item.estimatedSizeMb <= 0) return false;
      if (!q) return true;
      return (
        item.name.toLowerCase().includes(q) ||
        item.publisher.toLowerCase().includes(q) ||
        item.category.toLowerCase().includes(q) ||
        item.reasons.some((r) => r.toLowerCase().includes(q)) ||
        item.runningServices.some((s) => s.toLowerCase().includes(q))
      );
    });

    const effectiveSort: SortBy = view === "largest" && sortBy === "score" ? "size" : sortBy;
    list = [...list].sort((a, b) => {
      switch (effectiveSort) {
        case "size":
          return b.estimatedSizeMb - a.estimatedSizeMb || b.bloatScore - a.bloatScore;
        case "ram":
          return b.runningRamMb - a.runningRamMb || b.runningServices.length - a.runningServices.length;
        case "name":
          return a.name.localeCompare(b.name);
        case "score":
        default:
          return b.bloatScore - a.bloatScore || b.runningRamMb - a.runningRamMb || b.estimatedSizeMb - a.estimatedSizeMb;
      }
    });

    return list;
  }, [report.items, view, sourceFilter, sortBy, search]);

  const validSelectedStore = useMemo(() => {
    const validIds = new Set(safeStorePackages.map((p) => p.id));
    return new Set(Array.from(selectedStore).filter((id) => validIds.has(id)));
  }, [selectedStore, safeStorePackages]);

  const toggleStoreSelect = (id: string) => {
    setSelectedStore((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const selectAllSafeStore = () => {
    if (validSelectedStore.size === safeStorePackages.length) {
      setSelectedStore(new Set());
    } else {
      setSelectedStore(new Set(safeStorePackages.map((p) => p.id)));
    }
  };

  const removeSelectedStore = () => {
    const fullNames = Array.from(validSelectedStore)
      .filter((id) => id.startsWith("store:"))
      .map((id) => id.slice("store:".length));
    if (fullNames.length > 0) {
      onRemoveStoreBatch(fullNames);
      setSelectedStore(new Set());
    }
  };

  return (
    <div className="space-y-5">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-lg font-semibold text-white">Bloat Software Finder</h1>
          <p className="text-xs text-slate-500">
            Scans all Win32 desktop &amp; Microsoft Store apps · Correlates running services, RAM, startup hooks &amp; disk size
          </p>
        </div>

        <button
          disabled={scanning || isMutating}
          onClick={onRescanSoftware}
          className="inline-flex items-center gap-1.5 rounded-lg border border-white/10 bg-white/[0.04] px-3 py-1.5 text-xs font-medium text-slate-200 transition hover:bg-white/10 hover:text-white disabled:opacity-40"
        >
          <RefreshCw className={`h-3.5 w-3.5 ${scanning ? "animate-spin" : ""}`} />
          {scanning ? "Scanning Software..." : "Rescan Software"}
        </button>
      </div>

      {/* 4 Quiet Summary Tiles */}
      <section className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <button
          onClick={() => setView("bloat")}
          className="surface-card-interactive rounded-xl p-4 text-left"
        >
          <div className="text-xs text-slate-400">Detected Bloat</div>
          <div
            className={`font-mono-num mt-1.5 text-xl font-semibold ${
              report.bloatCount > 0 ? "text-amber-400" : "text-emerald-400"
            }`}
          >
            {report.bloatCount}
          </div>
          <div className="mt-0.5 text-[11px] text-slate-500">OEM, trialware, PUP &amp; Store</div>
        </button>

        <button
          onClick={() => setView("heavy")}
          className="surface-card-interactive rounded-xl p-4 text-left"
        >
          <div className="text-xs text-slate-400">Heavy Background</div>
          <div className="font-mono-num mt-1.5 text-xl font-semibold text-sky-400">
            {report.heavyBackgroundCount}
          </div>
          <div className="mt-0.5 text-[11px] text-slate-500">Active services or auto-start</div>
        </button>

        <button
          onClick={() => {
            setView("largest");
            setSortBy("size");
          }}
          className="surface-card-interactive rounded-xl p-4 text-left"
        >
          <div className="text-xs text-slate-400">Bloat Disk Footprint</div>
          <div className="font-mono-num mt-1.5 text-xl font-semibold text-white">
            {report.reclaimableBloatMb > 0 ? formatDiskSize(report.reclaimableBloatMb) : "0 MB"}
          </div>
          <div className="mt-0.5 text-[11px] text-slate-500">
            Across {report.totalInstalled} installed apps
          </div>
        </button>

        <button
          onClick={() => {
            setView("all");
            setSortBy("ram");
          }}
          className="surface-card-interactive rounded-xl p-4 text-left"
        >
          <div className="text-xs text-slate-400">Flagged Background RAM</div>
          <div className="font-mono-num mt-1.5 text-xl font-semibold text-white">
            {report.bloatBackgroundRamMb > 0 ? formatDiskSize(report.bloatBackgroundRamMb) : "0 MB"}
          </div>
          <div className="mt-0.5 text-[11px] text-slate-500">Live working set memory</div>
        </button>
      </section>

      {/* Main Filter + List Surface */}
      <section className="surface-card overflow-hidden rounded-2xl">
        {/* Controls Row */}
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-white/6 px-5 py-3.5">
          {/* View Tabs */}
          <div className="inline-flex rounded-lg border border-white/8 bg-[#0A0B0E] p-0.5">
            {[
              { id: "bloat" as ViewFilter, label: `Bloat (${report.bloatCount})` },
              { id: "heavy" as ViewFilter, label: `Background (${report.heavyBackgroundCount})` },
              { id: "largest" as ViewFilter, label: "Largest" },
              { id: "all" as ViewFilter, label: `All (${report.totalInstalled})` },
            ].map((t) => (
              <button
                key={t.id}
                onClick={() => setView(t.id)}
                className={`rounded-md px-3 py-1 text-xs font-medium transition ${
                  view === t.id ? "bg-white/10 text-white" : "text-slate-400 hover:text-slate-200"
                }`}
              >
                {t.label}
              </button>
            ))}
          </div>

          {/* Search + Source + Sort */}
          <div className="flex flex-wrap items-center gap-2">
            <div className="relative w-56">
              <Search className="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-slate-500" />
              <input
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder="Search app, publisher, service..."
                className="w-full rounded-lg border border-white/8 bg-[#0A0B0E] py-1.5 pr-3 pl-8 text-xs text-white placeholder-slate-500 focus:border-white/25 focus:outline-none"
              />
            </div>

            <div className="inline-flex rounded-lg border border-white/8 bg-[#0A0B0E] p-0.5">
              {(["all", "win32", "store"] as SourceFilter[]).map((src) => (
                <button
                  key={src}
                  onClick={() => setSourceFilter(src)}
                  className={`rounded-md px-2.5 py-1 text-[11px] font-medium transition ${
                    sourceFilter === src
                      ? "bg-white/10 text-white"
                      : "text-slate-400 hover:text-slate-200"
                  }`}
                >
                  {src === "all" ? "All" : src === "win32" ? "Win32" : "Store"}
                </button>
              ))}
            </div>

            <select
              aria-label="Sort installed software"
              value={sortBy}
              onChange={(e) => setSortBy(e.target.value as SortBy)}
              className="rounded-lg border border-white/8 bg-[#0A0B0E] px-2.5 py-1.5 text-xs text-slate-300 focus:border-white/25 focus:outline-none"
            >
              <option value="score">Sort: Bloat Score</option>
              <option value="size">Sort: Disk Size</option>
              <option value="ram">Sort: Live RAM</option>
              <option value="name">Sort: Name</option>
            </select>
          </div>
        </div>

        {/* Safe Store Bulk Removal Bar */}
        {safeStorePackages.length > 0 && (view === "bloat" || view === "all") && (
          <div className="flex flex-wrap items-center justify-between gap-2 border-b border-white/6 bg-white/[0.015] px-5 py-2.5">
            <span className="text-xs text-slate-400">
              {safeStorePackages.length} safe Microsoft Store package{safeStorePackages.length === 1 ? "" : "s"} can be batch-removed cleanly (reinstallable anytime).
            </span>
            <div className="flex items-center gap-2">
              <button
                onClick={selectAllSafeStore}
                className="rounded-lg border border-white/10 bg-white/[0.03] px-2.5 py-1 text-[11px] font-medium text-slate-300 hover:bg-white/10"
              >
                {validSelectedStore.size === safeStorePackages.length
                  ? "Clear Selection"
                  : `Select Safe Store (${safeStorePackages.length})`}
              </button>
              {validSelectedStore.size > 0 && (
                <button
                  disabled={isMutating}
                  onClick={removeSelectedStore}
                  className="inline-flex items-center gap-1.5 rounded-lg bg-rose-500 px-3 py-1 text-[11px] font-semibold text-white transition hover:bg-rose-400 disabled:opacity-40"
                >
                  <Trash2 className="h-3 w-3" />
                  {dryRun
                    ? `Simulate (${validSelectedStore.size})`
                    : `Remove (${validSelectedStore.size})`}
                </button>
              )}
            </div>
          </div>
        )}

        {/* Software Inventory Rows */}
        {visibleItems.length === 0 ? (
          <div className="py-12 text-center">
            <p className="text-sm font-medium text-slate-300">No matching software found</p>
            <p className="mt-1 text-xs text-slate-500">
              {view === "bloat"
                ? "No known bloatware detected in this view — check Background or All Installed."
                : "Try clearing your search or switching the source filter."}
            </p>
          </div>
        ) : (
          <div className="divide-y divide-white/6">
            {visibleItems.map((item) => {
              const canBulkCheck =
                item.source === "store" &&
                item.classification === "bloat" &&
                item.risk === "safe" &&
                !item.protected;
              const checked = validSelectedStore.has(item.id);

              return (
                <div
                  key={item.id}
                  className="flex flex-col justify-between gap-4 px-5 py-4 transition hover:bg-white/[0.02] md:flex-row md:items-center"
                >
                  <div className="flex min-w-0 flex-1 items-start gap-3">
                    {canBulkCheck ? (
                      <input
                        type="checkbox"
                        aria-label={`Select ${item.name}`}
                        checked={checked}
                        onChange={() => toggleStoreSelect(item.id)}
                        className="mt-1 h-4 w-4 shrink-0 rounded accent-rose-500"
                      />
                    ) : null}

                    <div className="min-w-0 flex-1">
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="text-sm font-medium text-white">{item.name}</span>
                        {item.version && (
                          <span className="font-mono-num text-[11px] text-slate-500">
                            v{item.version}
                          </span>
                        )}
                        <span className="rounded border border-white/10 bg-white/[0.03] px-1.5 py-0.5 text-[10px] font-medium uppercase text-slate-400">
                          {item.source === "win32" ? "Win32" : "Store"}
                        </span>
                        <span className="text-[11px] text-slate-400">{item.category}</span>
                        {!item.protected && item.classification !== "normal" && (
                          <RiskBadge risk={item.risk} />
                        )}
                      </div>

                      {/* Metadata & Live Footprint Line */}
                      <div className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-[11px] text-slate-500">
                        <span>{item.publisher}</span>
                        {item.estimatedSizeMb > 0 && (
                          <span className="font-mono-num inline-flex items-center gap-1 text-slate-400">
                            <HardDrive className="h-3 w-3 text-slate-500" />
                            {formatDiskSize(item.estimatedSizeMb)}
                          </span>
                        )}
                        {item.runningServices.length > 0 && (
                          <span
                            className="font-mono-num inline-flex items-center gap-1 text-amber-300/90"
                            title={item.runningServices.join(", ")}
                          >
                            <Server className="h-3 w-3" />
                            {item.runningServices.length} svc
                          </span>
                        )}
                        {item.runningRamMb > 0 && (
                          <span className="font-mono-num inline-flex items-center gap-1 text-sky-300/90">
                            <Activity className="h-3 w-3" />
                            {Math.round(item.runningRamMb)} MB RAM
                          </span>
                        )}
                        {item.startupEntries.length > 0 && (
                          <span className="text-amber-300/90">Auto-start</span>
                        )}
                      </div>

                      {/* Explicit Why Flagged Chips */}
                      {item.reasons.length > 0 && (
                        <div className="mt-2 flex flex-wrap gap-1.5">
                          {item.reasons.map((reason, idx) => (
                            <span
                              key={idx}
                              className="rounded-md border border-white/6 bg-white/[0.03] px-2 py-0.5 text-[11px] text-slate-300"
                            >
                              {reason}
                            </span>
                          ))}
                        </div>
                      )}

                      <p className="mt-1.5 text-xs text-slate-400">{item.description}</p>
                    </div>
                  </div>

                  {/* Right Actions */}
                  <div className="flex shrink-0 items-center gap-2 self-end md:self-center">
                    {!item.protected && item.bloatScore > 0 && (
                      <div
                        className={`font-mono-num rounded-lg border px-2 py-1 text-xs font-semibold ${scoreBadgeTone(item.bloatScore)}`}
                        title="Transparent bloat score (0–100) from signature + running services + RAM + startup + disk size"
                      >
                        {item.bloatScore}
                      </div>
                    )}

                    <button
                      onClick={() => onInspectCommand(item.name, buildInspectDetails(item))}
                      className="rounded-lg p-1.5 text-slate-400 transition hover:bg-white/8 hover:text-white"
                      title="Inspect uninstall command & linked services"
                      aria-label={`Inspect ${item.name}`}
                    >
                      <Eye className="h-4 w-4" />
                    </button>

                    {item.protected ? (
                      <span className="inline-flex items-center gap-1 rounded-lg border border-white/8 bg-white/[0.02] px-2.5 py-1.5 text-[11px] font-medium text-slate-500">
                        <Lock className="h-3 w-3" />
                        Protected
                      </span>
                    ) : item.uninstallCommand ? (
                      <button
                        disabled={isMutating}
                        onClick={() => onUninstallSoftware(item)}
                        className={`rounded-lg px-3 py-1.5 text-xs font-semibold transition disabled:opacity-40 ${
                          item.classification === "bloat"
                            ? "bg-white text-slate-950 hover:bg-slate-200"
                            : "border border-white/10 bg-white/[0.04] text-slate-200 hover:bg-white/10"
                        }`}
                      >
                        {dryRun ? "Simulate" : "Uninstall"}
                      </button>
                    ) : (
                      <button
                        onClick={onOpenWindowsAppsSettings}
                        className="inline-flex items-center gap-1 rounded-lg border border-white/10 bg-white/[0.03] px-2.5 py-1.5 text-xs font-medium text-slate-300 hover:bg-white/10"
                      >
                        Apps Settings
                        <ExternalLink className="h-3 w-3" />
                      </button>
                    )}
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
