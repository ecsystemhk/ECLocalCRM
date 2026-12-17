import { useSyncExternalStore } from 'react';
import i18n from '../i18n';

let currentPrimaryCurrency = 'HKD';
const listeners = new Set<() => void>();

export function getPrimaryCurrency(): string {
  return currentPrimaryCurrency;
}

export function setPrimaryCurrency(currency: string | undefined | null): void {
  const next = (currency ?? '').trim().toUpperCase() || 'HKD';
  if (next === currentPrimaryCurrency) return;
  currentPrimaryCurrency = next;
  listeners.forEach((l) => l());
  try {
    if (i18n.options?.interpolation) {
      i18n.options.interpolation.defaultVariables = {
        ...i18n.options.interpolation.defaultVariables,
        currency: next,
      };
    }
    i18n.emit('languageChanged', i18n.language);
  } catch {
    // Ignore if i18n not yet initialized
  }
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export function usePrimaryCurrency(): string {
  return useSyncExternalStore(subscribe, getPrimaryCurrency, getPrimaryCurrency);
}
