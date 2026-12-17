import React from 'react';
import { usePrimaryCurrency } from '../../services/currencyStore';

export interface MiniBarDataPoint {
  label: string;
  primary: number;
  secondary: number;
  projected?: number;
  isProjected?: boolean;
  projectedTooltip?: string;
}

interface MiniBarChartProps {
  data: MiniBarDataPoint[];
  primaryLabel: string;
  secondaryLabel: string;
  projectedLabel?: string;
  showProjectedLegend?: boolean;
}

export function MiniBarChart({
  data,
  primaryLabel,
  secondaryLabel,
  projectedLabel = 'Projected',
  showProjectedLegend = false,
}: MiniBarChartProps) {
  const primaryCurrency = usePrimaryCurrency();
  const rawMax = Math.max(
    1,
    ...data.map((d) => Math.max(d.primary, d.secondary, d.projected ?? 0))
  );
  const step = rawMax > 100000 ? 50000 : rawMax > 40000 ? 25000 : rawMax > 10000 ? 10000 : 1000;
  const maxVal = Math.max(Math.ceil(rawMax / step) * step, step);
  const ticks = [1, 0.75, 0.5, 0.25, 0];

  const formatTick = (val: number) => {
    if (val === 0) return '$0';
    if (val >= 1000) {
      const k = val / 1000;
      return `$${Number.isInteger(k) ? k : k.toFixed(1)}k`;
    }
    return `$${Math.round(val)}`;
  };

  return (
    <div className="space-y-3">
      <div className="flex items-center justify-end gap-4 text-xs text-slate-600">
        <span className="inline-flex items-center gap-1.5">
          <span className="h-2.5 w-2.5 rounded-sm bg-blue-600" />
          {primaryLabel}
        </span>
        <span className="inline-flex items-center gap-1.5">
          <span className="h-2.5 w-2.5 rounded-sm bg-emerald-500" />
          {secondaryLabel}
        </span>
        {showProjectedLegend && (
          <span className="inline-flex items-center gap-1.5">
            <span className="h-2.5 w-2.5 rounded-sm border border-dashed border-amber-500 bg-amber-400/75" />
            {projectedLabel}
          </span>
        )}
      </div>

      <div className="flex items-stretch gap-3 pt-2">
        {/* Y-Axis Labels */}
        <div className="flex h-40 w-12 shrink-0 select-none flex-col justify-between pb-6 text-right font-mono text-[11px] tabular-nums text-slate-400">
          {ticks.map((t) => (
            <span key={t} className="leading-none">
              {formatTick(maxVal * t)}
            </span>
          ))}
        </div>

        {/* Plot Area with Gridlines */}
        <div className="relative h-40 flex-1">
          <div className="pointer-events-none absolute inset-x-0 top-0 bottom-6 flex flex-col justify-between">
            {ticks.map((t) => (
              <div
                key={t}
                className={`w-full border-b ${
                  t === 0 ? 'border-slate-200' : 'border-dashed border-slate-100'
                }`}
              />
            ))}
          </div>

          <div className="relative z-10 flex h-40 items-end gap-2 pb-6">
            {data.map((point, idx) => {
              const isFirstProjected = Boolean(point.isProjected && !data[idx - 1]?.isProjected);
              const primaryPct = point.primary > 0 ? Math.max(4, Math.round((point.primary / maxVal) * 100)) : 0;
              const secondaryPct = point.secondary > 0 ? Math.max(4, Math.round((point.secondary / maxVal) * 100)) : 0;
              const projectedVal = point.projected ?? 0;
              const projectedPct = projectedVal > 0 ? Math.max(4, Math.round((projectedVal / maxVal) * 100)) : 0;
              return (
                <div
                  key={`${point.label}-${idx}`}
                  className={`relative flex h-full flex-1 flex-col items-center justify-end ${
                    isFirstProjected ? 'border-l border-dashed border-amber-300 pl-2' : ''
                  }`}
                >
                  {point.isProjected ? (
                    <div className="flex h-full w-full max-w-[36px] items-end justify-center">
                      <div
                        className="w-3/4 rounded-t-sm border border-b-0 border-dashed border-amber-500 bg-amber-400/75 transition-all hover:bg-amber-400"
                        style={{ height: `${projectedPct}%` }}
                        title={
                          point.projectedTooltip ||
                          `${projectedLabel}: ${primaryCurrency} ${projectedVal.toLocaleString()}`
                        }
                      />
                    </div>
                  ) : (
                    <div className="flex h-full w-full max-w-[44px] items-end justify-center gap-1">
                      <div
                        className="w-1/2 rounded-t-sm bg-blue-600 transition-all hover:bg-blue-700"
                        style={{ height: `${primaryPct}%` }}
                        title={`${primaryLabel}: ${primaryCurrency} ${point.primary.toLocaleString()}`}
                      />
                      <div
                        className="w-1/2 rounded-t-sm bg-emerald-500 transition-all hover:bg-emerald-600"
                        style={{ height: `${secondaryPct}%` }}
                        title={`${secondaryLabel}: ${primaryCurrency} ${point.secondary.toLocaleString()}`}
                      />
                    </div>
                  )}
                  <span
                    className={`absolute -bottom-5 whitespace-nowrap font-mono text-[11px] tabular-nums ${
                      point.isProjected ? 'font-semibold text-amber-700' : 'text-slate-500'
                    }`}
                  >
                    {point.label}
                  </span>
                </div>
              );
            })}
          </div>
        </div>
      </div>
    </div>
  );
}
