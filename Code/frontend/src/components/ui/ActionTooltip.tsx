import React from 'react';

interface ActionTooltipProps {
  content: string;
  align?: 'left' | 'center' | 'right';
  side?: 'top' | 'bottom';
  className?: string;
  children: React.ReactNode;
}

export function ActionTooltip({
  content,
  align = 'right',
  side = 'bottom',
  className = '',
  children,
}: ActionTooltipProps) {
  const alignClass =
    align === 'left'
      ? 'left-0'
      : align === 'center'
      ? 'left-1/2 -translate-x-1/2'
      : 'right-0';

  const sideClass = side === 'top' ? 'bottom-full mb-2' : 'top-full mt-2';

  return (
    <div className={`group relative inline-flex ${className}`.trim()}>
      {children}
      <div
        role="tooltip"
        className={`pointer-events-none absolute z-40 hidden w-64 rounded-md bg-slate-900 px-2.5 py-1.5 text-left text-[11px] font-normal leading-relaxed text-white shadow-lg group-hover:block ${alignClass} ${sideClass}`}
      >
        {content}
      </div>
    </div>
  );
}
