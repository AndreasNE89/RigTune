import React from "react";
import { Cpu, KeyRound, X } from "lucide-react";
import type { MemoryReport, MotherboardInfo } from "@/types/system";

interface BiosGuideModalProps {
  open: boolean;
  onClose: () => void;
  memory: MemoryReport;
  motherboard: MotherboardInfo;
}

export const BiosGuideModal: React.FC<BiosGuideModalProps> = ({
  open,
  onClose,
  memory,
  motherboard,
}) => {
  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4 backdrop-blur-sm"
      role="dialog"
      aria-modal="true"
      aria-label="BIOS Memory Frequency Guide"
    >
      <div className="glass-card w-full max-w-2xl rounded-2xl p-6 text-slate-100 shadow-2xl">
        <div className="flex items-start justify-between gap-4 border-b border-white/10 pb-4">
          <div className="flex items-center gap-3">
            <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-cyan-500/15 text-cyan-300">
              <Cpu className="h-5 w-5" />
            </div>
            <div>
              <h2 className="text-lg font-semibold text-white">
                {memory.biosGuide.brand} BIOS Guide — Enable {memory.biosGuide.profileName}
              </h2>
              <p className="text-xs text-slate-400">
                Tailored for {motherboard.manufacturer} {motherboard.product} (BIOS {motherboard.biosVersion})
              </p>
            </div>
          </div>
          <button
            onClick={onClose}
            className="rounded-lg p-1.5 text-slate-400 transition hover:bg-white/10 hover:text-white"
            aria-label="Close BIOS guide"
          >
            <X className="h-5 w-5" />
          </button>
        </div>

        <div className="mt-4 grid grid-cols-3 gap-3">
          <div className="rounded-xl border border-white/10 bg-white/[0.03] p-3">
            <div className="text-[11px] uppercase tracking-wider text-slate-400">BIOS Entry Key</div>
            <div className="mt-1 flex items-center gap-1.5 font-mono-num text-sm font-semibold text-cyan-300">
              <KeyRound className="h-3.5 w-3.5" />
              {memory.biosGuide.biosKey}
            </div>
          </div>
          <div className="rounded-xl border border-white/10 bg-white/[0.03] p-3">
            <div className="text-[11px] uppercase tracking-wider text-slate-400">Current RAM Clock</div>
            <div className="mt-1 font-mono-num text-sm font-semibold text-white">
              {memory.configuredSpeedMt} MT/s
            </div>
          </div>
          <div className="rounded-xl border border-white/10 bg-white/[0.03] p-3">
            <div className="text-[11px] uppercase tracking-wider text-slate-400">Rated Kit Target</div>
            <div className="mt-1 font-mono-num text-sm font-semibold text-emerald-300">
              {memory.estimatedRatedSpeedMt} MT/s
            </div>
          </div>
        </div>

        <ol className="mt-5 space-y-2.5">
          {memory.biosGuide.steps.map((step, i) => (
            <li
              key={i}
              className="flex items-start gap-3 rounded-xl border border-white/5 bg-white/[0.02] p-3 text-sm text-slate-200"
            >
              <span className="font-mono-num flex h-6 w-6 shrink-0 items-center justify-center rounded-full bg-cyan-500/15 text-xs font-semibold text-cyan-300">
                {i + 1}
              </span>
              <span className="leading-relaxed">{step}</span>
            </li>
          ))}
        </ol>

        <div className="mt-5 flex items-center justify-between gap-4 border-t border-white/10 pt-4">
          <p className="text-xs text-slate-400">
            Memory frequency is configured in UEFI firmware because Windows cannot safely overclock DRAM voltages at runtime.
          </p>
          <button
            onClick={onClose}
            className="shrink-0 whitespace-nowrap rounded-xl bg-cyan-500 px-4 py-2 text-sm font-semibold text-slate-950 transition hover:bg-cyan-400"
          >
            Got it
          </button>
        </div>
      </div>
    </div>
  );
};
