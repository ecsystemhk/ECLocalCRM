import React from 'react';
import { AlertCircle, ArrowRight, Loader2 } from 'lucide-react';

interface AlertBannerProps {
  title: string;
  description: string;
  ctaLabel: string;
  ctaTooltip?: string;
  onAction: () => void;
  loading?: boolean;
  disabled?: boolean;
  variant?: 'info' | 'warning';
  testId?: string;
}

export function AlertBanner({
  title,
  description,
  ctaLabel,
  ctaTooltip,
  onAction,
  loading = false,
  disabled = false,
  variant = 'warning',
  testId,
}: AlertBannerProps) {
  const styles =
    variant === 'warning'
      ? 'border-amber-200 border-l-amber-500 bg-amber-50/70'
      : 'border-blue-200 border-l-blue-600 bg-blue-50/70';

  const iconColor = variant === 'warning' ? 'text-amber-600' : 'text-blue-600';

  return (
    <div
      data-testid={testId}
      className={`flex flex-col justify-between gap-3 rounded-lg border border-l-4 px-4 py-3 shadow-sm sm:flex-row sm:items-center ${styles}`}
    >
      <div className="flex items-start gap-3">
        <AlertCircle className={`mt-0.5 h-4 w-4 shrink-0 ${iconColor}`} />
        <div>
          <div className="text-xs font-semibold text-slate-900">{title}</div>
          <div className="mt-0.5 text-xs text-slate-600">{description}</div>
        </div>
      </div>
      <div className="group relative shrink-0">
        <button
          type="button"
          title={ctaTooltip}
          disabled={disabled || loading}
          onClick={onAction}
          className="inline-flex shrink-0 items-center gap-1.5 rounded-md border border-blue-600 bg-blue-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-blue-700 disabled:cursor-not-allowed disabled:opacity-75"
        >
          <span>{ctaLabel}</span>
          {loading ? (
            <Loader2 className="h-3.5 w-3.5 animate-spin" />
          ) : (
            <ArrowRight className="h-3.5 w-3.5" />
          )}
        </button>
        {ctaTooltip && (
          <div className="pointer-events-none absolute right-0 top-full z-40 mt-2 hidden w-64 rounded-md bg-slate-900 px-2.5 py-1.5 text-left text-[11px] font-normal leading-relaxed text-white shadow-lg group-hover:block">
            {ctaTooltip}
          </div>
        )}
      </div>
    </div>
  );
}
