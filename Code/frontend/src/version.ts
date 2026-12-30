declare const __APP_FRONTEND_VERSION__: string | undefined;

export const FRONTEND_VERSION: string =
  typeof __APP_FRONTEND_VERSION__ !== 'undefined' ? __APP_FRONTEND_VERSION__ : 'V1.0.10';
