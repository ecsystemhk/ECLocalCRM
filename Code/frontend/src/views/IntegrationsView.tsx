import React, { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import {
  Mail,
  FileArchive,
  ShieldCheck,
  MessageCircle,
  CheckCircle2,
  AlertTriangle,
  FolderOpen,
  ExternalLink,
  RefreshCw,
  Copy,
  Check,
  Send,
  Lock,
  Globe,
  Briefcase,
  HardHat,
  Package,
  Building2,
  Sparkles,
} from 'lucide-react';
import {
  Client,
  CompanyProfile,
  Document,
  IntegrationConfig,
  DomainSslCheckItem,
  CustomExtensionsConfig,
  MessageTemplatesConfig,
  fetchClients,
  fetchCompanyProfile,
  fetchDocuments,
  fetchIntegrations,
  fetchMessageTemplates,
  updateIntegrationConfig,
  fetchDomainSsl,
  probeDomainSsl,
  draftOutlookEmail,
  openExternalUrl,
  fetchCustomExtensions,
} from '../services/api';
import { KpiCard } from '../components/ui/KpiCard';
import { FilterTabs } from '../components/ui/FilterTabs';
import { CompanyAvatar } from '../components/ui/CompanyAvatar';
import { getPrimaryCurrency } from '../services/currencyStore';
import {
  BUILD_IT_PACK_ENABLED,
  BUILD_ENTERPRISE_PACK_ENABLED,
} from '../packs/buildFlags';

type IntegrationTab = 'overview' | 'sector_packs' | 'outlook' | 'ssl' | 'whatsapp';

export const IntegrationsView: React.FC = () => {
  const { t } = useTranslation(['integrations', 'common']);
  const [activeTab, setActiveTab] = useState<IntegrationTab>('overview');
  const [clients, setClients] = useState<Client[]>([]);
  const [documents, setDocuments] = useState<Document[]>([]);
  const [configs, setConfigs] = useState<IntegrationConfig[]>([]);
  const [customExt, setCustomExt] = useState<CustomExtensionsConfig | null>(null);
  const [companyProfile, setCompanyProfile] = useState<CompanyProfile | null>(null);
  const [msgTemplates, setMsgTemplates] = useState<MessageTemplatesConfig | null>(null);
  const [bannerMsg, setBannerMsg] = useState<{ type: 'ok' | 'err'; text: string } | null>(null);

  // Outlook state
  const [outlookClientId, setOutlookClientId] = useState<number>(0);
  const [outlookProject, setOutlookProject] = useState<string>('');
  const [selectedOutlookDocId, setSelectedOutlookDocId] = useState<number>(0);
  const [outlookRecipient, setOutlookRecipient] = useState('');
  const [outlookSubject, setOutlookSubject] = useState('');
  const [outlookBody, setOutlookBody] = useState('');
  const [draftingOutlook, setDraftingOutlook] = useState(false);

  // Domain & SSL Monitor state
  const [sslItems, setSslItems] = useState<DomainSslCheckItem[]>([]);
  const [probingSsl, setProbingSsl] = useState(false);

  // WhatsApp Follow-Up state
  const [waClientId, setWaClientId] = useState<number>(0);
  const [waProject, setWaProject] = useState<string>('');
  const [selectedWaDocId, setSelectedWaDocId] = useState<number>(0);
  const [waPhone, setWaPhone] = useState('');
  const [waBody, setWaBody] = useState('');
  const [waCopied, setWaCopied] = useState(false);

  const activeClients = useMemo(
    () =>
      clients.filter(
        (c) =>
          c.is_visible &&
          ![
            'Declined',
            'Proj: Declined',
            'Sales: Declined',
            'Discontinued',
            'Cancelled',
            'Inactive',
            'Sales: N/A',
          ].includes(c.status)
      ),
    [clients]
  );

  const clientMap = useMemo(() => {
    const map = new Map<number, Client>();
    clients.forEach((c) => map.set(c.id, c));
    return map;
  }, [clients]);

  useEffect(() => {
    fetchClients()
      .then((clis) => {
        setClients(clis);
        const firstActive = clis.find(
          (c) =>
            c.is_visible &&
            ![
              'Declined',
              'Proj: Declined',
              'Sales: Declined',
              'Discontinued',
              'Cancelled',
              'Inactive',
              'Sales: N/A',
            ].includes(c.status)
        );
        if (firstActive || clis.length > 0) {
          const cid = (firstActive ?? clis[0]).id;
          setOutlookClientId(cid);
          setWaClientId(cid);
        }
      })
      .catch(() => {});
    fetchDocuments()
      .then((docs) => {
        const latest = docs.filter((d) => d.is_latest_revision);
        setDocuments(latest);
      })
      .catch(() => {});
    fetchCompanyProfile()
      .then(setCompanyProfile)
      .catch(() => {});
    fetchMessageTemplates()
      .then(setMsgTemplates)
      .catch(() => {});
    fetchDomainSsl()
      .then(setSslItems)
      .catch(() => {});
    fetchCustomExtensions()
      .then((ext) => {
        setCustomExt(ext);
      })
      .catch(() => {});
    fetchIntegrations()
      .then(setConfigs)
      .catch(() => {});
  }, []);

  useEffect(() => {
    if (activeTab === 'ssl' && sslItems.length === 0) {
      fetchDomainSsl()
        .then(setSslItems)
        .catch(() => {});
    }
  }, [activeTab, sslItems.length]);

  const renderMessageTemplate = (
    raw: string,
    cl: Client | undefined,
    projName: string,
    doc: Document | null
  ): string => {
    const matchedProj = projName
      ? cl?.projects?.find((p) => p.name === projName)
      : undefined;
    const contactName =
      matchedProj?.notes?.trim() ||
      cl?.contact_person?.trim() ||
      cl?.company_name ||
      '';
    const cur = doc?.currency || getPrimaryCurrency();
    const amt = doc
      ? Number(doc.total_amount || 0).toLocaleString('en-US', {
          minimumFractionDigits: 2,
          maximumFractionDigits: 2,
        })
      : '';
    return raw
      .replace(/\{\{CompanyName\}\}/g, companyProfile?.company_name_en || '')
      .replace(/\{\{CompanyNameTC\}\}/g, companyProfile?.company_name_tc || '')
      .replace(/\{\{ClientName\}\}/g, cl?.company_name || '')
      .replace(/\{\{ContactName\}\}/g, contactName)
      .replace(/\{\{ProjectName\}\}/g, projName)
      .replace(/\{\{DocType\}\}/g, doc?.doc_type || '')
      .replace(/\{\{DocNumber\}\}/g, doc?.doc_number || '')
      .replace(/\{\{Currency\}\}/g, cur)
      .replace(/\{\{Amount\}\}/g, amt)
      .replace(/\{\{Reference\}\}/g, doc?.reference || '')
      .trim();
  };

  const outlookClient = useMemo(
    () => clientMap.get(outlookClientId),
    [clientMap, outlookClientId]
  );
  const outlookDocs = useMemo(
    () => documents.filter((d) => d.client_id === outlookClientId),
    [documents, outlookClientId]
  );
  const selectedOutlookDoc = useMemo(
    () => outlookDocs.find((d) => d.id === selectedOutlookDocId) ?? null,
    [outlookDocs, selectedOutlookDocId]
  );

  useEffect(() => {
    if (!outlookClient) return;
    const matchedProj = outlookProject
      ? outlookClient.projects?.find((p) => p.name === outlookProject)
      : undefined;
    setOutlookRecipient(
      matchedProj?.owner_email?.trim() || outlookClient.email || ''
    );
    if (msgTemplates) {
      if (selectedOutlookDoc) {
        setOutlookSubject(
          renderMessageTemplate(
            msgTemplates.outlook_doc_subject,
            outlookClient,
            outlookProject,
            selectedOutlookDoc
          )
        );
        setOutlookBody(
          renderMessageTemplate(
            msgTemplates.outlook_doc_body,
            outlookClient,
            outlookProject,
            selectedOutlookDoc
          )
        );
      } else {
        setOutlookSubject(
          renderMessageTemplate(
            msgTemplates.outlook_general_subject,
            outlookClient,
            outlookProject,
            null
          )
        );
        setOutlookBody(
          renderMessageTemplate(
            msgTemplates.outlook_general_body,
            outlookClient,
            outlookProject,
            null
          )
        );
      }
    }
  }, [outlookClient, outlookProject, selectedOutlookDoc, msgTemplates, companyProfile]);

  const waClient = useMemo(
    () => clientMap.get(waClientId),
    [clientMap, waClientId]
  );
  const waDocs = useMemo(
    () => documents.filter((d) => d.client_id === waClientId),
    [documents, waClientId]
  );
  const selectedWaDoc = useMemo(
    () => waDocs.find((d) => d.id === selectedWaDocId) ?? null,
    [waDocs, selectedWaDocId]
  );

  useEffect(() => {
    if (!waClient) return;
    const matchedProj = waProject
      ? waClient.projects?.find((p) => p.name === waProject)
      : undefined;
    const rawPhone = matchedProj?.owner_phone?.trim() || waClient.phone || '';
    setWaPhone(rawPhone.replace(/[^0-9]/g, ''));
    if (msgTemplates) {
      if (selectedWaDoc) {
        const tpl =
          selectedWaDoc.doc_type.toUpperCase() === 'INVOICE'
            ? msgTemplates.whatsapp_invoice_body
            : msgTemplates.whatsapp_quote_body;
        setWaBody(
          renderMessageTemplate(tpl, waClient, waProject, selectedWaDoc)
        );
      } else {
        setWaBody(
          renderMessageTemplate(
            msgTemplates.whatsapp_general_body,
            waClient,
            waProject,
            null
          )
        );
      }
    }
  }, [waClient, waProject, selectedWaDoc, msgTemplates, companyProfile]);

  const handleToggleProvider = async (cfg: IntegrationConfig) => {
    try {
      const updated = await updateIntegrationConfig(cfg.provider, {
        is_enabled: !cfg.is_enabled,
        config_json: cfg.config_json,
      });
      setConfigs((prev) =>
        prev.map((c) => (c.provider === cfg.provider ? updated : c))
      );
      setBannerMsg({ type: 'ok', text: t('integrations:messages.toggleSaved') });
    } catch (e: unknown) {
      setBannerMsg({
        type: 'err',
        text: e instanceof Error ? e.message : String(e),
      });
    }
  };

  const handleOutlookDraft = async () => {
    setDraftingOutlook(true);
    setBannerMsg(null);
    try {
      const res = await draftOutlookEmail({
        document_id: selectedOutlookDocId > 0 ? selectedOutlookDocId : null,
        client_id: outlookClientId > 0 ? outlookClientId : null,
        project_name: outlookProject.trim() || null,
        recipient_email: outlookRecipient.trim() || null,
        subject: outlookSubject.trim() || null,
        body: outlookBody.trim() || null,
      });
      const msgText =
        typeof res.message === 'string' && res.message.trim().length > 0
          ? res.message
          : t('integrations:status.ready');
      setBannerMsg({ type: 'ok', text: msgText });
    } catch (e: unknown) {
      setBannerMsg({
        type: 'err',
        text: e instanceof Error ? e.message : String(e),
      });
    } finally {
      setDraftingOutlook(false);
    }
  };

  const handleProbeSsl = async () => {
    setProbingSsl(true);
    setBannerMsg(null);
    try {
      const items = await probeDomainSsl();
      setSslItems(items);
    } catch (e: unknown) {
      setBannerMsg({
        type: 'err',
        text: e instanceof Error ? e.message : String(e),
      });
    } finally {
      setProbingSsl(false);
    }
  };

  const itPackOn = BUILD_IT_PACK_ENABLED && Boolean(customExt?.enable_it_industry_pack);

  const allProviderCards: Array<{
    key: 'outlook' | 'domain_ssl' | 'whatsapp';
    tab: IntegrationTab;
    icon: React.ReactNode;
    accent: string;
    packBadge: string;
    packBadgeStyle: string;
    visible: boolean;
  }> = [
    {
      key: 'outlook',
      tab: 'outlook',
      icon: <Mail className="w-5 h-5 text-blue-600" />,
      accent: 'border-l-4 border-l-blue-600',
      packBadge: t('integrations:packs.coreBadge'),
      packBadgeStyle: 'bg-blue-50 text-blue-700 border-blue-200',
      visible: true,
    },
    {
      key: 'whatsapp',
      tab: 'whatsapp',
      icon: <MessageCircle className="w-5 h-5 text-emerald-600" />,
      accent: 'border-l-4 border-l-emerald-600',
      packBadge: t('integrations:packs.coreBadge'),
      packBadgeStyle: 'bg-blue-50 text-blue-700 border-blue-200',
      visible: true,
    },
    {
      key: 'domain_ssl',
      tab: 'ssl',
      icon: <ShieldCheck className="w-5 h-5 text-amber-600" />,
      accent: 'border-l-4 border-l-amber-500',
      packBadge: t('integrations:packs.itPackBadge'),
      packBadgeStyle: 'bg-amber-50 text-amber-700 border-amber-200',
      visible: itPackOn,
    },
  ];

  const providerCards = allProviderCards.filter((c) => c.visible);
  const isProviderEnabled = (providerKey: string): boolean => {
    const cfg = configs.find((c) => c.provider === providerKey);
    return cfg ? cfg.is_enabled : true;
  };
  const outlookEnabled = isProviderEnabled('outlook');
  const whatsappEnabled = isProviderEnabled('whatsapp');
  const sslEnabled = itPackOn && isProviderEnabled('domain_ssl');

  const enabledCount = providerCards.filter((c) => isProviderEnabled(c.key)).length;
  const sslConfiguredCount = sslItems.filter((i) => i.domain_url.trim().length > 0).length;
  const sslAlertCount = sslItems.filter(
    (i) => i.status === 'ExpiringSoon' || i.status === 'Expired'
  ).length;

  const navTabs = [
    { id: 'overview', label: t('integrations:tabs.overview'), count: providerCards.length },
    { id: 'sector_packs', label: t('integrations:tabs.sectorPacks'), count: 6 },
    ...(outlookEnabled ? [{ id: 'outlook', label: t('integrations:tabs.outlook') }] : []),
    ...(whatsappEnabled ? [{ id: 'whatsapp', label: t('integrations:tabs.whatsapp') }] : []),
    ...(sslEnabled
      ? [{ id: 'ssl', label: t('integrations:tabs.ssl'), count: sslConfiguredCount }]
      : []),
  ];

  return (
    <div className="space-y-6">
      {/* Header */}
      <div className="flex flex-col md:flex-row md:items-center md:justify-between gap-4">
        <div>
          <h1 className="text-xl font-bold text-slate-900 tracking-tight">
            {t('integrations:title')}
          </h1>
          <p className="text-xs text-slate-500 mt-0.5">{t('integrations:subtitle')}</p>
        </div>
      </div>

      {/* KPI Row */}
      <div className={`grid grid-cols-1 ${sslEnabled ? 'md:grid-cols-4' : 'md:grid-cols-2'} gap-4`}>
        <KpiCard
          label={t('integrations:kpi.enabledConnectors')}
          value={`${enabledCount} / ${providerCards.length}`}
          subtext={t('integrations:kpi.enabledSub')}
          icon={CheckCircle2}
          accent="blue"
        />
        {sslEnabled && (
          <>
            <KpiCard
              label={t('integrations:kpi.sslMonitored')}
              value={String(sslConfiguredCount)}
              subtext={t('integrations:kpi.sslSub')}
              icon={Globe}
              accent="emerald"
            />
            <KpiCard
              label={t('integrations:kpi.sslAlerts')}
              value={String(sslAlertCount)}
              subtext={t('integrations:kpi.sslAlertsSub')}
              icon={AlertTriangle}
              accent={sslAlertCount > 0 ? 'amber' : 'emerald'}
            />
          </>
        )}
        <KpiCard
          label={t('integrations:kpi.privacyMode')}
          value={t('integrations:kpi.privacyModeVal')}
          subtext={t('integrations:kpi.privacySub')}
          icon={Lock}
          accent="blue"
        />
      </div>

      {bannerMsg && (
        <div
          className={`px-4 py-3 rounded-lg border text-xs font-medium flex items-center justify-between ${
            bannerMsg.type === 'ok'
              ? 'bg-emerald-50 border-emerald-200 text-emerald-800'
              : 'bg-rose-50 border-rose-200 text-rose-800'
          }`}
        >
          <span>{bannerMsg.text}</span>
          <button
            onClick={() => setBannerMsg(null)}
            className="text-slate-400 hover:text-slate-600 ml-4"
          >
            ✕
          </button>
        </div>
      )}

      {/* Navigation Tabs */}
      <FilterTabs
        tabs={navTabs}
        activeTab={activeTab}
        onChange={(id) => setActiveTab(id as IntegrationTab)}
      />

      {/* Tab 1: Overview Cards + Modular Add-On Packs */}
      {(activeTab === 'overview' || activeTab === 'sector_packs') && (
        <div className="space-y-6">
          {activeTab === 'overview' && (
          <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
            {providerCards.map((card) => {
              const cfg = configs.find((c) => c.provider === card.key);
              const isEnabled = cfg ? cfg.is_enabled : true;
              return (
                <div
                  key={card.key}
                  className={`bg-white rounded-lg border border-slate-200/80 shadow-sm p-5 flex flex-col justify-between ${card.accent}`}
                >
                  <div>
                    <div className="flex items-start justify-between gap-3">
                      <div className="flex items-center gap-3">
                        <div className="w-10 h-10 rounded-lg bg-slate-50 border border-slate-200/80 flex items-center justify-center">
                          {card.icon}
                        </div>
                        <div>
                          <div className="flex flex-wrap items-center gap-2">
                            <h3 className="text-sm font-semibold text-slate-900">
                              {t(`integrations:providers.${card.key}.name`)}
                            </h3>
                            <span
                              className={`px-2 py-0.5 rounded-md text-[10px] font-semibold border ${card.packBadgeStyle}`}
                            >
                              {card.packBadge}
                            </span>
                          </div>
                          <span
                            className={`inline-flex items-center gap-1.5 px-2 py-0.5 rounded-md text-[11px] font-medium mt-1 ${
                              isEnabled
                                ? 'bg-emerald-50 text-emerald-700 border border-emerald-200'
                                : 'bg-slate-100 text-slate-600 border border-slate-200'
                            }`}
                          >
                            <span
                              className={`w-1.5 h-1.5 rounded-full ${
                                isEnabled ? 'bg-emerald-500' : 'bg-slate-400'
                              }`}
                            />
                            {isEnabled
                              ? t('integrations:status.enabled')
                              : t('integrations:status.disabled')}
                          </span>
                        </div>
                      </div>
                    </div>
                    <p className="text-xs text-slate-600 mt-3 leading-relaxed">
                      {t(`integrations:providers.${card.key}.desc`)}
                    </p>
                  </div>

                  <div className="flex items-center justify-between pt-4 mt-4 border-t border-slate-100">
                    <span className="text-[11px] font-mono text-slate-400">
                      {cfg?.last_sync_at
                        ? `${t('integrations:status.lastRun')}: ${cfg.last_sync_at.slice(0, 16).replace('T', ' ')}`
                        : t('integrations:status.ready')}
                    </span>
                    <div className="flex items-center gap-2">
                      {cfg && (
                        <button
                          onClick={() => handleToggleProvider(cfg)}
                          className="px-2.5 py-1.5 text-xs font-medium rounded-md border border-slate-200 text-slate-700 hover:bg-slate-50"
                        >
                          {isEnabled
                            ? t('integrations:actions.disable')
                            : t('integrations:actions.enable')}
                        </button>
                      )}
                      {isEnabled && (
                        <button
                          onClick={() => setActiveTab(card.tab)}
                          className="px-3 py-1.5 text-xs font-medium rounded-md bg-blue-600 hover:bg-blue-700 text-white shadow-sm"
                        >
                          {t('integrations:actions.openTool')}
                        </button>
                      )}
                    </div>
                  </div>
                </div>
              );
            })}
          </div>
          )}

          {/* Sector-Specific Industry Packs Showcase (Teaser Cards) */}
          <div
            className="bg-white rounded-lg border border-slate-200/80 shadow-sm p-5 space-y-4"
            data-testid="sector-packs-showcase"
          >
            <div className="flex flex-col md:flex-row md:items-center md:justify-between gap-3 border-b border-slate-100 pb-3.5">
              <div>
                <h2 className="text-sm font-bold text-slate-900 tracking-tight">
                  {t('integrations:sectorPacks.sectionTitle')}
                </h2>
                <p className="text-xs text-slate-500 mt-0.5">
                  {t('integrations:sectorPacks.sectionSubtitle')}
                </p>
              </div>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
              {[
                {
                  key: 'it_pack',
                  icon: <ShieldCheck className="w-4 h-4 text-emerald-600" />,
                  accent: 'border-l-4 border-l-emerald-500',
                  isFree: true,
                },
                {
                  key: 'pro_services',
                  icon: <Briefcase className="w-4 h-4 text-blue-600" />,
                  accent: 'border-l-4 border-l-blue-600',
                  isFree: false,
                },
                {
                  key: 'engineering',
                  icon: <HardHat className="w-4 h-4 text-amber-600" />,
                  accent: 'border-l-4 border-l-amber-500',
                  isFree: false,
                },
                {
                  key: 'trading',
                  icon: <Package className="w-4 h-4 text-blue-600" />,
                  accent: 'border-l-4 border-l-blue-600',
                  isFree: false,
                },
                {
                  key: 'property',
                  icon: <Building2 className="w-4 h-4 text-emerald-600" />,
                  accent: 'border-l-4 border-l-emerald-500',
                  isFree: false,
                },
                {
                  key: 'agency',
                  icon: <Sparkles className="w-4 h-4 text-amber-600" />,
                  accent: 'border-l-4 border-l-amber-500',
                  isFree: false,
                },
              ].map((pack) => {
                const isUnlocked = pack.isFree || BUILD_ENTERPRISE_PACK_ENABLED;
                return (
                  <div
                    key={pack.key}
                    data-testid={`sector-pack-card-${pack.key}`}
                    className={`rounded-lg border border-slate-200/80 bg-slate-50/40 p-4 flex flex-col justify-between ${pack.accent}`}
                  >
                    <div>
                      <div className="flex items-start justify-between gap-2">
                        <div className="flex items-center gap-2.5">
                          <div className="w-8 h-8 rounded-md bg-white border border-slate-200 flex items-center justify-center shrink-0">
                            {pack.icon}
                          </div>
                          <div>
                            <h3 className="text-xs font-semibold text-slate-900 leading-snug">
                              {t(`integrations:sectorPacks.items.${pack.key}.name`)}
                            </h3>
                            <div className="text-[11px] font-medium text-blue-600 mt-0.5">
                              {t(`integrations:sectorPacks.items.${pack.key}.target`)}
                            </div>
                          </div>
                        </div>
                      </div>

                      <p className="text-xs text-slate-600 mt-2.5 leading-relaxed">
                        {t(`integrations:sectorPacks.items.${pack.key}.desc`)}
                      </p>
                    </div>

                    <div className="flex items-center justify-between pt-3 mt-3 border-t border-slate-200/70">
                      <span
                        className={`inline-flex items-center gap-1.5 px-2 py-0.5 rounded-md text-[10px] font-semibold border ${
                          pack.isFree
                            ? 'bg-emerald-50 text-emerald-700 border-emerald-200'
                            : 'bg-blue-50 text-blue-700 border-blue-200'
                        }`}
                      >
                        <span
                          className={`w-1.5 h-1.5 rounded-full ${
                            isUnlocked ? 'bg-emerald-500' : 'bg-blue-500'
                          }`}
                        />
                        {pack.isFree
                          ? t('integrations:sectorPacks.badgeIncludedFree')
                          : t('integrations:sectorPacks.badgeEnterprise')}
                      </span>

                      <span className="text-[11px] font-medium text-slate-500">
                        {pack.isFree
                          ? t('integrations:sectorPacks.statusActiveFree')
                          : isUnlocked
                          ? t('integrations:sectorPacks.statusEnterpriseUnlocked')
                          : t('integrations:sectorPacks.statusEnterpriseOnly')}
                      </span>
                    </div>
                  </div>
                );
              })}
            </div>

            <div className="rounded-md border border-blue-200 bg-blue-50/60 px-4 py-3 flex flex-col sm:flex-row sm:items-center sm:justify-between gap-3">
              <div>
                <div className="text-xs font-semibold text-blue-900">
                  {t('integrations:sectorPacks.bannerTitle')}
                </div>
                <div className="text-[11px] text-blue-800 mt-0.5">
                  {t('integrations:sectorPacks.bannerDesc')}
                </div>
              </div>
              <button
                type="button"
                onClick={() =>
                  void openExternalUrl('https://www.ecitsystem.com/projects/eclocalcrm-enterprise')
                }
                className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md text-xs font-semibold bg-white border border-blue-300 text-blue-700 hover:bg-blue-50 shrink-0"
              >
                <span>{t('integrations:sectorPacks.exploreEnterpriseBtn')}</span>
                <ExternalLink className="w-3 h-3" />
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Tab 2: Microsoft Outlook 1-Click Draft Composer */}
      {activeTab === 'outlook' && (
        <div className="bg-white rounded-lg border border-slate-200/80 shadow-sm p-6 max-w-3xl space-y-5">
          <div className="flex items-center gap-3 border-b border-slate-100 pb-4">
            <div className="w-10 h-10 rounded-lg bg-blue-50 border border-blue-200 flex items-center justify-center">
              <Mail className="w-5 h-5 text-blue-600" />
            </div>
            <div>
              <h2 className="text-base font-semibold text-slate-900">
                {t('integrations:outlook.title')}
              </h2>
              <p className="text-xs text-slate-500">{t('integrations:outlook.desc')}</p>
            </div>
          </div>

          <div className="space-y-4">
            <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
              <div>
                <label className="block text-xs font-medium text-slate-700 mb-1">
                  {t('integrations:outlook.selectClient')}
                </label>
                <select
                  value={outlookClientId}
                  onChange={(e) => {
                    const nextCid = Number(e.target.value);
                    setOutlookClientId(nextCid);
                    setOutlookProject('');
                    setSelectedOutlookDocId(0);
                  }}
                  className="w-full px-3 py-2 text-xs rounded-md border border-slate-300 focus:ring-2 focus:ring-blue-500"
                >
                  {activeClients.map((cl) => (
                    <option key={cl.id} value={cl.id}>
                      {cl.customer_no ? `${cl.customer_no} · ` : ''}
                      {cl.company_name}
                    </option>
                  ))}
                </select>
              </div>
              <div>
                <label className="block text-xs font-medium text-slate-700 mb-1">
                  {t('integrations:outlook.selectProject')}
                </label>
                <select
                  value={outlookProject}
                  onChange={(e) => setOutlookProject(e.target.value)}
                  className="w-full px-3 py-2 text-xs rounded-md border border-slate-300 focus:ring-2 focus:ring-blue-500"
                >
                  <option value="">{t('integrations:outlook.projectGeneral')}</option>
                  {(outlookClient?.projects ?? []).map((p, idx) => (
                    <option key={`${p.name}-${idx}`} value={p.name}>
                      {p.name}
                      {p.notes ? ` (${p.notes})` : ''}
                    </option>
                  ))}
                </select>
              </div>
            </div>

            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">
                {t('integrations:outlook.selectDoc')}
              </label>
              <select
                value={selectedOutlookDocId}
                onChange={(e) => setSelectedOutlookDocId(Number(e.target.value))}
                className="w-full px-3 py-2 text-xs rounded-md border border-slate-300 focus:ring-2 focus:ring-blue-500 focus:border-blue-500 font-mono"
              >
                <option value={0}>{t('integrations:outlook.noDocOption')}</option>
                {outlookDocs.map((d) => (
                  <option key={d.id} value={d.id}>
                    [{d.doc_type}] {d.doc_number} ·{' '}
                    {d.currency || getPrimaryCurrency()}{' '}
                    {Number(d.total_amount || 0).toLocaleString('en-US', {
                      minimumFractionDigits: 2,
                    })}
                    {d.reference ? ` · ${d.reference}` : ''}
                  </option>
                ))}
              </select>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
              <div>
                <label className="block text-xs font-medium text-slate-700 mb-1">
                  {t('integrations:outlook.recipient')}
                </label>
                <input
                  type="email"
                  value={outlookRecipient}
                  onChange={(e) => setOutlookRecipient(e.target.value)}
                  placeholder={t('integrations:outlook.recipientPlaceholder')}
                  className="w-full px-3 py-2 text-xs rounded-md border border-slate-300 focus:ring-2 focus:ring-blue-500"
                />
              </div>
              <div>
                <label className="block text-xs font-medium text-slate-700 mb-1">
                  {t('integrations:outlook.subject')}
                </label>
                <input
                  type="text"
                  value={outlookSubject}
                  onChange={(e) => setOutlookSubject(e.target.value)}
                  placeholder={t('integrations:outlook.subjectPlaceholder')}
                  className="w-full px-3 py-2 text-xs rounded-md border border-slate-300 focus:ring-2 focus:ring-blue-500"
                />
              </div>
            </div>

            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">
                {t('integrations:outlook.body')}
              </label>
              <textarea
                rows={6}
                value={outlookBody}
                onChange={(e) => setOutlookBody(e.target.value)}
                placeholder={t('integrations:outlook.bodyPlaceholder')}
                className="w-full px-3 py-2 text-xs rounded-md border border-slate-300 focus:ring-2 focus:ring-blue-500"
              />
            </div>

            <div className="flex justify-end pt-2">
              <button
                onClick={handleOutlookDraft}
                disabled={draftingOutlook}
                className="inline-flex items-center gap-2 px-4 py-2 rounded-md text-xs font-semibold bg-blue-600 hover:bg-blue-700 text-white shadow-sm disabled:opacity-50"
              >
                <Send className="w-3.5 h-3.5" />
                {draftingOutlook
                  ? t('integrations:outlook.drafting')
                  : selectedOutlookDocId > 0
                  ? t('integrations:outlook.draftBtn')
                  : t('integrations:outlook.draftGenericBtn')}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Tab 4: Domain & SSL Certificate Expiry Monitor */}
      {activeTab === 'ssl' && (
        <div className="bg-white rounded-lg border border-slate-200/80 shadow-sm overflow-hidden">
          <div className="p-4 border-b border-slate-200 flex items-center justify-between">
            <div>
              <h2 className="text-sm font-semibold text-slate-900">
                {t('integrations:ssl.title')}
              </h2>
              <p className="text-xs text-slate-500">{t('integrations:ssl.desc')}</p>
            </div>
            <button
              onClick={handleProbeSsl}
              disabled={probingSsl}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md text-xs font-medium bg-blue-600 hover:bg-blue-700 text-white shadow-sm disabled:opacity-50"
            >
              <RefreshCw className={`w-3.5 h-3.5 ${probingSsl ? 'animate-spin' : ''}`} />
              {probingSsl
                ? t('integrations:ssl.probing')
                : t('integrations:ssl.probeBtn')}
            </button>
          </div>

          <div className="overflow-x-auto">
            <table className="w-full text-left border-collapse">
              <thead>
                <tr className="bg-slate-50/80 border-b border-slate-200 text-[11px] font-semibold text-slate-500 uppercase tracking-wider">
                  <th className="py-2.5 px-4">{t('integrations:ssl.colClient')}</th>
                  <th className="py-2.5 px-4">{t('integrations:ssl.colAgreement')}</th>
                  <th className="py-2.5 px-4">{t('integrations:ssl.colDomain')}</th>
                  <th className="py-2.5 px-4">{t('integrations:ssl.colSslExpiry')}</th>
                  <th className="py-2.5 px-4">{t('integrations:ssl.colDomainExpiry')}</th>
                  <th className="py-2.5 px-4">{t('integrations:ssl.colDaysRemaining')}</th>
                  <th className="py-2.5 px-4">{t('integrations:ssl.colStatus')}</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100 text-xs">
                {sslItems.length === 0 ? (
                  <tr>
                    <td colSpan={7} className="py-8 text-center text-slate-400">
                      {t('integrations:ssl.emptyHint')}
                    </td>
                  </tr>
                ) : (
                  sslItems.map((item) => {
                    const cl = clientMap.get(item.client_id);
                    const statusPill =
                      item.status === 'Healthy'
                        ? 'bg-emerald-50 text-emerald-700 border-emerald-200'
                        : item.status === 'ExpiringSoon'
                        ? 'bg-amber-50 text-amber-700 border-amber-200'
                        : item.status === 'Expired'
                        ? 'bg-rose-50 text-rose-700 border-rose-200'
                        : 'bg-slate-100 text-slate-600 border-slate-200';
                    const statusLabel =
                      item.status === 'Healthy'
                        ? t('integrations:ssl.statusHealthy')
                        : item.status === 'ExpiringSoon'
                        ? t('integrations:ssl.statusExpiringSoon')
                        : item.status === 'Expired'
                        ? t('integrations:ssl.statusExpired')
                        : t('integrations:ssl.statusUnconfigured');
                    return (
                      <tr key={item.schedule_id} className="hover:bg-blue-50/40">
                        <td className="py-2.5 px-4">
                          <div className="flex items-center gap-2">
                            <CompanyAvatar name={cl?.company_name ?? '?'} size="sm" />
                            <span className="font-medium text-slate-900">
                              {cl?.company_name ?? `#${item.client_id}`}
                            </span>
                          </div>
                        </td>
                        <td className="py-2.5 px-4 text-slate-700">{item.title}</td>
                        <td className="py-2.5 px-4 font-mono text-slate-700">
                          {item.domain_url || '—'}
                        </td>
                        <td className="py-2.5 px-4 font-mono tabular-nums text-slate-700">
                          {item.ssl_expiry_date || '—'}
                        </td>
                        <td className="py-2.5 px-4 font-mono tabular-nums text-slate-700">
                          {item.domain_expiry_date || '—'}
                        </td>
                        <td className="py-2.5 px-4 font-mono tabular-nums text-slate-700">
                          {item.days_remaining !== null
                            ? t('integrations:ssl.daysLeft', { days: item.days_remaining })
                            : '—'}
                        </td>
                        <td className="py-2.5 px-4">
                          <span
                            className={`inline-flex items-center px-2 py-0.5 rounded-md text-[11px] font-medium border ${statusPill}`}
                          >
                            {statusLabel}
                          </span>
                        </td>
                      </tr>
                    );
                  })
                )}
              </tbody>
            </table>
          </div>
        </div>
      )}

      {/* Tab 5: WhatsApp Quick Follow-Up Generator */}
      {activeTab === 'whatsapp' && (
        <div className="bg-white rounded-lg border border-slate-200/80 shadow-sm p-6 max-w-3xl space-y-5">
          <div className="flex items-center gap-3 border-b border-slate-100 pb-4">
            <div className="w-10 h-10 rounded-lg bg-emerald-50 border border-emerald-200 flex items-center justify-center">
              <MessageCircle className="w-5 h-5 text-emerald-600" />
            </div>
            <div>
              <h2 className="text-base font-semibold text-slate-900">
                {t('integrations:whatsapp.title')}
              </h2>
              <p className="text-xs text-slate-500">{t('integrations:whatsapp.desc')}</p>
            </div>
          </div>

          <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">
                {t('integrations:whatsapp.selectClient')}
              </label>
              <select
                value={waClientId}
                onChange={(e) => {
                  const nextCid = Number(e.target.value);
                  setWaClientId(nextCid);
                  setWaProject('');
                  setSelectedWaDocId(0);
                }}
                className="w-full px-3 py-2 text-xs rounded-md border border-slate-300"
              >
                {activeClients.map((cl) => (
                  <option key={cl.id} value={cl.id}>
                    {cl.customer_no ? `${cl.customer_no} · ` : ''}
                    {cl.company_name}
                  </option>
                ))}
              </select>
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">
                {t('integrations:whatsapp.selectProject')}
              </label>
              <select
                value={waProject}
                onChange={(e) => setWaProject(e.target.value)}
                className="w-full px-3 py-2 text-xs rounded-md border border-slate-300"
              >
                <option value="">{t('integrations:whatsapp.projectGeneral')}</option>
                {(waClient?.projects ?? []).map((p, idx) => (
                  <option key={`${p.name}-${idx}`} value={p.name}>
                    {p.name}
                    {p.notes ? ` (${p.notes})` : ''}
                  </option>
                ))}
              </select>
            </div>
          </div>

          <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">
                {t('integrations:whatsapp.selectDoc')}
              </label>
              <select
                value={selectedWaDocId}
                onChange={(e) => setSelectedWaDocId(Number(e.target.value))}
                className="w-full px-3 py-2 text-xs rounded-md border border-slate-300 font-mono"
              >
                <option value={0}>{t('integrations:whatsapp.noDocOption')}</option>
                {waDocs.map((d) => (
                  <option key={d.id} value={d.id}>
                    [{d.doc_type}] {d.doc_number} ·{' '}
                    {d.currency || getPrimaryCurrency()}{' '}
                    {Number(d.total_amount || 0).toLocaleString('en-US', {
                      minimumFractionDigits: 2,
                    })}
                    {d.reference ? ` · ${d.reference}` : ''}
                  </option>
                ))}
              </select>
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">
                {t('integrations:whatsapp.phone')}
              </label>
              <input
                type="text"
                value={waPhone}
                onChange={(e) => setWaPhone(e.target.value)}
                placeholder={t('integrations:whatsapp.phonePlaceholder')}
                className="w-full px-3 py-2 text-xs rounded-md border border-slate-300 font-mono"
              />
            </div>
          </div>

          <div>
            <label className="block text-xs font-medium text-slate-700 mb-1">
              {t('integrations:whatsapp.preview')}
            </label>
            <textarea
              rows={6}
              value={waBody}
              onChange={(e) => setWaBody(e.target.value)}
              className="w-full px-3 py-2 text-xs rounded-md border border-slate-300 bg-white text-slate-800 focus:ring-2 focus:ring-blue-500"
            />
          </div>

          <div className="flex items-center justify-end gap-2">
            <button
              onClick={() => {
                navigator.clipboard.writeText(waBody);
                setWaCopied(true);
                setTimeout(() => setWaCopied(false), 2000);
              }}
              className="inline-flex items-center gap-1.5 px-3 py-2 rounded-md text-xs font-medium border border-slate-200 text-slate-700 hover:bg-slate-50"
            >
              {waCopied ? (
                <Check className="w-3.5 h-3.5 text-emerald-600" />
              ) : (
                <Copy className="w-3.5 h-3.5" />
              )}
              {waCopied
                ? t('integrations:whatsapp.copied')
                : t('integrations:whatsapp.copyBtn')}
            </button>
            <button
              type="button"
              onClick={async () => {
                const digits = waPhone.replace(/[^0-9]/g, '');
                const waUrl = `https://wa.me/${digits}?text=${encodeURIComponent(waBody)}`;
                try {
                  await openExternalUrl(waUrl);
                } catch (e: unknown) {
                  setBannerMsg({
                    type: 'err',
                    text: e instanceof Error ? e.message : String(e),
                  });
                }
              }}
              className="inline-flex items-center gap-1.5 px-4 py-2 rounded-md text-xs font-semibold bg-emerald-600 hover:bg-emerald-700 text-white shadow-sm"
            >
              <MessageCircle className="w-3.5 h-3.5" />
              {t('integrations:whatsapp.openWaBtn')}
            </button>
          </div>
        </div>
      )}
    </div>
  );
};
