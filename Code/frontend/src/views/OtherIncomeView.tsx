import React, { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Coins, CreditCard, Edit2, Paperclip, Plus, Receipt, Settings2, Trash2, Wallet, X } from 'lucide-react';
import {
  Client,
  createOtherIncome,
  CustomExtensionsConfig,
  deleteOtherIncome,
  fetchClients,
  fetchCustomExtensions,
  fetchOtherIncome,
  openLocalFile,
  OtherIncomeEntry,
  stageAttachmentFile,
  updateCustomExtensions,
  updateOtherIncome,
} from '../services/api';
import { getPrimaryCurrency } from '../services/currencyStore';
import {
  AttachmentDropzone,
  CurrencyDisplay,
  DateDisplay,
  DenseTable,
  DrawerModal,
  FilterTabs,
  KpiCard,
} from '../components/ui';

interface OtherIncomeViewProps {
  onToast: (msg: string) => void;
  onInspectDocument?: (docNumber: string) => void;
  onOpenIncomeRecords?: () => void;
}

interface SplitAllocationRow {
  clientId: number | '';
  projectName: string;
  amount: string;
  isClientCredit: boolean;
}

const BASE_CHANNEL_OPTIONS = [
  'payment_platform',
  'app_store',
  'advertising',
  'sponsorship',
  'affiliate',
  'rebate',
  'instant_payment',
  'bank_interest',
  'grant',
  'other',
] as const;

const BASE_CURRENCY_OPTIONS = ['USD', 'EUR', 'GBP', 'HKD', 'JPY', 'SGD', 'CNY', 'AUD', 'CAD', 'TWD'];

