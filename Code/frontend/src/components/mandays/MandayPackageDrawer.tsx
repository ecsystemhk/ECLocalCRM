import React, { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { CheckCircle2, FileText, Link2, Plus, Search, X } from 'lucide-react';
import {
  createMandayPackage,
  Document,
  MandayPackage,
} from '../../services/api';
import { DrawerModal } from '../ui';
import { usePrimaryCurrency } from '../../services/currencyStore';

export function isMandayInvoice(inv: Document): boolean {
  if (
    inv.items?.some(
      (it) =>
        /^man-days?$/i.test(it.unit || '') ||
        /man-day/i.test(it.description || ''),
    )
  ) {
    return true;
  }
  return /man-day/i.test(inv.notes || '');
}

interface MandayPackageDrawerProps {
  open: boolean;
  onClose: () => void;
  clientId: number | null;
  clientInvoices: Document[];
  existingPackages: MandayPackage[];
  projectOptions?: string[];
  onSaved: (pkg: MandayPackage) => Promise<void> | void;
  onError: (msg: string) => void;
  testId?: string;
}

export function MandayPackageDrawer({
  open,
  onClose,
  clientId,
  clientInvoices,
  existingPackages,
  projectOptions = [],
  onSaved,
  onError,
  testId = 'manday-pkg-drawer',
}: MandayPackageDrawerProps) {
  const { t } = useTranslation('manday');
  const primaryCurrency = usePrimaryCurrency();

  const [pkgMode, setPkgMode] = useState<'invoice' | 'manual'>('invoice');
  const [invFilter, setInvFilter] = useState<'unlinked_md' | 'all_md' | 'all'>('unlinked_md');
  const [invSearch, setInvSearch] = useState('');
  const [pkgInvoiceId, setPkgInvoiceId] = useState<number | null>(null);

  const [pkgName, setPkgName] = useState('');
  const [pkgProject, setPkgProject] = useState('');
  const [pkgDays, setPkgDays] = useState('5.00');
  const [pkgListRate, setPkgListRate] = useState('6000.00');
  const [pkgDiscountPct, setPkgDiscountPct] = useState('0.00');
  const [pkgRate, setPkgRate] = useState('6000.00');
  const [pkgDate, setPkgDate] = useState(() => new Date().toISOString().slice(0, 10));
  const [pkgNotes, setPkgNotes] = useState('');
  const [saving, setSaving] = useState(false);

  const linkedInvoiceIds = useMemo(() => {
    const s = new Set<number>();
    for (const p of existingPackages) {
      if (p.invoice_id) s.add(p.invoice_id);
    }
    return s;
  }, [existingPackages]);

  const invoiceMap = useMemo(() => {
    const map = new Map<number, Document>();
    for (const inv of clientInvoices) {
      map.set(inv.id, inv);
    }
    return map;
  }, [clientInvoices]);

  const sortedInvoices = useMemo(() => {
    return [...clientInvoices].sort((a, b) => {
      const aMd = isMandayInvoice(a) ? 1 : 0;
      const bMd = isMandayInvoice(b) ? 1 : 0;
      if (aMd !== bMd) return bMd - aMd;
      const aLinked = linkedInvoiceIds.has(a.id) ? 1 : 0;
      const bLinked = linkedInvoiceIds.has(b.id) ? 1 : 0;
      if (aLinked !== bLinked) return aLinked - bLinked;
      return b.issue_date.localeCompare(a.issue_date);
    });
  }, [clientInvoices, linkedInvoiceIds]);

  const counts = useMemo(() => {
    const allMd = sortedInvoices.filter((inv) => isMandayInvoice(inv));
    const unlinkedMd = allMd.filter((inv) => !linkedInvoiceIds.has(inv.id));
    return {
      unlinkedMd: unlinkedMd.length,
      allMd: allMd.length,
      all: sortedInvoices.length,
    };
  }, [sortedInvoices, linkedInvoiceIds]);

  const displayedInvoices = useMemo(() => {
    const q = invSearch.trim().toLowerCase();
    return sortedInvoices.filter((inv) => {
      const isMd = isMandayInvoice(inv);
      const isLinked = linkedInvoiceIds.has(inv.id);
      if (invFilter === 'unlinked_md' && (!isMd || isLinked)) return false;
      if (invFilter === 'all_md' && !isMd) return false;
      if (q) {
        const desc = (inv.items || []).map((it) => it.description).join(' ');
        const hay = `${inv.doc_number} ${inv.reference || ''} ${inv.issue_date} ${desc}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });
  }, [sortedInvoices, invFilter, invSearch, linkedInvoiceIds]);

  function applyInvoiceToForm(inv: Document) {
    setPkgInvoiceId(inv.id);
    setPkgDate(inv.issue_date || new Date().toISOString().slice(0, 10));
    const mdItems = (inv.items || []).filter(
      (it) =>
        (parseFloat(it.line_total || '0') || 0) > 0 &&
        (/^man-days?$/i.test(it.unit || '') || /man-day/i.test(it.description || '')),
    );
    const sourceItems =
      mdItems.length > 0
        ? mdItems
        : (inv.items || []).filter((it) => (parseFloat(it.line_total || '0') || 0) > 0);
    const firstDesc = (sourceItems[0]?.description || inv.reference || inv.doc_number)
      .replace(/^\[[^\]]+\]\s*/, '')
      .split(/\s+[—–-]\s+\d/)[0]
      .trim();
    setPkgName(`${firstDesc} (${inv.doc_number})`);

    let totalDays = 0;
    let listRate = 6000;
    let discPct = 0;
    if (mdItems.length > 0) {
      totalDays = mdItems.reduce((acc, it) => acc + (parseFloat(it.quantity || '0') || 0), 0);
      listRate = parseFloat(mdItems[0].unit_price || '0') || 6000;
      discPct = parseFloat(mdItems[0].discount_rate || '0') || 0;
    } else {
      const allDesc = sourceItems.map((it) => it.description).join(' ');
      const dayMatch = allDesc.match(/(\d+(?:\.\d+)?)\s*(?:purchased\s+)?man-days?/i);
      const rateMatch = allDesc.match(/\$\s*([\d,]+(?:\.\d+)?)\s*\/\s*day/i);
      const discMatch = allDesc.match(/(\d+(?:\.\d+)?)\s*%\s*(?:promotion\s+|special\s+)?discount/i);
      totalDays = dayMatch ? parseFloat(dayMatch[1]) : 1;
      listRate = rateMatch
        ? parseFloat(rateMatch[1].replace(/,/g, ''))
        : parseFloat(inv.total_amount || '0') || 6000;
      discPct = discMatch ? parseFloat(discMatch[1]) : 0;
    }
    if (totalDays <= 0) totalDays = 1;
    const invTotal =
      parseFloat(inv.total_amount || '0') || listRate * totalDays * (1 - discPct / 100);
    const effectiveRate = totalDays > 0 ? invTotal / totalDays : listRate;
    setPkgDays(totalDays.toFixed(2));
    setPkgListRate(listRate.toFixed(2));
    setPkgDiscountPct(discPct.toFixed(2));
    setPkgRate(effectiveRate.toFixed(2));
    setPkgNotes(
      discPct > 0
        ? `${totalDays.toFixed(2)} ${t('documents:mandayUnitLabel')} @ ${primaryCurrency} ${listRate.toFixed(2)} (${discPct.toFixed(0)}% ${t('documents:a4DiscountLabel')}) = ${primaryCurrency} ${invTotal.toFixed(2)} (${inv.doc_number})`
        : `${totalDays.toFixed(2)} ${t('documents:mandayUnitLabel')} @ ${primaryCurrency} ${effectiveRate.toFixed(2)} = ${primaryCurrency} ${invTotal.toFixed(2)} (${inv.doc_number})`,
    );
  }

  function resetManualDefaults() {
    setPkgInvoiceId(null);
    setPkgName('');
    setPkgDays('5.00');
    setPkgListRate('6000.00');
    setPkgDiscountPct('0.00');
    setPkgRate('6000.00');
    setPkgDate(new Date().toISOString().slice(0, 10));
    setPkgNotes('');
  }

  useEffect(() => {
    if (!open) return;
    setInvSearch('');
    const unlinkedMd = sortedInvoices.find(
      (inv) => isMandayInvoice(inv) && !linkedInvoiceIds.has(inv.id),
    );
    if (unlinkedMd) {
      setPkgMode('invoice');
      setInvFilter('unlinked_md');
      applyInvoiceToForm(unlinkedMd);
    } else if (sortedInvoices.length > 0) {
      setPkgMode('invoice');
      setInvFilter(counts.allMd > 0 ? 'all_md' : 'all');
      resetManualDefaults();
    } else {
      setPkgMode('manual');
      resetManualDefaults();
    }
  }, [open, clientId]);

  function handleListRateOrDiscountChange(newListRateStr: string, newDiscPctStr: string) {
    setPkgListRate(newListRateStr);
    setPkgDiscountPct(newDiscPctStr);
    const lr = parseFloat(newListRateStr || '0') || 0;
    const dp = Math.min(100, Math.max(0, parseFloat(newDiscPctStr || '0') || 0));
    const netRate = lr * (1 - dp / 100);
    setPkgRate(netRate.toFixed(2));
  }

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    if (!clientId || !pkgName.trim()) return;
    setSaving(true);
    try {
      const created = await createMandayPackage({
        client_id: clientId,
        package_name: pkgName.trim(),
        project_name: pkgProject.trim() || null,
        invoice_id: pkgMode === 'invoice' ? pkgInvoiceId : null,
        purchased_days: pkgDays,
        unit_rate: pkgRate,
        purchase_date: pkgDate,
        notes: pkgNotes.trim() || null,
      });
      await onSaved(created);
      onClose();
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  }

  const selectedInvoice = pkgInvoiceId ? invoiceMap.get(pkgInvoiceId) : undefined;

  return (
    <DrawerModal
      open={open}
      onClose={onClose}
      title={t('pkgDrawerTitle')}
      testId={testId}
    >
      <form onSubmit={handleSubmit} className="space-y-4">
        <div className="grid grid-cols-2 gap-1.5 rounded-lg border border-slate-200 bg-slate-100 p-1">
          <button
            type="button"
            data-testid="manday-pkg-mode-invoice"
            onClick={() => setPkgMode('invoice')}
            className={`inline-flex items-center justify-center gap-1.5 rounded-md px-2.5 py-1.5 text-xs font-medium transition ${
              pkgMode === 'invoice'
                ? 'bg-blue-600 text-white shadow-sm'
                : 'text-slate-600 hover:text-slate-900'
            }`}
          >
            <FileText className="h-3.5 w-3.5" />
            <span>{t('pkgModeInvoiceTab')}</span>
          </button>
          <button
            type="button"
            data-testid="manday-pkg-mode-manual"
            onClick={() => {
              setPkgMode('manual');
              setPkgInvoiceId(null);
            }}
            className={`inline-flex items-center justify-center gap-1.5 rounded-md px-2.5 py-1.5 text-xs font-medium transition ${
              pkgMode === 'manual'
                ? 'bg-blue-600 text-white shadow-sm'
                : 'text-slate-600 hover:text-slate-900'
            }`}
          >
            <Plus className="h-3.5 w-3.5" />
            <span>{t('pkgModeManualTab')}</span>
          </button>
        </div>

        <p className="text-[11px] text-slate-500">{t('common:validation.requiredHint')}</p>

        {pkgMode === 'invoice' && (
          <div className="space-y-2.5 rounded-lg border border-slate-200 bg-slate-50/70 p-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <span className="text-xs font-semibold text-slate-800">
                {t('pkgSelectInvoiceLabel')}
              </span>
              <div className="flex flex-wrap items-center gap-1">
                {(
                  [
                    { id: 'unlinked_md' as const, label: `${t('pkgInvoiceFilterUnlinkedMd')} (${counts.unlinkedMd})` },
                    { id: 'all_md' as const, label: `${t('pkgInvoiceFilterAllMd')} (${counts.allMd})` },
                    { id: 'all' as const, label: `${t('pkgInvoiceFilterAll')} (${counts.all})` },
                  ]
                ).map((tab) => (
                  <button
                    key={tab.id}
                    type="button"
                    onClick={() => setInvFilter(tab.id)}
                    className={`rounded-md px-2 py-1 text-[11px] font-medium transition ${
                      invFilter === tab.id
                        ? 'bg-blue-600 text-white shadow-sm'
                        : 'border border-slate-200 bg-white text-slate-600 hover:bg-slate-100'
                    }`}
                  >
                    {tab.label}
                  </button>
                ))}
              </div>
            </div>

            {selectedInvoice && (
              <div className="flex items-center justify-between gap-2 rounded-md border border-blue-200 bg-blue-50 px-2.5 py-1.5 text-xs">
                <div className="flex min-w-0 items-center gap-1.5 text-blue-900">
                  <Link2 className="h-3.5 w-3.5 shrink-0 text-blue-600" />
                  <span className="font-medium">{t('pkgSelectedInvoiceLabel')}:</span>
                  <span className="font-mono font-semibold">{selectedInvoice.doc_number}</span>
                  <span className="font-mono text-[11px] text-blue-700">
                    ({selectedInvoice.issue_date})
                  </span>
                </div>
                <button
                  type="button"
                  onClick={() => setPkgInvoiceId(null)}
                  className="inline-flex shrink-0 items-center gap-1 rounded border border-blue-200 bg-white px-2 py-0.5 text-[11px] font-medium text-blue-700 hover:bg-blue-100"
                >
                  <X className="h-3 w-3" />
                  <span>{t('pkgClearInvoiceBtn')}</span>
                </button>
              </div>
            )}

            <div className="relative">
              <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-slate-400" />
              <input
                type="text"
                value={invSearch}
                onChange={(e) => setInvSearch(e.target.value)}
                placeholder={t('pkgInvoiceSearchPlaceholder')}
                className="w-full rounded-md border border-slate-200 bg-white py-1.5 pl-8 pr-2.5 text-xs text-slate-800 focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500"
              />
            </div>

            <div
              data-testid="manday-pkg-invoice-select"
              className="max-h-52 divide-y divide-slate-100 overflow-y-auto rounded-md border border-slate-200 bg-white"
            >
              {displayedInvoices.length === 0 ? (
                <div className="px-3 py-5 text-center text-xs text-slate-500">
                  {t('pkgInvoiceEmptyFilter')}
                </div>
              ) : (
                displayedInvoices.map((inv) => {
                  const isMd = isMandayInvoice(inv);
                  const isLinked = linkedInvoiceIds.has(inv.id);
                  const isSelected = pkgInvoiceId === inv.id;
                  const firstDesc =
                    inv.items?.find((it) => (parseFloat(it.line_total || '0') || 0) > 0)
                      ?.description ||
                    inv.items?.[0]?.description ||
                    inv.reference ||
                    '';
                  return (
                    <button
                      key={inv.id}
                      type="button"
                      onClick={() => applyInvoiceToForm(inv)}
                      className={`flex w-full flex-col gap-1 px-3 py-2 text-left transition ${
                        isSelected
                          ? 'bg-blue-50/90 shadow-[inset_3px_0_0_0_#2563eb]'
                          : 'hover:bg-slate-50'
                      }`}
                    >
                      <div className="flex items-center justify-between gap-2">
                        <div className="flex flex-wrap items-center gap-1.5">
                          {isSelected && (
                            <CheckCircle2 className="h-3.5 w-3.5 shrink-0 text-blue-600" />
                          )}
                          <span className="font-mono text-xs font-semibold text-blue-700">
                            {inv.doc_number}
                          </span>
                          {isMd && (
                            <span className="rounded bg-emerald-50 px-1.5 py-0.5 text-[10px] font-semibold text-emerald-700 ring-1 ring-inset ring-emerald-600/20">
                              {t('pkgInvoiceMandayTag')}
                            </span>
                          )}
                          {isLinked && (
                            <span className="rounded bg-amber-50 px-1.5 py-0.5 text-[10px] font-medium text-amber-700 ring-1 ring-inset ring-amber-600/20">
                              {t('pkgInvoiceAlreadyLinked')}
                            </span>
                          )}
                          <span className="font-mono text-[11px] text-slate-500">
                            {inv.issue_date}
                          </span>
                        </div>
                        <span className="shrink-0 font-mono text-xs font-semibold tabular-nums text-slate-900">
                          {primaryCurrency}{' '}
                          {Number(inv.total_amount).toLocaleString('en-US', {
                            minimumFractionDigits: 2,
                          })}
                        </span>
                      </div>
                      {firstDesc && (
                        <div className="truncate text-[11px] text-slate-600" title={firstDesc}>
                          {firstDesc}
                        </div>
                      )}
                    </button>
                  );
                })
              )}
            </div>
          </div>
        )}

        <div>
          <label className="mb-1 block text-xs font-medium text-slate-700">
            {t('pkgFieldName')}
            <span className="ml-0.5 text-rose-600">*</span>
          </label>
          <input
            type="text"
            required
            data-testid="manday-pkg-name-input"
            value={pkgName}
            onChange={(e) => setPkgName(e.target.value)}
            className="w-full rounded-md border border-slate-200 px-3 py-2 text-sm text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
          />
        </div>

        {projectOptions.length > 0 && (
          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">
              {t('pkgFieldProject')}
            </label>
            <select
              data-testid="manday-pkg-project-select"
              value={pkgProject}
              onChange={(e) => setPkgProject(e.target.value)}
              className="w-full rounded-md border border-slate-200 bg-white px-3 py-2 text-xs text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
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

        <div className="grid grid-cols-3 gap-2.5">
          <div className="flex flex-col">
            <label className="mb-1 flex flex-1 items-center text-xs font-medium leading-tight text-slate-700">
              <span>
                {t('pkgFieldDays')}
                <span className="ml-0.5 text-rose-600">*</span>
              </span>
            </label>
            <input
              type="number"
              step="0.01"
              min="0.01"
              required
              data-testid="manday-pkg-days-input"
              value={pkgDays}
              onChange={(e) => setPkgDays(e.target.value)}
              className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm tabular-nums text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
            />
          </div>
          <div className="flex flex-col">
            <label className="mb-1 flex flex-1 items-center text-xs font-medium leading-tight text-slate-700">
              {t('pkgFieldListRate')}
            </label>
            <input
              type="number"
              step="0.01"
              min="0"
              data-testid="manday-pkg-list-rate-input"
              value={pkgListRate}
              onChange={(e) => handleListRateOrDiscountChange(e.target.value, pkgDiscountPct)}
              className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm tabular-nums text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
            />
          </div>
          <div className="flex flex-col">
            <label className="mb-1 flex flex-1 items-center text-xs font-medium leading-tight text-slate-700">
              {t('pkgFieldDiscountPct')}
            </label>
            <input
              type="number"
              step="0.5"
              min="0"
              max="100"
              data-testid="manday-pkg-discount-input"
              value={pkgDiscountPct}
              onChange={(e) => handleListRateOrDiscountChange(pkgListRate, e.target.value)}
              className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm tabular-nums text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
            />
          </div>
        </div>

        <div className="grid grid-cols-2 gap-3 rounded-lg border border-slate-200 bg-slate-50/70 p-2.5">
          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">
              {t('pkgFieldRate')}
              <span className="ml-0.5 text-rose-600">*</span>
            </label>
            <input
              type="number"
              step="0.01"
              min="0"
              required
              data-testid="manday-pkg-rate-input"
              value={pkgRate}
              onChange={(e) => setPkgRate(e.target.value)}
              className="w-full rounded-md border border-slate-200 bg-white px-3 py-1.5 font-mono text-sm tabular-nums text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
            />
          </div>
          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">
              {t('pkgFieldNetTotal')}
            </label>
            <div
              data-tabular="true"
              className="flex h-[34px] items-center rounded-md border border-slate-200 bg-slate-100 px-3 font-mono text-sm font-semibold tabular-nums text-blue-700"
            >
              {primaryCurrency}{' '}
              {(
                (parseFloat(pkgDays || '0') || 0) * (parseFloat(pkgRate || '0') || 0)
              ).toLocaleString('en-US', {
                minimumFractionDigits: 2,
                maximumFractionDigits: 2,
              })}
            </div>
          </div>
        </div>

        <div className="grid grid-cols-2 gap-3">
          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">
              {t('pkgFieldDate')}
              <span className="ml-0.5 text-rose-600">*</span>
            </label>
            <input
              type="date"
              required
              data-testid="manday-pkg-date-input"
              value={pkgDate}
              onChange={(e) => setPkgDate(e.target.value)}
              className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm tabular-nums text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
            />
          </div>
          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">
              {t('pkgFieldNotes')}
            </label>
            <input
              type="text"
              value={pkgNotes}
              onChange={(e) => setPkgNotes(e.target.value)}
              className="w-full rounded-md border border-slate-200 px-3 py-2 text-xs text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
            />
          </div>
        </div>

        <div className="flex justify-end gap-2 pt-3">
          <button
            type="button"
            onClick={onClose}
            className="rounded-md border border-slate-200 bg-white px-4 py-2 text-xs font-medium text-slate-700 hover:bg-slate-50"
          >
            {t('cancelBtn')}
          </button>
          <button
            type="submit"
            disabled={saving}
            data-testid="manday-pkg-save-btn"
            className="rounded-md bg-blue-600 px-4 py-2 text-xs font-medium text-white hover:bg-blue-700 disabled:opacity-50"
          >
            {t('saveBtn')}
          </button>
        </div>
      </form>
    </DrawerModal>
  );
}
