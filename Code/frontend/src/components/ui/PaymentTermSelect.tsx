import React from 'react';
import { useTranslation } from 'react-i18next';
import { PAYMENT_TERM_PRESETS } from '../../utils/paymentTerm';

interface PaymentTermSelectProps {
  value: string;
  onChange: (next: string) => void;
  allowSystemDefault?: boolean;
  testId?: string;
}

export function PaymentTermSelect({
  value,
  onChange,
  allowSystemDefault = false,
  testId = 'payment-term-select',
}: PaymentTermSelectProps) {
  const { t } = useTranslation('common');
  const trimmed = (value || '').trim().toUpperCase();
  const isCustom = trimmed.startsWith('CUSTOM:');
  const selectValue = isCustom
    ? 'CUSTOM'
    : trimmed || (allowSystemDefault ? 'SYSTEM_DEFAULT' : 'NET_30');
  const customDays = isCustom ? trimmed.slice(7) || '30' : '30';

  return (
    <div className="flex items-center gap-2">
      <select
        data-testid={testId}
        value={selectValue}
        onChange={(e) => {
          const next = e.target.value;
          if (next === 'CUSTOM') {
            onChange(`CUSTOM:${customDays}`);
          } else {
            onChange(next);
          }
        }}
        className="w-full rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500"
      >
        {allowSystemDefault && (
          <option value="SYSTEM_DEFAULT">{t('paymentTerms.SYSTEM_DEFAULT')}</option>
        )}
        {PAYMENT_TERM_PRESETS.map((code) => (
          <option key={code} value={code}>
            {t(`paymentTerms.${code}`)}
          </option>
        ))}
        <option value="CUSTOM">{t('paymentTerms.CUSTOM')}</option>
      </select>
      {isCustom && (
        <div className="flex shrink-0 items-center gap-1.5">
          <input
            type="number"
            min={0}
            max={365}
            data-testid={`${testId}-custom-days`}
            value={customDays}
            onChange={(e) => {
              const raw = parseInt(e.target.value || '0', 10);
              const safe = Number.isNaN(raw) ? 0 : Math.max(0, Math.min(365, raw));
              onChange(`CUSTOM:${safe}`);
            }}
            className="w-20 rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-right font-mono text-xs tabular-nums text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500"
          />
          <span className="text-xs text-slate-500">{t('paymentTerms.customDaysUnit')}</span>
        </div>
      )}
    </div>
  );
}
