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
      <div className="glass-card w-full max-w-xl rounded-2xl p-6 text-slate-100 shadow-2xl">
        <div className="flex items-start justify-between gap-4 border-b border-white/10 pb-3">
          <div className="flex items-center gap-2.5">
            <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-slate-800 text-cyan-300">
              <Terminal className="h-4 w-4" />
            </div>
            <div>
              <h3 className="text-base font-semibold text-white">Exact System Action</h3>
              <p className="text-xs text-slate-400">{title}</p>
            </div>
          </div>
          <button
            onClick={onClose}
            className="rounded-lg p-1 text-slate-400 transition hover:bg-white/10 hover:text-white"
            aria-label="Close technical preview"
          >
            <X className="h-5 w-5" />
          </button>
        </div>

        <pre className="font-mono-num mt-4 max-h-64 overflow-auto rounded-xl border border-white/10 bg-[#07090E] p-4 text-xs leading-relaxed text-cyan-200 whitespace-pre-wrap break-all">
          {command}
        </pre>

        <div className="mt-4 flex items-center justify-between">
          <span className="text-xs text-slate-400">
            RigTune creates an automatic JSON rollback snapshot before modifying registry or power settings.
          </span>
          <button
            onClick={onClose}
            className="rounded-lg border border-white/15 bg-white/5 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-white/10"
          >
            Close
          </button>
        </div>
      </div>
    </div>
  );
};
