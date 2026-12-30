import React, { useState } from "react";
import {
  CheckCircle2,
  Download,
  FileText,
  FlaskConical,
  History,
  RotateCcw,
  ShieldCheck,
  ShieldPlus,
} from "lucide-react";
import type { AuditLogEntry, BackupSnapshot, SystemScanReport } from "@/types/system";

interface SafetyPageProps {
  report: SystemScanReport;
  dryRun: boolean;
  onToggleDryRun: (next: boolean) => void;
  backups: BackupSnapshot[];
  auditLog: AuditLogEntry[];
  busyKey: string | null;
  onCreateRestorePoint: () => void;
  onRollback: (snapshotId: string) => void;
  onExportMarkdown: () => void;
  onExportJson: () => void;
}

export const SafetyPage: React.FC<SafetyPageProps> = ({
  report,
  dryRun,
  onToggleDryRun,
  backups,
  auditLog,
  busyKey,
  onCreateRestorePoint,
  onRollback,
  onExportMarkdown,
  onExportJson,
}) => {
  const [expandedSnap, setExpandedSnap] = useState<string | null>(null);

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-xl font-bold text-white">Safety, Backups &amp; Audit Trail</h1>
        <p className="text-xs text-slate-400">
          Every registry and power-plan modification saves an automatic rollback snapshot in{" "}
          <span className="font-mono-num text-slate-300">%LOCALAPPDATA%\RigTune\backups</span>
        </p>
      </div>

      {/* Controls row */}
      <section className="grid grid-cols-1 gap-4 lg:grid-cols-3">
        {/* Dry-Run Toggle */}
        <div className="glass-card flex flex-col justify-between rounded-2xl p-5">
          <div>
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2 text-cyan-300">
                <FlaskConical className="h-4 w-4" />
                <span className="text-xs font-semibold uppercase tracking-wider">Simulation Mode</span>
              </div>
              <button
                role="switch"
                aria-checked={dryRun}
                onClick={() => onToggleDryRun(!dryRun)}
                className={`relative h-6 w-11 rounded-full transition ${
                  dryRun ? "bg-cyan-500" : "bg-slate-700"
                }`}
              >
                <span
                  className={`absolute top-0.5 left-0.5 h-5 w-5 rounded-full bg-white transition-transform ${
                    dryRun ? "translate-x-5" : "translate-x-0"
                  }`}
                />
              </button>
            </div>
            <h3 className="mt-2 text-sm font-semibold text-white">Dry-Run Preview Mode</h3>
            <p className="mt-1 text-xs text-slate-400">
              When ON, every tweak, display change, and cleanup logs exact actions without touching Windows Registry or files.
            </p>
          </div>
          <div className="mt-3 text-xs font-medium text-cyan-300">
            Status: {dryRun ? "ENABLED (Safe Preview)" : "OFF (Live Changes Active)"}
          </div>
        </div>

        {/* Windows System Restore Point */}
        <div className="glass-card flex flex-col justify-between rounded-2xl p-5">
          <div>
            <div className="flex items-center gap-2 text-emerald-300">
              <ShieldPlus className="h-4 w-4" />
              <span className="text-xs font-semibold uppercase tracking-wider">OS Recovery</span>
            </div>
            <h3 className="mt-2 text-sm font-semibold text-white">Windows System Restore Point</h3>
            <p className="mt-1 text-xs text-slate-400">
              Creates a native Windows Volume Shadow Copy checkpoint before major driver or system tuning.
            </p>
          </div>
          <button
            disabled={busyKey === "restore-point"}
            onClick={onCreateRestorePoint}
            className="mt-4 w-full rounded-lg bg-emerald-500 py-2 text-xs font-semibold text-slate-950 transition hover:bg-emerald-400 disabled:opacity-50"
          >
            {busyKey === "restore-point"
              ? "Creating Checkpoint..."
              : dryRun
                ? "Simulate Restore Point"
                : "Create Restore Point"}
          </button>
        </div>

        {/* Report Export */}
        <div className="glass-card flex flex-col justify-between rounded-2xl p-5">
          <div>
            <div className="flex items-center gap-2 text-violet-300">
              <FileText className="h-4 w-4" />
              <span className="text-xs font-semibold uppercase tracking-wider">Diagnostics Export</span>
            </div>
            <h3 className="mt-2 text-sm font-semibold text-white">Shareable Hardware Report</h3>
            <p className="mt-1 text-xs text-slate-400">
              Export your complete frequency, PCIe, RAM, and driver audit ({report.scores.overall}/100) for GitHub issues or troubleshooting.
            </p>
          </div>
          <div className="mt-4 grid grid-cols-2 gap-2">
            <button
              onClick={onExportMarkdown}
              className="inline-flex items-center justify-center gap-1.5 rounded-lg border border-white/12 bg-white/5 py-2 text-xs font-semibold text-white hover:bg-white/10"
            >
              <Download className="h-3.5 w-3.5" />
              Markdown
            </button>
            <button
              onClick={onExportJson}
              className="inline-flex items-center justify-center gap-1.5 rounded-lg border border-white/12 bg-white/5 py-2 text-xs font-semibold text-white hover:bg-white/10"
            >
              <Download className="h-3.5 w-3.5" />
              JSON
            </button>
          </div>
        </div>
      </section>

      {/* Automatic Rollback Snapshots */}
      <section className="glass-card rounded-2xl p-5">
        <div className="flex items-center gap-2.5 border-b border-white/8 pb-3">
          <ShieldCheck className="h-4 w-4 text-emerald-400" />
          <h2 className="text-sm font-semibold text-white">
            Automatic Rollback Snapshots ({backups.length})
          </h2>
        </div>

        {backups.length === 0 ? (
          <p className="py-8 text-center text-xs text-slate-400">
            No rollback snapshots yet. One will be automatically created the first time you apply any tweak or power-plan change.
          </p>
        ) : (
          <div className="mt-3 space-y-2.5">
            {backups.map((snap) => {
              const isOpen = expandedSnap === snap.id;
              return (
                <div key={snap.id} className="rounded-xl border border-white/8 bg-white/[0.02] p-3.5">
                  <div className="flex flex-wrap items-center justify-between gap-3">
                    <div>
                      <div className="text-sm font-semibold text-white">{snap.label}</div>
                      <div className="font-mono-num mt-0.5 text-[11px] text-slate-400">
                        {snap.id} &middot; {new Date(snap.createdAt).toLocaleString()} &middot;{" "}
                        {snap.registryEntries.length} registry value(s)
                        {snap.previousPowerPlanGuid ? " + power plan" : ""}
                      </div>
                    </div>
                    <div className="flex items-center gap-2">
                      <button
                        onClick={() => setExpandedSnap(isOpen ? null : snap.id)}
                        className="rounded-lg border border-white/10 bg-white/5 px-3 py-1.5 text-xs text-slate-300 hover:bg-white/10"
                      >
                        {isOpen ? "Hide Diff" : "Inspect"}
                      </button>
                      <button
                        disabled={busyKey === `rollback-${snap.id}`}
                        onClick={() => onRollback(snap.id)}
                        className="inline-flex items-center gap-1.5 rounded-lg bg-amber-500 px-3 py-1.5 text-xs font-semibold text-slate-950 hover:bg-amber-400 disabled:opacity-50"
                      >
                        <RotateCcw className="h-3.5 w-3.5" />
                        {dryRun ? "Simulate Rollback" : "Rollback"}
                      </button>
                    </div>
                  </div>
                  {isOpen && (
                    <div className="font-mono-num mt-3 space-y-1 rounded-lg bg-[#07090F] p-3 text-[11px] text-slate-300">
                      {snap.registryEntries.map((r, i) => (
                        <div key={i} className="break-all">
                          {r.hive}\{r.subkey}\{r.valueName} &rarr;{" "}
                          {r.existed
                            ? String(r.dwordValue ?? r.stringValue ?? "")
                            : "(did not exist — will delete)"}
                        </div>
                      ))}
                      {snap.previousPowerPlanGuid && (
                        <div>Power Plan GUID &rarr; {snap.previousPowerPlanGuid}</div>
                      )}
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        )}
      </section>

      {/* Audit Log */}
      <section className="glass-card rounded-2xl p-5">
        <div className="flex items-center gap-2.5 border-b border-white/8 pb-3">
          <History className="h-4 w-4 text-cyan-400" />
          <h2 className="text-sm font-semibold text-white">Action Audit Trail</h2>
        </div>

        {auditLog.length === 0 ? (
          <p className="py-6 text-center text-xs text-slate-400">No actions recorded yet.</p>
        ) : (
          <div className="mt-3 max-h-64 space-y-1.5 overflow-y-auto pr-1">
            {auditLog.map((e, i) => (
              <div
                key={i}
                className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-white/6 bg-white/[0.015] px-3 py-2 text-xs"
              >
                <div className="flex items-center gap-2">
                  <CheckCircle2
                    className={`h-3.5 w-3.5 shrink-0 ${e.success ? "text-emerald-400" : "text-rose-400"}`}
                  />
                  <span className="font-mono-num text-[11px] text-cyan-300">{e.action}</span>
                  {e.dryRun && (
                    <span className="rounded bg-cyan-500/15 px-1.5 py-0.5 text-[10px] font-semibold text-cyan-300">
                      DRY RUN
                    </span>
                  )}
                  <span className="text-slate-300">{e.summary}</span>
                </div>
                <span className="font-mono-num text-[10px] text-slate-500">
                  {new Date(e.timestamp).toLocaleString()}
                </span>
              </div>
            ))}
          </div>
        )}
      </section>
    </div>
  );
};
