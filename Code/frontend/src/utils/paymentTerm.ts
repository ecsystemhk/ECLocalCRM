export const PAYMENT_TERM_PRESETS = [
  'DUE_ON_RECEIPT',
  'NET_7',
  'NET_14',
  'NET_15',
  'NET_30',
  'NET_45',
  'NET_60',
  'EOM',
  'EOM_NEXT',
] as const;

export type PaymentTermPreset = (typeof PAYMENT_TERM_PRESETS)[number];

export function normalizePaymentTerm(raw?: string | null): string | null {
  const trimmed = (raw ?? '').trim();
  if (!trimmed || trimmed.toUpperCase() === 'SYSTEM_DEFAULT') return null;
  const upper = trimmed.toUpperCase();
  if ((PAYMENT_TERM_PRESETS as readonly string[]).includes(upper)) {
    return upper;
  }
  if (upper.startsWith('CUSTOM:')) {
    const days = parseInt(upper.slice(7).trim(), 10);
    if (!Number.isNaN(days) && days >= 0) return `CUSTOM:${days}`;
  } else if (/^\d+$/.test(upper)) {
    return `CUSTOM:${parseInt(upper, 10)}`;
  }
  return null;
}

export function resolveEffectivePaymentTerm(
  clientTerm?: string | null,
  systemTerm?: string | null,
  fallbackDays = 30,
): string {
  const fromClient = normalizePaymentTerm(clientTerm);
  if (fromClient) return fromClient;
  const fromSystem = normalizePaymentTerm(systemTerm);
  if (fromSystem) return fromSystem;
  const d = Math.max(0, Math.round(fallbackDays));
  switch (d) {
    case 0:
      return 'DUE_ON_RECEIPT';
    case 7:
      return 'NET_7';
    case 14:
      return 'NET_14';
    case 15:
      return 'NET_15';
    case 30:
      return 'NET_30';
    case 45:
      return 'NET_45';
    case 60:
      return 'NET_60';
    default:
      return `CUSTOM:${d}`;
  }
}

export function computeDueDateForTerm(issueDateStr: string, term: string): string {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec((issueDateStr || '').trim());
  const base = match
    ? new Date(Date.UTC(Number(match[1]), Number(match[2]) - 1, Number(match[3])))
    : new Date();
  const normalized = normalizePaymentTerm(term) ?? 'NET_30';

  const formatUtcDate = (d: Date) => {
    const y = d.getUTCFullYear();
    const m = String(d.getUTCMonth() + 1).padStart(2, '0');
    const day = String(d.getUTCDate()).padStart(2, '0');
    return `${y}-${m}-${day}`;
  };

  if (normalized === 'DUE_ON_RECEIPT') {
    return formatUtcDate(base);
  }
  if (normalized === 'EOM') {
    const eom = new Date(Date.UTC(base.getUTCFullYear(), base.getUTCMonth() + 1, 0));
    return formatUtcDate(eom);
  }
  if (normalized === 'EOM_NEXT') {
    const eomNext = new Date(Date.UTC(base.getUTCFullYear(), base.getUTCMonth() + 2, 0));
    return formatUtcDate(eomNext);
  }

  let days = 30;
  if (normalized === 'NET_7') days = 7;
  else if (normalized === 'NET_14') days = 14;
  else if (normalized === 'NET_15') days = 15;
  else if (normalized === 'NET_30') days = 30;
  else if (normalized === 'NET_45') days = 45;
  else if (normalized === 'NET_60') days = 60;
  else if (normalized.startsWith('CUSTOM:')) {
    const parsed = parseInt(normalized.slice(7), 10);
    if (!Number.isNaN(parsed) && parsed >= 0) days = parsed;
  }

  const target = new Date(base.getTime());
  target.setUTCDate(target.getUTCDate() + days);
  return formatUtcDate(target);
}
