import React from 'react';
import { useTranslation } from 'react-i18next';

export type StatusType =
  | 'Draft'
  | 'Sent'
  | 'Accepted'
  | 'Paid'
  | 'Overdue'
  | 'BillReady'
  | 'Void'
  | 'Superseded'
  | 'Active'
  | 'Depleted'
  | 'Intermittent'
  | 'Declined'
  | 'Discontinued'
  | 'Cancelled'
  | 'Inactive'
  | 'Pending'
  | 'Paused'
  | 'Operational'
  | 'Open'
  | 'InProgress'
  | 'WaitingClient'
  | 'Resolved'
  | 'Closed';

interface StatusBadgeProps {
  status: StatusType | string;
  testId?: string;
}

const STATUS_STYLE_MAP: Record<string, { pill: string; dot: string }> = {
  Paid: {
    pill: 'border-emerald-200 bg-emerald-50 text-emerald-700',
    dot: 'bg-emerald-500',
  },
  Accepted: {
    pill: 'border-emerald-200 bg-emerald-50 text-emerald-700',
    dot: 'bg-emerald-500',
  },
  Active: {
    pill: 'border-emerald-200 bg-emerald-50 text-emerald-700',
    dot: 'bg-emerald-500',
  },
  Operational: {
    pill: 'border-emerald-200 bg-emerald-50 text-emerald-700',
    dot: 'bg-emerald-500',
  },
  Sent: {
    pill: 'border-blue-200 bg-blue-50 text-blue-700',
    dot: 'bg-blue-500',
  },
  Intermittent: {
    pill: 'border-amber-200 bg-amber-50 text-amber-700',
    dot: 'bg-amber-500',
  },
  Overdue: {
    pill: 'border-rose-200 bg-rose-50 text-rose-700',
    dot: 'bg-rose-500',
  },
  BillReady: {
    pill: 'border-amber-200 bg-amber-50 text-amber-700',
    dot: 'bg-amber-500',
  },
  Depleted: {
    pill: 'border-rose-200 bg-rose-50 text-rose-700',
    dot: 'bg-rose-500',
  },
  Declined: {
    pill: 'border-slate-200 bg-slate-100 text-slate-600',
    dot: 'bg-slate-400',
  },
  Cancelled: {
    pill: 'border-rose-200 bg-rose-50 text-rose-700',
    dot: 'bg-rose-500',
  },
  Discontinued: {
    pill: 'border-slate-200 bg-slate-100 text-slate-600',
    dot: 'bg-slate-400',
  },
  Inactive: {
    pill: 'border-slate-200 bg-slate-100 text-slate-600',
    dot: 'bg-slate-400',
  },
  Draft: {
    pill: 'border-slate-200 bg-slate-100 text-slate-700',
    dot: 'bg-slate-400',
  },
  Superseded: {
    pill: 'border-slate-200 bg-slate-100 text-slate-600',
    dot: 'bg-slate-400',
  },
  Void: {
    pill: 'border-slate-200 bg-slate-100 text-slate-500',
    dot: 'bg-slate-400',
  },
  Pending: {
    pill: 'border-amber-200 bg-amber-50 text-amber-700',
    dot: 'bg-amber-500',
  },
  Paused: {
    pill: 'border-slate-200 bg-slate-100 text-slate-700',
    dot: 'bg-slate-400',
  },
  Open: {
    pill: 'border-rose-200 bg-rose-50 text-rose-700',
    dot: 'bg-rose-500',
  },
  InProgress: {
    pill: 'border-blue-200 bg-blue-50 text-blue-700',
    dot: 'bg-blue-500',
  },
  WaitingClient: {
    pill: 'border-amber-200 bg-amber-50 text-amber-700',
    dot: 'bg-amber-500',
  },
  Resolved: {
    pill: 'border-emerald-200 bg-emerald-50 text-emerald-700',
    dot: 'bg-emerald-500',
  },
  Closed: {
    pill: 'border-slate-200 bg-slate-100 text-slate-600',
    dot: 'bg-slate-400',
  },
};

function resolveStatusStyle(rawStatus: string): { pill: string; dot: string } {
  const status = String(rawStatus || '').trim();
  if (STATUS_STYLE_MAP[status]) return STATUS_STYLE_MAP[status];
  const baseStatus = status.replace(/\s*\(\d+\)$/, '').trim();
  if (STATUS_STYLE_MAP[baseStatus]) return STATUS_STYLE_MAP[baseStatus];
  if (baseStatus.includes('Active') || status.includes('Active')) return STATUS_STYLE_MAP.Active;
  if (status.includes('Maintenance')) return STATUS_STYLE_MAP.Active;
  if (
    status.includes('SA&D') ||
    status.includes('Dev') ||
    status.includes('DEV') ||
    status.includes('UAT')
  ) {
    return STATUS_STYLE_MAP.Sent;
  }
  if (
    status.includes('Declined') ||
    status.includes('Closed') ||
    status.includes('N/A')
  ) {
    return STATUS_STYLE_MAP.Inactive;
  }
  if (status.includes('Sales') || status.includes('Prospect')) {
    return STATUS_STYLE_MAP.Intermittent;
  }
  return STATUS_STYLE_MAP.Draft;
}

export function StatusBadge({ status, testId }: StatusBadgeProps) {
  const { t } = useTranslation('common');
  const strStatus = String(status || '');
  const style = resolveStatusStyle(strStatus);

  const match = strStatus.match(/^(.+?)\s*(\(\d+\))$/);
  const label = match
    ? `${t(`status.${match[1].trim()}`, { defaultValue: match[1].trim() })} ${match[2]}`
    : t(`status.${strStatus}`, { defaultValue: strStatus });

  return (
    <span
      data-testid={testId}
      className={`inline-flex shrink-0 items-center gap-1.5 whitespace-nowrap rounded-md border px-2 py-0.5 text-xs font-medium ${style.pill}`}
    >
      <span className={`h-1.5 w-1.5 shrink-0 rounded-full ${style.dot}`} />
      {label}
    </span>
  );
}
