import React, { useEffect } from 'react';
import { ensurePreferencesSynced } from '../../services/api';
import { usePrimaryCurrency } from '../../services/currencyStore';

interface CurrencyInputProps {
  label: string;
  value: string;
  onChange: (value: string) => void;
  currency?: string;
  testId?: string;
  required?: boolean;
}

export function CurrencyInput({
  label,
  value,
  onChange,
  currency,
  testId,
  required = false,
}: CurrencyInputProps) {
  const primaryCurrency = usePrimaryCurrency();
  useEffect(() => {
    ensurePreferencesSynced();
  }, []);
  const displayCurrency = currency || primaryCurrency;
  return (
    <div>
      <label className="block text-xs font-medium text-slate-700">
        {label}
        {required && <span className="ml-0.5 text-rose-600">*</span>}
      </label>
      <div className="mt-1 flex rounded-md border border-slate-300 bg-white focus-within:border-blue-500 focus-within:ring-1 focus:ring-blue-500">
        <span className="inline-flex items-center border-r border-slate-200 bg-slate-50 px-2.5 font-mono text-xs text-slate-500">
          {displayCurrency}
        </span>
        <input
          type="number"
          step="0.01"
          data-testid={testId}
          value={value}
          onChange={(e) => onChange(e.target.value)}
          className="w-full rounded-r-md px-3 py-1.5 font-mono text-xs tabular-nums text-slate-900 focus:outline-none"
        />
      </div>
    </div>
  );
}
