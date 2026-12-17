/**
 * Compile-time / bundle-time pack flags for Vite.
 * In Open Core (`ECLocalCRM-Core`), `it-pack` is enabled by default as the free
 * reference industry pack.
 */
export const BUILD_IT_PACK_ENABLED: boolean =
  import.meta.env.VITE_ENABLE_IT_PACK !== 'false';

export const BUILD_ENTERPRISE_PACK_ENABLED: boolean =
  import.meta.env.VITE_ENABLE_ENTERPRISE_PACK === 'true';
