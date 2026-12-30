import React from "react";
import { Terminal, X } from "lucide-react";

interface CommandPreviewModalProps {
  title: string | null;
  command: string | null;
  onClose: () => void;
}

export const CommandPreviewModal: React.FC<CommandPreviewModalProps> = ({
  title,
  command,
  onClose,
}) => {
  if (!title || !command) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4 backdrop-blur-sm"
      role="dialog"
      aria-modal="true"
      aria-label="Inspect Technical Action"
    >
      <div className="surface-card w-full max-w-xl rounded-2xl p-6 text-slate-100 shadow-2xl">
        <div className="flex items-start justify-between gap-4 border-b border-white/8 pb-3">
          <div className="flex items-center gap-2.5">
            <Terminal className="h-4 w-4 text-slate-400" />
            <div>
              <h3 className="text-sm font-semibold text-white">Exact System Action</h3>
              <p className="text-xs text-slate-400">{title}</p>
            </div>
          </div>
          <button
            onClick={onClose}
            className="rounded-lg p-1 text-slate-400 transition hover:bg-white/10 hover:text-white"
            aria-label="Close technical preview"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <pre className="font-mono-num mt-4 max-h-64 overflow-auto rounded-xl border border-white/8 bg-[#090A0D] p-4 text-xs leading-relaxed text-slate-200 whitespace-pre-wrap break-words">
          {command}
        </pre>

        <div className="mt-4 flex items-center justify-between gap-4">
          <span className="text-xs text-slate-500">
            Automatic JSON backup snapshot is created before any registry or power change.
          </span>
          <button
            onClick={onClose}
            className="shrink-0 whitespace-nowrap rounded-lg bg-white/8 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-white/15"
          >
            Close
          </button>
        </div>
      </div>
    </div>
  );
};