export function OtherIncomeView({
  onToast,
  onInspectDocument,
  onOpenIncomeRecords,
}: OtherIncomeViewProps) {
  const { t } = useTranslation(['otherIncome', 'common', 'clients']);
  const primaryCurrency = getPrimaryCurrency();

  const [entries, setEntries] = useState<OtherIncomeEntry[]>([]);
  const [clients, setClients] = useState<Client[]>([]);
  const [customExt, setCustomExt] = useState<CustomExtensionsConfig | null>(null);
  const [channelsDrawerOpen, setChannelsDrawerOpen] = useState(false);
  const [newChannelInput, setNewChannelInput] = useState('');

  const currencyOptions = useMemo(
    () => Array.from(new Set([primaryCurrency, ...BASE_CURRENCY_OPTIONS])),
    [primaryCurrency],
  );

  const channelOptions = useMemo(() => {
    const configured = customExt?.other_income_channels?.length
      ? customExt.other_income_channels.filter((c) => c !== 'other' && c !== 'Other')
      : BASE_CHANNEL_OPTIONS.filter((c) => c !== 'other');
    const customFromEntries = entries
      .map((e) => e.channel.trim())
      .filter((ch) => ch && ch !== 'other' && ch !== 'Other' && !configured.includes(ch));
    return Array.from(new Set([...configured, ...customFromEntries, 'other']));
  }, [entries, customExt]);
  const [loading, setLoading] = useState(true);
  const [activeTab, setActiveTab] = useState<'all' | 'credits' | 'general'>('all');
  const [search, setSearch] = useState('');

  const [drawerOpen, setDrawerOpen] = useState(false);
  const [editingEntry, setEditingEntry] = useState<OtherIncomeEntry | null>(null);
  const [saving, setSaving] = useState(false);
  const [deleteTarget, setDeleteTarget] = useState<OtherIncomeEntry | null>(null);

  const [incomeDate, setIncomeDate] = useState(() => new Date().toISOString().slice(0, 10));
  const [channel, setChannel] = useState<string>('');
  const [customChannel, setCustomChannel] = useState('');
  const [title, setTitle] = useState('');
  const [originalCurrency, setOriginalCurrency] = useState('USD');
  const [grossAmount, setGrossAmount] = useState('0.00');
  const [platformFee, setPlatformFee] = useState('0.00');
  const [exchangeRate, setExchangeRate] = useState('');
  const [settlementCurrency, setSettlementCurrency] = useState(primaryCurrency);
  const [netSettledAmount, setNetSettledAmount] = useState('0.00');
  const [referenceNo, setReferenceNo] = useState('');
  const [clientId, setClientId] = useState<number | ''>('');
  const [projectName, setProjectName] = useState('');
  const [isClientCredit, setIsClientCredit] = useState(false);
  const [notes, setNotes] = useState('');
  const [attachmentFile, setAttachmentFile] = useState<File | null>(null);
  const [existingAttachmentPath, setExistingAttachmentPath] = useState<string | null>(null);

  const [splitMode, setSplitMode] = useState(false);
  const [splitRows, setSplitRows] = useState<SplitAllocationRow[]>([
    { clientId: '', projectName: '', amount: '0.00', isClientCredit: true },
    { clientId: '', projectName: '', amount: '0.00', isClientCredit: true },
  ]);

  async function reloadData() {
    setLoading(true);
    try {
      const [oi, cl] = await Promise.all([fetchOtherIncome(), fetchClients()]);
      setEntries(oi);
      setClients(cl);
      fetchCustomExtensions().then(setCustomExt).catch(() => {});
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    void reloadData();
  }, []);

  const activeClients = useMemo(
    () =>
      clients.filter(
        (c) =>
          c.is_visible &&
          c.status !== 'Declined' &&
          c.status !== 'Inactive' &&
          c.status !== 'Discontinued',
      ),
    [clients],
  );

  const selectedClient = useMemo(
    () => activeClients.find((c) => c.id === Number(clientId)) || null,
    [activeClients, clientId],
  );

  const netOriginal = useMemo(() => {
    const g = Number(grossAmount || 0);
    const f = Number(platformFee || 0);
    return Math.max(0, g - f);
  }, [grossAmount, platformFee]);

  const splitAllocatedTotal = useMemo(
    () => splitRows.reduce((sum, r) => sum + (Number(r.amount) || 0), 0),
    [splitRows],
  );
  const splitRemaining = useMemo(
    () => Number(netSettledAmount || 0) - splitAllocatedTotal,
    [netSettledAmount, splitAllocatedTotal],
  );

  function handleFxOrOriginalChange(
    nextGross: string,
    nextFee: string,
    nextRate: string,
    nextOrigCur: string,
  ) {
    const g = Number(nextGross || 0);
    const f = Number(nextFee || 0);
    const netOrig = Math.max(0, g - f);
    if (nextOrigCur === settlementCurrency) {
      setNetSettledAmount(netOrig.toFixed(2));
    } else if (nextRate.trim() !== '' && Number(nextRate) > 0) {
      setNetSettledAmount((netOrig * Number(nextRate)).toFixed(2));
    }
  }

  function openCreateDrawer() {
    setEditingEntry(null);
    setIncomeDate(new Date().toISOString().slice(0, 10));
    setChannel('');
    setCustomChannel('');
    setTitle('');
    setOriginalCurrency('USD');
    setGrossAmount('0.00');
    setPlatformFee('0.00');
    setExchangeRate('');
    setSettlementCurrency(primaryCurrency);
    setNetSettledAmount('0.00');
    setReferenceNo('');
    setClientId('');
    setProjectName('');
    setIsClientCredit(false);
    setNotes('');
    setAttachmentFile(null);
    setExistingAttachmentPath(null);
    setSplitMode(false);
    setSplitRows([
      { clientId: '', projectName: '', amount: '0.00', isClientCredit: true },
      { clientId: '', projectName: '', amount: '0.00', isClientCredit: true },
    ]);
    setDrawerOpen(true);
  }

  function openEditDrawer(row: OtherIncomeEntry) {
    setEditingEntry(row);
    setIncomeDate(row.income_date);
    if (channelOptions.includes(row.channel) && row.channel !== 'other' && row.channel !== 'Other') {
      setChannel(row.channel);
      setCustomChannel('');
    } else {
      setChannel('other');
      setCustomChannel(row.channel);
    }
    setTitle(row.title);
    setOriginalCurrency(row.original_currency || primaryCurrency);
    setGrossAmount(Number(row.gross_amount || 0).toFixed(2));
    setPlatformFee(Number(row.platform_fee || 0).toFixed(2));
    setExchangeRate(row.exchange_rate ? String(row.exchange_rate) : '');
    setSettlementCurrency(row.settlement_currency || primaryCurrency);
    setNetSettledAmount(Number(row.net_settled_amount || 0).toFixed(2));
    setReferenceNo(row.reference_no || '');
    setClientId(row.client_id ?? '');
    setProjectName(row.project_name || '');
    setIsClientCredit(Boolean(row.is_client_credit));
    setNotes(row.notes || '');
    setAttachmentFile(null);
    setExistingAttachmentPath(row.attachment_path || null);
    setSplitMode(false);
    setDrawerOpen(true);
  }

  async function handleSave(e: React.FormEvent) {
    e.preventDefault();
    const resolvedChannel =
      channel === 'other' || channel === 'Other' ? customChannel.trim() || 'other' : channel;
    if (!title.trim()) {
      onToast(t('common:validation.fieldRequired', { field: t('fieldTitle') }));
      return;
    }

    const totalNetNum = Number(netSettledAmount || 0);
    if (!editingEntry && splitMode) {
      if (Math.abs(splitRemaining) > 0.01) {
        onToast(
          t('splitMismatchError', {
            total: `${settlementCurrency} ${totalNetNum.toFixed(2)}`,
          }),
        );
        return;
      }
      setSaving(true);
      try {
        let stagingToken: string | null = null;
        if (attachmentFile) {
          const staged = await stageAttachmentFile(attachmentFile);
          stagingToken = staged.staging_token;
        }
        let sharedCommittedPath: string | null = existingAttachmentPath;
        const totalGrossNum = Number(grossAmount || 0);
        const totalFeeNum = Number(platformFee || 0);
        for (const row of splitRows) {
          const rowNet = Number(row.amount || 0);
          if (rowNet <= 0) continue;
          const ratio = totalNetNum > 0 ? rowNet / totalNetNum : 0;
          const rowGross = (totalGrossNum * ratio).toFixed(2);
          const rowFee = (totalFeeNum * ratio).toFixed(2);
          const rowTitle = row.projectName
            ? `${title.trim()} (${row.projectName})`
            : title.trim();
          const created = await createOtherIncome({
            income_date: incomeDate,
            channel: resolvedChannel,
            title: rowTitle,
            original_currency: originalCurrency,
            gross_amount: rowGross,
            platform_fee: rowFee,
            exchange_rate: exchangeRate.trim() ? exchangeRate.trim() : null,
            settlement_currency: settlementCurrency,
            net_settled_amount: rowNet.toFixed(2),
            reference_no: referenceNo.trim() || null,
            client_id: row.clientId === '' ? null : Number(row.clientId),
            project_name:
              row.clientId !== '' && row.projectName.trim() ? row.projectName.trim() : null,
            is_client_credit: row.clientId !== '' ? row.isClientCredit : false,
            attachment_staging_token: stagingToken,
            attachment_path: stagingToken ? null : sharedCommittedPath,
            notes: notes.trim() || null,
          });
          if (stagingToken) {
            stagingToken = null;
            sharedCommittedPath = created.attachment_path || null;
          }
        }
        onToast(t('toastCreated'));
        setDrawerOpen(false);
        await reloadData();
      } catch (err) {
        onToast(err instanceof Error ? err.message : String(err));
      } finally {
        setSaving(false);
      }
      return;
    }

    setSaving(true);
    try {
      let stagingToken: string | null = null;
      if (attachmentFile) {
        const staged = await stageAttachmentFile(attachmentFile);
        stagingToken = staged.staging_token;
      }
      const payload = {
        income_date: incomeDate,
        channel: resolvedChannel,
        title: title.trim(),
        original_currency: originalCurrency,
        gross_amount: Number(grossAmount || 0).toFixed(2),
        platform_fee: Number(platformFee || 0).toFixed(2),
        exchange_rate: exchangeRate.trim() ? exchangeRate.trim() : null,
        settlement_currency: settlementCurrency,
        net_settled_amount: totalNetNum.toFixed(2),
        reference_no: referenceNo.trim() || null,
        client_id: clientId === '' ? null : Number(clientId),
        project_name: clientId !== '' && projectName.trim() ? projectName.trim() : null,
        is_client_credit: clientId !== '' ? isClientCredit : false,
        attachment_staging_token: stagingToken,
        attachment_path: stagingToken ? null : existingAttachmentPath,
        notes: notes.trim() || null,
      };
      if (editingEntry) {
        await updateOtherIncome(editingEntry.id, payload);
        onToast(t('toastUpdated'));
      } else {
        await createOtherIncome(payload);
        onToast(t('toastCreated'));
      }
      setDrawerOpen(false);
      await reloadData();
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  }

  async function handleConfirmDelete() {
    if (!deleteTarget) return;
    try {
      await deleteOtherIncome(deleteTarget.id);
      setDeleteTarget(null);
      onToast(t('toastDeleted'));
      await reloadData();
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    }
  }

  const totalSettled = useMemo(
    () => entries.reduce((sum, e) => sum + Number(e.primary_currency_amount || 0), 0),
    [entries],
  );
  const unconvertedCount = useMemo(
    () => entries.filter((e) => e.primary_currency_amount === null).length,
    [entries],
  );
  const availableCreditsTotal = useMemo(
    () =>
      entries
        .filter((e) => e.is_client_credit && !e.applied_invoice_id && e.primary_currency_amount !== null)
        .reduce((sum, e) => sum + Number(e.primary_currency_amount || 0), 0),
    [entries],
  );
  const appliedCreditsTotal = useMemo(
    () =>
      entries
        .filter((e) => e.is_client_credit && Boolean(e.applied_invoice_id) && e.primary_currency_amount !== null)
        .reduce((sum, e) => sum + Number(e.primary_currency_amount || 0), 0),
    [entries],
  );

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    return entries.filter((e) => {
      if (activeTab === 'credits' && !(e.is_client_credit && !e.applied_invoice_id)) return false;
      if (activeTab === 'general' && e.client_id !== null) return false;
      if (!q) return true;
      return (
        e.title.toLowerCase().includes(q) ||
        e.channel.toLowerCase().includes(q) ||
        (e.client_name || '').toLowerCase().includes(q) ||
        (e.project_name || '').toLowerCase().includes(q) ||
        (e.reference_no || '').toLowerCase().includes(q)
      );
    });
  }, [entries, activeTab, search]);

  return (
    <div className="mx-auto max-w-6xl space-y-5" data-testid="other-income-view">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-4 border-b border-slate-200 pb-4">
        <div>
          <h2 className="text-lg font-semibold text-slate-900">{t('title')}</h2>
          <p className="text-xs text-slate-500">{t('subtitle')}</p>
        </div>
        <div className="flex items-center gap-2">
          <button
            type="button"
            data-testid="other-income-manage-channels-btn"
            onClick={() => setChannelsDrawerOpen(true)}
            className="inline-flex items-center gap-1.5 rounded-md border border-slate-300 bg-white px-3 py-2 text-xs font-medium text-slate-700 shadow-sm hover:bg-slate-50"
          >
            <Settings2 className="h-3.5 w-3.5 text-slate-600" />
            <span>{t('manageChannelsBtn')}</span>
          </button>
          {onOpenIncomeRecords && (
            <button
              type="button"
              data-testid="other-income-central-records-btn"
              onClick={onOpenIncomeRecords}
              className="inline-flex items-center gap-1.5 rounded-md border border-slate-300 bg-white px-3 py-2 text-xs font-medium text-slate-700 shadow-sm hover:bg-slate-50"
            >
              <Receipt className="h-3.5 w-3.5 text-blue-600" />
              <span>{t('clients:incomeRecordsBtn')}</span>
            </button>
          )}
          <button
            type="button"
            data-testid="other-income-new-btn"
            onClick={openCreateDrawer}
            className="inline-flex items-center gap-1.5 rounded-md bg-blue-600 px-3.5 py-2 text-xs font-semibold text-white shadow-sm hover:bg-blue-700"
          >
            <Plus className="h-3.5 w-3.5" />
            <span>{t('newBtn')}</span>
          </button>
        </div>
      </div>

      {/* KPIs */}
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-3">
        <KpiCard
          label={t('kpiTotalSettled')}
          value={<CurrencyDisplay amount={totalSettled} />}
          subtext={
            unconvertedCount > 0
              ? t('unconvertedExcludedNote', { count: unconvertedCount, currency: primaryCurrency })
              : t('kpiTotalSettledDesc')
          }
          icon={Wallet}
          accent="blue"
        />
        <KpiCard
          label={t('kpiAvailableCredits')}
          value={<CurrencyDisplay amount={availableCreditsTotal} />}
          subtext={t('kpiAvailableCreditsDesc')}
          icon={Coins}
          accent="emerald"
        />
        <KpiCard
          label={t('kpiAppliedCredits')}
          value={<CurrencyDisplay amount={appliedCreditsTotal} />}
          subtext={t('kpiAppliedCreditsDesc')}
          icon={CreditCard}
          accent="amber"
        />
      </div>

      {/* Filter & Table */}
      <div className="rounded-lg border border-slate-200/80 bg-white shadow-sm">
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-200 px-4 py-3">
          <FilterTabs
            activeTab={activeTab}
            onChange={(id) => setActiveTab(id as 'all' | 'credits' | 'general')}
            tabs={[
              { id: 'all', label: t('tabAll'), count: entries.length },
              {
                id: 'credits',
                label: t('tabCreditsAvailable'),
                count: entries.filter((e) => e.is_client_credit && !e.applied_invoice_id).length,
              },
              {
                id: 'general',
                label: t('tabGeneral'),
                count: entries.filter((e) => e.client_id === null).length,
              },
            ]}
          />
          <input
            type="text"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder={t('searchPlaceholder')}
            className="w-64 rounded-md border border-slate-200 px-3 py-1.5 text-xs text-slate-900 focus:border-blue-500 focus:outline-none"
          />
        </div>

        <DenseTable
          rows={filtered}
          rowKey={(r) => r.id}
          emptyMessage={loading ? '...' : t('emptyState')}
          columns={[
            {
              key: 'income_date',
              header: t('colDate'),
              render: (r) => <DateDisplay date={r.income_date} />,
            },
            {
              key: 'channel',
              header: t('colChannel'),
              render: (r) => (
                <span className="inline-flex items-center rounded-md border border-slate-200 bg-slate-50 px-2 py-0.5 text-xs font-medium text-slate-800">
                  {t(`channels.${r.channel}`, { defaultValue: r.channel })}
                </span>
              ),
            },
            {
              key: 'title',
              header: t('colTitle'),
              render: (r) => (
                <div>
                  <div className="font-medium text-slate-900">{r.title}</div>
                  {r.reference_no && (
                    <div className="font-mono text-[11px] text-slate-500">{r.reference_no}</div>
                  )}
                </div>
              ),
            },
            {
              key: 'original',
              header: t('colOriginal'),
              align: 'right',
              render: (r) => (
                <div className="font-mono text-xs tabular-nums text-slate-700">
                  <div>
                    {r.original_currency}{' '}
                    {Number(r.net_original_amount).toLocaleString('en-US', {
                      minimumFractionDigits: 2,
                      maximumFractionDigits: 2,
                    })}
                  </div>
                  {Number(r.platform_fee) > 0 && (
                    <div className="text-[10px] text-slate-400">
                      ({Number(r.gross_amount).toFixed(2)} - {Number(r.platform_fee).toFixed(2)})
                    </div>
                  )}
                </div>
              ),
            },
            {
              key: 'net_settled',
              header: t('colSettled'),
              align: 'right',
              render: (r) => (
                <div className="space-y-0.5 text-right">
                  <div className="font-mono text-xs font-semibold tabular-nums text-slate-900">
                    <CurrencyDisplay
                      amount={Number(r.net_settled_amount)}
                      currency={r.settlement_currency}
                    />
                  </div>
                  {r.primary_currency_amount === null && (
                    <div className="text-[10px] font-medium text-amber-700">
                      {t('badgeUnconverted', { currency: r.settlement_currency })}
                    </div>
                  )}
                </div>
              ),
            },
            {
              key: 'client',
              header: t('colClient'),
              render: (r) => {
                if (!r.client_id) {
                  return (
                    <span className="inline-flex items-center rounded-md border border-slate-200 bg-slate-50 px-2 py-0.5 text-[11px] font-medium text-slate-600">
                      {t('badgeGeneral')}
                    </span>
                  );
                }
                return (
                  <div className="space-y-1">
                    <div className="text-xs font-medium text-slate-800">
                      {r.client_name}
                      {r.project_name ? ` · ${r.project_name}` : ''}
                    </div>
                    {r.is_client_credit && !r.applied_invoice_id && (
                      <span className="inline-flex items-center gap-1 rounded-md border border-emerald-200 bg-emerald-50 px-2 py-0.5 text-[11px] font-medium text-emerald-700">
                        <span className="h-1.5 w-1.5 rounded-full bg-emerald-500" />
                        {t('badgeCreditAvailable')}
                      </span>
                    )}
                    {r.is_client_credit && r.applied_invoice_id && (
                      <button
                        type="button"
                        onClick={(ev) => {
                          ev.stopPropagation();
                          if (r.applied_invoice_number) onInspectDocument?.(r.applied_invoice_number);
                        }}
                        className="inline-flex items-center rounded-md border border-blue-200 bg-blue-50 px-2 py-0.5 font-mono text-[11px] font-medium text-blue-700 hover:bg-blue-100"
                      >
                        {t('badgeCreditApplied', {
                          docNo: r.applied_invoice_number || `#${r.applied_invoice_id}`,
                        })}
                      </button>
                    )}
                  </div>
                );
              },
            },
            {
              key: 'actions',
              header: t('colActions'),
              align: 'right',
              render: (r) => (
                <div className="inline-flex items-center gap-1">
                  {r.attachment_path && (
                    <button
                      type="button"
                      title={t('viewAttachmentBtn')}
                      onClick={() => void openLocalFile(r.attachment_path!, false)}
                      className="rounded p-1.5 text-blue-600 hover:bg-blue-50"
                    >
                      <Paperclip className="h-3.5 w-3.5" />
                    </button>
                  )}
                  <button
                    type="button"
                    onClick={() => openEditDrawer(r)}
                    className="rounded p-1.5 text-slate-500 hover:bg-slate-100 hover:text-blue-600"
                  >
                    <Edit2 className="h-3.5 w-3.5" />
                  </button>
                  <button
                    type="button"
                    onClick={() => setDeleteTarget(r)}
                    className="rounded p-1.5 text-slate-400 hover:bg-rose-50 hover:text-rose-600"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>
              ),
            },
          ]}
        />
      </div>

      {/* Create / Edit Drawer */}
      <DrawerModal
        open={drawerOpen}
        onClose={() => setDrawerOpen(false)}
        title={editingEntry ? t('drawerEditTitle') : t('drawerCreateTitle')}
      >
        <form
          onSubmit={handleSave}
          onPaste={(e) => {
            const items = e.clipboardData?.items;
            if (!items) return;
            for (const item of Array.from(items)) {
              if (item.kind === 'file') {
                const f = item.getAsFile();
                if (f) {
                  setAttachmentFile(f);
                  break;
                }
              }
            }
          }}
          className="space-y-4"
        >
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('fieldDate')} <span className="text-rose-600">*</span>
              </label>
              <input
                type="date"
                required
                value={incomeDate}
                onChange={(e) => setIncomeDate(e.target.value)}
                className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm text-slate-900"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('fieldChannel')} <span className="text-rose-600">*</span>
              </label>
              <select
                required
                value={channel}
                onChange={(e) => setChannel(e.target.value)}
                className="w-full rounded-md border border-slate-200 bg-white px-3 py-2 text-sm text-slate-900"
              >
                <option value="">{t('channelSelectPlaceholder')}</option>
                {channelOptions.map((ch) => (
                  <option key={ch} value={ch}>
                    {t(`channels.${ch}`, { defaultValue: ch })}
                  </option>
                ))}
              </select>
            </div>
          </div>

          {(channel === 'other' || channel === 'Other') && (
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('fieldCustomChannel')} <span className="text-rose-600">*</span>
              </label>
              <input
                type="text"
                required
                value={customChannel}
                onChange={(e) => setCustomChannel(e.target.value)}
                className="w-full rounded-md border border-slate-200 px-3 py-2 text-sm text-slate-900"
              />
            </div>
          )}

          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">
              {t('fieldTitle')} <span className="text-rose-600">*</span>
            </label>
            <input
              type="text"
              required
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              placeholder={t('fieldTitlePlaceholder')}
              className="w-full rounded-md border border-slate-200 px-3 py-2 text-sm text-slate-900"
            />
          </div>

          <div className="rounded-lg border border-slate-200 bg-slate-50/70 p-3 space-y-3">
            <div className="grid grid-cols-3 items-end gap-2">
              <div>
                <label className="mb-1 block text-[11px] font-medium text-slate-700">
                  {t('fieldOriginalCurrency')}
                </label>
                <select
                  value={originalCurrency}
                  onChange={(e) => {
                    const next = e.target.value;
                    setOriginalCurrency(next);
                    handleFxOrOriginalChange(grossAmount, platformFee, exchangeRate, next);
                  }}
                  className="w-full rounded-md border border-slate-200 bg-white px-2.5 py-1.5 font-mono text-xs text-slate-900"
                >
                  {currencyOptions.map((c) => (
                    <option key={c} value={c}>
                      {c}
                    </option>
                  ))}
                </select>
              </div>
              <div>
                <label className="mb-1 block text-[11px] font-medium text-slate-700">
                  {t('fieldGrossAmount')}
                </label>
                <input
                  type="number"
                  step="0.01"
                  min="0"
                  value={grossAmount}
                  onChange={(e) => {
                    const next = e.target.value;
                    setGrossAmount(next);
                    handleFxOrOriginalChange(next, platformFee, exchangeRate, originalCurrency);
                  }}
                  className="w-full rounded-md border border-slate-200 bg-white px-2.5 py-1.5 text-right font-mono text-xs text-slate-900"
                />
              </div>
              <div>
                <label className="mb-1 block text-[11px] font-medium text-slate-700">
                  {t('fieldPlatformFee')}
                </label>
                <input
                  type="number"
                  step="0.01"
                  min="0"
                  value={platformFee}
                  onChange={(e) => {
                    const next = e.target.value;
                    setPlatformFee(next);
                    handleFxOrOriginalChange(grossAmount, next, exchangeRate, originalCurrency);
                  }}
                  className="w-full rounded-md border border-slate-200 bg-white px-2.5 py-1.5 text-right font-mono text-xs text-slate-900"
                />
              </div>
            </div>

            <div className="flex items-center justify-between text-xs text-slate-600">
              <span>{t('fieldNetOriginal')}:</span>
              <span className="font-mono font-semibold text-slate-900">
                {originalCurrency} {netOriginal.toFixed(2)}
              </span>
            </div>

            <div className="grid grid-cols-3 items-end gap-2 border-t border-slate-200 pt-2.5">
              <div>
                <label className="mb-1 block text-[11px] font-medium text-slate-700">
                  {t('fieldExchangeRate')}
                </label>
                <input
                  type="number"
                  step="0.0001"
                  min="0"
                  value={exchangeRate}
                  onChange={(e) => {
                    const next = e.target.value;
                    setExchangeRate(next);
                    handleFxOrOriginalChange(grossAmount, platformFee, next, originalCurrency);
                  }}
                  className="w-full rounded-md border border-slate-200 bg-white px-2.5 py-1.5 text-right font-mono text-xs text-slate-900"
                />
              </div>
              <div>
                <label className="mb-1 block text-[11px] font-medium text-slate-700">
                  {t('fieldSettlementCurrency')}
                </label>
                <select
                  value={settlementCurrency}
                  onChange={(e) => setSettlementCurrency(e.target.value)}
                  className="w-full rounded-md border border-slate-200 bg-white px-2.5 py-1.5 font-mono text-xs text-slate-900"
                >
                  {currencyOptions.map((c) => (
                    <option key={c} value={c}>
                      {c}
                    </option>
                  ))}
                </select>
              </div>
              <div>
                <label className="mb-1 block text-[11px] font-medium text-slate-700">
                  {t('fieldNetSettled')} <span className="text-rose-600">*</span>
                </label>
                <input
                  type="number"
                  step="0.01"
                  min="0"
                  required
                  value={netSettledAmount}
                  onChange={(e) => setNetSettledAmount(e.target.value)}
                  className="w-full rounded-md border border-blue-300 bg-white px-2.5 py-1.5 text-right font-mono text-xs font-semibold text-slate-900"
                />
              </div>
            </div>
          </div>

          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">
              {t('fieldReference')}
            </label>
            <input
              type="text"
              value={referenceNo}
              onChange={(e) => setReferenceNo(e.target.value)}
              className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm text-slate-900"
            />
          </div>

          {/* Client Link / Split Payout Section */}
          <div className="rounded-lg border border-slate-200 bg-slate-50/70 p-3 space-y-3">
            {!editingEntry && (
              <label className="flex cursor-pointer items-center gap-2 text-xs font-semibold text-slate-800">
                <input
                  type="checkbox"
                  checked={splitMode}
                  onChange={(e) => setSplitMode(e.target.checked)}
                  className="h-3.5 w-3.5 rounded border-slate-300 text-blue-600"
                />
                <span>{t('splitToggleLabel')}</span>
              </label>
            )}

            {!splitMode ? (
              <>
                <div>
                  <label className="mb-1 block text-xs font-medium text-slate-700">
                    {t('fieldClient')}
                  </label>
                  <select
                    value={clientId}
                    onChange={(e) => {
                      const val = e.target.value ? Number(e.target.value) : '';
                      setClientId(val);
                      setProjectName('');
                      if (val === '') setIsClientCredit(false);
                    }}
                    className="w-full rounded-md border border-slate-200 bg-white px-3 py-2 text-sm text-slate-900"
                  >
                    <option value="">{t('clientNoneOption')}</option>
                    {activeClients.map((c) => (
                      <option key={c.id} value={c.id}>
                        {c.customer_no ? `#${c.customer_no} · ` : ''}
                        {c.company_name}
                      </option>
                    ))}
                  </select>
                </div>

                {selectedClient && (
                  <>
                    <div>
                      <label className="mb-1 block text-xs font-medium text-slate-700">
                        {t('fieldProject')}
                      </label>
                      <select
                        value={projectName}
                        onChange={(e) => setProjectName(e.target.value)}
                        className="w-full rounded-md border border-slate-200 bg-white px-3 py-2 text-sm text-slate-900"
                      >
                        <option value="">{t('projectNoneOption')}</option>
                        {(selectedClient.projects || []).map((p) => (
                          <option key={p.name} value={p.name}>
                            {p.name}
                          </option>
                        ))}
                      </select>
                    </div>

                    <label className="flex cursor-pointer items-start gap-2 rounded-md border border-emerald-200 bg-emerald-50/60 p-2.5 text-xs text-emerald-950">
                      <input
                        type="checkbox"
                        checked={isClientCredit}
                        onChange={(e) => setIsClientCredit(e.target.checked)}
                        className="mt-0.5 h-3.5 w-3.5 rounded border-emerald-400 text-emerald-600"
                      />
                      <div>
                        <div className="font-semibold">{t('fieldIsClientCredit')}</div>
                        <div className="text-[11px] text-emerald-800">
                          {t('fieldIsClientCreditHint')}
                        </div>
                      </div>
                    </label>
                  </>
                )}
              </>
            ) : (
              <div className="space-y-2.5 border-t border-slate-200 pt-2.5">
                {splitRows.map((row, idx) => {
                  const rowClient =
                    activeClients.find((c) => c.id === Number(row.clientId)) || null;
                  return (
                    <div
                      key={idx}
                      className="space-y-2 rounded-md border border-slate-200 bg-white p-2.5"
                    >
                      <div className="flex items-center gap-2">
                        <select
                          value={row.clientId}
                          onChange={(e) => {
                            const val = e.target.value ? Number(e.target.value) : '';
                            setSplitRows((prev) =>
                              prev.map((r, i) =>
                                i === idx
                                  ? { ...r, clientId: val, projectName: '' }
                                  : r,
                              ),
                            );
                          }}
                          className="min-w-0 flex-1 rounded border border-slate-200 bg-white px-2 py-1 text-xs text-slate-900"
                        >
                          <option value="">{t('clientNoneOption')}</option>
                          {activeClients.map((c) => (
                            <option key={c.id} value={c.id}>
                              {c.customer_no ? `#${c.customer_no} · ` : ''}
                              {c.company_name}
                            </option>
                          ))}
                        </select>
                        <input
                          type="number"
                          step="0.01"
                          min="0"
                          value={row.amount}
                          onChange={(e) => {
                            const val = e.target.value;
                            setSplitRows((prev) =>
                              prev.map((r, i) => (i === idx ? { ...r, amount: val } : r)),
                            );
                          }}
                          placeholder={t('splitAmountLabel', { currency: settlementCurrency })}
                          className="w-24 shrink-0 rounded border border-slate-200 px-2 py-1 text-right font-mono text-xs text-slate-900"
                        />
                        {splitRows.length > 2 && (
                          <button
                            type="button"
                            onClick={() =>
                              setSplitRows((prev) => prev.filter((_, i) => i !== idx))
                            }
                            className="shrink-0 rounded p-1 text-slate-400 hover:bg-rose-50 hover:text-rose-600"
                          >
                            <X className="h-3.5 w-3.5" />
                          </button>
                        )}
                      </div>
                      {rowClient && (
                        <div className="flex items-center justify-between gap-2">
                          <select
                            value={row.projectName}
                            onChange={(e) => {
                              const val = e.target.value;
                              setSplitRows((prev) =>
                                prev.map((r, i) =>
                                  i === idx ? { ...r, projectName: val } : r,
                                ),
                              );
                            }}
                            className="min-w-0 flex-1 rounded border border-slate-200 bg-white px-2 py-1 text-xs text-slate-900"
                          >
                            <option value="">{t('projectNoneOption')}</option>
                            {(rowClient.projects || []).map((p) => (
                              <option key={p.name} value={p.name}>
                                {p.name}
                              </option>
                            ))}
                          </select>
                          <label className="inline-flex shrink-0 cursor-pointer items-center gap-1.5 text-[11px] font-medium text-emerald-800">
                            <input
                              type="checkbox"
                              checked={row.isClientCredit}
                              onChange={(e) => {
                                const checked = e.target.checked;
                                setSplitRows((prev) =>
                                  prev.map((r, i) =>
                                    i === idx ? { ...r, isClientCredit: checked } : r,
                                  ),
                                );
                              }}
                              className="h-3.5 w-3.5 rounded border-emerald-400 text-emerald-600"
                            />
                            <span>{t('splitCreditShort')}</span>
                          </label>
                        </div>
                      )}
                    </div>
                  );
                })}
                <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
                  <button
                    type="button"
                    onClick={() =>
                      setSplitRows((prev) => [
                        ...prev,
                        { clientId: '', projectName: '', amount: '0.00', isClientCredit: true },
                      ])
                    }
                    className="rounded border border-blue-200 bg-blue-50 px-2.5 py-1 text-[11px] font-medium text-blue-700 hover:bg-blue-100"
                  >
                    {t('splitAddRowBtn')}
                  </button>
                  <span
                    className={`font-mono text-[11px] font-medium ${
                      Math.abs(splitRemaining) <= 0.01 ? 'text-emerald-700' : 'text-amber-700'
                    }`}
                  >
                    {t('splitSummary', {
                      allocated: `${settlementCurrency} ${splitAllocatedTotal.toFixed(2)}`,
                      total: `${settlementCurrency} ${Number(netSettledAmount || 0).toFixed(2)}`,
                      remaining: `${settlementCurrency} ${splitRemaining.toFixed(2)}`,
                    })}
                  </span>
                </div>
              </div>
            )}
          </div>

          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">
              {t('fieldAttachment')}
            </label>
            <AttachmentDropzone
              file={attachmentFile}
              existingPath={existingAttachmentPath}
              onFileSelect={(f) => setAttachmentFile(f)}
              onClear={() => {
                setAttachmentFile(null);
                setExistingAttachmentPath(null);
              }}
              onOpenExisting={(p) => void openLocalFile(p, false)}
              chooseLabel={t('chooseFileBtn')}
              hintText={t('fieldAttachmentHint')}
              clearLabel={t('clearAttachmentBtn')}
              testId="other-income-attachment-dropzone"
            />
          </div>

          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">
              {t('fieldNotes')}
            </label>
            <textarea
              rows={2}
              value={notes}
              onChange={(e) => setNotes(e.target.value)}
              className="w-full rounded-md border border-slate-200 px-3 py-2 text-sm text-slate-900"
            />
          </div>

          <div className="flex justify-end gap-2 pt-2">
            <button
              type="button"
              onClick={() => setDrawerOpen(false)}
              className="rounded-md border border-slate-300 bg-white px-4 py-2 text-xs font-medium text-slate-700 hover:bg-slate-50"
            >
              {t('common:actions.cancel')}
            </button>
            <button
              type="submit"
              disabled={saving}
              className="rounded-md bg-blue-600 px-4 py-2 text-xs font-semibold text-white hover:bg-blue-700 disabled:opacity-50"
            >
              {saving ? t('savingBtn') : t('saveBtn')}
            </button>
          </div>
        </form>
      </DrawerModal>

      {/* Delete Confirmation */}
      <DrawerModal
        open={Boolean(deleteTarget)}
        onClose={() => setDeleteTarget(null)}
        title={t('deleteConfirmTitle')}
      >
        <div className="space-y-4">
          <p className="text-sm text-slate-700">
            {deleteTarget
              ? t('deleteConfirmMsg', {
                  title: deleteTarget.title,
                  amount: `${deleteTarget.settlement_currency} ${Number(deleteTarget.net_settled_amount).toFixed(2)}`,
                })
              : ''}
          </p>
          <div className="flex justify-end gap-2">
            <button
              type="button"
              onClick={() => setDeleteTarget(null)}
              className="rounded-md border border-slate-300 bg-white px-4 py-2 text-xs font-medium text-slate-700 hover:bg-slate-50"
            >
              {t('common:actions.cancel')}
            </button>
            <button
              type="button"
              onClick={() => void handleConfirmDelete()}
              className="rounded-md bg-rose-600 px-4 py-2 text-xs font-semibold text-white hover:bg-rose-700"
            >
              {t('common:actions.delete')}
            </button>
          </div>
        </div>
      </DrawerModal>

      {/* Manage Configurable Channels Drawer */}
      <DrawerModal
        open={channelsDrawerOpen}
        onClose={() => setChannelsDrawerOpen(false)}
        title={t('manageChannelsTitle')}
      >
        <div className="space-y-4">
          <p className="text-xs text-slate-500">{t('manageChannelsDesc')}</p>
          <div className="flex gap-2">
            <input
              type="text"
              value={newChannelInput}
              onChange={(e) => setNewChannelInput(e.target.value)}
              placeholder={t('newChannelPlaceholder')}
              className="flex-1 rounded-md border border-slate-300 px-3 py-1.5 text-xs text-slate-900"
            />
            <button
              type="button"
              onClick={async () => {
                const trimmed = newChannelInput.trim();
                if (!trimmed || !customExt) return;
                const current = customExt.other_income_channels?.length
                  ? customExt.other_income_channels
                  : BASE_CHANNEL_OPTIONS.filter((c) => c !== 'other');
                if (current.includes(trimmed)) {
                  setNewChannelInput('');
                  return;
                }
                const nextCfg: CustomExtensionsConfig = {
                  ...customExt,
                  other_income_channels: [...current, trimmed],
                };
                try {
                  const saved = await updateCustomExtensions(nextCfg);
                  setCustomExt(saved);
                  setNewChannelInput('');
                  onToast(t('channelsSavedToast'));
                } catch (err) {
                  onToast(err instanceof Error ? err.message : String(err));
                }
              }}
              className="rounded-md bg-blue-600 px-3 py-1.5 text-xs font-semibold text-white hover:bg-blue-700"
            >
              {t('addChannelBtn')}
            </button>
          </div>
          <div className="divide-y divide-slate-200 rounded-md border border-slate-200 bg-white">
            {(customExt?.other_income_channels?.length
              ? customExt.other_income_channels
              : BASE_CHANNEL_OPTIONS.filter((c) => c !== 'other')
            ).map((ch) => (
              <div key={ch} className="flex items-center justify-between px-3 py-2 text-xs">
                <div>
                  <span className="font-medium text-slate-900">
                    {t(`channels.${ch}`, { defaultValue: ch })}
                  </span>
                  {t(`channels.${ch}`, { defaultValue: ch }) !== ch && (
                    <span className="ml-2 font-mono text-[10px] text-slate-400">{ch}</span>
                  )}
                </div>
                <button
                  type="button"
                  onClick={async () => {
                    if (!customExt) return;
                    const current = customExt.other_income_channels?.length
                      ? customExt.other_income_channels
                      : BASE_CHANNEL_OPTIONS.filter((c) => c !== 'other');
                    const nextList = current.filter((item) => item !== ch);
                    if (nextList.length === 0) return;
                    try {
                      const saved = await updateCustomExtensions({
                        ...customExt,
                        other_income_channels: nextList,
                      });
                      setCustomExt(saved);
                      onToast(t('channelsSavedToast'));
                    } catch (err) {
                      onToast(err instanceof Error ? err.message : String(err));
                    }
                  }}
                  className="rounded p-1 text-slate-400 hover:bg-rose-50 hover:text-rose-600"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                </button>
              </div>
            ))}
          </div>
        </div>
      </DrawerModal>
    </div>
  );
}
