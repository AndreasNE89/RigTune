import React from "react";
import { KeyRound, X } from "lucide-react";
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
      <div className="surface-card w-full max-w-xl rounded-2xl p-6 text-slate-100 shadow-2xl">
        <div className="flex items-start justify-between gap-4 border-b border-white/8 pb-4">
          <div>
            <h2 className="text-base font-semibold text-white">
              {memory.biosGuide.brand} BIOS — {memory.biosGuide.profileName}
            </h2>
            <p className="mt-0.5 text-xs text-slate-400">
              {motherboard.manufacturer} {motherboard.product} · BIOS {motherboard.biosVersion}
            </p>
          </div>
          <button
            onClick={onClose}
            className="rounded-lg p-1 text-slate-400 transition hover:bg-white/10 hover:text-white"
            aria-label="Close BIOS guide"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="mt-4 grid grid-cols-3 gap-3 text-xs">
          <div className="rounded-xl bg-white/[0.03] p-3">
            <div className="text-slate-500">BIOS Key</div>
            <div className="font-mono-num mt-1 flex items-center gap-1.5 font-medium text-white">
              <KeyRound className="h-3.5 w-3.5 text-sky-400" />
              {memory.biosGuide.biosKey}
            </div>
          </div>
          <div className="rounded-xl bg-white/[0.03] p-3">
            <div className="text-slate-500">Current</div>
            <div className="font-mono-num mt-1 font-medium text-white">
              {memory.configuredSpeedMt} MT/s
            </div>
          </div>
          <div className="rounded-xl bg-white/[0.03] p-3">
            <div className="text-slate-500">Rated Target</div>
            <div className="font-mono-num mt-1 font-medium text-emerald-400">
              {memory.estimatedRatedSpeedMt} MT/s
            </div>
          </div>
        </div>

        <ol className="mt-5 space-y-2.5">
          {memory.biosGuide.steps.map((step, i) => (
            <li key={i} className="flex items-start gap-3 text-sm text-slate-300">
              <span className="font-mono-num mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-white/8 text-[11px] font-medium text-slate-200">
                {i + 1}
              </span>
              <span className="leading-relaxed">{step}</span>
            </li>
          ))}
        </ol>

        <div className="mt-6 flex items-center justify-between gap-4 border-t border-white/8 pt-4">
          <p className="text-xs text-slate-500">
            Memory frequency must be set in UEFI firmware; Windows cannot change DRAM clocks at runtime.
          </p>
          <button
            onClick={onClose}
            className="shrink-0 whitespace-nowrap rounded-lg bg-white px-4 py-2 text-xs font-semibold text-slate-950 transition hover:bg-slate-200"
          >
            Got it
          </button>
        </div>
      </div>
    </div>
  );
};
