import React, { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { CalendarClock, Cloud, DollarSign, FilePlus2, Layers, Loader2, Pencil, Plus, Trash2, X, Zap } from 'lucide-react';
import {
  ActionTooltip,
  CurrencyDisplay,
  DateDisplay,
  DenseTable,
  DenseTableColumn,
  DrawerModal,
  FilterTabs,
  KpiCard,
  StatusBadge,
} from '../components/ui';
import {
  batchGenerateRecurringInvoices,
  Client,
  createRecurringSchedule,
  CustomExtensionsConfig,
  deleteRecurringSchedule,
  fetchClients,
  fetchCustomExtensions,
  fetchRecurringScheduleItems,
  fetchRecurringSchedules,
  generateRecurringScheduleInvoice,
  RecurringSchedule,
  RecurringScheduleItemInput,
  updateRecurringSchedule,
} from '../services/api';
import { usePrimaryCurrency } from '../services/currencyStore';
import { BUILD_IT_PACK_ENABLED } from '../packs/buildFlags';

interface RecurringViewProps {
  onToast: (msg: string) => void;
  onInspectDocument?: (docNo: string) => void;
  initialCreateClientId?: number | null;
  initialCreateProjectName?: string | null;
  onConsumeCreateClient?: () => void;
  openNewTrigger?: number;
  onConsumeOpenNew?: () => void;
}

export function RecurringView({
  onToast,
  onInspectDocument,
  initialCreateClientId = null,
  initialCreateProjectName = null,
  onConsumeCreateClient,
  openNewTrigger = 0,
  onConsumeOpenNew,
}: RecurringViewProps) {
  const { t } = useTranslation('recurring');
  const primaryCurrency = usePrimaryCurrency();

  const [schedules, setSchedules] = useState<RecurringSchedule[]>([]);
  const [clients, setClients] = useState<Client[]>([]);
  const [customExt, setCustomExt] = useState<CustomExtensionsConfig | null>(null);
  const [filterTab, setFilterTab] = useState<'all' | 'due' | 'active'>('active');
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [editingSchedule, setEditingSchedule] = useState<RecurringSchedule | null>(null);
  const [deleteTargetContract, setDeleteTargetContract] = useState<RecurringSchedule | null>(null);
  const [batching, setBatching] = useState(false);
  const [generatingId, setGeneratingId] = useState<number | null>(null);

  // Form state
  const [clientId, setClientId] = useState<number>(0);
  const [projectName, setProjectName] = useState('');
  const [title, setTitle] = useState('');
  const [frequency, setFrequency] = useState<'Monthly' | 'Yearly' | '2-Year'>('Yearly');
  const [billingDay, setBillingDay] = useState('1');
  const [nextBillingDate, setNextBillingDate] = useState(() =>
    new Date().toISOString().slice(0, 10),
  );
  const [amount, setAmount] = useState('12000.00');
  const [withHosting, setWithHosting] = useState(true);
  const [hostingProvider, setHostingProvider] = useState('Azure');
  const [customHostingProvider, setCustomHostingProvider] = useState('');
  const [hostingCost, setHostingCost] = useState('2400.00');
  const [domainUrl, setDomainUrl] = useState('');
  const [referenceNo, setReferenceNo] = useState('');
  const [status, setStatus] = useState<'Active' | 'Pending' | 'Paused' | 'Void'>('Active');
  const [scheduleItems, setScheduleItems] = useState<RecurringScheduleItemInput[]>([]);
  const [hideQtyPrice, setHideQtyPrice] = useState(false);
  const [billingMonthOffset, setBillingMonthOffset] = useState(0);
  const [saving, setSaving] = useState(false);

  const today = useMemo(() => new Date().toISOString().slice(0, 10), []);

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
          ].includes(c.status),
      ),
    [clients],
  );

  async function reloadData() {
    const [scheds, clis, ext] = await Promise.all([
      fetchRecurringSchedules(false),
      fetchClients(),
      fetchCustomExtensions().catch(() => null),
    ]);
    setSchedules(scheds);
    setClients(clis);
    if (ext) setCustomExt(ext);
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
        ].includes(c.status),
    );
    if (firstActive || clis.length > 0) {
      setClientId((prev) => (prev === 0 ? (firstActive ?? clis[0]).id : prev));
    }
  }

  useEffect(() => {
    void reloadData();
  }, []);

  const clientNameMap = useMemo(() => {
    const map = new Map<number, string>();
    for (const c of clients) {
      map.set(c.id, c.company_name);
    }
    return map;
  }, [clients]);

  const dueCount = useMemo(
    () => schedules.filter((s) => s.is_active && s.next_billing_date <= today).length,
    [schedules, today],
  );

  const filteredSchedules = useMemo(() => {
    if (filterTab === 'due') {
      return schedules.filter((s) => s.is_active && s.next_billing_date <= today);
    }
    if (filterTab === 'active') {
      return schedules.filter((s) => s.is_active);
    }
    return schedules;
  }, [schedules, filterTab, today]);

  const metrics = useMemo(() => {
    let mrr = 0;
    let activeCount = 0;
    let totalCost = 0;
    let totalMargin = 0;
    let pendingCount = 0;
    let mrrWithPending = 0;
    let totalCostWithPending = 0;
    let totalMarginWithPending = 0;
    for (const s of schedules) {
      const isPending = !s.is_active && s.status === 'Pending';
      if (!s.is_active && !isPending) continue;
      const amt = Number(s.amount || 0);
      const cost = Number(s.hosting_cost || 0);
      const yearAmt =
        Number(s.year_amount || 0) ||
        (s.frequency === 'Monthly'
          ? amt * 12
          : s.frequency === '2-Year' || s.frequency === 'TwoYears'
            ? amt / 2
            : amt);
      const itemMrr =
        s.frequency === 'Monthly'
          ? amt
          : s.frequency === 'Yearly'
            ? amt / 12
            : s.frequency === '2-Year' || s.frequency === 'TwoYears'
              ? amt / 24
              : 0;
      const itemMargin = yearAmt - cost;

      totalCostWithPending += cost;
      totalMarginWithPending += itemMargin;
      mrrWithPending += itemMrr;

      if (s.is_active) {
        activeCount += 1;
        totalCost += cost;
        totalMargin += itemMargin;
        mrr += itemMrr;
      } else if (isPending) {
        pendingCount += 1;
      }
    }
    return {
      mrr,
      activeCount,
      totalCost,
      totalMargin,
      pendingCount,
      mrrWithPending,
      totalCostWithPending,
      totalMarginWithPending,
    };
  }, [schedules]);

  useEffect(() => {
    if (openNewTrigger > 0) {
      openNewContractDrawer();
      onConsumeOpenNew?.();
    }
  }, [openNewTrigger]);

  useEffect(() => {
    if (initialCreateClientId && clients.length > 0) {
      openNewContractDrawer(initialCreateClientId, initialCreateProjectName || undefined);
      onConsumeCreateClient?.();
    }
  }, [initialCreateClientId, initialCreateProjectName, clients.length]);

  function openNewContractDrawer(overrideClientId?: number, overrideProjectName?: string) {
    setEditingSchedule(null);
    if (overrideClientId) {
      setClientId(overrideClientId);
    }
    setProjectName(overrideProjectName || '');
    setTitle(overrideProjectName || '');
    setFrequency('Yearly');
    setBillingDay('1');
    setNextBillingDate(new Date().toISOString().slice(0, 10));
    setAmount('12000.00');
    setWithHosting(true);
    setHostingProvider('Azure');
    setCustomHostingProvider('');
    setHostingCost('2400.00');
    setDomainUrl('');
    setReferenceNo('');
    setStatus('Active');
    setScheduleItems([]);
    setHideQtyPrice(false);
    setBillingMonthOffset(0);
    setDrawerOpen(true);
  }

  function openEditContractDrawer(row: RecurringSchedule) {
    setEditingSchedule(row);
    setClientId(row.client_id);
    setProjectName(row.project_name || '');
    setTitle(row.title);
    setFrequency((row.frequency === 'TwoYears' ? '2-Year' : row.frequency) as 'Monthly' | 'Yearly' | '2-Year');
    setBillingDay(String(row.billing_day || 1));
    setNextBillingDate(row.next_billing_date);
    setAmount(String(row.amount || '0.00'));
    setWithHosting(row.with_hosting);
    const presetProviders = customExt?.hosting_providers ?? [];
    const rawProvider = (row.hosting_provider || presetProviders[0] || '').trim();
    if (presetProviders.includes(rawProvider)) {
      setHostingProvider(rawProvider);
      setCustomHostingProvider('');
    } else if (rawProvider) {
      setHostingProvider('Other');
      setCustomHostingProvider(rawProvider === 'Other' ? '' : rawProvider);
    } else {
      setHostingProvider(presetProviders[0] || 'Other');
      setCustomHostingProvider('');
    }
    setHostingCost(String(row.hosting_cost || '0.00'));
    setDomainUrl(row.domain_url || '');
    setReferenceNo(row.external_id || '');
    setStatus((row.status || (row.is_active ? 'Active' : 'Void')) as 'Active' | 'Pending' | 'Paused' | 'Void');
    setScheduleItems([]);
    setHideQtyPrice(Boolean(row.hide_qty_price));
    setBillingMonthOffset(Number(row.billing_month_offset || 0));
    setDrawerOpen(true);
    void fetchRecurringScheduleItems(row.id)
      .then((items) => {
        setScheduleItems(
          items.map((it) => ({
            item_code: it.item_code || '',
            description: it.description,
            quantity: String(it.quantity || '1'),
            unit: it.unit || 'lot',
            unit_price: String(it.unit_price || '0.00'),
          })),
        );
      })
      .catch(() => {});
  }

  async function handleDeleteContract(row: RecurringSchedule) {
    try {
      await deleteRecurringSchedule(row.id);
      setDeleteTargetContract(null);
      onToast(t('toastDeleted'));
      await reloadData();
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleSaveContract(e: React.FormEvent) {
    e.preventDefault();
    const targetClientId = clientId || clients[0]?.id || null;
    if (!targetClientId) {
      onToast(t('common:validation.clientRequired'));
      return;
    }
    if (!title.trim()) {
      onToast(t('common:validation.fieldRequired', { field: t('fieldTitle') }));
      return;
    }
    setSaving(true);
    try {
      const amtNum = Number(amount || 0);
      const yearAmt =
        frequency === 'Monthly'
          ? (amtNum * 12).toFixed(2)
          : frequency === '2-Year'
            ? (amtNum / 2).toFixed(2)
            : amtNum.toFixed(2);
      const cleanedItems = scheduleItems
        .map((it) => ({
          item_code: it.item_code?.trim() || null,
          description: it.description.trim(),
          quantity: it.quantity || '1',
          unit: it.unit || 'lot',
          unit_price: Number(it.unit_price || 0).toFixed(2),
        }))
        .filter((it) => it.description.length > 0);
      const resolvedProvider =
        hostingProvider === 'Other'
          ? customHostingProvider.trim() || 'Other'
          : hostingProvider;
      if (editingSchedule) {
        await updateRecurringSchedule(editingSchedule.id, {
          title: title.trim(),
          frequency,
          billing_day: Number(billingDay || 1),
          next_billing_date: nextBillingDate,
          with_hosting: withHosting,
          hosting_provider: withHosting ? resolvedProvider : null,
          hosting_cost: withHosting ? hostingCost : '0.00',
          amount,
          year_amount: yearAmt,
          is_active: status === 'Active',
          status,
          domain_url: domainUrl.trim() || null,
          external_id: referenceNo.trim() || null,
          items: cleanedItems,
          hide_qty_price: hideQtyPrice,
          project_name: projectName.trim() || null,
          billing_month_offset: billingMonthOffset,
        });
        onToast(t('toastUpdated'));
      } else {
        await createRecurringSchedule({
          client_id: targetClientId,
          title: title.trim(),
          frequency,
          billing_day: Number(billingDay || 1),
          advance_notice_days: 7,
          next_billing_date: nextBillingDate,
          next_bill_year: nextBillingDate.slice(0, 4),
          with_hosting: withHosting,
          hosting_provider: withHosting ? resolvedProvider : null,
          hosting_cost: withHosting ? hostingCost : '0.00',
          amount,
          year_amount: yearAmt,
          domain_url: domainUrl.trim() || null,
          external_id: referenceNo.trim() || null,
          status,
          items: cleanedItems.length > 0 ? cleanedItems : undefined,
          hide_qty_price: hideQtyPrice,
          project_name: projectName.trim() || null,
          billing_month_offset: billingMonthOffset,
        });
        onToast(t('toastCreated'));
      }
      setDrawerOpen(false);
      setEditingSchedule(null);
      setTitle('');
      setDomainUrl('');
      await reloadData();
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  }

  async function handleBatchGenerate() {
    setBatching(true);
    try {
      const res = await batchGenerateRecurringInvoices(today);
      onToast(t('toastBatchGenerated', { count: res.generated_count }));
      await reloadData();
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    } finally {
      setBatching(false);
    }
  }

  async function handleCreateInvoiceForSchedule(row: RecurringSchedule) {
    setGeneratingId(row.id);
    try {
      const res = await generateRecurringScheduleInvoice(row.id);
      const formattedAmt = `${primaryCurrency} ${Number(res.invoice.total_amount || 0).toLocaleString('en-HK', {
        minimumFractionDigits: 2,
        maximumFractionDigits: 2,
      })}`;
      onToast(
        t('toastInvoiceGenerated', {
          docNumber: res.invoice.doc_number,
          amount: formattedAmt,
          nextDate: res.updated_schedule.next_billing_date,
        }),
      );
      await reloadData();
      onInspectDocument?.(res.invoice.doc_number);
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    } finally {
      setGeneratingId(null);
    }
  }

  const itPackOn = BUILD_IT_PACK_ENABLED && Boolean(customExt?.enable_it_industry_pack);

  const getFrequencyLabel = (freq: string): string => {
    switch (freq) {
      case 'Monthly':
        return t('freqMonthly');
      case 'Yearly':
        return t('freqYearly');
      case '2-Year':
      case 'TwoYears':
        return t('freqTwoYears');
      default:
        return freq;
    }
  };

  const columns: DenseTableColumn<RecurringSchedule>[] = [
    {
      key: 'title',
      header: t('colTitle'),
      sortable: true,
      sortValue: (row) => row.title,
      render: (row) => (
        <div>
          <div className="font-medium text-slate-900">{row.title}</div>
          {itPackOn && row.domain_url && (
            <div className="text-xs text-slate-500">{row.domain_url}</div>
          )}
        </div>
      ),
    },
    {
      key: 'client_id',
      header: t('colClient'),
      sortable: true,
      sortValue: (row) => clientNameMap.get(row.client_id) ?? `#${row.client_id}`,
      render: (row) => (
        <span className="text-slate-700">
          {clientNameMap.get(row.client_id) ?? `#${row.client_id}`}
        </span>
      ),
    },
    {
      key: 'frequency',
      header: t('colFrequency'),
      sortable: true,
      nowrap: true,
      sortValue: (row) => row.frequency,
      render: (row) => (
        <span className="inline-block whitespace-nowrap rounded-md bg-slate-100 px-2 py-0.5 text-xs font-medium text-slate-700">
          {getFrequencyLabel(row.frequency)}
        </span>
      ),
    },
    {
      key: 'next_billing_date',
      header: t('colNextBilling'),
      sortable: true,
      nowrap: true,
      sortValue: (row) => row.next_billing_date,
      render: (row) => <DateDisplay date={row.next_billing_date} />,
    },
    ...(itPackOn
      ? ([
          {
            key: 'hosting',
            header: t('colHosting'),
            sortable: true,
            nowrap: true,
            sortValue: (row: RecurringSchedule) =>
              row.with_hosting ? row.hosting_provider || 'Cloud' : '',
            render: (row: RecurringSchedule) =>
              row.with_hosting ? (
                <span className="inline-flex shrink-0 whitespace-nowrap items-center gap-1 rounded-md bg-blue-50 px-2 py-0.5 text-xs font-medium text-blue-700">
                  <Cloud className="h-3 w-3" />
                  {row.hosting_provider || 'Cloud'}
                </span>
              ) : (
                <span className="text-xs text-slate-400">—</span>
              ),
          },
        ] as DenseTableColumn<RecurringSchedule>[])
      : []),
    {
      key: 'amount',
      header: t('colAmount'),
      align: 'right',
      sortable: true,
      nowrap: true,
      sortValue: (row) => Number(row.amount || 0),
      render: (row) => <CurrencyDisplay amount={Number(row.amount)} />,
    },
    ...(itPackOn
      ? ([
          {
            key: 'hosting_cost',
            header: t('colCost'),
            align: 'right',
            sortable: true,
            nowrap: true,
            sortValue: (row: RecurringSchedule) => Number(row.hosting_cost || 0),
            render: (row: RecurringSchedule) => (
              <span className="whitespace-nowrap">
                <CurrencyDisplay amount={Number(row.hosting_cost)} />
                {Number(row.hosting_cost) > 0 && (
                  <span className="ml-1 text-[10px] text-slate-400">/ yr</span>
                )}
              </span>
            ),
          },
          {
            key: 'net_margin',
            header: t('colMargin'),
            align: 'right',
            sortable: true,
            nowrap: true,
            sortValue: (row: RecurringSchedule) => Number(row.net_margin || 0),
            render: (row: RecurringSchedule) => (
              <span className="whitespace-nowrap font-semibold text-emerald-700">
                <CurrencyDisplay amount={Number(row.net_margin)} />
              </span>
            ),
          },
        ] as DenseTableColumn<RecurringSchedule>[])
      : []),
    {
      key: 'status',
      header: t('colStatus'),
      sortable: true,
      nowrap: true,
      sortValue: (row) => {
        if (!row.is_active) return row.status || 'Void';
        if (row.next_billing_date <= today) return 'BillReady';
        return 'Active';
      },
      render: (row) => {
        if (!row.is_active) return <StatusBadge status={row.status || 'Void'} />;
        if (row.next_billing_date <= today) return <StatusBadge status="BillReady" />;
        return <StatusBadge status="Active" />;
      },
    },
    {
      key: 'actions',
      header: t('colActions'),
      align: 'right',
      nowrap: true,
      render: (row) => (
        <div
          className="inline-flex items-center gap-1.5 whitespace-nowrap"
          onClick={(e) => e.stopPropagation()}
        >
          {row.is_active && (
            <ActionTooltip content={t('tooltipCreateInvoice')} align="right">
              <button
                type="button"
                data-testid={`recurring-create-invoice-${row.id}`}
                disabled={generatingId !== null || batching}
                onClick={() => void handleCreateInvoiceForSchedule(row)}
                className="inline-flex shrink-0 whitespace-nowrap items-center gap-1 rounded border border-blue-200 bg-blue-50 px-2 py-1 text-[11px] font-medium text-blue-700 hover:bg-blue-100 disabled:cursor-not-allowed disabled:opacity-60"
              >
                {generatingId === row.id ? (
                  <Loader2 className="h-3 w-3 animate-spin text-blue-600" />
                ) : (
                  <FilePlus2 className="h-3 w-3 text-blue-600" />
                )}
                <span className="whitespace-nowrap">
                  {generatingId === row.id ? t('creatingInvoiceBtn') : t('createInvoiceBtn')}
                </span>
              </button>
            </ActionTooltip>
          )}
          <ActionTooltip content={t('tooltipEditContract')} align="right">
            <button
              type="button"
              data-testid={`recurring-edit-${row.id}`}
              onClick={() => openEditContractDrawer(row)}
              className="inline-flex shrink-0 whitespace-nowrap items-center gap-1 rounded border border-slate-300 bg-white px-2 py-1 text-[11px] font-medium text-slate-700 hover:bg-slate-50"
            >
              <Pencil className="h-3 w-3 text-blue-600" />
              <span className="whitespace-nowrap">{t('editBtn')}</span>
            </button>
          </ActionTooltip>
          <ActionTooltip content={t('tooltipDeleteContract')} align="right">
            <button
              type="button"
              data-testid={`recurring-delete-${row.id}`}
              onClick={() => setDeleteTargetContract(row)}
              className="inline-flex shrink-0 whitespace-nowrap items-center gap-1 rounded border border-rose-200 bg-rose-50 px-2 py-1 text-[11px] font-medium text-rose-700 hover:bg-rose-100"
            >
              <Trash2 className="h-3 w-3" />
              <span className="whitespace-nowrap">{t('deleteBtn')}</span>
            </button>
          </ActionTooltip>
        </div>
      ),
    },
  ];

  return (
    <div className="space-y-6" data-testid="recurring-view">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-xl font-semibold tracking-tight text-slate-900">
            {t('title')}
          </h1>
          <p className="mt-0.5 text-sm text-slate-500">{t('subtitle')}</p>
        </div>
        <div className="flex flex-wrap items-center gap-2.5">
          <ActionTooltip content={t('tooltipBatchGenerate')} align="right" side="bottom">
            <button
              type="button"
              data-testid="recurring-batch-generate-btn"
              disabled={dueCount === 0 || batching}
              onClick={handleBatchGenerate}
              className="inline-flex items-center gap-1.5 rounded-md border border-amber-300 bg-amber-50 px-3 py-1.5 text-xs font-medium text-amber-800 shadow-sm hover:bg-amber-100 disabled:cursor-not-allowed disabled:opacity-60"
            >
              {batching ? (
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
              ) : (
                <Zap className="h-3.5 w-3.5" />
              )}
              <span>{batching ? t('batchGeneratingBtn') : `${t('batchGenerateBtn')} (${dueCount})`}</span>
            </button>
          </ActionTooltip>
          <ActionTooltip content={t('tooltipNewContract')} align="right" side="bottom">
            <button
              type="button"
              data-testid="recurring-new-btn"
              onClick={() => openNewContractDrawer()}
              className="inline-flex items-center gap-1.5 rounded-md bg-blue-600 px-3 py-1.5 text-xs font-medium text-white shadow-sm hover:bg-blue-700"
            >
              <Plus className="h-3.5 w-3.5" />
              {t('newContractBtn')}
            </button>
          </ActionTooltip>
        </div>
      </div>

      {/* KPI Strip */}
      <div className={`grid grid-cols-1 gap-4 sm:grid-cols-2 ${itPackOn ? 'lg:grid-cols-4' : 'lg:grid-cols-2'}`}>
        <KpiCard
          testId="recurring-kpi-mrr"
          label={t('kpiMrr')}
          value={<CurrencyDisplay amount={metrics.mrr} />}
          subtext={
            metrics.pendingCount > 0
              ? t('kpiInclPendingAmount', {
                  amount: metrics.mrrWithPending.toLocaleString('en-US', {
                    minimumFractionDigits: 2,
                    maximumFractionDigits: 2,
                  }),
                })
              : undefined
          }
          icon={DollarSign}
          accent="blue"
        />
        <KpiCard
          testId="recurring-kpi-active"
          label={t('kpiActiveContracts')}
          value={<span data-tabular="true">{metrics.activeCount}</span>}
          subtext={
            metrics.pendingCount > 0
              ? t('kpiInclPendingCount', { count: metrics.pendingCount })
              : undefined
          }
          icon={CalendarClock}
          accent="emerald"
        />
        {itPackOn && (
          <>
            <KpiCard
              testId="recurring-kpi-cost"
              label={t('kpiHostingCost')}
              value={<CurrencyDisplay amount={metrics.totalCost} />}
              subtext={
                metrics.pendingCount > 0
                  ? t('kpiInclPendingAmount', {
                      amount: metrics.totalCostWithPending.toLocaleString('en-US', {
                        minimumFractionDigits: 2,
                        maximumFractionDigits: 2,
                      }),
                    })
                  : undefined
              }
              icon={Cloud}
              accent="amber"
            />
            <KpiCard
              testId="recurring-kpi-margin"
              label={t('kpiNetMargin')}
              value={<CurrencyDisplay amount={metrics.totalMargin} />}
              subtext={
                metrics.pendingCount > 0
                  ? t('kpiInclPendingAmount', {
                      amount: metrics.totalMarginWithPending.toLocaleString('en-US', {
                        minimumFractionDigits: 2,
                        maximumFractionDigits: 2,
                      }),
                    })
                  : undefined
              }
              icon={Layers}
              accent="emerald"
            />
          </>
        )}
      </div>

      {/* Filter Tabs + Table */}
      <div className="space-y-3">
        <FilterTabs
          activeTab={filterTab}
          onChange={(k) => setFilterTab(k as 'all' | 'due' | 'active')}
          tabs={[
            { id: 'all', label: t('filterAll'), count: schedules.length },
            { id: 'due', label: t('filterDue'), count: dueCount, alert: dueCount > 0 },
            {
              id: 'active',
              label: t('filterActive'),
              count: schedules.filter((s) => s.is_active).length,
            },
          ]}
        />
        {deleteTargetContract && (
          <div
            data-testid="recurring-delete-confirm-banner"
            className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-rose-200 border-l-4 border-l-rose-600 bg-rose-50 p-3 text-xs text-rose-900 shadow-sm"
          >
            <div className="font-semibold">
              {t('confirmDeleteContract', { title: deleteTargetContract.title })}
            </div>
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() => setDeleteTargetContract(null)}
                className="rounded-md border border-slate-300 bg-white px-2.5 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50"
              >
                {t('cancelBtn')}
              </button>
              <button
                type="button"
                data-testid="recurring-confirm-delete-btn"
                onClick={() => void handleDeleteContract(deleteTargetContract)}
                className="inline-flex items-center gap-1 rounded-md bg-rose-600 px-3 py-1 text-xs font-medium text-white hover:bg-rose-700"
              >
                <Trash2 className="h-3.5 w-3.5" />
                <span>{t('deleteBtn')}</span>
              </button>
            </div>
          </div>
        )}
        <div data-testid="recurring-table">
          <DenseTable<RecurringSchedule>
            rows={filteredSchedules}
            columns={columns}
            rowKey={(row) => String(row.id)}
          />
        </div>
      </div>

      {/* Create / Edit MA Contract Drawer */}
      <DrawerModal
        open={drawerOpen}
        onClose={() => {
          setDrawerOpen(false);
          setEditingSchedule(null);
        }}
        title={editingSchedule ? t('editDrawerTitle') : t('drawerTitle')}
        testId="recurring-drawer"
      >
        <form onSubmit={handleSaveContract} className="space-y-4">
          <p className="text-[11px] text-slate-500">{t('common:validation.requiredHint')}</p>
          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">
              {t('fieldClient')}
              <span className="ml-0.5 text-rose-600">*</span>
            </label>
            <select
              data-testid="recurring-input-client"
              disabled={Boolean(editingSchedule)}
              value={clientId}
              onChange={(e) => {
                setClientId(Number(e.target.value));
                setProjectName('');
              }}
              className="w-full rounded-md border border-slate-200 bg-white px-3 py-2 text-sm text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20 disabled:bg-slate-100"
            >
              {(editingSchedule ? clients : activeClients).map((c) => (
                <option key={c.id} value={c.id}>
                  {c.customer_no ? `[${c.customer_no}] ` : ''}
                  {c.company_name}
                </option>
              ))}
            </select>
          </div>
          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">
              {t('fieldProject')}
            </label>
            <select
              data-testid="recurring-input-project"
              value={projectName}
              onChange={(e) => setProjectName(e.target.value)}
              className="w-full rounded-md border border-slate-200 bg-white px-3 py-2 text-sm text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
            >
              <option value="">{t('projectGeneralOption')}</option>
              {(clients.find((c) => c.id === clientId)?.projects || []).map((p) => (
                <option key={p.name} value={p.name}>
                  {p.name}
                </option>
              ))}
            </select>
          </div>
          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">
              {t('fieldTitle')}
              <span className="ml-0.5 text-rose-600">*</span>
            </label>
            <input
              type="text"
              required
              data-testid="recurring-input-title"
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              className="w-full rounded-md border border-slate-200 px-3 py-2 text-sm text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
            />
          </div>
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('fieldFrequency')}
                <span className="ml-0.5 text-rose-600">*</span>
              </label>
              <select
                data-testid="recurring-input-frequency"
                value={frequency}
                onChange={(e) =>
                  setFrequency(e.target.value as 'Monthly' | 'Yearly' | '2-Year')
                }
                className="w-full rounded-md border border-slate-200 bg-white px-3 py-2 text-sm text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
              >
                <option value="Monthly">{t('freqMonthly')}</option>
                <option value="Yearly">{t('freqYearly')}</option>
                <option value="2-Year">{t('freqTwoYears')}</option>
              </select>
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('fieldBillingDay')}
                <span className="ml-0.5 text-rose-600">*</span>
              </label>
              <input
                type="number"
                min="1"
                max="28"
                required
                data-testid="recurring-input-day"
                value={billingDay}
                onChange={(e) => setBillingDay(e.target.value)}
                className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm tabular-nums text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
              />
            </div>
          </div>
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('fieldNextDate')}
                <span className="ml-0.5 text-rose-600">*</span>
              </label>
              <input
                type="date"
                required
                data-testid="recurring-input-next-date"
                value={nextBillingDate}
                onChange={(e) => setNextBillingDate(e.target.value)}
                className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm tabular-nums text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('fieldAmount')}
                <span className="ml-0.5 text-rose-600">*</span>
              </label>
              <input
                type="number"
                step="0.01"
                min="0"
                required
                data-testid="recurring-input-amount"
                value={amount}
                onChange={(e) => setAmount(e.target.value)}
                className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm tabular-nums text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
              />
            </div>
          </div>
          {customExt?.enable_it_industry_pack && (
            <>
              <label className="flex items-center gap-2 text-xs text-slate-700">
                <input
                  type="checkbox"
                  data-testid="recurring-input-with-hosting"
                  checked={withHosting}
                  onChange={(e) => setWithHosting(e.target.checked)}
                  className="rounded border-slate-300 text-blue-600 focus:ring-blue-500"
                />
                {t('fieldWithHosting')}
              </label>
              {withHosting && (
                <div className="grid grid-cols-2 gap-3">
                  <div>
                    <label className="mb-1 block text-xs font-medium text-slate-700">
                      {t('fieldProvider')}
                    </label>
                    <select
                      data-testid="recurring-input-provider"
                      value={hostingProvider}
                      onChange={(e) => setHostingProvider(e.target.value)}
                      className="w-full rounded-md border border-slate-200 bg-white px-3 py-2 text-sm text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
                    >
                      {(customExt?.hosting_providers ?? []).map((p) => (
                        <option key={p} value={p}>
                          {p}
                        </option>
                      ))}
                      <option value="Other">{t('otherProviderOption')}</option>
                    </select>
                    {hostingProvider === 'Other' && (
                      <input
                        type="text"
                        data-testid="recurring-input-custom-provider"
                        value={customHostingProvider}
                        onChange={(e) => setCustomHostingProvider(e.target.value)}
                        placeholder={t('customProviderPlaceholder')}
                        className="mt-2 w-full rounded-md border border-slate-200 px-3 py-1.5 text-sm text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
                      />
                    )}
                  </div>
                  <div>
                    <label className="mb-1 block text-xs font-medium text-slate-700">
                      {t('fieldHostingCost')}
                    </label>
                    <input
                      type="number"
                      step="0.01"
                      min="0"
                      data-testid="recurring-input-cost"
                      value={hostingCost}
                      onChange={(e) => setHostingCost(e.target.value)}
                      className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm tabular-nums text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
                    />
                  </div>
                </div>
              )}
              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">
                  {t('fieldDomain')}
                </label>
                <input
                  type="text"
                  data-testid="recurring-input-domain"
                  value={domainUrl}
                  onChange={(e) => setDomainUrl(e.target.value)}
                  placeholder="https://example.com"
                  className="w-full rounded-md border border-slate-200 px-3 py-2 text-sm text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
                />
              </div>
            </>
          )}
          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">
              {t('fieldReference')}
            </label>
            <textarea
              rows={3}
              data-testid="recurring-input-reference"
              value={referenceNo}
              onChange={(e) => setReferenceNo(e.target.value)}
              placeholder="Q#2025_001, PO#12345..."
              className="w-full rounded-md border border-slate-200 px-3 py-2 text-sm text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
            />
          </div>
          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">
              {t('fieldBillingMonthOffset')}
            </label>
            <select
              data-testid="recurring-select-month-offset"
              value={billingMonthOffset}
              onChange={(e) => setBillingMonthOffset(Number(e.target.value))}
              className="w-full rounded-md border border-slate-200 bg-white px-3 py-2 text-sm text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500"
            >
              <option value={0}>{t('billingMonthOffsetOptions.0')}</option>
              <option value={1}>{t('billingMonthOffsetOptions.1')}</option>
              <option value={-1}>{t('billingMonthOffsetOptions.-1')}</option>
            </select>
          </div>
          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">
              {t('fieldStatus')}
            </label>
            <select
              data-testid="recurring-select-status"
              value={status}
              onChange={(e) => setStatus(e.target.value as 'Active' | 'Pending' | 'Paused' | 'Void')}
              className="w-full rounded-md border border-slate-200 bg-white px-3 py-2 text-sm text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500"
            >
              <option value="Active">{t('statusOptions.Active')}</option>
              <option value="Pending">{t('statusOptions.Pending')}</option>
              <option value="Paused">{t('statusOptions.Paused')}</option>
              <option value="Void">{t('statusOptions.Void')}</option>
            </select>
          </div>
          <label className="flex cursor-pointer items-center gap-2 rounded-md border border-slate-200 bg-slate-50 px-3 py-2 text-xs font-medium text-slate-800">
            <input
              type="checkbox"
              data-testid="recurring-input-hide-qty-price"
              checked={hideQtyPrice}
              onChange={(e) => setHideQtyPrice(e.target.checked)}
              className="h-3.5 w-3.5 rounded border-slate-300 text-blue-600"
            />
            <span>{t('fieldHideQtyPrice')}</span>
          </label>
          <div className="rounded-lg border border-slate-200 bg-slate-50/70 p-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <div className="text-xs font-semibold text-slate-800">
                  {t('lineItemsSectionTitle')}
                </div>
                <p className="text-[11px] text-slate-500">{t('lineItemsSectionHint')}</p>
              </div>
              <button
                type="button"
                onClick={() =>
                  setScheduleItems((prev) => [
                    ...prev,
                    { item_code: '', description: '', quantity: '1', unit: 'lot', unit_price: '0.00' },
                  ])
                }
                className="inline-flex items-center gap-1 rounded border border-blue-200 bg-blue-50 px-2 py-1 text-[11px] font-medium text-blue-700 hover:bg-blue-100"
              >
                {t('addLineItemBtn')}
              </button>
            </div>
            {scheduleItems.length > 0 && (
              <div className="mt-2.5 space-y-2">
                {scheduleItems.map((it, idx) => (
                  <div key={idx} className="space-y-1.5 rounded border border-slate-200 bg-white p-2">
                    <div className="flex items-center gap-2">
                      <input
                        type="text"
                        data-testid={`recurring-item-code-${idx}`}
                        value={it.item_code || ''}
                        onChange={(e) => {
                          const val = e.target.value;
                          setScheduleItems((prev) =>
                            prev.map((row, i) => (i === idx ? { ...row, item_code: val } : row)),
                          );
                        }}
                        placeholder={t('lineItemCodePlaceholder')}
                        className="flex-1 rounded border border-slate-200 bg-white px-2.5 py-1 font-mono text-xs text-slate-800 focus:border-blue-500 focus:outline-none"
                      />
                      <input
                        type="number"
                        step="0.01"
                        value={it.unit_price}
                        onChange={(e) => {
                          const val = e.target.value;
                          setScheduleItems((prev) =>
                            prev.map((row, i) => (i === idx ? { ...row, unit_price: val } : row)),
                          );
                        }}
                        placeholder={t('lineItemPricePlaceholder')}
                        className="w-28 rounded border border-slate-200 bg-white px-2 py-1 text-right font-mono text-xs tabular-nums text-slate-900 focus:border-blue-500 focus:outline-none"
                      />
                      <button
                        type="button"
                        onClick={() =>
                          setScheduleItems((prev) => prev.filter((_, i) => i !== idx))
                        }
                        className="rounded p-1 text-slate-400 hover:bg-rose-50 hover:text-rose-600"
                      >
                        <X className="h-3.5 w-3.5" />
                      </button>
                    </div>
                    <textarea
                      rows={2}
                      value={it.description}
                      onChange={(e) => {
                        const val = e.target.value;
                        setScheduleItems((prev) =>
                          prev.map((row, i) => (i === idx ? { ...row, description: val } : row)),
                        );
                      }}
                      placeholder={t('lineItemDescPlaceholder')}
                      className="w-full rounded border border-slate-200 bg-white px-2.5 py-1.5 text-xs text-slate-800 focus:border-blue-500 focus:outline-none"
                    />
                  </div>
                ))}
                <div className="flex justify-end pt-1">
                  <button
                    type="button"
                    onClick={() => {
                      const sum = scheduleItems.reduce(
                        (acc, row) => acc + Number(row.unit_price || 0) * Number(row.quantity || 1),
                        0,
                      );
                      setAmount(sum.toFixed(2));
                    }}
                    className="rounded border border-slate-300 bg-white px-2.5 py-1 font-mono text-[11px] font-medium text-slate-700 hover:bg-slate-100"
                  >
                    {t('useItemsSumBtn', {
                      sum: `${primaryCurrency} ${scheduleItems
                        .reduce(
                          (acc, row) => acc + Number(row.unit_price || 0) * Number(row.quantity || 1),
                          0,
                        )
                        .toLocaleString('en-HK', {
                          minimumFractionDigits: 2,
                          maximumFractionDigits: 2,
                        })}`,
                    })}
                  </button>
                </div>
              </div>
            )}
          </div>
          <div className="flex justify-end gap-2 pt-3">
            <button
              type="button"
              onClick={() => {
                setDrawerOpen(false);
                setEditingSchedule(null);
              }}
              className="rounded-md border border-slate-200 bg-white px-4 py-2 text-xs font-medium text-slate-700 hover:bg-slate-50"
            >
              {t('cancelBtn')}
            </button>
            <button
              type="submit"
              disabled={saving}
              data-testid="recurring-save-btn"
              className="inline-flex items-center gap-1.5 rounded-md bg-blue-600 px-4 py-2 text-xs font-medium text-white hover:bg-blue-700 disabled:cursor-not-allowed disabled:opacity-60"
            >
              {saving && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
              <span>{saving ? t('savingBtn') : t('saveBtn')}</span>
            </button>
          </div>
        </form>
      </DrawerModal>
    </div>
  );
}
