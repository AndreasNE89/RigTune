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

  const hasErrors = !result.success || result.errors.length > 0;
  const borderClass = result.dryRun
    ? "border-sky-500/35"
    : hasErrors
      ? "border-rose-500/45"
      : "border-emerald-500/35";

  return (
    <div
      role="status"
      aria-live="polite"
      className={`fixed right-5 bottom-5 z-40 w-full max-w-md rounded-xl border bg-[#14171F]/98 p-4 shadow-2xl backdrop-blur-md ${borderClass}`}
    >
      <div className="flex items-start gap-3">
        <div className="mt-0.5 shrink-0">
          {result.dryRun ? (
            <FlaskConical className="h-4 w-4 text-sky-400" />
          ) : hasErrors ? (
            <AlertCircle className="h-4 w-4 text-rose-400" />
          ) : (
            <CheckCircle2 className="h-4 w-4 text-emerald-400" />
          )}
        </div>

        <div className="min-w-0 flex-1">
          <div className="flex items-start justify-between gap-2">
            <p className="text-sm font-medium leading-snug text-white">{result.message}</p>
            <button
              onClick={onDismiss}
              className="rounded p-0.5 text-slate-400 transition hover:bg-white/10 hover:text-white"
              aria-label="Dismiss notification"
            >
              <X className="h-4 w-4" />
            </button>
          </div>

          {result.backupId && (
            <p className="font-mono-num mt-1 text-[11px] text-slate-400">
              Snapshot saved: {result.backupId}
            </p>
          )}

          {result.requiresReboot && !result.dryRun && result.success && (
            <p className="mt-1 text-xs text-amber-300">
              Restart Windows for this hardware setting to take effect.
            </p>
          )}

          {/* Errors always shown FIRST and never hidden behind truncation */}
          {result.errors.length > 0 && (
            <ul className="font-mono-num mt-2 max-h-32 space-y-1 overflow-y-auto rounded-lg border border-rose-500/25 bg-rose-950/35 p-2.5 text-[11px] text-rose-200">
              {result.errors.map((err, i) => (
                <li key={i} className="break-words">
                  {err}
                </li>
              ))}
            </ul>
          )}

          {/* Scrollable operations log without silent hiding */}
          {result.details.length > 0 && (
            <ul className="font-mono-num mt-2 max-h-36 space-y-0.5 overflow-y-auto rounded-lg bg-black/35 p-2.5 text-[11px] text-slate-300">
              {result.details.map((d, i) => (
                <li key={i} className="break-words">
                  {d}
                </li>
              ))}
            </ul>
          )}

          {result.requiresAdmin && (
            <button
              onClick={onElevate}
              className="mt-3 inline-flex items-center gap-1.5 rounded-lg bg-white px-3 py-1.5 text-xs font-semibold text-slate-950 transition hover:bg-slate-200"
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
