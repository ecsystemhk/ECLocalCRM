import React from 'react';

interface DateDisplayProps {
  date: string | null | undefined;
  className?: string;
}

export function DateDisplay({ date, className = '' }: DateDisplayProps) {
  return (
    <span className={`whitespace-nowrap font-mono tabular-nums text-slate-600 ${className}`} data-tabular="true">
      {date || '—'}
    </span>
  );
}
