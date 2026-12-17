import React from 'react';

interface QuotaProgressBarProps {
  label: string;
  remaining: number;
  total: number;
  unitLabel: string;
}

export function QuotaProgressBar({ label, remaining, total, unitLabel }: QuotaProgressBarProps) {
  const pct = total > 0 ? Math.max(0, Math.min(100, (remaining / total) * 100)) : 0;
  const barColor =
    pct <= 20 ? 'bg-rose-500' : pct <= 45 ? 'bg-amber-500' : 'bg-emerald-500';

  return (
    <div className="space-y-1.5">
      <div className="flex items-center justify-between text-xs">
        <span className="font-medium text-slate-800">{label}</span>
        <span className="font-mono tabular-nums text-slate-600">
          {remaining.toFixed(2)} / {total.toFixed(2)} {unitLabel}
        </span>
      </div>
      <div className="h-2 w-full overflow-hidden rounded-full bg-slate-100">
        <div
          className={`h-full rounded-full transition-all ${barColor}`}
          style={{ width: `${pct}%` }}
        />
      </div>
    </div>
  );
}
