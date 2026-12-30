import React from "react";

interface ScoreGaugeProps {
  score: number;
  size?: number;
  label?: string;
}

export const ScoreGauge: React.FC<ScoreGaugeProps> = ({
  score,
  size = 156,
  label = "Rig Health",
}) => {
  const clamped = Math.max(0, Math.min(100, score));
  const strokeWidth = 11;
  const radius = (size - strokeWidth) / 2;
  const circumference = 2 * Math.PI * radius;
  // 270 degree open bottom gauge
  const arcLength = circumference * 0.75;
  const offset = arcLength - (clamped / 100) * arcLength;

  const strokeColor =
    clamped >= 90
      ? "#10B981"
      : clamped >= 75
        ? "#22D3EE"
        : clamped >= 55
          ? "#F59E0B"
          : "#F43F5E";

  const verdict =
    clamped >= 90
      ? "Peak Tuned"
      : clamped >= 75
        ? "Well Tuned"
        : clamped >= 55
          ? "Needs Tuning"
          : "Bottlenecked";

  return (
    <div className="relative flex flex-col items-center justify-center" style={{ width: size, height: size }}>
      <svg width={size} height={size} className="overflow-visible">
        <defs>
          <filter id="gaugeGlow" x="-20%" y="-20%" width="140%" height="140%">
            <feGaussianBlur stdDeviation="3.5" result="blur" />
            <feMerge>
              <feMergeNode in="blur" />
              <feMergeNode in="SourceGraphic" />
            </feMerge>
          </filter>
        </defs>
        <g transform={`rotate(135 ${size / 2} ${size / 2})`}>
          {/* Track */}
          <circle
            cx={size / 2}
            cy={size / 2}
            r={radius}
            fill="none"
            stroke="rgba(148, 163, 184, 0.14)"
            strokeWidth={strokeWidth}
            strokeDasharray={`${arcLength} ${circumference}`}
            strokeLinecap="round"
          />
          {/* Progress */}
          <circle
            cx={size / 2}
            cy={size / 2}
            r={radius}
            fill="none"
            stroke={strokeColor}
            strokeWidth={strokeWidth}
            strokeDasharray={`${arcLength} ${circumference}`}
            strokeDashoffset={offset}
            strokeLinecap="round"
            filter="url(#gaugeGlow)"
            style={{ transition: "stroke-dashoffset 650ms cubic-bezier(0.22, 1, 0.36, 1), stroke 300ms ease" }}
          />
        </g>
      </svg>
      <div className="pointer-events-none absolute inset-0 flex flex-col items-center justify-center pt-1">
        <span className="font-mono-num text-4xl font-bold tracking-tight text-white">
          {clamped}
        </span>
        <span className="text-[11px] font-medium uppercase tracking-wider text-slate-400">
          {label}
        </span>
        <span
          className="mt-1 rounded-full px-2 py-0.5 text-[10px] font-semibold"
          style={{
            color: strokeColor,
            backgroundColor: `${strokeColor}18`,
          }}
        >
          {verdict}
        </span>
      </div>
    </div>
  );
};
