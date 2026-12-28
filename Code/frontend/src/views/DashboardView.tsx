import React, { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import {
  CalendarClock,
  ChevronDown,
  ChevronRight,
  DollarSign,
  ExternalLink,
  FileWarning,
  LifeBuoy,
  TrendingUp,
  Users,
} from 'lucide-react';
import {
  AlertBanner,
  CompanyAvatar,
  CurrencyDisplay,
  DateDisplay,
  DenseTable,
  DenseTableColumn,
  FilterTabs,
  KpiCard,
  MiniBarChart,
  ResizableSplitPane,
  StatusBadge,
  ToastAction,
} from '../components/ui';
import { usePrimaryCurrency } from '../services/currencyStore';
import {
  batchGenerateRecurringInvoices,
  Client,
  CustomExtensionsConfig,
  DashboardSummary,
  Document,
  fetchClients,
  fetchCustomExtensions,
  fetchDashboardSummary,
  fetchDocuments,
  fetchRecurringSchedules,
  fetchSupportCases,
  RecurringSchedule,
  SupportCase,
} from '../services/api';

interface DashboardDocRow {
  id: string;
  docNumber: string;
  clientName: string;
  docType: string;
  issueDate: string;
  amount: number;
  currency?: string;
  status: string;
}

interface DashboardViewProps {
  onNavigateRecurring: () => void;
  onNavigateDocuments?: () => void;
  onNavigateSupport?: () => void;
  onInspectSupportCase?: (caseId: number) => void;
  onRowInspect: (docNumber: string) => void;
  onToast?: (msg: string, action?: ToastAction) => void;
}

export function DashboardView({
  onNavigateRecurring,
  onNavigateDocuments,
  onNavigateSupport,
  onInspectSupportCase,
  onRowInspect,
  onToast,
}: DashboardViewProps) {
  const { t } = useTranslation('dashboard');
  const primaryCurrency = usePrimaryCurrency();
  const [activeFilter, setActiveFilter] = useState('invoices');
  const [showProjection, setShowProjection] = useState<boolean>(() => {
    try {
      return localStorage.getItem('ec_crm_dashboard_show_projection') !== 'false';
    } catch {
      return true;
    }
  });
  const [summary, setSummary] = useState<DashboardSummary | null>(null);
  const [clients, setClients] = useState<Client[]>([]);
  const [schedules, setSchedules] = useState<RecurringSchedule[]>([]);
  const [allDocuments, setAllDocuments] = useState<Document[]>([]);
  const [activeCases, setActiveCases] = useState<SupportCase[]>([]);
  const [revViewMode, setRevViewMode] = useState<'client' | 'fy'>(() => {
    try {
      const saved = JSON.parse(sessionStorage.getItem('ec_crm_dashboard_rev_state') || '{}');
      if (saved.revViewMode === 'client' || saved.revViewMode === 'fy') return saved.revViewMode;
    } catch {}
    return 'client';
  });
  const [revFyFilter, setRevFyFilter] = useState<string>(() => {
    try {
      const saved = JSON.parse(sessionStorage.getItem('ec_crm_dashboard_rev_state') || '{}');
      if (typeof saved.revFyFilter === 'string' && saved.revFyFilter) return saved.revFyFilter;
    } catch {}
    return String(new Date().getFullYear());
  });
  const [revClientFilter, setRevClientFilter] = useState<string>(() => {
    try {
      const saved = JSON.parse(sessionStorage.getItem('ec_crm_dashboard_rev_state') || '{}');
      if (typeof saved.revClientFilter === 'string' && saved.revClientFilter) return saved.revClientFilter;
    } catch {}
    return 'all';
  });
  const [revIncludeMa, setRevIncludeMa] = useState<boolean>(() => {
    try {
      const saved = JSON.parse(sessionStorage.getItem('ec_crm_dashboard_rev_state') || '{}');
      if (typeof saved.revIncludeMa === 'boolean') return saved.revIncludeMa;
    } catch {}
    return false;
  });
  const [expandedRevClientId, setExpandedRevClientId] = useState<number | null>(() => {
    try {
      const saved = JSON.parse(sessionStorage.getItem('ec_crm_dashboard_rev_state') || '{}');
      if (typeof saved.expandedRevClientId === 'number') return saved.expandedRevClientId;
    } catch {}
    return null;
  });
  const [expandedRevFy, setExpandedRevFy] = useState<number | null>(() => {
    try {
      const saved = JSON.parse(sessionStorage.getItem('ec_crm_dashboard_rev_state') || '{}');
      if (typeof saved.expandedRevFy === 'number') return saved.expandedRevFy;
    } catch {}
    return null;
  });
  const [batching, setBatching] = useState(false);
  const [customExt, setCustomExt] = useState<CustomExtensionsConfig | null>(null);

  useEffect(() => {
    try {
      sessionStorage.setItem(
        'ec_crm_dashboard_rev_state',
        JSON.stringify({
          revViewMode,
          revFyFilter,
          revClientFilter,
          revIncludeMa,
          expandedRevClientId,
          expandedRevFy,
        }),
      );
    } catch {}
  }, [revViewMode, revFyFilter, revClientFilter, revIncludeMa, expandedRevClientId, expandedRevFy]);

  async function loadDashboard() {
    try {
      const [sum, clis, scheds, docs, cases, ext] = await Promise.all([
        fetchDashboardSummary(),
        fetchClients(),
        fetchRecurringSchedules(false),
        fetchDocuments().catch(() => [] as Document[]),
        fetchSupportCases({ only_active: true }).catch(() => [] as SupportCase[]),
        fetchCustomExtensions().catch(() => null),
      ]);
      setSummary(sum);
      setClients(clis);
      setSchedules(scheds);
      setAllDocuments(docs);
      setActiveCases(cases);
      if (ext) setCustomExt(ext);
    } catch {
      // Fallback to preview mode if backend is unavailable
    }
  }

  useEffect(() => {
    void loadDashboard();
  }, []);

  const clientNameMap = useMemo(() => {
    const map = new Map<number, string>();
    for (const c of clients) {
      map.set(c.id, c.company_name);
    }
    return map;
  }, [clients]);

  const docRows: DashboardDocRow[] = useMemo(() => {
    if (!summary) return [];
    return summary.recent_documents.map((d) => ({
      id: String(d.id),
      docNumber: d.doc_number,
      clientName: clientNameMap.get(d.client_id) ?? `Client #${d.client_id}`,
      docType: d.doc_type,
      issueDate: d.issue_date,
      amount: Number(d.total_amount),
      currency: d.currency,
      status: d.status,
    }));
  }, [summary, clientNameMap]);

  const filteredDocs = useMemo(() => {
    if (activeFilter === 'invoices') {
      return docRows.filter((d) => d.docType === 'Invoice');
    }
    if (activeFilter === 'quotations') {
      return docRows.filter((d) => d.docType === 'Quotation');
    }
    if (activeFilter === 'overdue') {
      return docRows.filter((d) => d.status === 'Overdue');
    }
    return docRows;
  }, [activeFilter, docRows]);

  const projectedSixMonths = useMemo(() => {
    if (!summary) return [];
    const MONTH_NAMES = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
    const baseStr = summary.as_of_date || new Date().toISOString().slice(0, 10);
    const [baseYearStr, baseMonthStr] = baseStr.split('-');
    const baseYear = parseInt(baseYearStr, 10) || new Date().getFullYear();
    const baseMonth = parseInt(baseMonthStr, 10) || new Date().getMonth() + 1;

    const buckets: Array<{
      ym: string;
      label: string;
      maAmt: number;
      arAmt: number;
    }> = [];
    const bucketMap = new Map<string, number>();

    for (let offset = 1; offset <= 6; offset++) {
      const totalMonths = baseYear * 12 + (baseMonth - 1) + offset;
      const y = Math.floor(totalMonths / 12);
      const m = (totalMonths % 12) + 1;
      const ym = `${y}-${String(m).padStart(2, '0')}`;
      const label = y !== baseYear && m === 1 ? `${MONTH_NAMES[m - 1]} '${String(y).slice(-2)}` : MONTH_NAMES[m - 1];
      bucketMap.set(ym, buckets.length);
      buckets.push({ ym, label, maAmt: 0, arAmt: 0 });
    }

    const firstYm = buckets[0].ym;
    const lastYm = buckets[buckets.length - 1].ym;

    const addMonthsToYm = (ym: string, step: number) => {
      const [yy, mm] = ym.split('-').map((n) => parseInt(n, 10));
      const total = yy * 12 + (mm - 1) + step;
      const ny = Math.floor(total / 12);
      const nm = (total % 12) + 1;
      return `${ny}-${String(nm).padStart(2, '0')}`;
    };

    // 1. Recurring MA & Cloud Hosting projections
    for (const s of schedules) {
      if (!s.is_active && s.status !== 'Pending') continue;
      const amt = Number(s.amount || 0);
      if (amt <= 0 || !s.next_billing_date || s.next_billing_date.length < 7) continue;
      const stepMonths =
        s.frequency === 'Monthly'
          ? 1
          : s.frequency === '2-Year' || s.frequency === 'TwoYears'
            ? 24
            : 12;
      let cursorYm = s.next_billing_date.slice(0, 7);
      let guard = 0;
      while (cursorYm < firstYm && guard < 36) {
        cursorYm = addMonthsToYm(cursorYm, stepMonths);
        guard++;
      }
      while (cursorYm <= lastYm && guard < 48) {
        const bIdx = bucketMap.get(cursorYm);
        if (bIdx !== undefined) {
          buckets[bIdx].maAmt += amt;
        }
        cursorYm = addMonthsToYm(cursorYm, stepMonths);
        guard++;
      }
    }

    // 2. Contract AR / Unbilled Scheduled Quotations (target_completion_date)
    for (const item of summary.unbilled_ar_items ?? []) {
      const amt = Number(item.amount || 0);
      if (amt <= 0 || !item.target_completion_date || item.target_completion_date.length < 7) continue;
      const ym = item.target_completion_date.slice(0, 7);
      const bIdx = bucketMap.get(ym);
      if (bIdx !== undefined) {
        buckets[bIdx].arAmt += amt;
      }
    }

    return buckets.map((b) => {
      const total = Math.round((b.maAmt + b.arAmt) * 100) / 100;
      const fmt = (n: number) =>
        `${primaryCurrency} ${n.toLocaleString('en-HK', { maximumFractionDigits: 0 })}`;
      const breakdownParts: string[] = [];
      if (b.maAmt > 0) breakdownParts.push(`${t('charts.projMaShort')}: ${fmt(b.maAmt)}`);
      if (b.arAmt > 0) breakdownParts.push(`${t('charts.projArShort')}: ${fmt(b.arAmt)}`);
      const detail = breakdownParts.length > 0 ? ` (${breakdownParts.join(' + ')})` : '';
      return {
        label: b.label,
        primary: 0,
        secondary: 0,
        projected: total,
        isProjected: true,
        projectedTooltip: `${b.ym} ${t('charts.legendProjected')}: ${fmt(total)}${detail}`,
      };
    });
  }, [summary, schedules, primaryCurrency, t]);

  const projectedSixMonthTotal = useMemo(
    () => projectedSixMonths.reduce((acc, p) => acc + (p.projected ?? 0), 0),
    [projectedSixMonths],
  );

  const chartSeries = useMemo(() => {
    if (!summary) return [];
    const historical = summary.cashflow_series.map((pt) => ({
      label: pt.label,
      primary: Number(pt.invoiced),
      secondary: Number(pt.received),
    }));
    return showProjection ? [...historical, ...projectedSixMonths] : historical;
  }, [summary, showProjection, projectedSixMonths]);

  async function handleBatchGenerateAll() {
    setBatching(true);
    try {
      const res = await batchGenerateRecurringInvoices(summary?.as_of_date);
      const firstDoc = res.invoices?.[0]?.doc_number;
      onToast?.(
        t('batchGeneratedToast', { count: res.generated_count }),
        res.generated_count > 0
          ? {
              label: t('viewDocumentsAction'),
              onClick: () => {
                if (res.generated_count === 1 && firstDoc) {
                  onRowInspect(firstDoc);
                } else if (onNavigateDocuments) {
                  onNavigateDocuments();
                } else if (firstDoc) {
                  onRowInspect(firstDoc);
                }
              },
            }
          : undefined,
      );
      await loadDashboard();
    } finally {
      setBatching(false);
    }
  }

  const dueTotal = useMemo(() => {
    if (!summary) return 0;
    return summary.due_schedules.reduce((acc, s) => acc + Number(s.amount || 0), 0);
  }, [summary]);

  const activeRenewals = useMemo(() => {
    const active = schedules
      .filter((s) => s.is_active)
      .sort((a, b) => a.next_billing_date.localeCompare(b.next_billing_date));
    if (active.length > 0) return active;
    return summary?.upcoming_renewals ?? [];
  }, [schedules, summary]);

  const activeInvoices = useMemo(() => {
    return allDocuments.filter(
      (d) =>
        d.doc_type === 'Invoice' &&
        d.is_latest_revision !== false &&
        !['Superseded', 'Void', 'Draft', 'Declined', 'Cancelled'].includes(d.status),
    );
  }, [allDocuments]);

  const todayIso = useMemo(
    () => summary?.as_of_date || new Date().toISOString().slice(0, 10),
    [summary?.as_of_date],
  );

  const fyStartMonth = Math.min(
    12,
    Math.max(1, customExt?.fiscal_year_start_month || 1),
  );

  const currentFyStart = useMemo(() => {
    const yr = parseInt(todayIso.slice(0, 4), 10) || new Date().getFullYear();
    const mo = parseInt(todayIso.slice(5, 7), 10) || new Date().getMonth() + 1;
    return mo >= fyStartMonth ? yr : yr - 1;
  }, [todayIso, fyStartMonth]);

  const isFiscalYearIncomplete = (fyStart: number) => {
    if (fyStartMonth === 1) {
      return `${fyStart}-12-31` > todayIso;
    }
    const endMonth = fyStartMonth - 1;
    const endDay = new Date(fyStart + 1, endMonth, 0).getDate();
    const fyEndIso = `${fyStart + 1}-${String(endMonth).padStart(2, '0')}-${String(endDay).padStart(2, '0')}`;
    return fyEndIso > todayIso;
  };

  const availableFiscalYears = useMemo(() => {
    const fyStarts = new Set<number>([currentFyStart]);
    for (const inv of activeInvoices) {
      if (!inv.issue_date || inv.issue_date.length < 7) continue;
      const yr = parseInt(inv.issue_date.slice(0, 4), 10);
      const mo = parseInt(inv.issue_date.slice(5, 7), 10);
      if (!isNaN(yr) && !isNaN(mo)) {
        const fyStart = mo >= fyStartMonth ? yr : yr - 1;
        fyStarts.add(fyStart);
      }
    }
    return Array.from(fyStarts).sort((a, b) => b - a);
  }, [activeInvoices, currentFyStart, fyStartMonth]);

  const isRecurringMaLineItem = (rawDesc: string): boolean => {
    const desc = (rawDesc || '').trim();
    return /(maintenance|retainer|subscription|hosting|domain|ssl|recurring|monthly\s+fee|annual\s+fee|維護|保養|月費|年費|主機|託管|寄存|域名|續期|年保)/i.test(
      desc,
    );
  };

  const classifyInvoiceRevenue = (inv: Document) => {
    const totVal = parseFloat(inv.total_amount || '0') || 0;
    const settledByMandays =
      Boolean(inv.settled_by_mandays) || /settled via.*man-day/i.test(inv.notes || '');
    const isMaGeneratedInvoice =
      (inv.recurring_schedule_id != null && inv.recurring_schedule_id > 0) ||
      /^Generated from recurring schedule:/i.test(inv.notes || '') ||
      /^Recurring Maintenance & Retainer$/i.test(inv.terms_conditions || '');
    const items = inv.items || [];
    let projAmt = settledByMandays || isMaGeneratedInvoice ? 0 : totVal;
    let maAmt = !settledByMandays && isMaGeneratedInvoice ? totVal : 0;
    const projDescriptions: string[] = [];
    const allDescriptions: string[] = [];

    if (items.length > 0) {
      let maNet = 0;
      let projNet = 0;
      for (const it of items) {
        const lt = parseFloat(it.line_total || '0') || 0;
        const desc = (it.description || '').trim();
        if (desc && lt > 0) allDescriptions.push(desc);
        if (isMaGeneratedInvoice || isRecurringMaLineItem(desc)) {
          maNet += lt;
        } else {
          projNet += lt;
          if (desc && lt > 0) projDescriptions.push(desc);
        }
      }
      const maPos = Math.max(0, maNet);
      const projPos = Math.max(0, projNet);
      const gross = maPos + projPos;
      if (gross > 0 && !settledByMandays) {
        projAmt = totVal * (projPos / gross);
        maAmt = totVal * (maPos / gross);
      }
    }

    return { totVal, projAmt, maAmt, projDescriptions, allDescriptions, settledByMandays };
  };

  const fyRevenueData = useMemo(() => {
    interface FyInvoiceDetail {
      id: number;
      clientId: number;
      customerNo: string;
      companyName: string;
      docNumber: string;
      issueDate: string;
      status: string;
      projAmt: number;
      maAmt: number;
      totVal: number;
      countedAmt: number;
      projDescriptions: string[];
      allDescriptions: string[];
      settledByMandays: boolean;
      settledNote?: string;
    }

    const map = new Map<
      number,
      {
        fyStart: number;
        projectRev: number;
        maRev: number;
        invoices: FyInvoiceDetail[];
      }
    >();

    for (const inv of activeInvoices) {
      if (revClientFilter !== 'all' && String(inv.client_id) !== revClientFilter) continue;
      if (!inv.issue_date || inv.issue_date.length < 7) continue;
      const yr = parseInt(inv.issue_date.slice(0, 4), 10);
      const mo = parseInt(inv.issue_date.slice(5, 7), 10);
      if (isNaN(yr) || isNaN(mo)) continue;
      const fyStart = mo >= fyStartMonth ? yr : yr - 1;

      const {
        totVal,
        projAmt,
        maAmt,
        projDescriptions,
        allDescriptions,
        settledByMandays,
      } = classifyInvoiceRevenue(inv);
      if (totVal <= 0) continue;

      const cli = clients.find((c) => c.id === inv.client_id);
      const existing = map.get(fyStart) || {
        fyStart,
        projectRev: 0,
        maRev: 0,
        invoices: [],
      };
      existing.projectRev += projAmt;
      existing.maRev += maAmt;
      existing.invoices.push({
        id: inv.id,
        clientId: inv.client_id,
        customerNo: cli?.customer_no || String(inv.client_id),
        companyName: cli?.company_name || `Client #${inv.client_id}`,
        docNumber: inv.doc_number,
        issueDate: inv.issue_date,
        status: inv.status,
        projAmt,
        maAmt,
        totVal,
        countedAmt: revIncludeMa ? projAmt + maAmt : projAmt,
        projDescriptions,
        allDescriptions,
        settledByMandays,
        settledNote: inv.notes || undefined,
      });
      map.set(fyStart, existing);
    }

    const rows = Array.from(map.values())
      .map((r) => {
        const filteredInvoices = r.invoices
          .filter((inv) =>
            revIncludeMa
              ? inv.projAmt + inv.maAmt > 0.005 || inv.settledByMandays
              : inv.projAmt > 0.005,
          )
          .sort((a, b) => b.issueDate.localeCompare(a.issueDate) || b.docNumber.localeCompare(a.docNumber));
        return {
          ...r,
          invoices: filteredInvoices,
          displayTotal: revIncludeMa ? r.projectRev + r.maRev : r.projectRev,
          fullTotal: r.projectRev + r.maRev,
        };
      })
      .filter((r) => r.displayTotal > 0.005 || r.invoices.length > 0)
      .sort((a, b) => b.fyStart - a.fyStart);

    const totalProject = Array.from(map.values()).reduce((acc, r) => acc + r.projectRev, 0);
    const totalMa = Array.from(map.values()).reduce((acc, r) => acc + r.maRev, 0);
    const totalDisplayed = revIncludeMa ? totalProject + totalMa : totalProject;
    const maxDisplay = rows.reduce((m, r) => Math.max(m, r.displayTotal), 0);

    return {
      rows,
      totalProject,
      totalMa,
      totalDisplayed,
      maxDisplay,
    };
  }, [activeInvoices, clients, revClientFilter, revIncludeMa, fyStartMonth, customExt]);

  const clientRevenueData = useMemo(() => {
    interface ClientInvoiceDetail {
      id: number;
      docNumber: string;
      issueDate: string;
      status: string;
      projAmt: number;
      maAmt: number;
      totVal: number;
      countedAmt: number;
      projDescriptions: string[];
      allDescriptions: string[];
      settledByMandays: boolean;
      settledNote?: string;
    }

    const map = new Map<
      number,
      {
        clientId: number;
        customerNo: string;
        companyName: string;
        projectRev: number;
        maRev: number;
        invoices: ClientInvoiceDetail[];
      }
    >();

    for (const inv of activeInvoices) {
      if (revFyFilter !== 'all') {
        const fyStart = parseInt(revFyFilter, 10);
        const startStr = fyStartMonth === 1 ? `${fyStart}-01-01` : `${fyStart}-04-01`;
        const endStr = fyStartMonth === 1 ? `${fyStart}-12-31` : `${fyStart + 1}-03-31`;
        if (inv.issue_date < startStr || inv.issue_date > endStr) continue;
      }
      const {
        totVal,
        projAmt,
        maAmt,
        projDescriptions,
        allDescriptions,
        settledByMandays,
      } = classifyInvoiceRevenue(inv);
      if (totVal <= 0) continue;

      const cli = clients.find((c) => c.id === inv.client_id);
      const existing = map.get(inv.client_id) || {
        clientId: inv.client_id,
        customerNo: cli?.customer_no || String(inv.client_id),
        companyName: cli?.company_name || `Client #${inv.client_id}`,
        projectRev: 0,
        maRev: 0,
        invoices: [],
      };
      existing.projectRev += projAmt;
      existing.maRev += maAmt;
      existing.invoices.push({
        id: inv.id,
        docNumber: inv.doc_number,
        issueDate: inv.issue_date,
        status: inv.status,
        projAmt,
        maAmt,
        totVal,
        countedAmt: revIncludeMa ? projAmt + maAmt : projAmt,
        projDescriptions,
        allDescriptions,
        settledByMandays,
        settledNote: inv.notes || undefined,
      });
      map.set(inv.client_id, existing);
    }

    const rows = Array.from(map.values())
      .map((r) => {
        const filteredInvoices = r.invoices
          .filter((inv) =>
            revIncludeMa
              ? inv.projAmt + inv.maAmt > 0.005 || inv.settledByMandays
              : inv.projAmt > 0.005,
          )
          .sort((a, b) => b.issueDate.localeCompare(a.issueDate) || b.docNumber.localeCompare(a.docNumber));
        return {
          ...r,
          invoices: filteredInvoices,
          displayTotal: revIncludeMa ? r.projectRev + r.maRev : r.projectRev,
          fullTotal: r.projectRev + r.maRev,
        };
      })
      .filter((r) => r.displayTotal > 0.005 || r.invoices.length > 0)
      .sort((a, b) => b.displayTotal - a.displayTotal);

    const totalProject = Array.from(map.values()).reduce((acc, r) => acc + r.projectRev, 0);
    const totalMa = Array.from(map.values()).reduce((acc, r) => acc + r.maRev, 0);
    const totalDisplayed = revIncludeMa ? totalProject + totalMa : totalProject;
    const maxDisplay = rows.reduce((m, r) => Math.max(m, r.displayTotal), 0);

    return {
      rows,
      totalProject,
      totalMa,
      totalDisplayed,
      maxDisplay,
    };
  }, [activeInvoices, clients, revFyFilter, revIncludeMa]);

  const columns: DenseTableColumn<DashboardDocRow>[] = [
    {
      key: 'docNumber',
      header: t('recentDocs.colDocNo'),
      sortable: true,
      sortValue: (row) => row.docNumber,
      render: (row) => (
        <span className="font-mono tabular-nums text-xs font-semibold text-blue-600" data-tabular="true">
          {row.docNumber}
        </span>
      ),
    },
    {
      key: 'clientName',
      header: t('recentDocs.colClient'),
      sortable: true,
      sortValue: (row) => row.clientName,
      render: (row) => (
        <div className="flex items-center gap-2.5">
          <CompanyAvatar name={row.clientName} />
          <span className="font-medium text-slate-900">{row.clientName}</span>
        </div>
      ),
    },
    {
      key: 'docType',
      header: t('recentDocs.colType'),
      sortable: true,
      sortValue: (row) => row.docType,
      render: (row) => <span className="text-xs text-slate-600">{row.docType}</span>,
    },
    {
      key: 'issueDate',
      header: t('recentDocs.colIssueDate'),
      sortable: true,
      sortValue: (row) => row.issueDate,
      render: (row) => <DateDisplay date={row.issueDate} />,
    },
    {
      key: 'amount',
      header: t('recentDocs.colAmount'),
      align: 'right',
      sortable: true,
      sortValue: (row) => row.amount,
      render: (row) => <CurrencyDisplay amount={row.amount} currency={row.currency} />,
    },
    {
      key: 'status',
      header: t('recentDocs.colStatus'),
      sortable: true,
      sortValue: (row) => row.status,
      render: (row) => <StatusBadge status={row.status} />,
    },
  ];

  return (
    <div className="mx-auto max-w-7xl space-y-6" data-testid="dashboard-view">
      <div>
        <h2
          className="text-lg font-semibold tracking-tight text-slate-900"
          data-testid="dashboard-heading"
        >
          {t('title')}
        </h2>
        <p className="mt-0.5 text-xs text-slate-500">{t('subtitle')}</p>
      </div>

      {/* Bill-Ready MA Action Banner (hidden until live summary confirms due schedules) */}
      {summary && summary.due_schedules.length > 0 && (
        <AlertBanner
          variant="warning"
          title={t('liveBillReadyTitle', { count: summary.due_schedules.length })}
          description={t('liveBillReadyDesc', {
            amount: dueTotal.toLocaleString('en-US', {
              minimumFractionDigits: 2,
              maximumFractionDigits: 2,
            }),
          })}
          ctaLabel={batching ? t('batchGeneratingBtn') : t('batchGenerateBtn')}
          loading={batching}
          ctaTooltip={t('tooltipBatchGenerate')}
          onAction={handleBatchGenerateAll}
          testId="bill-ready-alert"
        />
      )}

      {/* Real-Time KPI Header Bar */}
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <KpiCard
          label={t('kpis.mrr')}
          value={
            summary ? (
              <CurrencyDisplay
                amount={activeRenewals.reduce((acc, s) => acc + Number(s.year_amount || s.amount || 0), 0)}
              />
            ) : (
              <span className="inline-block h-6 w-28 animate-pulse rounded bg-slate-200/80 align-middle" aria-hidden="true" />
            )
          }
          subtext={
            summary ? (
              `${t('kpis.monthlyAvg')}: ${primaryCurrency} ${Number(summary.mrr).toLocaleString()} · ${activeRenewals.length} ${t('charts.projMaShort')}`
            ) : (
              <span className="inline-block h-3.5 w-36 animate-pulse rounded bg-slate-100 align-middle" aria-hidden="true" />
            )
          }
          icon={DollarSign}
          accent="blue"
          testId="kpi-revenue"
        />
        <KpiCard
          label={t('kpis.fytdTitle')}
          value={
            summary ? (
              <CurrencyDisplay amount={Number(summary.fy_collected ?? summary.ytd_collected)} />
            ) : (
              <span className="inline-block h-6 w-28 animate-pulse rounded bg-slate-200/80 align-middle" aria-hidden="true" />
            )
          }
          subtext={
            summary ? (
              t('kpis.fytdSubtext', {
                invoiced: Number(summary.fy_invoiced ?? summary.ytd_invoiced).toLocaleString(),
                start: summary.fy_start_date ?? '2026-04-01',
              })
            ) : (
              <span className="inline-block h-3.5 w-36 animate-pulse rounded bg-slate-100 align-middle" aria-hidden="true" />
            )
          }
          icon={CalendarClock}
          accent="emerald"
          testId="kpi-fytd"
        />
        <KpiCard
          label={t('kpis.outstandingReceivables')}
          value={
            summary ? (
              <CurrencyDisplay amount={Number(summary.outstanding_ar)} />
            ) : (
              <span className="inline-block h-6 w-28 animate-pulse rounded bg-slate-200/80 align-middle" aria-hidden="true" />
            )
          }
          subtext={
            summary ? (
              `${t('widgets.unpaidInvoicesLabel')}: ${summary.overdue_invoices.length} · ${t('widgets.scheduledBacklogLabel')}: ${summary.unbilled_ar_items?.length ?? 0}`
            ) : (
              <span className="inline-block h-3.5 w-36 animate-pulse rounded bg-slate-100 align-middle" aria-hidden="true" />
            )
          }
          icon={FileWarning}
          accent="amber"
          testId="kpi-receivables"
        />
        <KpiCard
          label={t('kpis.openQuotes')}
          value={
            summary ? (
              <CurrencyDisplay amount={Number(summary.open_quotes_value)} />
            ) : (
              <span className="inline-block h-6 w-28 animate-pulse rounded bg-slate-200/80 align-middle" aria-hidden="true" />
            )
          }
          subtext={
            summary ? (
              `${t('kpis.activeClients')}: ${clients.filter((c) => c.is_visible && c.status !== 'Declined').length} · ${t('widgets.renewalsTitle')}: ${activeRenewals.length}`
            ) : (
              <span className="inline-block h-3.5 w-36 animate-pulse rounded bg-slate-100 align-middle" aria-hidden="true" />
            )
          }
          icon={Users}
          accent="emerald"
          testId="kpi-clients"
        />
      </div>

      {/* 12-Month Cashflow Trends + Optional 6-Month Projection */}
      <div className="rounded-lg border border-slate-200/80 bg-white p-5 shadow-sm">
        <div className="mb-3 flex flex-wrap items-start justify-between gap-3">
          <div>
            <h3 className="text-sm font-semibold text-slate-900">
              {showProjection
                ? t('charts.cashflowWithProjectionTitle')
                : t('charts.cashflowTitle')}
            </h3>
            <p className="text-xs text-slate-500">
              {showProjection
                ? t('charts.cashflowWithProjectionSubtitle')
                : t('charts.cashflowSubtitle')}
            </p>
          </div>
          <div className="flex items-center gap-2.5">
            {showProjection && projectedSixMonthTotal > 0 && (
              <span className="rounded-md border border-amber-200 bg-amber-50 px-2.5 py-1 font-mono text-[11px] font-medium text-amber-800">
                {t('charts.projected6mTotalBadge', {
                  amount: `${primaryCurrency} ${projectedSixMonthTotal.toLocaleString('en-HK', {
                    maximumFractionDigits: 0,
                  })}`,
                })}
              </span>
            )}
            <button
              type="button"
              data-testid="toggle-cashflow-projection"
              onClick={() =>
                setShowProjection((prev) => {
                  const next = !prev;
                  try {
                    localStorage.setItem('ec_crm_dashboard_show_projection', String(next));
                  } catch {}
                  return next;
                })
              }
              className={`inline-flex items-center gap-1.5 rounded-md border px-2.5 py-1 text-xs font-medium transition-colors ${
                showProjection
                  ? 'border-amber-300 bg-amber-50 text-amber-800 hover:bg-amber-100'
                  : 'border-slate-200 bg-white text-slate-600 hover:bg-slate-50'
              }`}
            >
              <TrendingUp className="h-3.5 w-3.5" />
              {showProjection ? t('charts.hideProjectionBtn') : t('charts.showProjectionBtn')}
            </button>
          </div>
        </div>
        <MiniBarChart
          primaryLabel={t('charts.legendInvoiced')}
          secondaryLabel={t('charts.legendReceived')}
          projectedLabel={t('charts.legendProjected')}
          showProjectedLegend={showProjection}
          data={chartSeries}
        />
      </div>

      {/* Client Revenue Breakdown Chart (Project / Phase / Man-Day vs MA + Fiscal Year Filter) */}
      <div
        className="rounded-lg border border-slate-200/80 bg-white p-5 shadow-sm"
        data-testid="client-revenue-chart-card"
      >
        <div className="flex flex-wrap items-start justify-between gap-3 border-b border-slate-100 pb-4">
          <div>
            <h3 className="text-sm font-semibold text-slate-900">
              {t('charts.clientRevTitle')}
            </h3>
            <p className="mt-0.5 text-xs text-slate-500">
              {t('charts.clientRevSubtitle')}
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            {/* View Mode Toggle: By Client vs By Fiscal Year (YoY) */}
            <div className="inline-flex rounded-md border border-slate-200 bg-slate-100 p-0.5">
              <button
                type="button"
                data-testid="rev-mode-by-client-btn"
                onClick={() => setRevViewMode('client')}
                className={`rounded px-2.5 py-1 text-xs font-medium transition-colors ${
                  revViewMode === 'client'
                    ? 'bg-slate-900 text-white shadow-sm'
                    : 'text-slate-600 hover:text-slate-900'
                }`}
              >
                {t('charts.viewByClient')}
              </button>
              <button
                type="button"
                data-testid="rev-mode-by-fy-btn"
                onClick={() => setRevViewMode('fy')}
                className={`rounded px-2.5 py-1 text-xs font-medium transition-colors ${
                  revViewMode === 'fy'
                    ? 'bg-slate-900 text-white shadow-sm'
                    : 'text-slate-600 hover:text-slate-900'
                }`}
              >
                {t('charts.viewByFiscalYear')}
              </button>
            </div>

            {revViewMode === 'client' ? (
              <div className="inline-flex items-center gap-1.5">
                <select
                  data-testid="client-rev-fy-select"
                  value={revFyFilter}
                  onChange={(e) => setRevFyFilter(e.target.value)}
                  className="rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs font-medium text-slate-700 shadow-sm focus:border-blue-500 focus:outline-none"
                >
                  <option value="all">{t('charts.fyAllTime')}</option>
                  {availableFiscalYears.map((fy) => (
                    <option key={fy} value={String(fy)}>
                      {isFiscalYearIncomplete(fy)
                        ? t('charts.fyOptionFytd', { start: fy, end: fy + 1 })
                        : t('charts.fyOption', { start: fy, end: fy + 1 })}
                    </option>
                  ))}
                </select>
                {revFyFilter !== 'all' &&
                  isFiscalYearIncomplete(parseInt(revFyFilter, 10)) && (
                    <span
                      title={t('charts.fytdTooltip')}
                      className="inline-flex items-center gap-1 rounded-md border border-amber-300 bg-amber-50 px-2 py-1 font-mono text-[11px] font-semibold text-amber-800"
                    >
                      <span className="h-1.5 w-1.5 rounded-full bg-amber-500" />
                      {t('charts.fytdBadge')}
                    </span>
                  )}
              </div>
            ) : (
              <select
                data-testid="fy-rev-client-select"
                value={revClientFilter}
                onChange={(e) => setRevClientFilter(e.target.value)}
                className="rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs font-medium text-slate-700 shadow-sm focus:border-blue-500 focus:outline-none"
              >
                <option value="all">{t('charts.filterAllClients')}</option>
                {clients
                  .filter((c) => c.is_visible !== false)
                  .map((c) => (
                    <option key={c.id} value={String(c.id)}>
                      {c.customer_no ? `[${c.customer_no}] ` : ''}
                      {c.company_name}
                    </option>
                  ))}
              </select>
            )}

            <div className="inline-flex rounded-md border border-slate-200 bg-slate-100 p-0.5">
              <button
                type="button"
                data-testid="client-rev-exclude-ma-btn"
                onClick={() => setRevIncludeMa(false)}
                className={`rounded px-2.5 py-1 text-xs font-medium transition-colors ${
                  !revIncludeMa
                    ? 'bg-blue-600 text-white shadow-sm'
                    : 'text-slate-600 hover:text-slate-900'
                }`}
              >
                {t('charts.modeExcludeMa')}
              </button>
              <button
                type="button"
                data-testid="client-rev-include-ma-btn"
                onClick={() => setRevIncludeMa(true)}
                className={`rounded px-2.5 py-1 text-xs font-medium transition-colors ${
                  revIncludeMa
                    ? 'bg-blue-600 text-white shadow-sm'
                    : 'text-slate-600 hover:text-slate-900'
                }`}
              >
                {t('charts.modeIncludeMa')}
              </button>
            </div>
          </div>
        </div>

        {/* Summary KPI Strip */}
        <div className="mt-4 grid grid-cols-1 gap-3 sm:grid-cols-3">
          <div className="rounded-md border border-slate-200 border-l-4 border-l-blue-600 bg-slate-50/70 p-3">
            <div className="flex items-center justify-between gap-2 text-[11px] font-medium text-slate-500">
              <span>{t('charts.kpiSelectedTotal')}</span>
              {revViewMode === 'client' &&
                revFyFilter !== 'all' &&
                isFiscalYearIncomplete(parseInt(revFyFilter, 10)) && (
                  <span className="rounded bg-amber-100 px-1.5 py-0.5 font-mono text-[10px] font-semibold text-amber-800">
                    FYTD
                  </span>
                )}
            </div>
            <div className="mt-1 text-sm font-bold text-slate-900">
              <CurrencyDisplay
                amount={
                  revViewMode === 'client'
                    ? clientRevenueData.totalDisplayed
                    : fyRevenueData.totalDisplayed
                }
              />
            </div>
          </div>
          <div className="rounded-md border border-slate-200 border-l-4 border-l-indigo-500 bg-slate-50/70 p-3">
            <div className="flex items-center gap-1.5 text-[11px] font-medium text-slate-500">
              <span className="h-2 w-2 rounded-full bg-blue-600" />
              <span>{t('charts.kpiProjectRev')}</span>
            </div>
            <div className="mt-1 text-sm font-bold text-slate-900">
              <CurrencyDisplay
                amount={
                  revViewMode === 'client'
                    ? clientRevenueData.totalProject
                    : fyRevenueData.totalProject
                }
              />
            </div>
          </div>
          <div
            className={`rounded-md border border-slate-200 border-l-4 border-l-emerald-500 bg-slate-50/70 p-3 transition-opacity ${
              revIncludeMa ? 'opacity-100' : 'opacity-60'
            }`}
          >
            <div className="flex items-center gap-1.5 text-[11px] font-medium text-slate-500">
              <span className="h-2 w-2 rounded-full bg-emerald-500" />
              <span>{t('charts.kpiMaRev')}</span>
            </div>
            <div className="mt-1 text-sm font-bold text-slate-900">
              <CurrencyDisplay
                amount={
                  revViewMode === 'client' ? clientRevenueData.totalMa : fyRevenueData.totalMa
                }
              />
            </div>
          </div>
        </div>

        {/* Horizontal Bar Chart (By Client OR By Fiscal Year YoY) */}
        {revViewMode === 'fy' ? (
          fyRevenueData.rows.length === 0 ? (
            <div className="mt-4 rounded-md border border-dashed border-slate-200 p-6 text-center text-xs text-slate-500">
              {t('charts.clientRevEmpty')}
            </div>
          ) : (
            <div className="mt-4 space-y-2.5" data-testid="fy-rev-chart">
              <div className="flex items-center justify-end text-[11px] text-slate-400">
                <span>{t('charts.clickFyBarToInspect')}</span>
              </div>
              {fyRevenueData.rows.map((row) => {
                const maxVal = fyRevenueData.maxDisplay || 1;
                const projPct = Math.max(
                  row.projectRev > 0 ? 1.5 : 0,
                  Math.min(100, (row.projectRev / maxVal) * 100),
                );
                const maPct = revIncludeMa
                  ? Math.max(
                      row.maRev > 0 ? 1.5 : 0,
                      Math.min(100 - projPct, (row.maRev / maxVal) * 100),
                    )
                  : 0;
                const sharePct =
                  fyRevenueData.totalDisplayed > 0
                    ? ((row.displayTotal / fyRevenueData.totalDisplayed) * 100).toFixed(1)
                    : '0.0';
                const isExpanded = expandedRevFy === row.fyStart;
                const isFytd = isFiscalYearIncomplete(row.fyStart);

                return (
                  <div
                    key={row.fyStart}
                    className={`rounded-md border transition-colors ${
                      isExpanded
                        ? 'border-blue-300 bg-blue-50/20 shadow-sm'
                        : 'border-slate-100 bg-slate-50/50 hover:border-blue-200 hover:bg-blue-50/30'
                    }`}
                  >
                    <button
                      type="button"
                      data-testid={`fy-rev-bar-${row.fyStart}`}
                      onClick={() =>
                        setExpandedRevFy((prev) => (prev === row.fyStart ? null : row.fyStart))
                      }
                      className="w-full cursor-pointer px-3 py-2.5 text-left"
                    >
                      <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
                        <div className="flex items-center gap-2">
                          {isExpanded ? (
                            <ChevronDown className="h-3.5 w-3.5 text-blue-600" />
                          ) : (
                            <ChevronRight className="h-3.5 w-3.5 text-slate-400" />
                          )}
                          <span className="font-mono text-xs font-bold text-slate-900 tabular-nums">
                            {t('charts.fyOption', { start: row.fyStart, end: row.fyStart + 1 })}
                          </span>
                          {isFytd && (
                            <span
                              title={t('charts.fytdTooltip')}
                              className="inline-flex items-center gap-1 rounded border border-amber-300 bg-amber-50 px-1.5 py-0.5 font-mono text-[10px] font-semibold text-amber-800"
                            >
                              <span className="h-1.5 w-1.5 rounded-full bg-amber-500" />
                              {t('charts.fytdBadge')}
                            </span>
                          )}
                          <span className="rounded-full bg-slate-200/70 px-1.5 py-0.5 font-mono text-[10px] font-semibold text-slate-600 tabular-nums">
                            {row.invoices.length}
                          </span>
                        </div>
                        <div className="flex items-center gap-3 font-mono text-xs tabular-nums">
                          {revIncludeMa && row.maRev > 0 && (
                            <span className="text-[11px] text-slate-500">
                              <span className="text-blue-700">
                                <CurrencyDisplay amount={row.projectRev} />
                              </span>
                              {' + '}
                              <span className="text-emerald-700">
                                {t('charts.projMaShort')} <CurrencyDisplay amount={row.maRev} />
                              </span>
                            </span>
                          )}
                          <span className="font-bold text-slate-900">
                            <CurrencyDisplay amount={row.displayTotal} />
                          </span>
                          <span className="w-12 text-right text-[11px] text-slate-500">
                            {sharePct}%
                          </span>
                        </div>
                      </div>
                      <div className="mt-1.5 flex h-2.5 w-full overflow-hidden rounded-full bg-slate-200/70">
                        {row.projectRev > 0 && (
                          <div
                            style={{ width: `${projPct}%` }}
                            className="h-full bg-blue-600 transition-all duration-300"
                            title={`${t('charts.kpiProjectRev')}: ${primaryCurrency} ${row.projectRev.toLocaleString()}`}
                          />
                        )}
                        {revIncludeMa && row.maRev > 0 && (
                          <div
                            style={{ width: `${maPct}%` }}
                            className="h-full bg-emerald-500 transition-all duration-300"
                            title={`${t('charts.kpiMaRev')}: ${primaryCurrency} ${row.maRev.toLocaleString()}`}
                          />
                        )}
                      </div>
                    </button>

                    {isExpanded && row.invoices.length > 0 && (
                      <div
                        className="border-t border-slate-200/80 bg-white px-3 py-2.5"
                        data-testid={`fy-rev-invoices-${row.fyStart}`}
                      >
                        <div className="mb-2 flex items-center justify-between text-[11px] font-semibold text-slate-600">
                          <span>
                            {t('charts.invoiceBreakdownTitle')} ({row.invoices.length})
                          </span>
                        </div>
                        <div className="overflow-x-auto rounded border border-slate-200/80">
                          <table className="w-full text-left text-xs">
                            <thead className="border-b border-slate-200 bg-slate-50/90 text-[11px] font-semibold text-slate-600">
                              <tr>
                                <th className="px-2.5 py-1.5">{t('charts.colInvoiceNo')}</th>
                                <th className="px-2.5 py-1.5">{t('charts.colClient')}</th>
                                <th className="px-2.5 py-1.5">{t('charts.colIssueDate')}</th>
                                <th className="px-2.5 py-1.5">{t('charts.colScopeSummary')}</th>
                                <th className="px-2.5 py-1.5 text-right">
                                  {t('charts.colProjectPortion')}
                                </th>
                                <th className="px-2.5 py-1.5 text-right">
                                  {t('charts.colMaPortion')}
                                </th>
                                <th className="px-2.5 py-1.5 text-right">
                                  {t('charts.colCountedAmount')}
                                </th>
                              </tr>
                            </thead>
                            <tbody className="divide-y divide-slate-100">
                              {row.invoices.map((inv) => {
                                const summaryList = revIncludeMa
                                  ? inv.allDescriptions
                                  : inv.projDescriptions.length > 0
                                    ? inv.projDescriptions
                                    : inv.allDescriptions;
                                const summaryText =
                                  summaryList.length > 0 ? summaryList.join(' · ') : inv.docNumber;

                                return (
                                  <tr key={inv.id} className="hover:bg-blue-50/40">
                                    <td className="whitespace-nowrap px-2.5 py-1.5">
                                      <button
                                        type="button"
                                        onClick={() => onRowInspect(inv.docNumber)}
                                        title={t('charts.openInStudio')}
                                        className="inline-flex items-center gap-1 font-mono text-xs font-semibold text-blue-600 hover:text-blue-800 hover:underline tabular-nums"
                                      >
                                        <span>{inv.docNumber}</span>
                                        <ExternalLink className="h-3 w-3" />
                                      </button>
                                    </td>
                                    <td className="whitespace-nowrap px-2.5 py-1.5 text-xs font-medium text-slate-800">
                                      <span className="mr-1 font-mono text-[11px] text-blue-600">
                                        #{inv.customerNo}
                                      </span>
                                      {inv.companyName}
                                    </td>
                                    <td className="whitespace-nowrap px-2.5 py-1.5 font-mono text-[11px] text-slate-600 tabular-nums">
                                      <DateDisplay date={inv.issueDate} />
                                    </td>
                                    <td
                                      className="max-w-md truncate px-2.5 py-1.5 text-[11px] text-slate-700"
                                      title={inv.settledNote ? `${summaryText} — ${inv.settledNote}` : summaryText}
                                    >
                                      {inv.settledByMandays && (
                                        <span className="mr-1.5 inline-flex items-center rounded bg-amber-100 px-1.5 py-0.5 font-mono text-[10px] font-semibold text-amber-800">
                                          {t('charts.settledViaMandaysBadge')}
                                        </span>
                                      )}
                                      {summaryText}
                                    </td>
                                    <td className="whitespace-nowrap px-2.5 py-1.5 text-right font-mono text-xs text-blue-700 tabular-nums">
                                      <CurrencyDisplay amount={inv.projAmt} />
                                    </td>
                                    <td className="whitespace-nowrap px-2.5 py-1.5 text-right font-mono text-xs text-emerald-700 tabular-nums">
                                      <CurrencyDisplay amount={inv.maAmt} />
                                    </td>
                                    <td className="whitespace-nowrap px-2.5 py-1.5 text-right font-mono text-xs font-bold text-slate-900 tabular-nums">
                                      <CurrencyDisplay amount={inv.countedAmt} />
                                    </td>
                                  </tr>
                                );
                              })}
                            </tbody>
                          </table>
                        </div>
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          )
        ) : clientRevenueData.rows.length === 0 ? (
          <div className="mt-4 rounded-md border border-dashed border-slate-200 p-6 text-center text-xs text-slate-500">
            {t('charts.clientRevEmpty')}
          </div>
        ) : (
          <div className="mt-4 space-y-2.5">
            <div className="flex items-center justify-end text-[11px] text-slate-400">
              <span>{t('charts.clickBarToInspect')}</span>
            </div>
            {clientRevenueData.rows.map((row) => {
              const maxVal = clientRevenueData.maxDisplay || 1;
              const projPct = Math.max(
                row.projectRev > 0 ? 1.5 : 0,
                Math.min(100, (row.projectRev / maxVal) * 100),
              );
              const maPct = revIncludeMa
                ? Math.max(
                    row.maRev > 0 ? 1.5 : 0,
                    Math.min(100 - projPct, (row.maRev / maxVal) * 100),
                  )
                : 0;
              const sharePct =
                clientRevenueData.totalDisplayed > 0
                  ? ((row.displayTotal / clientRevenueData.totalDisplayed) * 100).toFixed(1)
                  : '0.0';
              const isExpanded = expandedRevClientId === row.clientId;

              return (
                <div
                  key={row.clientId}
                  className={`rounded-md border transition-colors ${
                    isExpanded
                      ? 'border-blue-300 bg-blue-50/20 shadow-sm'
                      : 'border-slate-100 bg-slate-50/50 hover:border-blue-200 hover:bg-blue-50/30'
                  }`}
                >
                  <button
                    type="button"
                    data-testid={`client-rev-bar-${row.clientId}`}
                    onClick={() =>
                      setExpandedRevClientId((prev) =>
                        prev === row.clientId ? null : row.clientId,
                      )
                    }
                    className="w-full cursor-pointer px-3 py-2.5 text-left"
                  >
                    <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
                      <div className="flex items-center gap-2">
                        {isExpanded ? (
                          <ChevronDown className="h-3.5 w-3.5 text-blue-600" />
                        ) : (
                          <ChevronRight className="h-3.5 w-3.5 text-slate-400" />
                        )}
                        <CompanyAvatar name={row.companyName} />
                        <span className="font-mono text-[11px] font-semibold text-blue-600">
                          #{row.customerNo}
                        </span>
                        <span className="font-medium text-slate-900">{row.companyName}</span>
                        <span className="rounded-full bg-slate-200/70 px-1.5 py-0.5 font-mono text-[10px] font-semibold text-slate-600 tabular-nums">
                          {row.invoices.length}
                        </span>
                      </div>
                      <div className="flex items-center gap-3 font-mono text-xs tabular-nums">
                        {revIncludeMa && row.maRev > 0 && (
                          <span className="text-[11px] text-slate-500">
                            <span className="text-blue-700">
                              <CurrencyDisplay amount={row.projectRev} />
                            </span>
                            {' + '}
                            <span className="text-emerald-700">
                              {t('charts.projMaShort')} <CurrencyDisplay amount={row.maRev} />
                            </span>
                          </span>
                        )}
                        <span className="font-bold text-slate-900">
                          <CurrencyDisplay amount={row.displayTotal} />
                        </span>
                        <span className="w-12 text-right text-[11px] text-slate-500">
                          {sharePct}%
                        </span>
                      </div>
                    </div>
                    <div className="mt-1.5 flex h-2.5 w-full overflow-hidden rounded-full bg-slate-200/70">
                      {row.projectRev > 0 && (
                        <div
                          style={{ width: `${projPct}%` }}
                          className="h-full bg-blue-600 transition-all duration-300"
                          title={`${t('charts.kpiProjectRev')}: ${primaryCurrency} ${row.projectRev.toLocaleString()}`}
                        />
                      )}
                      {revIncludeMa && row.maRev > 0 && (
                        <div
                          style={{ width: `${maPct}%` }}
                          className="h-full bg-emerald-500 transition-all duration-300"
                          title={`${t('charts.kpiMaRev')}: ${primaryCurrency} ${row.maRev.toLocaleString()}`}
                        />
                      )}
                    </div>
                  </button>

                  {isExpanded && row.invoices.length > 0 && (
                    <div
                      className="border-t border-slate-200/80 bg-white px-3 py-2.5"
                      data-testid={`client-rev-invoices-${row.clientId}`}
                    >
                      <div className="mb-2 flex items-center justify-between text-[11px] font-semibold text-slate-600">
                        <span>
                          {t('charts.invoiceBreakdownTitle')} ({row.invoices.length})
                        </span>
                      </div>
                      <div className="overflow-x-auto rounded border border-slate-200/80">
                        <table className="w-full text-left text-xs">
                          <thead className="border-b border-slate-200 bg-slate-50/90 text-[11px] font-semibold text-slate-600">
                            <tr>
                              <th className="px-2.5 py-1.5">{t('charts.colInvoiceNo')}</th>
                              <th className="px-2.5 py-1.5">{t('charts.colIssueDate')}</th>
                              <th className="px-2.5 py-1.5">{t('charts.colScopeSummary')}</th>
                              <th className="px-2.5 py-1.5 text-right">
                                {t('charts.colProjectPortion')}
                              </th>
                              <th className="px-2.5 py-1.5 text-right">
                                {t('charts.colMaPortion')}
                              </th>
                              <th className="px-2.5 py-1.5 text-right">
                                {t('charts.colCountedAmount')}
                              </th>
                            </tr>
                          </thead>
                          <tbody className="divide-y divide-slate-100">
                            {row.invoices.map((inv) => {
                              const summaryList = revIncludeMa
                                ? inv.allDescriptions
                                : inv.projDescriptions.length > 0
                                  ? inv.projDescriptions
                                  : inv.allDescriptions;
                              const summaryText =
                                summaryList.length > 0 ? summaryList.join(' · ') : inv.docNumber;

                              return (
                                <tr
                                  key={inv.id}
                                  className="hover:bg-blue-50/40"
                                >
                                  <td className="whitespace-nowrap px-2.5 py-1.5">
                                    <button
                                      type="button"
                                      onClick={() => onRowInspect(inv.docNumber)}
                                      title={t('charts.openInStudio')}
                                      className="inline-flex items-center gap-1 font-mono text-xs font-semibold text-blue-600 hover:text-blue-800 hover:underline tabular-nums"
                                    >
                                      <span>{inv.docNumber}</span>
                                      <ExternalLink className="h-3 w-3" />
                                    </button>
                                  </td>
                                  <td className="whitespace-nowrap px-2.5 py-1.5 font-mono text-[11px] text-slate-600 tabular-nums">
                                    <DateDisplay date={inv.issueDate} />
                                  </td>
                                  <td
                                    className="max-w-md truncate px-2.5 py-1.5 text-[11px] text-slate-700"
                                    title={inv.settledNote ? `${summaryText} — ${inv.settledNote}` : summaryText}
                                  >
                                    {inv.settledByMandays && (
                                      <span className="mr-1.5 inline-flex items-center rounded bg-amber-100 px-1.5 py-0.5 font-mono text-[10px] font-semibold text-amber-800">
                                        {t('charts.settledViaMandaysBadge')}
                                      </span>
                                    )}
                                    {summaryText}
                                  </td>
                                  <td className="whitespace-nowrap px-2.5 py-1.5 text-right font-mono text-xs text-blue-700 tabular-nums">
                                    <CurrencyDisplay amount={inv.projAmt} />
                                  </td>
                                  <td className="whitespace-nowrap px-2.5 py-1.5 text-right font-mono text-xs text-emerald-700 tabular-nums">
                                    <CurrencyDisplay amount={inv.maAmt} />
                                  </td>
                                  <td className="whitespace-nowrap px-2.5 py-1.5 text-right font-mono text-xs font-bold text-slate-900 tabular-nums">
                                    <CurrencyDisplay amount={inv.countedAmt} />
                                  </td>
                                </tr>
                              );
                            })}
                          </tbody>
                        </table>
                      </div>
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        )}
      </div>

      {/* Live 60-Day Renewal Timeline + Overdue Invoices Tracker */}
      {summary && (
        <ResizableSplitPane
          storageKey="dashboard_widgets"
          defaultLeftPct={50}
          minLeftPct={28}
          maxLeftPct={72}
          stickyRight={false}
          testId="dashboard-split-pane"
          left={
            <div
              className="rounded-lg border border-slate-200/80 bg-white p-5 shadow-sm"
              data-testid="renewals-timeline-widget"
            >
              <div className="mb-3 flex items-center justify-between">
                <div className="flex items-center gap-2">
                  <CalendarClock className="h-4 w-4 text-blue-600" />
                  <h3 className="text-sm font-semibold text-slate-900">
                    {t('widgets.renewalsTitle')}
                  </h3>
                </div>
                <button
                  type="button"
                  onClick={onNavigateRecurring}
                  className="text-xs font-medium text-blue-600 hover:underline"
                >
                  {t('billReadyAlertCta')}
                </button>
              </div>
              {activeRenewals.length === 0 ? (
                <p className="text-xs text-slate-500">{t('widgets.renewalsEmpty')}</p>
              ) : (
                <div className="space-y-2">
                  {activeRenewals.map((r) => (
                    <div
                      key={r.id}
                      className="flex items-center justify-between rounded-md border border-slate-100 bg-slate-50/70 px-3 py-2 text-xs"
                    >
                      <div>
                        <div className="font-medium text-slate-900">{r.title}</div>
                        <div className="text-slate-500">
                          {clientNameMap.get(r.client_id) ?? `#${r.client_id}`} ·{' '}
                          {r.frequency === 'Monthly'
                            ? t('recurring:freqMonthly')
                            : r.frequency === 'Yearly'
                              ? t('recurring:freqYearly')
                              : t('recurring:freqTwoYears')}
                        </div>
                      </div>
                      <div className="text-right">
                        <DateDisplay date={r.next_billing_date} />
                        <div className="mt-0.5">
                          <CurrencyDisplay amount={Number(r.amount)} />
                        </div>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>
          }
          right={
            <div
              className="rounded-lg border border-slate-200/80 bg-white p-5 shadow-sm"
              data-testid="overdue-tracker-widget"
            >
              <div className="mb-3 flex items-center gap-2">
                <FileWarning className="h-4 w-4 text-amber-500" />
                <h3 className="text-sm font-semibold text-slate-900">
                  {t('widgets.overdueTitle')}
                </h3>
              </div>
              {summary.overdue_invoices.length === 0 &&
              (!summary.unbilled_ar_items || summary.unbilled_ar_items.length === 0) ? (
                <p className="text-xs text-slate-500">{t('widgets.overdueEmpty')}</p>
              ) : (
                <div className="space-y-2">
                  {summary.overdue_invoices.map((inv) => (
                    <div
                      key={inv.id}
                      className="flex items-center justify-between rounded-md border border-rose-100 bg-rose-50/50 px-3 py-2 text-xs"
                    >
                      <div>
                        <div className="font-mono font-semibold text-slate-900">
                          {inv.doc_number}
                        </div>
                        <div className="text-slate-600">
                          {clientNameMap.get(inv.client_id) ?? `#${inv.client_id}`}
                        </div>
                      </div>
                      <div className="text-right">
                        <StatusBadge status={inv.status} />
                        <div className="mt-0.5">
                          <CurrencyDisplay
                            amount={Number(inv.total_amount) - Number(inv.paid_amount)}
                          />
                        </div>
                      </div>
                    </div>
                  ))}
                  {(summary.unbilled_ar_items ?? []).map((item, idx) => (
                    <div
                      key={`unbilled-${idx}`}
                      className="flex items-center justify-between rounded-md border border-blue-100 bg-blue-50/30 px-3 py-2 text-xs"
                    >
                      <div>
                        <div className="font-medium text-slate-900">{item.title}</div>
                        <div className="text-slate-500">
                          {item.company_name} · <span className="font-mono">{item.reference}</span>
                          {item.target_completion_date ? ` · ${item.target_completion_date}` : ''}
                        </div>
                      </div>
                      <div className="text-right">
                        <span className="inline-flex items-center rounded-md bg-blue-50 px-2 py-0.5 text-[10px] font-medium text-blue-700 ring-1 ring-inset ring-blue-600/20">
                          {t('widgets.scheduledBacklogLabel')}
                        </span>
                        <div className="mt-0.5">
                          <CurrencyDisplay amount={Number(item.amount)} />
                        </div>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>
          }
        />
      )}

      {/* Active Support Cases Widget */}
      <div
        data-testid="dashboard-support-cases"
        className="rounded-lg border border-slate-200/80 bg-white p-4 shadow-sm"
      >
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-slate-200 pb-3">
          <div className="flex items-center gap-2">
            <LifeBuoy className="h-4 w-4 text-blue-600" />
            <h3 className="text-sm font-semibold text-slate-900">
              {t('widgets.supportCasesTitle')} ({activeCases.length})
            </h3>
            {activeCases.some((c) => c.status === 'WaitingClient') && (
              <span className="rounded-md border border-amber-200 bg-amber-50 px-2 py-0.5 text-[11px] font-medium text-amber-800">
                {t('widgets.supportWaitingClient', {
                  count: activeCases.filter((c) => c.status === 'WaitingClient').length,
                })}
              </span>
            )}
            {activeCases.some((c) => c.is_chargeable && !c.deducted_log_id) && (
              <span className="rounded-md border border-rose-200 bg-rose-50 px-2 py-0.5 text-[11px] font-medium text-rose-700">
                {t('widgets.supportChargeablePending', {
                  count: activeCases.filter((c) => c.is_chargeable && !c.deducted_log_id).length,
                })}
              </span>
            )}
          </div>
          {onNavigateSupport && (
            <button
              type="button"
              onClick={onNavigateSupport}
              className="inline-flex items-center gap-1 text-xs font-medium text-blue-600 hover:text-blue-800 hover:underline"
            >
              <span>{t('widgets.supportCasesViewAll')}</span>
              <ExternalLink className="h-3 w-3" />
            </button>
          )}
        </div>
        {activeCases.length === 0 ? (
          <p className="py-5 text-center text-xs text-slate-400">
            {t('widgets.supportCasesEmpty')}
          </p>
        ) : (
          <div className="mt-2 divide-y divide-slate-100">
            {activeCases.slice(0, 6).map((sc) => (
              <button
                key={sc.id}
                type="button"
                onClick={() => (onInspectSupportCase ? onInspectSupportCase(sc.id) : onNavigateSupport?.())}
                className="flex w-full items-center justify-between gap-3 py-2 text-left transition hover:bg-blue-50/40 px-2 rounded"
              >
                <div className="min-w-0 flex-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="font-mono text-xs font-semibold text-blue-700">
                      {sc.case_number}
                    </span>
                    <span className="text-xs font-medium text-slate-700">
                      {clientNameMap.get(sc.client_id) ?? `Client #${sc.client_id}`}
                    </span>
                    {sc.project_name && (
                      <span className="rounded bg-slate-100 px-1.5 py-0.5 text-[10px] font-medium text-slate-600">
                        {sc.project_name}
                      </span>
                    )}
                    {sc.is_chargeable && !sc.deducted_log_id && (
                      <span className="rounded bg-amber-50 px-1.5 py-0.5 font-mono text-[10px] font-medium text-amber-800 border border-amber-200">
                        {sc.estimated_days} d
                      </span>
                    )}
                  </div>
                  <div className="mt-0.5 truncate text-xs text-slate-800">{sc.title}</div>
                </div>
                <div className="flex shrink-0 items-center gap-2">
                  <StatusBadge status={sc.status} />
                </div>
              </button>
            ))}
          </div>
        )}
      </div>

      {/* Recent Documents DenseTable */}
      <div className="space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <h3 className="text-sm font-semibold text-slate-900">{t('recentDocs.title')}</h3>
          <FilterTabs
            activeTab={activeFilter}
            onChange={setActiveFilter}
            tabs={[
              { id: 'all', label: t('recentDocs.filterAll'), count: docRows.length },
              {
                id: 'invoices',
                label: t('recentDocs.filterInvoices'),
                count: docRows.filter((d) => d.docType === 'Invoice').length,
              },
              {
                id: 'quotations',
                label: t('recentDocs.filterQuotations'),
                count: docRows.filter((d) => d.docType === 'Quotation').length,
              },
              {
                id: 'overdue',
                label: t('recentDocs.filterOverdue'),
                count: docRows.filter((d) => d.status === 'Overdue').length,
              },
            ]}
          />
        </div>

        <DenseTable
          columns={columns}
          rows={filteredDocs}
          rowKey={(row) => row.id}
          onRowClick={(row) => onRowInspect(row.docNumber)}
        />
      </div>
    </div>
  );
}
