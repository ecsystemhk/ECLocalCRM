import React, { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Clock, ExternalLink, FileText, Layers, Link2, Link2Off, Pencil, Plus, Trash2, TrendingDown } from 'lucide-react';
import {
  ActionTooltip,
  CurrencyDisplay,
  DateDisplay,
  DenseTable,
  DenseTableColumn,
  DrawerModal,
  KpiCard,
  QuotaProgressBar,
  StatusBadge,
} from '../components/ui';
import { MandayPackageDrawer } from '../components/mandays/MandayPackageDrawer';
import {
  Client,
  ClientMandaySummary,
  deductMandayTask,
  deleteMandayLog,
  deleteMandayPackage,
  Document,
  fetchClientMandays,
  fetchClients,
  fetchDocuments,
  MandayLog,
  MandayPackage,
  updateMandayLog,
  updateMandayPackage,
} from '../services/api';
import { usePrimaryCurrency } from '../services/currencyStore';

interface MandaysViewProps {
  onToast: (msg: string) => void;
  onInspectDocument?: (docNumber: string) => void;
  openLogTaskTrigger?: number;
  onConsumeOpenLogTask?: () => void;
}

export function MandaysView({
  onToast,
  onInspectDocument,
  openLogTaskTrigger = 0,
  onConsumeOpenLogTask,
}: MandaysViewProps) {
  const { t } = useTranslation('manday');
  const primaryCurrency = usePrimaryCurrency();

  const [clients, setClients] = useState<Client[]>([]);
  const [selectedClientId, setSelectedClientId] = useState<number | null>(null);
  const [summary, setSummary] = useState<ClientMandaySummary | null>(null);
  const [clientInvoices, setClientInvoices] = useState<Document[]>([]);
  const [loading, setLoading] = useState<boolean>(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  // Add Package Drawer
  const [pkgDrawerOpen, setPkgDrawerOpen] = useState(false);

  // Log Task Drawer
  const [taskDrawerOpen, setTaskDrawerOpen] = useState(false);

  useEffect(() => {
    if (openLogTaskTrigger > 0) {
      setTaskDrawerOpen(true);
      onConsumeOpenLogTask?.();
    }
  }, [openLogTaskTrigger]);
  const [taskTitle, setTaskTitle] = useState('');
  const [taskDays, setTaskDays] = useState('1.00');
  const [taskStaff, setTaskStaff] = useState('');
  const [taskDate, setTaskDate] = useState(() => new Date().toISOString().slice(0, 10));
  const [taskRef, setTaskRef] = useState('');
  const [taskScope, setTaskScope] = useState('auto');
  const [allowOverage, setAllowOverage] = useState(false);
  const [savingTask, setSavingTask] = useState(false);

  // Project Filter
  const [projectFilter, setProjectFilter] = useState<string>('all');

  // Edit Package Drawer & Delete Confirmation
  const [editingPkg, setEditingPkg] = useState<MandayPackage | null>(null);
  const [editPkgName, setEditPkgName] = useState('');
  const [editPkgProject, setEditPkgProject] = useState('');
  const [editPkgDays, setEditPkgDays] = useState('5.00');
  const [editPkgConsumed, setEditPkgConsumed] = useState('0.00');
  const [editPkgRate, setEditPkgRate] = useState('4000.00');
  const [editPkgDate, setEditPkgDate] = useState('');
  const [editPkgStatus, setEditPkgStatus] = useState('Active');
  const [editPkgNotes, setEditPkgNotes] = useState('');
  const [unlinkEditPkgInvoice, setUnlinkEditPkgInvoice] = useState(false);
  const [savingEditPkg, setSavingEditPkg] = useState(false);
  const [deleteTargetPkg, setDeleteTargetPkg] = useState<MandayPackage | null>(null);

  // Edit Log Drawer & Delete Confirmation
  const [editingLog, setEditingLog] = useState<MandayLog | null>(null);
  const [editLogTitle, setEditLogTitle] = useState('');
  const [editLogPackageId, setEditLogPackageId] = useState('');
  const [editLogDays, setEditLogDays] = useState('1.00');
  const [editLogStaff, setEditLogStaff] = useState('');
  const [editLogDate, setEditLogDate] = useState('');
  const [editLogRef, setEditLogRef] = useState('');
  const [savingEditLog, setSavingEditLog] = useState(false);
  const [deleteTargetLog, setDeleteTargetLog] = useState<MandayLog | null>(null);

  useEffect(() => {
    void (async () => {
      try {
        const list = await fetchClients();
        const activeList = list.filter(
          (c) =>
            c.is_visible &&
            !['Declined', 'Discontinued', 'Cancelled', 'Inactive', 'Sales: N/A'].includes(
              c.status,
            ),
        );
        const checks = await Promise.all(
          activeList.map(async (c) => {
            try {
              const md = await fetchClientMandays(c.id);
              const hasRecords =
                (md.packages && md.packages.length > 0) || (md.logs && md.logs.length > 0);
              return hasRecords ? c : null;
            } catch {
              return null;
            }
          }),
        );
        const filtered = checks.filter((c): c is Client => c !== null);
        const finalClients = filtered.length > 0 ? filtered : activeList;
        setClients(finalClients);
        if (finalClients.length > 0) {
          setSelectedClientId((prev) => prev ?? finalClients[0].id);
        }
      } catch (err) {
        setErrorMsg(err instanceof Error ? err.message : String(err));
      }
    })();
  }, []);

  async function refreshSummary(clientId: number) {
    setLoading(true);
    setErrorMsg(null);
    try {
      const [data, docs] = await Promise.all([
        fetchClientMandays(clientId),
        fetchDocuments().catch(() => [] as Document[]),
      ]);
      setSummary(data);
      setClientInvoices(
        docs
          .filter(
            (d) =>
              d.client_id === clientId &&
              d.doc_type === 'Invoice' &&
              d.status !== 'Superseded' &&
              d.status !== 'Void',
          )
          .sort((a, b) => b.issue_date.localeCompare(a.issue_date) || b.doc_number.localeCompare(a.doc_number)),
      );
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    if (selectedClientId !== null) {
      void refreshSummary(selectedClientId);
    }
  }, [selectedClientId]);

  const invoiceMap = useMemo(() => {
    const m = new Map<number, Document>();
    for (const inv of clientInvoices) {
      m.set(inv.id, inv);
    }
    return m;
  }, [clientInvoices]);

  const selectedClient = useMemo(
    () => clients.find((c) => c.id === selectedClientId) ?? null,
    [clients, selectedClientId],
  );

  const projectOptions = useMemo(() => {
    const set = new Set<string>();
    for (const p of selectedClient?.projects ?? []) {
      if (p.name?.trim()) set.add(p.name.trim());
    }
    for (const pkg of summary?.packages ?? []) {
      if (pkg.project_name?.trim()) set.add(pkg.project_name.trim());
    }
    return Array.from(set);
  }, [selectedClient, summary]);

  const filteredPackages = useMemo(() => {
    const pkgs = summary?.packages ?? [];
    if (projectFilter === 'all') return pkgs;
    return pkgs.filter((p) => p.project_name === projectFilter);
  }, [summary, projectFilter]);

  const filteredLogs = useMemo(() => {
    const logs = summary?.logs ?? [];
    if (projectFilter === 'all') return logs;
    const pkgIds = new Set(filteredPackages.map((p) => p.id));
    return logs.filter(
      (l) => l.project_name === projectFilter || (l.package_id != null && pkgIds.has(l.package_id)),
    );
  }, [summary, projectFilter, filteredPackages]);

  const metrics = useMemo(() => {
    const activePkgs = filteredPackages.filter((p) => p.status === 'Active');
    const depletedCount = filteredPackages.length - activePkgs.length;
    const activePurchased = activePkgs.reduce((acc, p) => acc + Number(p.purchased_days || 0), 0);
    const activeRemaining = activePkgs.reduce((acc, p) => acc + Number(p.remaining_days || 0), 0);
    const activeRemainingPct =
      activePurchased > 0
        ? Math.min(100, Math.max(0, (activeRemaining / activePurchased) * 100))
        : 0;

    if (projectFilter !== 'all') {
      const purchased = filteredPackages.reduce((acc, p) => acc + Number(p.purchased_days || 0), 0);
      const consumed = filteredPackages.reduce((acc, p) => acc + Number(p.consumed_days || 0), 0);
      const remaining = purchased - consumed;
      return {
        purchased,
        consumed,
        remaining,
        activePurchased,
        activeRemaining,
        activeRemainingPct,
        activeCount: activePkgs.length,
        depletedCount,
      };
    }
    const purchased = Number(summary?.total_purchased ?? 0);
    const consumed = Number(summary?.total_consumed ?? 0);
    const remaining = Number(summary?.remaining_balance ?? 0);
    return {
      purchased,
      consumed,
      remaining,
      activePurchased,
      activeRemaining,
      activeRemainingPct,
      activeCount: activePkgs.length,
      depletedCount,
    };
  }, [summary, projectFilter, filteredPackages]);

  async function handleSaveTask(e: React.FormEvent) {
    e.preventDefault();
    if (selectedClientId === null) {
      const msg = t('common:validation.clientRequired');
      setErrorMsg(msg);
      onToast(msg);
      return;
    }
    if (!taskTitle.trim()) {
      const msg = t('common:validation.fieldRequired', { field: t('taskFieldTitle') });
      setErrorMsg(msg);
      onToast(msg);
      return;
    }
    setSavingTask(true);
    setErrorMsg(null);
    try {
      const deductPackageId = taskScope.startsWith('pkg:')
        ? Number(taskScope.slice(4))
        : null;
      const deductProjectName = taskScope.startsWith('proj:')
        ? taskScope.slice(5)
        : null;
      await deductMandayTask({
        client_id: selectedClientId,
        package_id: deductPackageId,
        project_name: deductProjectName,
        task_date: taskDate,
        task_title: taskTitle.trim(),
        performed_by: taskStaff.trim() || null,
        days_spent: taskDays,
        reference_no: taskRef.trim() || null,
        allow_overage: allowOverage,
        dry_run: false,
      });
      setTaskDrawerOpen(false);
      setTaskTitle('');
      setTaskRef('');
      setTaskScope('auto');
      onToast(t('toastTaskLogged'));
      await refreshSummary(selectedClientId);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      setErrorMsg(msg);
      onToast(msg);
    } finally {
      setSavingTask(false);
    }
  }

  function openEditPkg(pkg: MandayPackage) {
    setEditingPkg(pkg);
    setEditPkgName(pkg.package_name);
    setEditPkgProject(pkg.project_name ?? '');
    setEditPkgDays(Number(pkg.purchased_days).toFixed(2));
    setEditPkgConsumed(Number(pkg.consumed_days).toFixed(2));
    setEditPkgRate(Number(pkg.unit_rate).toFixed(2));
    setEditPkgDate(pkg.purchase_date);
    setEditPkgStatus(pkg.status);
    setEditPkgNotes(pkg.notes ?? '');
    setUnlinkEditPkgInvoice(false);
  }

  async function handleSaveEditPkg(e: React.FormEvent) {
    e.preventDefault();
    if (!editingPkg || selectedClientId === null) return;
    setSavingEditPkg(true);
    setErrorMsg(null);
    try {
      await updateMandayPackage(editingPkg.id, {
        package_name: editPkgName.trim(),
        project_name: editPkgProject,
        purchased_days: editPkgDays,
        consumed_days: editPkgConsumed,
        unit_rate: editPkgRate,
        purchase_date: editPkgDate,
        status: editPkgStatus,
        notes: editPkgNotes.trim() || null,
        unlink_invoice: unlinkEditPkgInvoice,
      });
      setEditingPkg(null);
      onToast(t('toastPkgUpdated'));
      await refreshSummary(selectedClientId);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      setErrorMsg(msg);
      onToast(msg);
    } finally {
      setSavingEditPkg(false);
    }
  }

  async function handleConfirmDeletePkg() {
    if (!deleteTargetPkg || selectedClientId === null) return;
    try {
      await deleteMandayPackage(deleteTargetPkg.id);
      setDeleteTargetPkg(null);
      onToast(t('toastPkgDeleted'));
      await refreshSummary(selectedClientId);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      setErrorMsg(msg);
      onToast(msg);
    }
  }

  function openEditLog(log: MandayLog) {
    setEditingLog(log);
    setEditLogTitle(log.task_title);
    setEditLogPackageId(log.package_id != null ? String(log.package_id) : '');
    setEditLogDays(Number(log.days_spent).toFixed(2));
    setEditLogStaff(log.performed_by ?? '');
    setEditLogDate(log.task_date);
    setEditLogRef(log.reference_no ?? '');
  }

  async function handleSaveEditLog(e: React.FormEvent) {
    e.preventDefault();
    if (!editingLog || selectedClientId === null) return;
    setSavingEditLog(true);
    setErrorMsg(null);
    try {
      await updateMandayLog(editingLog.id, {
        package_id: editLogPackageId ? Number(editLogPackageId) : undefined,
        task_date: editLogDate,
        task_title: editLogTitle.trim(),
        performed_by: editLogStaff.trim() || null,
        days_spent: editLogDays,
        reference_no: editLogRef.trim() || null,
      });
      setEditingLog(null);
      onToast(t('toastTaskUpdated'));
      await refreshSummary(selectedClientId);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      setErrorMsg(msg);
      onToast(msg);
    } finally {
      setSavingEditLog(false);
    }
  }

  async function handleConfirmDeleteLog() {
    if (!deleteTargetLog || selectedClientId === null) return;
    try {
      await deleteMandayLog(deleteTargetLog.id);
      setDeleteTargetLog(null);
      onToast(t('toastTaskDeleted'));
      await refreshSummary(selectedClientId);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      setErrorMsg(msg);
      onToast(msg);
    }
  }

  const packageColumns: DenseTableColumn<MandayPackage>[] = [
    {
      key: 'package_name',
      header: t('colPkgName'),
      sortable: true,
      sortValue: (row) => `${row.purchase_date}_${row.package_name}`,
      render: (row) => (
        <div>
          <div className="font-medium text-slate-900">
            {row.package_name}
            {row.project_name && (
              <span className="ml-2 inline-flex items-center rounded bg-slate-100 px-1.5 py-0.5 text-[10px] font-medium text-slate-600">
                {row.project_name}
              </span>
            )}
          </div>
          <div className="mt-0.5 flex flex-wrap items-center gap-2 text-xs text-slate-500">
            <DateDisplay date={row.purchase_date} />
            {row.notes && (
              <span className="truncate max-w-md text-[11px] text-slate-400" title={row.notes}>
                • {row.notes}
              </span>
            )}
          </div>
        </div>
      ),
    },
    {
      key: 'invoice_id',
      header: t('colPkgInvoice'),
      sortable: true,
      sortValue: (row) => {
        const inv = row.invoice_id ? invoiceMap.get(row.invoice_id) : undefined;
        return inv?.doc_number ?? '';
      },
      render: (row) => {
        const inv = row.invoice_id ? invoiceMap.get(row.invoice_id) : undefined;
        const fallbackMatch = row.package_name.match(/\b(INV#\d{4}[-_]\d+[a-z0-9-]*)/i);
        const docNo = inv?.doc_number ?? fallbackMatch?.[1];
        return docNo ? (
          onInspectDocument ? (
            <button
              type="button"
              data-testid={`manday-pkg-invoice-link-${row.id}`}
              onClick={() => onInspectDocument(docNo)}
              className="inline-flex items-center gap-1 rounded border border-blue-200 bg-blue-50/70 px-2 py-0.5 font-mono text-xs font-medium tabular-nums text-blue-700 transition hover:border-blue-300 hover:bg-blue-100"
            >
              <FileText className="h-3 w-3" />
              <span>{docNo}</span>
              <ExternalLink className="h-3 w-3 opacity-75" />
            </button>
          ) : (
            <span className="inline-flex items-center gap-1 rounded border border-blue-200 bg-blue-50/70 px-2 py-0.5 font-mono text-xs font-medium tabular-nums text-blue-700">
              <FileText className="h-3 w-3" />
              {docNo}
            </span>
          )
        ) : (
          <span className="text-xs text-slate-400">—</span>
        );
      },
    },
    {
      key: 'unit_rate',
      header: t('colPkgRateTotal'),
      align: 'right',
      sortable: true,
      sortValue: (row) => Number(row.total_amount || 0),
      render: (row) => (
        <div className="text-right font-mono tabular-nums">
          <div className="text-xs font-semibold text-slate-900">
            <CurrencyDisplay amount={row.total_amount} currency={primaryCurrency} />
          </div>
          <div className="text-[11px] text-slate-500">
            @ {primaryCurrency} {Number(row.unit_rate || 0).toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}/{t('daysUnit')}
          </div>
        </div>
      ),
    },
    {
      key: 'purchased_days',
      header: t('colPkgPurchased'),
      align: 'right',
      sortable: true,
      sortValue: (row) => Number(row.purchased_days),
      render: (row) => (
        <span data-tabular="true" className="font-mono tabular-nums text-slate-700">
          {Number(row.purchased_days).toFixed(2)}
        </span>
      ),
    },
    {
      key: 'consumed_days',
      header: t('colPkgConsumed'),
      align: 'right',
      sortable: true,
      sortValue: (row) => Number(row.consumed_days),
      render: (row) => (
        <span data-tabular="true" className="font-mono tabular-nums text-slate-700">
          {Number(row.consumed_days).toFixed(2)}
        </span>
      ),
    },
    {
      key: 'remaining_days',
      header: t('colPkgRemaining'),
      align: 'right',
      sortable: true,
      sortValue: (row) => Number(row.remaining_days),
      render: (row) => (
        <span
          data-tabular="true"
          data-testid={`pkg-remaining-${row.id}`}
          className="font-mono font-semibold tabular-nums text-slate-900"
        >
          {Number(row.remaining_days).toFixed(2)}
        </span>
      ),
    },
    {
      key: 'status',
      header: t('colPkgStatus'),
      sortable: true,
      sortValue: (row) => row.status,
      render: (row) => <StatusBadge status={row.status} />,
    },
    {
      key: 'actions',
      header: t('colActions'),
      align: 'right',
      nowrap: true,
      render: (row) => (
        <div className="flex items-center justify-end gap-1 whitespace-nowrap">
          <button
            type="button"
            data-testid={`manday-pkg-edit-${row.id}`}
            title={t('editBtn')}
            onClick={() => openEditPkg(row)}
            className="inline-flex shrink-0 whitespace-nowrap items-center gap-1 rounded border border-slate-200 bg-white px-2 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50"
          >
            <Pencil className="h-3 w-3 text-blue-600" />
            <span className="whitespace-nowrap">{t('editBtn')}</span>
          </button>
          <button
            type="button"
            data-testid={`manday-pkg-delete-${row.id}`}
            title={t('deleteBtn')}
            onClick={() => setDeleteTargetPkg(row)}
            className="inline-flex shrink-0 whitespace-nowrap items-center gap-1 rounded border border-rose-200 bg-rose-50/70 px-2 py-1 text-xs font-medium text-rose-700 hover:bg-rose-100"
          >
            <Trash2 className="h-3 w-3" />
          </button>
        </div>
      ),
    },
  ];

  const logColumns: DenseTableColumn<MandayLog>[] = [
    {
      key: 'task_date',
      header: t('colLogDate'),
      sortable: true,
      sortValue: (row) => row.task_date,
      render: (row) => <DateDisplay date={row.task_date} />,
    },
    {
      key: 'task_title',
      header: t('colLogTitle'),
      sortable: true,
      sortValue: (row) => row.task_title,
      render: (row) => (
        <div>
          <div className="font-medium text-slate-900">{row.task_title}</div>
          {row.reference_no && (
            <div className="font-mono text-xs tabular-nums text-slate-500">{row.reference_no}</div>
          )}
        </div>
      ),
    },
    {
      key: 'performed_by',
      header: t('colLogStaff'),
      sortable: true,
      sortValue: (row) => row.performed_by ?? '',
      render: (row) => <span className="text-slate-600">{row.performed_by ?? '—'}</span>,
    },
    {
      key: 'days_spent',
      header: t('colLogSpent'),
      align: 'right',
      sortable: true,
      sortValue: (row) => Number(row.days_spent),
      render: (row) => (
        <span data-tabular="true" className="font-mono font-medium tabular-nums text-rose-600">
          -{Number(row.days_spent).toFixed(2)}
        </span>
      ),
    },
    {
      key: 'balance_after',
      header: t('colLogBalanceAfter'),
      align: 'right',
      sortable: true,
      sortValue: (row) => Number(row.balance_after),
      render: (row) => (
        <span data-tabular="true" className="font-mono font-semibold tabular-nums text-slate-900">
          {Number(row.balance_after).toFixed(2)}
        </span>
      ),
    },
    {
      key: 'actions',
      header: t('colActions'),
      align: 'right',
      nowrap: true,
      render: (row) => (
        <div className="flex items-center justify-end gap-1 whitespace-nowrap">
          <button
            type="button"
            data-testid={`manday-log-edit-${row.id}`}
            title={t('editBtn')}
            onClick={() => openEditLog(row)}
            className="inline-flex shrink-0 whitespace-nowrap items-center gap-1 rounded border border-slate-200 bg-white px-2 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50"
          >
            <Pencil className="h-3 w-3 text-blue-600" />
            <span className="whitespace-nowrap">{t('editBtn')}</span>
          </button>
          <button
            type="button"
            data-testid={`manday-log-delete-${row.id}`}
            title={t('deleteBtn')}
            onClick={() => setDeleteTargetLog(row)}
            className="inline-flex shrink-0 whitespace-nowrap items-center gap-1 rounded border border-rose-200 bg-rose-50/70 px-2 py-1 text-xs font-medium text-rose-700 hover:bg-rose-100"
          >
            <Trash2 className="h-3 w-3" />
          </button>
        </div>
      ),
    },
  ];

  return (
    <div className="space-y-6" data-testid="mandays-view">
      {/* Header + Client Selector + Actions */}
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-xl font-semibold tracking-tight text-slate-900">
            {t('title')}
          </h1>
          <p className="mt-0.5 text-sm text-slate-500">{t('subtitle')}</p>
        </div>

        <div className="flex flex-wrap items-center gap-2.5">
          <div className="flex items-center gap-2">
            <label htmlFor="manday-client-select" className="text-xs font-medium text-slate-600">
              {t('selectClientLabel')}
            </label>
            <select
              id="manday-client-select"
              data-testid="manday-client-select"
              value={selectedClientId ?? ''}
              onChange={(e) => setSelectedClientId(Number(e.target.value))}
              className="rounded-md border border-slate-200 bg-white px-3 py-1.5 text-sm text-slate-800 shadow-sm focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
            >
              {clients.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.customer_no ? `[${c.customer_no}] ` : ''}
                  {c.company_name}
                </option>
              ))}
            </select>
          </div>

          <ActionTooltip content={t('tooltipAddPackage')} align="right" side="bottom">
            <button
              type="button"
              data-testid="manday-add-package-btn"
              disabled={selectedClientId === null}
              onClick={() => {
                setErrorMsg(null);
                setPkgDrawerOpen(true);
              }}
              className="inline-flex items-center gap-1.5 rounded-md border border-slate-200 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 shadow-sm hover:bg-slate-50 disabled:opacity-50"
            >
              <Link2 className="h-3.5 w-3.5 text-blue-600" />
              {t('addPackageBtn')}
            </button>
          </ActionTooltip>

          <ActionTooltip content={t('tooltipLogTask')} align="right" side="bottom">
            <button
              type="button"
              data-testid="manday-log-task-btn"
              disabled={selectedClientId === null}
              onClick={() => setTaskDrawerOpen(true)}
              className="inline-flex items-center gap-1.5 rounded-md bg-blue-600 px-3 py-1.5 text-xs font-medium text-white shadow-sm hover:bg-blue-700 disabled:opacity-50"
            >
              <Clock className="h-3.5 w-3.5" />
              {t('logTaskBtn')}
            </button>
          </ActionTooltip>
        </div>
      </div>

      {errorMsg && (
        <div
          data-testid="manday-error-banner"
          className="rounded-lg border border-rose-200 border-l-4 border-l-rose-500 bg-rose-50 px-4 py-3 text-sm text-rose-700"
        >
          {errorMsg}
        </div>
      )}

      {/* KPI Strip */}
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <KpiCard
          testId="manday-kpi-purchased"
          label={t('kpiPurchased')}
          value={
            <span data-tabular="true">
              {metrics.purchased.toFixed(2)} {t('daysUnit')}
            </span>
          }
          icon={Layers}
          accent="blue"
        />
        <KpiCard
          testId="manday-kpi-consumed"
          label={t('kpiConsumed')}
          value={
            <span data-tabular="true">
              {metrics.consumed.toFixed(2)} {t('daysUnit')}
            </span>
          }
          icon={TrendingDown}
          accent="amber"
        />
        <KpiCard
          testId="manday-kpi-remaining"
          label={t('kpiRemaining')}
          value={
            <span data-tabular="true">
              {metrics.remaining.toFixed(2)} {t('daysUnit')}
            </span>
          }
          icon={Clock}
          accent={summary?.is_low_balance ? 'rose' : 'emerald'}
        />
        <div className="rounded-lg border border-slate-200/80 border-l-4 border-l-blue-600 bg-white p-4 shadow-sm">
          <div className="mb-2 text-xs font-medium text-slate-500">{t('kpiActiveBalance')}</div>
          <QuotaProgressBar
            label={t('remainingLabel')}
            remaining={metrics.activeRemaining}
            total={metrics.activePurchased}
            unitLabel={t('daysUnit')}
          />
          <div className="mt-2 font-mono text-[11px] tabular-nums text-slate-500">
            {metrics.activeCount > 0
              ? t('activePkgSummary', {
                  pct: metrics.activeRemainingPct.toFixed(1),
                  active: metrics.activeCount,
                  depleted: metrics.depletedCount,
                })
              : t('noActivePackages')}
          </div>
        </div>
      </div>

      {/* Prepaid Packages Table */}
      <section className="space-y-2.5">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h2 className="text-sm font-semibold text-slate-800">{t('packagesHeading')}</h2>
          {projectOptions.length > 0 && (
            <div className="flex flex-wrap items-center gap-1.5">
              <button
                type="button"
                onClick={() => setProjectFilter('all')}
                className={`rounded-md px-2.5 py-1 text-xs font-medium transition ${
                  projectFilter === 'all'
                    ? 'bg-slate-900 text-white'
                    : 'border border-slate-200 bg-white text-slate-600 hover:bg-slate-50'
                }`}
              >
                {t('filterAllProjects')}
              </button>
              {projectOptions.map((proj) => (
                <button
                  key={proj}
                  type="button"
                  onClick={() => setProjectFilter(proj)}
                  className={`rounded-md px-2.5 py-1 text-xs font-medium transition ${
                    projectFilter === proj
                      ? 'bg-blue-600 text-white'
                      : 'border border-slate-200 bg-white text-slate-600 hover:bg-slate-50'
                  }`}
                >
                  {proj}
                </button>
              ))}
            </div>
          )}
        </div>
        {deleteTargetPkg && (
          <div
            data-testid="manday-pkg-delete-confirm"
            className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-rose-200 border-l-4 border-l-rose-600 bg-rose-50 p-3 text-xs text-rose-900 shadow-sm"
          >
            <div className="font-semibold">
              {t('confirmDeletePkg', { name: deleteTargetPkg.package_name })}
            </div>
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() => setDeleteTargetPkg(null)}
                className="rounded-md border border-slate-300 bg-white px-2.5 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50"
              >
                {t('cancelBtn')}
              </button>
              <button
                type="button"
                data-testid="manday-pkg-confirm-delete-btn"
                onClick={handleConfirmDeletePkg}
                className="inline-flex items-center gap-1 rounded-md bg-rose-600 px-3 py-1 text-xs font-medium text-white hover:bg-rose-700"
              >
                <Trash2 className="h-3.5 w-3.5" />
                <span>{t('confirmDeleteBtn')}</span>
              </button>
            </div>
          </div>
        )}
        <div data-testid="manday-packages-table">
          <DenseTable<MandayPackage>
            rows={filteredPackages}
            columns={packageColumns}
            rowKey={(row) => String(row.id)}
          />
        </div>
      </section>

      {/* Chronological Consumption Logs */}
      <section className="space-y-2.5">
        <h2 className="text-sm font-semibold text-slate-800">{t('logsHeading')}</h2>
        {deleteTargetLog && (
          <div
            data-testid="manday-log-delete-confirm"
            className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-rose-200 border-l-4 border-l-rose-600 bg-rose-50 p-3 text-xs text-rose-900 shadow-sm"
          >
            <div className="font-semibold">
              {t('confirmDeleteLog', {
                title: deleteTargetLog.task_title,
                days: Number(deleteTargetLog.days_spent).toFixed(2),
              })}
            </div>
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() => setDeleteTargetLog(null)}
                className="rounded-md border border-slate-300 bg-white px-2.5 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50"
              >
                {t('cancelBtn')}
              </button>
              <button
                type="button"
                data-testid="manday-log-confirm-delete-btn"
                onClick={handleConfirmDeleteLog}
                className="inline-flex items-center gap-1 rounded-md bg-rose-600 px-3 py-1 text-xs font-medium text-white hover:bg-rose-700"
              >
                <Trash2 className="h-3.5 w-3.5" />
                <span>{t('confirmDeleteBtn')}</span>
              </button>
            </div>
          </div>
        )}
        <div data-testid="manday-logs-table">
          <DenseTable<MandayLog>
            rows={filteredLogs}
            columns={logColumns}
            rowKey={(row) => String(row.id)}
          />
        </div>
      </section>

      {/* Add Package Drawer */}
      <MandayPackageDrawer
        open={pkgDrawerOpen}
        onClose={() => setPkgDrawerOpen(false)}
        clientId={selectedClientId}
        clientInvoices={clientInvoices}
        existingPackages={summary?.packages ?? []}
        projectOptions={projectOptions}
        onSaved={async () => {
          onToast(t('toastPkgAdded'));
          if (selectedClientId !== null) {
            await refreshSummary(selectedClientId);
          }
        }}
        onError={(msg) => {
          setErrorMsg(msg);
          onToast(msg);
        }}
        testId="manday-pkg-drawer"
      />

      {/* Log Completed Task Drawer */}
      <DrawerModal
        open={taskDrawerOpen}
        onClose={() => setTaskDrawerOpen(false)}
        title={t('taskDrawerTitle')}
        testId="manday-task-drawer"
      >
        <form onSubmit={handleSaveTask} className="space-y-4">
          <p className="text-[11px] text-slate-500">{t('common:validation.requiredHint')}</p>
          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">
              {t('taskFieldTitle')}
              <span className="ml-0.5 text-rose-600">*</span>
            </label>
            <input
              type="text"
              required
              data-testid="manday-task-title-input"
              value={taskTitle}
              onChange={(e) => setTaskTitle(e.target.value)}
              className="w-full rounded-md border border-slate-200 px-3 py-2 text-sm text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
            />
          </div>
          {((summary?.packages.length ?? 0) > 0 || projectOptions.length > 0) && (
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('taskFieldDeductScope')}
              </label>
              <select
                data-testid="manday-task-scope-select"
                value={taskScope}
                onChange={(e) => setTaskScope(e.target.value)}
                className="w-full rounded-md border border-slate-200 bg-white px-3 py-2 text-xs text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
              >
                <option value="auto">{t('taskScopeAutoFifo')}</option>
                {projectOptions.length > 0 && (
                  <optgroup label={t('taskScopeProjectGroup')}>
                    {projectOptions.map((proj) => (
                      <option key={`proj:${proj}`} value={`proj:${proj}`}>
                        {proj}
                      </option>
                    ))}
                  </optgroup>
                )}
                {(summary?.packages.length ?? 0) > 0 && (
                  <optgroup label={t('taskScopePackageGroup')}>
                    {summary?.packages.map((p) => {
                      const invNo =
                        p.invoice_id != null ? invoiceMap.get(p.invoice_id)?.doc_number : undefined;
                      const depletedSuffix =
                        p.status === 'Depleted' ? ` · ${t('taskPackageDepletedTag')}` : '';
                      return (
                        <option key={`pkg:${p.id}`} value={`pkg:${p.id}`}>
                          {invNo ? `[${invNo}] ` : ''}
                          {p.package_name} ({Number(p.remaining_days).toFixed(2)} {t('daysUnit')}
                          {depletedSuffix})
                        </option>
                      );
                    })}
                  </optgroup>
                )}
              </select>
            </div>
          )}
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('taskFieldDays')}
                <span className="ml-0.5 text-rose-600">*</span>
              </label>
              <input
                type="number"
                step="0.01"
                min="0.01"
                required
                data-testid="manday-task-days-input"
                value={taskDays}
                onChange={(e) => setTaskDays(e.target.value)}
                className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm tabular-nums text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('taskFieldDate')}
                <span className="ml-0.5 text-rose-600">*</span>
              </label>
              <input
                type="date"
                required
                data-testid="manday-task-date-input"
                value={taskDate}
                onChange={(e) => setTaskDate(e.target.value)}
                className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm tabular-nums text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
              />
            </div>
          </div>
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('taskFieldStaff')}
              </label>
              <input
                type="text"
                data-testid="manday-task-staff-input"
                value={taskStaff}
                onChange={(e) => setTaskStaff(e.target.value)}
                className="w-full rounded-md border border-slate-200 px-3 py-2 text-sm text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('taskFieldRef')}
              </label>
              <input
                type="text"
                data-testid="manday-task-ref-input"
                value={taskRef}
                onChange={(e) => setTaskRef(e.target.value)}
                className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm tabular-nums text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
              />
            </div>
          </div>
          <label className="flex items-center gap-2 text-xs text-slate-700">
            <input
              type="checkbox"
              data-testid="manday-task-overage-checkbox"
              checked={allowOverage}
              onChange={(e) => setAllowOverage(e.target.checked)}
              className="rounded border-slate-300 text-blue-600 focus:ring-blue-500"
            />
            {t('taskFieldOverage')}
          </label>
          <div className="flex justify-end gap-2 pt-3">
            <button
              type="button"
              onClick={() => setTaskDrawerOpen(false)}
              className="rounded-md border border-slate-200 bg-white px-4 py-2 text-xs font-medium text-slate-700 hover:bg-slate-50"
            >
              {t('cancelBtn')}
            </button>
            <button
              type="submit"
              disabled={savingTask}
              data-testid="manday-task-save-btn"
              className="rounded-md bg-blue-600 px-4 py-2 text-xs font-medium text-white hover:bg-blue-700 disabled:opacity-50"
            >
              {t('saveBtn')}
            </button>
          </div>
        </form>
      </DrawerModal>

      {/* Edit Package Drawer */}
      <DrawerModal
        open={Boolean(editingPkg)}
        onClose={() => setEditingPkg(null)}
        title={t('editPkgDrawerTitle')}
        testId="manday-edit-pkg-drawer"
      >
        <form onSubmit={handleSaveEditPkg} className="space-y-4">
          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">
              {t('pkgFieldName')}
              <span className="ml-0.5 text-rose-600">*</span>
            </label>
            <input
              type="text"
              required
              data-testid="manday-edit-pkg-name"
              value={editPkgName}
              onChange={(e) => setEditPkgName(e.target.value)}
              className="w-full rounded-md border border-slate-200 px-3 py-2 text-sm text-slate-900"
            />
          </div>
          {projectOptions.length > 0 && (
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('pkgFieldProject')}
              </label>
              <select
                data-testid="manday-edit-pkg-project"
                value={editPkgProject}
                onChange={(e) => setEditPkgProject(e.target.value)}
                className="w-full rounded-md border border-slate-200 bg-white px-3 py-2 text-xs text-slate-900"
              >
                <option value="">{t('pkgProjectUnassigned')}</option>
                {projectOptions.map((proj) => (
                  <option key={proj} value={proj}>
                    {proj}
                  </option>
                ))}
              </select>
            </div>
          )}
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('pkgFieldDays')}
                <span className="ml-0.5 text-rose-600">*</span>
              </label>
              <input
                type="number"
                step="0.01"
                min="0.01"
                required
                data-testid="manday-edit-pkg-days"
                value={editPkgDays}
                onChange={(e) => setEditPkgDays(e.target.value)}
                className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm tabular-nums text-slate-900"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('pkgFieldConsumedDays')}
              </label>
              <input
                type="number"
                step="0.01"
                min="0"
                required
                data-testid="manday-edit-pkg-consumed"
                value={editPkgConsumed}
                onChange={(e) => setEditPkgConsumed(e.target.value)}
                className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm tabular-nums text-slate-900"
              />
            </div>
          </div>
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('pkgFieldRate')}
              </label>
              <input
                type="number"
                step="0.01"
                min="0"
                required
                value={editPkgRate}
                onChange={(e) => setEditPkgRate(e.target.value)}
                className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm tabular-nums text-slate-900"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('pkgFieldDate')}
              </label>
              <input
                type="date"
                required
                value={editPkgDate}
                onChange={(e) => setEditPkgDate(e.target.value)}
                className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm tabular-nums text-slate-900"
              />
            </div>
          </div>
          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">
              {t('pkgFieldStatus')}
            </label>
            <select
              value={editPkgStatus}
              onChange={(e) => setEditPkgStatus(e.target.value)}
              className="w-full rounded-md border border-slate-200 bg-white px-3 py-2 text-sm text-slate-900"
            >
              <option value="Active">{t('common:status.Active')}</option>
              <option value="Depleted">{t('common:status.Depleted')}</option>
            </select>
          </div>
          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">
              {t('pkgFieldNotes')}
            </label>
            <textarea
              rows={2}
              value={editPkgNotes}
              onChange={(e) => setEditPkgNotes(e.target.value)}
              className="w-full rounded-md border border-slate-200 px-3 py-2 text-xs text-slate-900"
            />
          </div>
          {editingPkg?.invoice_id != null && (
            <div className="rounded-md border border-slate-200 bg-slate-50 p-3">
              <div className="flex items-center justify-between gap-2">
                <div className="min-w-0">
                  <div className="text-[11px] font-medium text-slate-500">
                    {t('pkgSelectedInvoiceLabel')}
                  </div>
                  <div className="truncate font-mono text-xs font-semibold text-slate-800">
                    {unlinkEditPkgInvoice ? (
                      <span className="text-amber-700 line-through">
                        {invoiceMap.get(editingPkg.invoice_id)?.doc_number ?? `#${editingPkg.invoice_id}`}
                      </span>
                    ) : (
                      invoiceMap.get(editingPkg.invoice_id)?.doc_number ?? `#${editingPkg.invoice_id}`
                    )}
                  </div>
                </div>
                <button
                  type="button"
                  data-testid="manday-edit-pkg-unlink-btn"
                  onClick={() => setUnlinkEditPkgInvoice((prev) => !prev)}
                  className={`inline-flex shrink-0 items-center gap-1.5 rounded-md border px-2.5 py-1 text-xs font-medium transition ${
                    unlinkEditPkgInvoice
                      ? 'border-slate-300 bg-white text-slate-700 hover:bg-slate-100'
                      : 'border-rose-200 bg-rose-50 text-rose-700 hover:bg-rose-100'
                  }`}
                >
                  <Link2Off className="h-3.5 w-3.5" />
                  <span>{unlinkEditPkgInvoice ? t('pkgUndoUnlinkBtn') : t('pkgUnlinkInvoiceBtn')}</span>
                </button>
              </div>
              {unlinkEditPkgInvoice && (
                <p className="mt-1.5 text-[11px] text-amber-700">{t('pkgUnlinkPendingNote')}</p>
              )}
            </div>
          )}
          <div className="flex justify-end gap-2 pt-3">
            <button
              type="button"
              onClick={() => setEditingPkg(null)}
              className="rounded-md border border-slate-200 bg-white px-4 py-2 text-xs font-medium text-slate-700 hover:bg-slate-50"
            >
              {t('cancelBtn')}
            </button>
            <button
              type="submit"
              disabled={savingEditPkg}
              data-testid="manday-edit-pkg-save-btn"
              className="rounded-md bg-blue-600 px-4 py-2 text-xs font-medium text-white hover:bg-blue-700 disabled:opacity-50"
            >
              {t('saveBtn')}
            </button>
          </div>
        </form>
      </DrawerModal>

      {/* Edit Usage Log Drawer */}
      <DrawerModal
        open={Boolean(editingLog)}
        onClose={() => setEditingLog(null)}
        title={t('editTaskDrawerTitle')}
        testId="manday-edit-log-drawer"
      >
        <form onSubmit={handleSaveEditLog} className="space-y-4">
          <p className="text-[11px] text-slate-500">{t('common:validation.requiredHint')}</p>
          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">
              {t('taskFieldTitle')}
              <span className="ml-0.5 text-rose-600">*</span>
            </label>
            <input
              type="text"
              required
              data-testid="manday-edit-log-title"
              value={editLogTitle}
              onChange={(e) => setEditLogTitle(e.target.value)}
              className="w-full rounded-md border border-slate-200 px-3 py-2 text-sm text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
            />
          </div>
          {(summary?.packages.length ?? 0) > 0 && (
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('taskFieldDeductScope')}
              </label>
              <select
                data-testid="manday-edit-log-package"
                value={editLogPackageId}
                onChange={(e) => setEditLogPackageId(e.target.value)}
                className="w-full rounded-md border border-slate-200 bg-white px-3 py-2 text-xs text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
              >
                {summary?.packages.map((p) => {
                  const invNo =
                    p.invoice_id != null ? invoiceMap.get(p.invoice_id)?.doc_number : undefined;
                  const depletedSuffix =
                    p.status === 'Depleted' ? ` · ${t('taskPackageDepletedTag')}` : '';
                  return (
                    <option key={p.id} value={String(p.id)}>
                      {invNo ? `[${invNo}] ` : ''}
                      {p.package_name} ({Number(p.remaining_days).toFixed(2)} {t('daysUnit')}
                      {depletedSuffix})
                    </option>
                  );
                })}
              </select>
              {editingLog?.package_id != null &&
                editLogPackageId !== '' &&
                Number(editLogPackageId) !== editingLog.package_id && (
                  <p className="mt-1 text-[11px] text-amber-700">{t('taskFieldPackageHint')}</p>
                )}
            </div>
          )}
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('taskFieldDays')}
                <span className="ml-0.5 text-rose-600">*</span>
              </label>
              <input
                type="number"
                step="0.01"
                min="0.01"
                required
                data-testid="manday-edit-log-days"
                value={editLogDays}
                onChange={(e) => setEditLogDays(e.target.value)}
                className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm tabular-nums text-slate-900"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('taskFieldDate')}
                <span className="ml-0.5 text-rose-600">*</span>
              </label>
              <input
                type="date"
                required
                data-testid="manday-edit-log-date"
                value={editLogDate}
                onChange={(e) => setEditLogDate(e.target.value)}
                className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm tabular-nums text-slate-900"
              />
            </div>
          </div>
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('taskFieldStaff')}
              </label>
              <input
                type="text"
                value={editLogStaff}
                onChange={(e) => setEditLogStaff(e.target.value)}
                className="w-full rounded-md border border-slate-200 px-3 py-2 text-sm text-slate-900"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('taskFieldRef')}
              </label>
              <input
                type="text"
                value={editLogRef}
                onChange={(e) => setEditLogRef(e.target.value)}
                className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm tabular-nums text-slate-900"
              />
            </div>
          </div>
          <div className="flex justify-end gap-2 pt-3">
            <button
              type="button"
              onClick={() => setEditingLog(null)}
              className="rounded-md border border-slate-200 bg-white px-4 py-2 text-xs font-medium text-slate-700 hover:bg-slate-50"
            >
              {t('cancelBtn')}
            </button>
            <button
              type="submit"
              disabled={savingEditLog}
              data-testid="manday-edit-log-save-btn"
              className="rounded-md bg-blue-600 px-4 py-2 text-xs font-medium text-white hover:bg-blue-700 disabled:opacity-50"
            >
              {t('saveBtn')}
            </button>
          </div>
        </form>
      </DrawerModal>
      {loading && <span className="sr-only">Loading</span>}
    </div>
  );
}
