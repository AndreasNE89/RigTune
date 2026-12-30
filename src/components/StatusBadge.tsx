import React from "react";
import type { RiskLevel, Severity } from "@/types/system";

export const SeverityBadge: React.FC<{ severity: Severity; label?: string }> = ({
  severity,
  label,
}) => {
  const styles: Record<Severity, { dot: string; text: string; defaultLabel: string }> = {
    optimal: {
      dot: "bg-emerald-400",
      text: "text-emerald-300",
      defaultLabel: "Optimal",
    },
    info: {
      dot: "bg-sky-400",
      text: "text-slate-300",
      defaultLabel: "Tip",
    },
    warning: {
      dot: "bg-amber-400",
      text: "text-amber-300",
      defaultLabel: "Attention",
    },
    critical: {
      dot: "bg-rose-400",
      text: "text-rose-300",
      defaultLabel: "Critical",
    },
  };

  const s = styles[severity];
  return (
    <span className={`inline-flex shrink-0 items-center gap-1.5 whitespace-nowrap text-xs font-medium ${s.text}`}>
      <span className={`h-1.5 w-1.5 rounded-full ${s.dot}`} />
      <span>{label ?? s.defaultLabel}</span>
    </span>
  );
};

export const RiskBadge: React.FC<{ risk: RiskLevel }> = ({ risk }) => {
  const map: Record<RiskLevel, { cls: string; text: string }> = {
    safe: {
      cls: "text-emerald-400/90",
      text: "Safe",
    },
    moderate: {
      cls: "text-amber-400/90",
      text: "Moderate",
    },
    advanced: {
      cls: "text-rose-400/90",
      text: "Advanced",
    },
  };

  const item = map[risk];
  return (
    <span className={`shrink-0 whitespace-nowrap text-[11px] font-medium ${item.cls}`}>
      {item.text}
    </span>
  );
};
