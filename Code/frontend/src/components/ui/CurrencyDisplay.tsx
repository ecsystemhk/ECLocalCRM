import React, { useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { ensurePreferencesSynced } from '../../services/api';
import { usePrimaryCurrency } from '../../services/currencyStore';

interface CurrencyDisplayProps {
  amount: number | string;
  currency?: string;
  className?: string;
}

export function CurrencyDisplay({ amount, currency, className = '' }: CurrencyDisplayProps) {
  const { t } = useTranslation('documents');
  const primaryCurrency = usePrimaryCurrency();
  useEffect(() => {
    ensurePreferencesSynced();
  }, []);

  const numeric = typeof amount === 'string' ? parseFloat(amount) : amount;
  const formatted = Number.isFinite(numeric)
    ? numeric.toLocaleString('en-US', {
        minimumFractionDigits: 2,
        maximumFractionDigits: 2,
      })
    : '0.00';

  const rawCur = currency ?? '';
  const isManday = rawCur.toUpperCase() === 'MANDAY' || rawCur.toLowerCase() === 'man-days';

  return (
    <span className={`whitespace-nowrap font-mono tabular-nums ${className}`} data-tabular="true">
      {isManday ? `${formatted} ${t('mandayUnitLabel')}` : `${primaryCurrency} ${formatted}`}
    </span>
  );
}
