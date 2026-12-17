import i18n from 'i18next';
import { initReactI18next } from 'react-i18next';
import { getPrimaryCurrency } from './services/currencyStore';

import enCommon from './locales/en/common.json';
import enDashboard from './locales/en/dashboard.json';
import enClients from './locales/en/clients.json';
import enDocuments from './locales/en/documents.json';
import enManday from './locales/en/manday.json';
import enRecurring from './locales/en/recurring.json';
import enOtherIncome from './locales/en/otherIncome.json';
import enTemplates from './locales/en/templates.json';
import enSettings from './locales/en/settings.json';
import enSupport from './locales/en/support.json';
import enIntegrations from './locales/en/integrations.json';

import zhCommon from './locales/zh-HK/common.json';
import zhDashboard from './locales/zh-HK/dashboard.json';
import zhClients from './locales/zh-HK/clients.json';
import zhDocuments from './locales/zh-HK/documents.json';
import zhManday from './locales/zh-HK/manday.json';
import zhRecurring from './locales/zh-HK/recurring.json';
import zhOtherIncome from './locales/zh-HK/otherIncome.json';
import zhTemplates from './locales/zh-HK/templates.json';
import zhSettings from './locales/zh-HK/settings.json';
import zhSupport from './locales/zh-HK/support.json';
import zhIntegrations from './locales/zh-HK/integrations.json';

i18n
  .use({
    type: 'postProcessor',
    name: 'primaryCurrency',
    process(value: string) {
      const cur = getPrimaryCurrency();
      if (typeof value === 'string' && cur) {
        return value.replace(/\{\{currency\}\}/g, cur);
      }
      return value;
    },
  })
  .use(initReactI18next)
  .init({
  resources: {
    en: {
      common: enCommon,
      dashboard: enDashboard,
      clients: enClients,
      documents: enDocuments,
      manday: enManday,
      recurring: enRecurring,
      otherIncome: enOtherIncome,
      templates: enTemplates,
      settings: enSettings,
      support: enSupport,
      integrations: enIntegrations,
    },
    'zh-HK': {
      common: zhCommon,
      dashboard: zhDashboard,
      clients: zhClients,
      documents: zhDocuments,
      manday: zhManday,
      recurring: zhRecurring,
      otherIncome: zhOtherIncome,
      templates: zhTemplates,
      settings: zhSettings,
      support: zhSupport,
      integrations: zhIntegrations,
    },
  },
  lng: 'en',
  fallbackLng: 'en',
  defaultNS: 'common',
  ns: ['common', 'dashboard', 'clients', 'documents', 'manday', 'recurring', 'otherIncome', 'templates', 'settings', 'support', 'integrations'],
  interpolation: {
    escapeValue: false,
    defaultVariables: {
      currency: getPrimaryCurrency(),
    },
  },
  postProcess: ['primaryCurrency'],
});

export default i18n;
