import React from "react";
import { AlertCircle, CheckCircle2, FlaskConical, ShieldAlert, X } from "lucide-react";
import type { ActionResult } from "@/types/system";

interface ActionToastProps {
  result: ActionResult | null;
  onDismiss: () => void;
  onElevate: () => void;
}

export const ActionToast: React.FC<ActionToastProps> = ({ result, onDismiss, onElevate }) => {
  if (!result) return null;

  const tone = result.dryRun
    ? "border-cyan-500/35 bg-[#0C1824]/95 text-cyan-100"
    : result.success
      ? "border-emerald-500/35 bg-[#0A1E1A]/95 text-emerald-100"
      : "border-rose-500/40 bg-[#230E15]/95 text-rose-100";

  return (
    <div className={`fixed right-5 bottom-5 z-40 w-full max-w-md rounded-2xl border p-4 shadow-2xl backdrop-blur-md ${tone}`}>
      <div className="flex items-start gap-3">
        <div className="mt-0.5 shrink-0">
          {result.dryRun ? (
            <FlaskConical className="h-5 w-5 text-cyan-400" />
          ) : result.success ? (
            <CheckCircle2 className="h-5 w-5 text-emerald-400" />
          ) : (
            <AlertCircle className="h-5 w-5 text-rose-400" />
          )}
        </div>
        <div className="min-w-0 flex-1">
          <div className="flex items-center justify-between gap-2">
            <p className="text-sm font-semibold leading-snug">{result.message}</p>
            <button
              onClick={onDismiss}
              className="rounded-md p-1 opacity-70 transition hover:bg-white/10 hover:opacity-100"
              aria-label="Dismiss notification"
            >
              <X className="h-4 w-4" />
            </button>
          </div>
          {result.backupId && (
            <p className="font-mono-num mt-1 text-[11px] opacity-80">
              Rollback snapshot saved: {result.backupId}
            </p>
          )}
          {result.requiresReboot && !result.dryRun && result.success && (
            <p className="mt-1 text-xs font-medium text-amber-300">
              Restart Windows for this hardware setting to take effect.
            </p>
          )}
          {result.details.length > 0 && (
            <ul className="font-mono-num mt-2 max-h-28 space-y-0.5 overflow-y-auto rounded-lg bg-black/30 p-2 text-[11px] opacity-85">
              {result.details.slice(0, 6).map((d, i) => (
                <li key={i} className="truncate">
                  {d}
                </li>
              ))}
              {result.details.length > 6 && (
                <li className="text-slate-400">+{result.details.length - 6} more operations</li>
              )}
            </ul>
          )}
          {result.requiresAdmin && (
            <button
              onClick={onElevate}
              className="mt-2.5 inline-flex items-center gap-1.5 rounded-lg bg-amber-500 px-3 py-1.5 text-xs font-semibold text-slate-950 transition hover:bg-amber-400"
            >
              <ShieldAlert className="h-3.5 w-3.5" />
              Relaunch as Administrator
            </button>
          )}
        </div>
      </div>
    </div>
  );
};
