import React, { useEffect, useState } from "react";
import { Monitor, RotateCcw } from "lucide-react";

interface DisplayConfirmModalProps {
  pending: {
    deviceName: string;
    friendlyName: string;
    targetHz: number;
    previousHz: number;
  } | null;
  onKeep: () => void;
  onRevert: () => void;
}

export const DisplayConfirmModal: React.FC<DisplayConfirmModalProps> = ({
  pending,
  onKeep,
  onRevert,
}) => {
  const [secondsLeft, setSecondsLeft] = useState(15);

  useEffect(() => {
    if (!pending) {
      setSecondsLeft(15);
      return;
    }
    setSecondsLeft(15);
    const id = window.setInterval(() => {
      setSecondsLeft((prev) => {
        if (prev <= 1) {
          window.clearInterval(id);
          onRevert();
          return 0;
        }
        return prev - 1;
      });
    }, 1000);
    return () => window.clearInterval(id);
  }, [pending, onRevert]);

  if (!pending) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4 backdrop-blur-sm"
      role="dialog"
      aria-modal="true"
      aria-label="Confirm display refresh rate"
    >
      <div className="surface-card w-full max-w-md rounded-2xl p-6 shadow-2xl">
        <div className="flex items-center gap-3">
          <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-white/6 text-sky-400">
            <Monitor className="h-5 w-5" />
          </div>
          <div>
            <h2 className="text-base font-semibold text-white">Keep {pending.targetHz} Hz display mode?</h2>
            <p className="text-xs text-slate-400">{pending.friendlyName}</p>
          </div>
        </div>

        <p className="mt-4 text-sm leading-relaxed text-slate-300">
          Your display is temporarily running at{" "}
          <strong className="font-mono-num text-white">{pending.targetHz} Hz</strong>. If the image
          looks sharp and stable, click <strong>Keep Changes</strong>. Otherwise it will
          automatically revert to{" "}
          <span className="font-mono-num text-slate-200">{pending.previousHz} Hz</span> in{" "}
          <strong className="font-mono-num text-amber-300">{secondsLeft}s</strong>.
        </p>

        <div className="mt-6 flex items-center justify-end gap-2">
          <button
            onClick={onRevert}
            className="inline-flex items-center gap-1.5 rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-slate-200 transition hover:bg-white/10"
          >
            <RotateCcw className="h-3.5 w-3.5" />
            Revert ({pending.previousHz} Hz)
          </button>
          <button
            onClick={onKeep}
            className="rounded-lg bg-white px-4 py-2 text-xs font-semibold text-slate-950 transition hover:bg-slate-200"
          >
            Keep Changes
          </button>
        </div>
      </div>
    </div>
  );
};
