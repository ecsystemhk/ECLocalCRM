import React from 'react';
import { LucideIcon } from 'lucide-react';

export type KpiAccent = 'blue' | 'emerald' | 'amber' | 'rose';

interface KpiCardProps {
  label: string;
  value: React.ReactNode;
  subtext?: React.ReactNode;
  icon: LucideIcon;
  accent?: KpiAccent;
  testId?: string;
}

const ACCENT_MAP: Record<KpiAccent, { border: string; iconBg: string }> = {
  blue: { border: 'border-l-blue-600', iconBg: 'bg-blue-50 text-blue-600 border-blue-100' },
  emerald: { border: 'border-l-emerald-500', iconBg: 'bg-emerald-50 text-emerald-600 border-emerald-100' },
  amber: { border: 'border-l-amber-500', iconBg: 'bg-amber-50 text-amber-600 border-amber-100' },
  rose: { border: 'border-l-rose-500', iconBg: 'bg-rose-50 text-rose-600 border-rose-100' },
};

export function KpiCard({ label, value, subtext, icon: Icon, accent = 'blue', testId }: KpiCardProps) {
  const styles = ACCENT_MAP[accent];

  return (
    <div
      data-testid={testId}
      className={`rounded-lg border border-slate-200/80 border-l-4 ${styles.border} bg-white p-4 shadow-sm`}
    >
      <div className="flex items-start justify-between gap-3">
        <div>
          <div className="text-xs font-medium text-slate-500">{label}</div>
          <div className="mt-1.5 font-mono text-xl font-semibold tracking-tight tabular-nums text-slate-900">
            {value}
          </div>
        </div>
        <div className={`rounded-md border p-2 ${styles.iconBg}`}>
          <Icon className="h-4 w-4" />
        </div>
      </div>
      {subtext && <div className="mt-2 text-xs text-slate-600">{subtext}</div>}
    </div>
  );
}
