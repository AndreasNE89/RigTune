import React, { useState } from "react";
import { Download, FolderOpen, RotateCcw } from "lucide-react";
import type { AuditLogEntry, BackupSnapshot, SystemScanReport } from "@/types/system";

interface SafetyPageProps {
  report: SystemScanReport;
  dryRun: boolean;
  onToggleDryRun: (next: boolean) => void;
  backups: BackupSnapshot[];
  auditLog: AuditLogEntry[];
  isMutating: boolean;
  onCreateRestorePoint: () => void;
  onRollback: (snapshotId: string) => void;
  onExportMarkdown: () => void;
  onExportJson: () => void;
  onOpenBackupFolder: () => void;
}

export const SafetyPage: React.FC<SafetyPageProps> = ({
  report,
  dryRun,
  onToggleDryRun,
  backups,
  auditLog,
  isMutating,
  onCreateRestorePoint,
  onRollback,
  onExportMarkdown,
  onExportJson,
  onOpenBackupFolder,
}) => {
  const [expandedSnap, setExpandedSnap] = useState<string | null>(null);

  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-lg font-semibold text-white">Safety &amp; Rollback</h1>
        <p className="text-xs text-slate-500">
          Every registry and power-plan change captures a reversible JSON snapshot before writing
        </p>
      </div>

      {/* Clean Settings List */}
      <section className="surface-card divide-y divide-white/6 rounded-2xl">
        <div className="flex items-center justify-between gap-4 px-5 py-4">
          <div>
            <div className="text-sm font-medium text-white">Dry-Run Simulation Mode</div>
            <div className="text-xs text-slate-400">
              Preview exact actions without modifying Windows Registry, power plans, or files
            </div>
          </div>
          <button
            role="switch"
            aria-checked={dryRun}
            aria-label="Dry-Run Simulation Mode"
            onClick={() => onToggleDryRun(!dryRun)}
            className={`relative h-5 w-9 shrink-0 rounded-full transition ${
              dryRun ? "bg-sky-400" : "bg-white/15"
            }`}
          >
            <span
              className={`absolute top-0.5 left-0.5 h-4 w-4 rounded-full bg-white transition-transform ${
                dryRun ? "translate-x-4" : "translate-x-0"
              }`}
            />
          </button>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-4 px-5 py-4">
          <div>
            <div className="text-sm font-medium text-white">Windows System Restore Point</div>
            <div className="text-xs text-slate-400">
              Create a native OS checkpoint before applying system or driver updates
            </div>
          </div>
          <button
            disabled={isMutating}
            onClick={onCreateRestorePoint}
            className="rounded-lg bg-white px-3.5 py-1.5 text-xs font-semibold text-slate-950 hover:bg-slate-200 disabled:opacity-40"
          >
            {dryRun ? "Simulate Restore Point" : "Create Checkpoint"}
          </button>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-4 px-5 py-4">
          <div className="min-w-0">
            <div className="text-sm font-medium text-white">Backup Storage Location</div>
            <div className="font-mono-num mt-0.5 truncate text-xs text-slate-500">
              {report.backupDir}
            </div>
          </div>
          <div className="flex items-center gap-2">
            <button
              onClick={onOpenBackupFolder}
              className="inline-flex items-center gap-1.5 rounded-lg border border-white/10 bg-white/[0.03] px-3 py-1.5 text-xs font-medium text-slate-200 hover:bg-white/10"
            >
              <FolderOpen className="h-3.5 w-3.5" />
              Open Folder
            </button>
            <button
              onClick={onExportMarkdown}
              className="inline-flex items-center gap-1.5 rounded-lg border border-white/10 bg-white/[0.03] px-3 py-1.5 text-xs font-medium text-slate-200 hover:bg-white/10"
            >
              <Download className="h-3.5 w-3.5" />
              Markdown
            </button>
            <button
              onClick={onExportJson}
              className="inline-flex items-center gap-1.5 rounded-lg border border-white/10 bg-white/[0.03] px-3 py-1.5 text-xs font-medium text-slate-200 hover:bg-white/10"
            >
              <Download className="h-3.5 w-3.5" />
              JSON
            </button>
          </div>
        </div>
      </section>

      {/* Rollback Snapshots */}
      <section className="surface-card overflow-hidden rounded-2xl">
        <div className="border-b border-white/6 px-5 py-3.5">
          <h2 className="text-sm font-medium text-white">Rollback Snapshots ({backups.length})</h2>
        </div>

        {backups.length === 0 ? (
          <p className="py-10 text-center text-xs text-slate-500">
            No snapshots yet. One is saved automatically before any tweak or power-plan change.
          </p>
        ) : (
          <div className="divide-y divide-white/6">
            {backups.map((snap) => {
              const isOpen = expandedSnap === snap.id;
              return (
                <div key={snap.id} className="px-5 py-3.5">
                  <div className="flex flex-wrap items-center justify-between gap-3">
                    <div>
                      <div className="text-sm font-medium text-white">{snap.label}</div>
                      <div className="font-mono-num mt-0.5 text-[11px] text-slate-500">
                        {snap.id} · {new Date(snap.createdAt).toLocaleString()} ·{" "}
                        {snap.registryEntries.length} key(s)
                        {snap.previousPowerPlanGuid ? " + power plan" : ""}
                      </div>
                    </div>
                    <div className="flex items-center gap-2">
                      <button
                        onClick={() => setExpandedSnap(isOpen ? null : snap.id)}
                        className="rounded-lg border border-white/10 bg-white/[0.03] px-3 py-1.5 text-xs text-slate-300 hover:bg-white/10"
                      >
                        {isOpen ? "Hide" : "Inspect"}
                      </button>
                      <button
                        disabled={isMutating}
                        onClick={() => onRollback(snap.id)}
                        className="inline-flex items-center gap-1.5 rounded-lg bg-amber-400 px-3 py-1.5 text-xs font-semibold text-slate-950 hover:bg-amber-300 disabled:opacity-40"
                      >
                        <RotateCcw className="h-3.5 w-3.5" />
                        {dryRun ? "Simulate" : "Rollback"}
                      </button>
                    </div>
                  </div>
                  {isOpen && (
                    <div className="font-mono-num mt-3 space-y-1 rounded-xl bg-[#0A0B0E] p-3 text-[11px] text-slate-300">
                      {snap.registryEntries.map((r, i) => (
                        <div key={i} className="break-all">
                          {r.hive}\{r.subkey}\{r.valueName} →{" "}
                          {r.existed ? String(r.dwordValue ?? r.stringValue ?? "") : "(delete)"}
                        </div>
                      ))}
                      {snap.previousPowerPlanGuid && (
                        <div>Power Plan → {snap.previousPowerPlanGuid}</div>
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
      <section className="surface-card overflow-hidden rounded-2xl">
        <div className="border-b border-white/6 px-5 py-3.5">
          <h2 className="text-sm font-medium text-white">Audit Log</h2>
        </div>
        {auditLog.length === 0 ? (
          <p className="py-8 text-center text-xs text-slate-500">No actions recorded yet.</p>
        ) : (
          <div className="max-h-60 divide-y divide-white/5 overflow-y-auto">
            {auditLog.map((e, i) => (
              <div
                key={i}
                className="flex flex-wrap items-center justify-between gap-2 px-5 py-2.5 text-xs"
              >
                <div className="flex items-center gap-2.5">
                  <span
                    className={`h-1.5 w-1.5 shrink-0 rounded-full ${
                      e.success ? "bg-emerald-400" : "bg-rose-400"
                    }`}
                  />
                  <span className="font-mono-num text-[11px] text-slate-400">{e.action}</span>
                  {e.dryRun && <span className="text-[10px] font-medium text-sky-400">DRY RUN</span>}
                  <span className="text-slate-200">{e.summary}</span>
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
