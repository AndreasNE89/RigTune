import React from "react";
import { AlertCircle, AlertTriangle, CheckCircle2, Info, ShieldAlert, ShieldCheck } from "lucide-react";
import type { RiskLevel, Severity } from "@/types/system";

export const SeverityBadge: React.FC<{ severity: Severity; label?: string }> = ({
  severity,
  label,
}) => {
  const styles: Record<Severity, { cls: string; icon: React.ReactNode; defaultLabel: string }> = {
    optimal: {
      cls: "bg-emerald-500/12 text-emerald-300 border-emerald-500/25",
      icon: <CheckCircle2 className="h-3.5 w-3.5" />,
      defaultLabel: "Optimal",
    },
    info: {
      cls: "bg-cyan-500/12 text-cyan-300 border-cyan-500/25",
      icon: <Info className="h-3.5 w-3.5" />,
      defaultLabel: "Advisory",
    },
    warning: {
      cls: "bg-amber-500/12 text-amber-300 border-amber-500/25",
      icon: <AlertTriangle className="h-3.5 w-3.5" />,
      defaultLabel: "Suboptimal",
    },
    critical: {
      cls: "bg-rose-500/14 text-rose-300 border-rose-500/30",
      icon: <AlertCircle className="h-3.5 w-3.5" />,
      defaultLabel: "Critical",
    },
  };

  const s = styles[severity];
  return (
    <span
      className={`inline-flex shrink-0 items-center gap-1.5 whitespace-nowrap rounded-full border px-2.5 py-0.5 text-xs font-medium ${s.cls}`}
    >
      {s.icon}
      <span>{label ?? s.defaultLabel}</span>
    </span>
  );
};

export const RiskBadge: React.FC<{ risk: RiskLevel }> = ({ risk }) => {
  const map: Record<RiskLevel, { cls: string; text: string; icon: React.ReactNode }> = {
    safe: {
      cls: "bg-emerald-500/10 text-emerald-300 border-emerald-500/20",
      text: "Safe",
      icon: <ShieldCheck className="h-3 w-3" />,
    },
    moderate: {
      cls: "bg-amber-500/10 text-amber-300 border-amber-500/20",
      text: "Moderate",
      icon: <ShieldAlert className="h-3 w-3" />,
    },
    advanced: {
      cls: "bg-rose-500/10 text-rose-300 border-rose-500/20",
      text: "Advanced",
      icon: <AlertTriangle className="h-3 w-3" />,
    },
  };

  const item = map[risk];
  return (
    <span
      className={`inline-flex shrink-0 items-center gap-1 whitespace-nowrap rounded-md border px-2 py-0.5 text-[11px] font-medium ${item.cls}`}
    >
      {item.icon}
      {item.text}
    </span>
  );
};
