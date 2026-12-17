import React from 'react';

export interface FilterTabItem {
  id: string;
  label: string;
  count?: number;
  alert?: boolean;
}

interface FilterTabsProps {
  tabs: FilterTabItem[];
  activeTab: string;
  onChange: (id: string) => void;
  testIdPrefix?: string;
}

export function FilterTabs({ tabs, activeTab, onChange, testIdPrefix = 'filter-tab' }: FilterTabsProps) {
  return (
    <div className="inline-flex items-center gap-1 rounded-md border border-slate-200 bg-slate-100/80 p-1">
      {tabs.map((tab) => {
        const isActive = tab.id === activeTab;
        const isAlert = Boolean(tab.alert);
        return (
          <button
            key={tab.id}
            type="button"
            data-testid={`${testIdPrefix}-${tab.id}`}
            onClick={() => onChange(tab.id)}
            className={`inline-flex shrink-0 whitespace-nowrap items-center gap-1.5 rounded-md px-3 py-1 text-xs font-medium transition-colors ${
              isAlert
                ? isActive
                  ? 'bg-amber-50 text-amber-900 shadow-sm ring-1 ring-amber-400'
                  : 'bg-amber-50/90 text-amber-800 ring-1 ring-amber-300/80 hover:bg-amber-100'
                : isActive
                  ? 'bg-white text-blue-600 shadow-sm'
                  : 'text-slate-600 hover:bg-white/60 hover:text-slate-900'
            }`}
          >
            {isAlert && (
              <span className="h-1.5 w-1.5 shrink-0 rounded-full bg-amber-500" />
            )}
            <span>{tab.label}</span>
            {typeof tab.count === 'number' && (
              <span
                className={`rounded-md px-1.5 py-0.2 font-mono text-[11px] tabular-nums ${
                  isAlert
                    ? 'bg-amber-500 font-semibold text-white'
                    : isActive
                      ? 'bg-blue-50 text-blue-700'
                      : 'bg-slate-200/80 text-slate-600'
                }`}
              >
                {tab.count}
              </span>
            )}
          </button>
        );
      })}
    </div>
  );
}
