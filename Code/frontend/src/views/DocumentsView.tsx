import React, { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import {
  ArrowRightLeft,
  CheckCircle2,
  Clock,
  CreditCard,
  Eye,
  FileOutput,
  FileText,
  FolderOpen,
  GitBranch,
  ImagePlus,
  Loader2,
  Mail,
  Pencil,
  Plus,
  Search,
  Trash2,
  X,
} from 'lucide-react';
import {
  ActionTooltip,
  AttachmentDropzone,
  CompanyAvatar,
  CurrencyDisplay,
  DateDisplay,
  DenseTable,
  DenseTableColumn,
  DrawerModal,
  FilterTabs,
  ResizableSplitPane,
  StatusBadge,
} from '../components/ui';
import {
  applyOtherIncomeCreditsToInvoice,
  Client,
  commitAttachment,
  CompanyProfile,
  CompiledDocumentArtifact,
  compileDocumentFiles,
  convertQuotationToInvoice,
  createDocument,
  createDocumentRevision,
  createMandayPackage,
  deleteDocument,
  Document,
  DocumentItemInput,
  draftOutlookEmail,
  fetchClientMandays,
  fetchClients,
  fetchCompanyProfile,
  fetchDocumentLineage,
  fetchDocumentPayments,
  fetchDocuments,
  fetchOtherIncome,
  fetchPreferences,
  getCompanyLogoUrl,
  getLocalFileViewUrl,
  MandayPackage,
  openLocalFile,
  OtherIncomeEntry,
  Payment,
  recordDocumentPayment,
  stageAttachmentFile,
  updateDocumentMetadata,
  updateDocumentPayment,
} from '../services/api';
import {
  computeDueDateForTerm,
  resolveEffectivePaymentTerm,
} from '../utils/paymentTerm';

interface DocumentsViewProps {
  onToast: (msg: string) => void;
  initialDocNumber?: string | null;
  initialCreateClientId?: number | null;
  onConsumeCreateClient?: () => void;
  initialCreateDocType?: 'Quotation' | 'Invoice' | 'Receipt' | null;
  onConsumeCreateDocType?: () => void;
}

export function DocumentsView({
  onToast,
  initialDocNumber,
  initialCreateClientId,
  onConsumeCreateClient,
  initialCreateDocType,
  onConsumeCreateDocType,
}: DocumentsViewProps) {
  const { t } = useTranslation('documents');
  const [docs, setDocs] = useState<Document[]>([]);
  const [clients, setClients] = useState<Client[]>([]);
  const currentYear = String(new Date().getFullYear());
  const savedDocState = useMemo(() => {
    try {
      return JSON.parse(sessionStorage.getItem('ec_crm_documents_state') || '{}') as {
        selectedDocId?: number | null;
        filterType?: 'all' | 'Quotation' | 'Invoice' | 'Receipt';
        statusFilter?: string;
        yearFilter?: string;
        hideSuperseded?: boolean;
      };
    } catch {
      return {};
    }
  }, []);

  const [filterType, setFilterType] = useState<'all' | 'Quotation' | 'Invoice' | 'Receipt'>(
    savedDocState.filterType || 'Invoice',
  );
  const [statusFilter, setStatusFilter] = useState<string>(savedDocState.statusFilter || 'all');
  const [yearFilter, setYearFilter] = useState<string>(savedDocState.yearFilter || currentYear);
  const [hideSuperseded, setHideSuperseded] = useState<boolean>(
    savedDocState.hideSuperseded !== undefined ? savedDocState.hideSuperseded : true,
  );
  const [docSearch, setDocSearch] = useState<string>('');
  const [selectedDoc, setSelectedDoc] = useState<Document | null>(null);

  useEffect(() => {
    if (docs.length === 0 && !selectedDoc) return;
    try {
      sessionStorage.setItem(
        'ec_crm_documents_state',
        JSON.stringify({
          selectedDocId: selectedDoc?.id ?? null,
          filterType,
          yearFilter,
          statusFilter,
          hideSuperseded,
        }),
      );
    } catch {}
  }, [docs.length, selectedDoc?.id, filterType, yearFilter, statusFilter, hideSuperseded]);
  const [lineage, setLineage] = useState<Document[]>([]);
  const [compiledInfo, setCompiledInfo] = useState<CompiledDocumentArtifact | null>(null);
  const [pdfPreviewPath, setPdfPreviewPath] = useState<string | null>(null);
  const [compilingPdf, setCompilingPdf] = useState(false);
  const [draftingOutlook, setDraftingOutlook] = useState(false);
  const [convertingInvoice, setConvertingInvoice] = useState(false);
  const [creatingRevision, setCreatingRevision] = useState(false);
  const [savingDoc, setSavingDoc] = useState(false);
  const [savingPayment, setSavingPayment] = useState(false);

  // Create Document Drawer
  const [newDrawerOpen, setNewDrawerOpen] = useState(false);
  const [docClientId, setDocClientId] = useState<number>(0);
  const [docType, setDocType] = useState<'Quotation' | 'Invoice' | 'Receipt'>('Quotation');
  const [customDocNo, setCustomDocNo] = useState('');
  const [docRef, setDocRef] = useState('');
  const [issueDate, setIssueDate] = useState(() => new Date().toISOString().slice(0, 10));
  const [dueDate, setDueDate] = useState(() =>
    computeDueDateForTerm(new Date().toISOString().slice(0, 10), 'NET_30'),
  );
  const [dueDateManuallyEdited, setDueDateManuallyEdited] = useState(false);
  const [systemPaymentTerm, setSystemPaymentTerm] = useState('NET_30');
  const [discountAmount, setDiscountAmount] = useState('0.00');
  const [discountLabel, setDiscountLabel] = useState('');
  const [termsConditions, setTermsConditions] = useState('');
  const [createNotes, setCreateNotes] = useState('');
  const [preparedFor, setPreparedFor] = useState('');
  const [preparedForTouched, setPreparedForTouched] = useState(false);
  const [preparedBy, setPreparedBy] = useState('');
  const [preparedByTouched, setPreparedByTouched] = useState(false);
  const [items, setItems] = useState<DocumentItemInput[]>([
    {
      description: '',
      quantity: '1.00',
      unit: 'lot',
      unit_price: '0.00',
      discount_rate: '0.00',
    },
  ]);

  // Payment Drawer
  const [payDrawerOpen, setPayDrawerOpen] = useState(false);
  const [editingPaymentId, setEditingPaymentId] = useState<number | null>(null);
  const [payDate, setPayDate] = useState(() => new Date().toISOString().slice(0, 10));
  const [payAmount, setPayAmount] = useState('0.00');
  const [payBankCharge, setPayBankCharge] = useState('0.00');
  const [payNetAmount, setPayNetAmount] = useState('0.00');
  const [payMethod, setPayMethod] = useState('bank_transfer');
  const [payRef, setPayRef] = useState('');
  const [payNotes, setPayNotes] = useState('');
  const [genReceipt, setGenReceipt] = useState(true);
  const [payProofFile, setPayProofFile] = useState<File | null>(null);
  const [docPayments, setDocPayments] = useState<Payment[]>([]);
  const [docFormError, setDocFormError] = useState<string | null>(null);
  const [payFormError, setPayFormError] = useState<string | null>(null);
  const [deleteTargetDoc, setDeleteTargetDoc] = useState<Document | null>(null);

  // Edit Document Metadata / Amount Drawer
  const [editMetaDrawerOpen, setEditMetaDrawerOpen] = useState(false);
  const [editIssueDate, setEditIssueDate] = useState('');
  const [editDueDate, setEditDueDate] = useState('');
  const [editTargetCompletionDate, setEditTargetCompletionDate] = useState('');
  const [editStatus, setEditStatus] = useState('Draft');
  const [editReference, setEditReference] = useState('');
  const [editDiscountAmount, setEditDiscountAmount] = useState('0.00');
  const [editDiscountLabel, setEditDiscountLabel] = useState('');
  const [editTermsConditions, setEditTermsConditions] = useState('');
  const [editPreparedFor, setEditPreparedFor] = useState('');
  const [editPreparedBy, setEditPreparedBy] = useState('');
  const [editTotalAmount, setEditTotalAmount] = useState('0.00');
  const [editItems, setEditItems] = useState<DocumentItemInput[]>([]);
  const [editNotes, setEditNotes] = useState('');
  const [appendixTitle, setAppendixTitle] = useState('');
  const [appendixImageData, setAppendixImageData] = useState<string | null>(null);
  const [editAppendixTitle, setEditAppendixTitle] = useState('');
  const [editAppendixImageData, setEditAppendixImageData] = useState<string | null>(null);
  const [editClearAppendix, setEditClearAppendix] = useState(false);
  const [tableMode, setTableMode] = useState<'standard' | 'simplified' | 'manday'>('standard');
  const [editTableMode, setEditTableMode] = useState<'standard' | 'simplified' | 'manday'>('standard');
  const [companyProfile, setCompanyProfile] = useState<CompanyProfile | null>(null);
  const [docDateFormat, setDocDateFormat] = useState<string>('YYYY-MM-DD');
  const [docAmountDecimalMode, setDocAmountDecimalMode] = useState<string>('2dp');
  const [primaryCurrency, setPrimaryCurrency] = useState<string>('HKD');

  const activeClients = useMemo(
    () => clients.filter((c) => c.is_visible && c.status !== 'Declined'),
    [clients],
  );

  const drawerClients = useMemo(() => {
    if (docClientId && !activeClients.some((c) => c.id === docClientId)) {
      const target = clients.find((c) => c.id === docClientId);
      if (target) return [target, ...activeClients];
    }
    return activeClients;
  }, [activeClients, clients, docClientId]);

  const clientMap = useMemo(() => {
    const map = new Map<number, Client>();
    clients.forEach((c) => map.set(c.id, c));
    return map;
  }, [clients]);

  async function reloadData(selectDocId?: number | null) {
    const [dList, cList] = await Promise.all([fetchDocuments(), fetchClients()]);
    setDocs(dList);
    setClients(cList);
    fetchCompanyProfile().then(setCompanyProfile).catch(() => {});
    fetchPreferences()
      .then((p) => {
        setDocDateFormat(p.date_format || 'YYYY-MM-DD');
        setDocAmountDecimalMode(p.amount_decimal_mode || '2dp');
        setPrimaryCurrency(p.default_currency || 'HKD');
        setSystemPaymentTerm(p.default_payment_term || 'NET_30');
      })
      .catch(() => {});
    const activeList = cList.filter((c) => c.is_visible && c.status !== 'Declined');
    if (activeList.length > 0 && docClientId === 0 && !initialCreateClientId) {
      setDocClientId(activeList[0].id);
    }
    if (selectDocId) {
      const found = dList.find((d) => d.id === selectDocId) || dList[0] || null;
      setSelectedDoc(found);
      if (found) {
        if (found.doc_type === 'Quotation' || found.doc_type === 'Invoice' || found.doc_type === 'Receipt') {
          setFilterType(found.doc_type);
        }
        if (found.status === 'Superseded') {
          setHideSuperseded(false);
        }
        if (yearFilter !== 'all' && !(found.issue_date || '').startsWith(yearFilter)) {
          setYearFilter((found.issue_date || '').slice(0, 4) || 'all');
        }
      }
    } else if (selectDocId === undefined && initialDocNumber) {
      const normTarget = initialDocNumber.trim().replace(/_/g, '-').toLowerCase();
      const matched =
        dList.find(
          (d) => d.doc_number.trim().replace(/_/g, '-').toLowerCase() === normTarget,
        ) ||
        dList.find((d) =>
          d.doc_number.trim().replace(/_/g, '-').toLowerCase().includes(normTarget),
        ) ||
        null;
      if (matched) {
        setSelectedDoc(matched);
        if (matched.doc_type === 'Quotation' || matched.doc_type === 'Invoice' || matched.doc_type === 'Receipt') {
          setFilterType(matched.doc_type);
        }
        if (matched.status === 'Superseded') {
          setHideSuperseded(false);
        }
        if (yearFilter !== 'all' && !(matched.issue_date || '').startsWith(yearFilter)) {
          setYearFilter((matched.issue_date || '').slice(0, 4) || 'all');
        }
      } else {
        setSelectedDoc(
          dList.find(
            (d) =>
              (filterType === 'all' || d.doc_type === filterType) &&
              (!hideSuperseded || d.status !== 'Superseded'),
          ) ||
            dList[0] ||
            null,
        );
      }
    } else if (selectDocId !== null && selectedDoc && dList.some((d) => d.id === selectedDoc.id)) {
      const found = dList.find((d) => d.id === selectedDoc.id) || null;
      setSelectedDoc(found);
    } else if (dList.length > 0) {
      const restored =
        selectDocId !== null && savedDocState.selectedDocId
          ? dList.find((d) => d.id === savedDocState.selectedDocId)
          : undefined;
      const sortByDocNoDesc = (arr: Document[]) =>
        [...arr].sort((a, b) => b.doc_number.localeCompare(a.doc_number));
      const yearCandidates = sortByDocNoDesc(
        dList.filter(
          (d) =>
            (filterType === 'all' || d.doc_type === filterType) &&
            (!hideSuperseded || d.status !== 'Superseded') &&
            (yearFilter === 'all' || (d.issue_date || '').startsWith(yearFilter)),
        ),
      );
      const typeCandidates = sortByDocNoDesc(
        dList.filter(
          (d) =>
            (filterType === 'all' || d.doc_type === filterType) &&
            (!hideSuperseded || d.status !== 'Superseded'),
        ),
      );
      const initialMatch =
        restored || yearCandidates[0] || typeCandidates[0] || dList[0];
      setSelectedDoc(initialMatch);
    } else {
      setSelectedDoc(null);
    }
  }

  useEffect(() => {
    reloadData();
  }, [initialDocNumber]);

  useEffect(() => {
    if (initialCreateDocType && clients.length > 0) {
      setDocType(initialCreateDocType);
      if (activeClients.length > 0 && !activeClients.some((c) => c.id === docClientId)) {
        setDocClientId(activeClients[0].id);
      }
      setCustomDocNo('');
      setDocRef('');
      setDocFormError(null);
      setNewDrawerOpen(true);
      onConsumeCreateDocType?.();
    }
  }, [initialCreateDocType, clients.length]);

  useEffect(() => {
    if (initialCreateClientId && clients.length > 0) {
      setDocClientId(initialCreateClientId);
      setCustomDocNo('');
      setDocRef('');
      setDocFormError(null);
      setNewDrawerOpen(true);
      onConsumeCreateClient?.();
    }
  }, [initialCreateClientId, clients.length]);

  const [clientMandayPackages, setClientMandayPackages] = useState<MandayPackage[]>([]);
  const [clientAvailableCredits, setClientAvailableCredits] = useState<OtherIncomeEntry[]>([]);

  useEffect(() => {
    if (!selectedDoc) {
      setLineage([]);
      setClientMandayPackages([]);
      setClientAvailableCredits([]);
      setDocPayments([]);
      return;
    }
    fetchDocumentLineage(selectedDoc.base_number)
      .then((list) => setLineage(list.filter((d) => d.client_id === selectedDoc.client_id)))
      .catch(() => setLineage([]));
    fetchClientMandays(selectedDoc.client_id)
      .then((md) => setClientMandayPackages(md.packages ?? []))
      .catch(() => setClientMandayPackages([]));
    if (selectedDoc.doc_type === 'Invoice') {
      fetchOtherIncome({ clientId: selectedDoc.client_id, unappliedOnly: true })
        .then(setClientAvailableCredits)
        .catch(() => setClientAvailableCredits([]));
      fetchDocumentPayments(selectedDoc.id)
        .then(setDocPayments)
        .catch(() => setDocPayments([]));
    } else {
      setClientAvailableCredits([]);
      setDocPayments([]);
    }
    setCompiledInfo(null);
    setDeleteTargetDoc(null);
  }, [selectedDoc?.id, selectedDoc?.base_number, selectedDoc?.client_id, docs]);

  function extractMandayInfoFromDoc(doc: Document) {
    const mdItems = (doc.items || []).filter(
      (it) =>
        (parseFloat(it.line_total || '0') || 0) > 0 &&
        (/^man-days?$/i.test(it.unit || '') || /man-days?/i.test(it.description || '')),
    );
    if (mdItems.length === 0) return null;
    let totalDays = 0;
    for (const it of mdItems) {
      if (/^man-days?$/i.test(it.unit || '')) {
        totalDays += parseFloat(it.quantity || '0') || 0;
      } else {
        const m = (it.description || '').match(/(\d+(?:\.\d+)?)\s*(?:purchased\s+)?man-days?/i);
        totalDays += m ? parseFloat(m[1]) : parseFloat(it.quantity || '0') || 1;
      }
    }
    if (totalDays <= 0) totalDays = 1;
    const listRate = parseFloat(mdItems[0].unit_price || '0') || 6000;
    const discPct = parseFloat(mdItems[0].discount_rate || '0') || 0;
    const totalAmt =
      mdItems.reduce((acc, it) => acc + (parseFloat(it.line_total || '0') || 0), 0) -
      (parseFloat(doc.discount_amount || '0') || 0);
    const netTotal = Math.max(0, totalAmt);
    const netRate = totalDays > 0 ? netTotal / totalDays : listRate;
    const rawDesc = (mdItems[0].description || doc.reference || doc.doc_number)
      .replace(/^\[[^\]]+\]\s*/, '')
      .split(/\s+[—–-]\s+\d/)[0]
      .trim();
    const packageName = `${rawDesc} (${doc.doc_number})`;
    const notes =
      discPct > 0
        ? `${totalDays.toFixed(2)} ${t('mandayUnitLabel')} @ ${primaryCurrency} ${listRate.toFixed(2)} (${discPct.toFixed(0)}% ${t('a4DiscountLabel')}) = ${primaryCurrency} ${netTotal.toFixed(2)} (${doc.doc_number})`
        : `${totalDays.toFixed(2)} ${t('mandayUnitLabel')} @ ${primaryCurrency} ${netRate.toFixed(2)} = ${primaryCurrency} ${netTotal.toFixed(2)} (${doc.doc_number})`;
    return {
      days: totalDays,
      listRate,
      discPct,
      netRate,
      netTotal,
      packageName,
      notes,
    };
  }

  async function syncDocToMandayQuota(doc: Document, silent = false) {
    if (doc.doc_type !== 'Invoice') return;
    const info = extractMandayInfoFromDoc(doc);
    if (!info) return;
    try {
      const md = await fetchClientMandays(doc.client_id);
      const already = (md.packages ?? []).some((p) => p.invoice_id === doc.id);
      if (already) {
        setClientMandayPackages(md.packages ?? []);
        return;
      }
      await createMandayPackage({
        client_id: doc.client_id,
        package_name: info.packageName,
        invoice_id: doc.id,
        purchased_days: info.days.toFixed(2),
        unit_rate: info.netRate.toFixed(2),
        purchase_date: doc.issue_date,
        notes: info.notes,
      });
      const updatedMd = await fetchClientMandays(doc.client_id);
      setClientMandayPackages(updatedMd.packages ?? []);
      if (!silent) {
        onToast(
          t('toastMandaySynced', {
            days: info.days.toFixed(2),
            docNo: doc.doc_number,
          }),
        );
      }
    } catch (err) {
      if (!silent) {
        onToast(err instanceof Error ? err.message : String(err));
      }
    }
  }

  const selectedDocMandayInfo = useMemo(
    () => (selectedDoc && selectedDoc.doc_type === 'Invoice' ? extractMandayInfoFromDoc(selectedDoc) : null),
    [selectedDoc],
  );

  const selectedDocLinkedPkg = useMemo(() => {
    if (!selectedDoc || selectedDoc.doc_type !== 'Invoice') return null;
    return (
      clientMandayPackages.find(
        (p) => p.invoice_id === selectedDoc.id || p.package_name.includes(selectedDoc.doc_number),
      ) ?? null
    );
  }, [selectedDoc, clientMandayPackages]);

  const baseVisibleDocs = useMemo(() => {
    if (hideSuperseded && statusFilter !== 'Superseded') {
      return docs.filter((d) => d.status !== 'Superseded');
    }
    return docs;
  }, [docs, hideSuperseded, statusFilter]);

  const availableYears = useMemo(() => {
    const years = new Set<string>([currentYear]);
    for (const d of docs) {
      const y = (d.issue_date || '').slice(0, 4);
      if (/^\d{4}$/.test(y)) {
        years.add(y);
      }
    }
    return Array.from(years).sort((a, b) => b.localeCompare(a));
  }, [docs, currentYear]);

  const filteredDocs = useMemo(() => {
    const q = docSearch.trim().toLowerCase();
    return baseVisibleDocs.filter((d) => {
      if (filterType !== 'all' && d.doc_type !== filterType) return false;
      if (statusFilter !== 'all' && d.status !== statusFilter) return false;
      if (yearFilter !== 'all' && !(d.issue_date || '').startsWith(yearFilter)) return false;
      if (q) {
        const c = clientMap.get(d.client_id);
        const hay = `${d.doc_number} ${c?.company_name || ''} ${c?.customer_no || ''} ${d.notes || ''}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });
  }, [baseVisibleDocs, filterType, statusFilter, yearFilter, docSearch, clientMap]);

  function buildDefaultPreparedForText(c?: Client | null): string {
    if (!c) return '';
    const telLbl = t('contactTelPrefix');
    const emailLbl = t('contactEmailPrefix');
    const lines = [
      c.contact_person?.trim() || '',
      c.company_name?.trim() || '',
      c.billing_address?.trim() || '',
      c.phone?.trim() ? `${telLbl}: ${c.phone.trim()}` : '',
      c.email?.trim() ? `${emailLbl}: ${c.email.trim()}` : '',
    ].filter(Boolean);
    return lines.join('\n');
  }

  function buildDefaultPreparedByText(prof?: CompanyProfile | null): string {
    if (!prof) return '';
    const telLbl = t('contactTelPrefix');
    const emailLbl = t('contactEmailPrefix');
    const phone = (prof.prepared_by_phone || prof.phone || '').trim();
    const email = (prof.prepared_by_email || prof.email || '').trim();
    const lines = [
      prof.prepared_by_name?.trim() || '',
      prof.prepared_by_title?.trim() || '',
      prof.company_name_en?.trim() || '',
      phone ? `${telLbl}: ${phone}` : '',
      email ? `${emailLbl}: ${email}` : '',
    ].filter(Boolean);
    return lines.join('\n');
  }

  function openNewDocDrawer() {
    const initialClientId =
      activeClients.length > 0 && (docClientId === 0 || !activeClients.some((c) => c.id === docClientId))
        ? activeClients[0].id
        : docClientId;
    if (initialClientId !== docClientId) {
      setDocClientId(initialClientId);
    }
    setCustomDocNo('');
    setDocRef('');
    setDiscountLabel('');
    setTermsConditions('');
    setCreateNotes('');
    setTableMode('standard');
    setPreparedForTouched(false);
    setPreparedByTouched(false);
    const cObj = clients.find((c) => c.id === initialClientId);
    setPreparedFor(buildDefaultPreparedForText(cObj));
    setPreparedBy(buildDefaultPreparedByText(companyProfile));
    setDueDateManuallyEdited(false);
    setNewDrawerOpen(true);
  }

  useEffect(() => {
    if (!newDrawerOpen || docType !== 'Quotation') return;
    if (!preparedForTouched) {
      const cObj = clients.find((c) => c.id === docClientId);
      setPreparedFor(buildDefaultPreparedForText(cObj));
    }
  }, [newDrawerOpen, docType, docClientId, clients, preparedForTouched]);

  useEffect(() => {
    if (!newDrawerOpen || docType !== 'Quotation') return;
    if (!preparedByTouched) {
      setPreparedBy(buildDefaultPreparedByText(companyProfile));
    }
  }, [newDrawerOpen, docType, companyProfile, preparedByTouched]);

  useEffect(() => {
    if (dueDateManuallyEdited) return;
    const selectedClient = clients.find((c) => c.id === docClientId);
    const effectiveTerm = resolveEffectivePaymentTerm(
      selectedClient?.payment_term,
      systemPaymentTerm,
    );
    setDueDate(computeDueDateForTerm(issueDate, effectiveTerm));
  }, [docClientId, issueDate, systemPaymentTerm, clients, dueDateManuallyEdited]);

  async function handleCreateDocument(e?: React.FormEvent) {
    if (e) e.preventDefault();
    const targetClientId = docClientId || activeClients[0]?.id || 0;
    if (!targetClientId) {
      const msg = t('common:validation.clientRequired');
      setDocFormError(msg);
      onToast(msg);
      return;
    }
    if (!issueDate.trim()) {
      const msg = t('common:validation.fieldRequired', { field: t('fieldIssueDate') });
      setDocFormError(msg);
      onToast(msg);
      return;
    }
    const invalidItem = items.some((it) => {
      const q = parseFloat(String(it.quantity));
      const p = parseFloat(String(it.unit_price));
      return !it.description.trim() || Number.isNaN(q) || q < 0 || Number.isNaN(p);
    });
    if (invalidItem) {
      const msg = t('common:validation.itemsRequired');
      setDocFormError(msg);
      onToast(msg);
      return;
    }
    if (savingDoc) return;
    setDocFormError(null);
    setSavingDoc(true);
    try {
      const created = await createDocument({
        client_id: targetClientId,
        doc_type: docType,
        custom_doc_number: customDocNo.trim() || null,
        reference: docRef.trim() || null,
        issue_date: issueDate,
        due_date: dueDate || null,
        currency: primaryCurrency,
        discount_amount: discountAmount || '0.00',
        discount_label: discountLabel.trim() || null,
        terms_conditions: termsConditions.trim() || null,
        notes: createNotes.trim() || null,
        prepared_for: docType === 'Quotation' ? preparedFor.trim() || null : null,
        prepared_by: docType === 'Quotation' ? preparedBy.trim() || null : null,
        items,
        appendix_title: appendixTitle.trim() || null,
        appendix_image_data: appendixImageData,
        hide_qty_price: tableMode === 'simplified',
        manday_table_mode: tableMode === 'manday',
      });
      setNewDrawerOpen(false);
      setAppendixTitle('');
      setAppendixImageData(null);
      setTableMode('standard');
      setDiscountLabel('');
      setTermsConditions('');
      setCreateNotes('');
      if (created.doc_type === 'Invoice') {
        await syncDocToMandayQuota(created, true);
      }
      await reloadData(created.id);
      onToast(t('toastCreated'));
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    } finally {
      setSavingDoc(false);
    }
  }

  function readImageFileAsDataUrl(file: File, onLoaded: (dataUrl: string) => void) {
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === 'string') {
        onLoaded(reader.result);
      }
    };
    reader.readAsDataURL(file);
  }

  function handleAppendixPaste(
    e: React.ClipboardEvent<HTMLDivElement>,
    onLoaded: (dataUrl: string) => void,
  ) {
    const items = e.clipboardData?.items;
    if (!items) return;
    for (let i = 0; i < items.length; i += 1) {
      const item = items[i];
      if (item.type.startsWith('image/')) {
        const blob = item.getAsFile();
        if (blob) {
          e.preventDefault();
          readImageFileAsDataUrl(blob, onLoaded);
          return;
        }
      }
    }
  }

  function renderAppendixEditor(
    titleVal: string,
    setTitleVal: (v: string) => void,
    imageVal: string | null,
    onImageSet: (dataUrl: string) => void,
    onImageClear: () => void,
    testIdPrefix: string,
  ) {
    return (
      <div className="space-y-2 rounded-lg border border-slate-200 bg-slate-50/70 p-3">
        <div className="flex items-center justify-between gap-2">
          <span className="text-xs font-semibold text-slate-800">{t('appendixSectionTitle')}</span>
          <div className="flex shrink-0 items-center gap-1.5">
            <label className="inline-flex shrink-0 cursor-pointer items-center gap-1 whitespace-nowrap rounded border border-slate-300 bg-white px-2.5 py-1 text-[11px] font-medium text-slate-700 hover:bg-slate-50">
              <ImagePlus className="h-3 w-3 shrink-0 text-blue-600" />
              <span>{t('appendixChooseFileBtn')}</span>
              <input
                type="file"
                accept="image/png,image/jpeg"
                onChange={(e) => {
                  const f = e.target.files?.[0];
                  if (f) readImageFileAsDataUrl(f, onImageSet);
                  e.target.value = '';
                }}
                className="hidden"
              />
            </label>
            {imageVal && (
              <button
                type="button"
                onClick={onImageClear}
                className="inline-flex items-center gap-1 rounded border border-rose-200 bg-rose-50 px-2 py-1 text-[11px] font-medium text-rose-700 hover:bg-rose-100"
              >
                <Trash2 className="h-3 w-3" />
                <span>{t('appendixClearBtn')}</span>
              </button>
            )}
          </div>
        </div>
        <input
          type="text"
          data-testid={`${testIdPrefix}-title`}
          value={titleVal}
          onChange={(e) => setTitleVal(e.target.value)}
          placeholder={t('appendixTitlePlaceholder')}
          className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs text-slate-900"
        />
        <div
          tabIndex={0}
          data-testid={`${testIdPrefix}-paste-zone`}
          onPaste={(e) => handleAppendixPaste(e, onImageSet)}
          className="cursor-pointer rounded-md border border-dashed border-slate-300 bg-white p-2.5 text-center transition focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
        >
          {imageVal ? (
            <img
              src={imageVal}
              alt={titleVal || 'Appendix'}
              className="mx-auto max-h-48 rounded object-contain"
            />
          ) : (
            <div className="py-2 text-[11px] text-slate-500">{t('appendixPasteHint')}</div>
          )}
        </div>
      </div>
    );
  }

  function formatDocDateStr(isoDate: string | null | undefined): string {
    if (!isoDate) return '—';
    const m = isoDate.trim().match(/^(\d{4})-(\d{2})-(\d{2})$/);
    if (!m) return isoDate;
    const [, y, mo, d] = m;
    if (docDateFormat === 'DD-MM-YYYY') return `${d}-${mo}-${y}`;
    if (docDateFormat === 'DD/MM/YYYY') return `${d}/${mo}/${y}`;
    if (docDateFormat === 'MM/DD/YYYY') return `${mo}/${d}/${y}`;
    if (docDateFormat === 'DD MMM YYYY') {
      const months = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
      return `${d} ${months[Number(mo) - 1] || mo} ${y}`;
    }
    return isoDate;
  }

  function renderInlineBold(text: string): React.ReactNode {
    if (!text.includes('**')) return text;
    const parts = text.split(/(\*\*[^*]+\*\*)/g);
    return parts.map((part, idx) =>
      part.startsWith('**') && part.endsWith('**') && part.length > 4 ? (
        <strong key={idx} className="font-semibold text-slate-950">
          {part.slice(2, -2)}
        </strong>
      ) : (
        <React.Fragment key={idx}>{part}</React.Fragment>
      ),
    );
  }

  function renderBoldDescription(text: string, indentSubItems = false): React.ReactNode {
    const lines = text.split(/\r?\n/);
    if (lines.length === 1 && !indentSubItems) {
      return renderInlineBold(text);
    }
    return (
      <div className="space-y-0.5">
        {lines.map((line, idx) => {
          const trimmed = line.trim();
          const isSub =
            indentSubItems &&
            (trimmed.startsWith('• ') ||
              trimmed.startsWith('- ') ||
              /^[a-zA-Z][.)]\s/.test(trimmed));
          return (
            <div key={idx} className={isSub ? 'pl-4' : ''}>
              {renderInlineBold(line)}
            </div>
          );
        })}
      </div>
    );
  }

  function renderContactBlockLines(text: string): React.ReactNode {
    const lines = text
      .split(/\r?\n/)
      .map((l) => l.trim())
      .filter(Boolean);
    return lines.map((line, idx) => {
      const m = line.match(/^((?:Email|電郵)\s*[:：])\s*(.+)$/i);
      if (m) {
        return (
          <div key={idx} className="text-slate-600">
            {m[1]}{' '}
            <span className="text-[#0563C1] underline">{m[2]}</span>
          </div>
        );
      }
      return (
        <div key={idx} className={idx === 0 ? 'mt-1 font-semibold text-slate-900' : 'text-slate-600'}>
          {line}
        </div>
      );
    });
  }

  function formatTrimmedManDay(val: string | number): string {
    const n = Number(val || 0);
    if (!Number.isFinite(n) || n === 0) return '';
    return String(Number(n.toFixed(4)));
  }

  function recalcEditTotal(nextItems: DocumentItemInput[], nextDiscStr: string) {
    if (nextItems.length === 0) return;
    const sub = nextItems.reduce((acc, it) => {
      const q = parseFloat(String(it.quantity)) || 0;
      const p = parseFloat(String(it.unit_price)) || 0;
      const d = parseFloat(String(it.discount_rate)) || 0;
      return acc + Math.round(q * p * (1 - d / 100) * 100) / 100;
    }, 0);
    const disc = parseFloat(nextDiscStr || '0') || 0;
    setEditTotalAmount(Math.max(0, sub - disc).toFixed(2));
  }

  function openEditMetaDrawer() {
    if (!selectedDoc) return;
    setEditIssueDate(selectedDoc.issue_date);
    setEditDueDate(selectedDoc.due_date || '');
    setEditTargetCompletionDate(selectedDoc.target_completion_date || '');
    setEditStatus(selectedDoc.status);
    setEditReference(selectedDoc.reference || '');
    setEditDiscountAmount(selectedDoc.discount_amount || '0.00');
    setEditDiscountLabel(selectedDoc.discount_label || '');
    setEditTermsConditions(selectedDoc.terms_conditions || '');
    setEditPreparedFor(
      selectedDoc.prepared_for ||
        (selectedDoc.doc_type === 'Quotation'
          ? buildDefaultPreparedForText(clientMap.get(selectedDoc.client_id))
          : ''),
    );
    setEditPreparedBy(
      selectedDoc.prepared_by ||
        (selectedDoc.doc_type === 'Quotation'
          ? buildDefaultPreparedByText(companyProfile)
          : ''),
    );
    setEditTotalAmount(selectedDoc.total_amount);
    setEditItems(
      (selectedDoc.items || []).map((it) => ({
        item_code: it.item_code || '',
        description: it.description,
        quantity: String(it.quantity ?? '1.00'),
        unit: it.unit || 'lot',
        unit_price: String(it.unit_price || '0.00'),
        discount_rate: String(it.discount_rate || '0.00'),
      })),
    );
    setEditNotes(selectedDoc.notes || '');
    setEditAppendixTitle(selectedDoc.appendix_title || '');
    setEditAppendixImageData(selectedDoc.appendix_image_data || null);
    setEditClearAppendix(false);
    setEditTableMode(
      selectedDoc.manday_table_mode
        ? 'manday'
        : selectedDoc.hide_qty_price
          ? 'simplified'
          : 'standard',
    );
    setEditMetaDrawerOpen(true);
  }

  async function handleSaveDocMeta(e?: React.FormEvent) {
    if (e) e.preventDefault();
    if (!selectedDoc || savingDoc) return;
    setSavingDoc(true);
    try {
      const cleanedEditItems = editItems.filter((it) => it.description.trim().length > 0);
      const updated = await updateDocumentMetadata(selectedDoc.id, {
        issue_date: editIssueDate,
        due_date: editDueDate.trim() || null,
        target_completion_date: editTargetCompletionDate.trim() || null,
        status: editStatus,
        reference: editReference.trim() || null,
        discount_amount: editDiscountAmount || '0.00',
        discount_label: editDiscountLabel.trim() || null,
        terms_conditions: editTermsConditions.trim() || null,
        prepared_for: selectedDoc.doc_type === 'Quotation' ? editPreparedFor.trim() || null : null,
        prepared_by: selectedDoc.doc_type === 'Quotation' ? editPreparedBy.trim() || null : null,
        total_amount: editTotalAmount || '0.00',
        items: cleanedEditItems,
        notes: editNotes.trim() || null,
        appendix_title: editAppendixTitle.trim() || null,
        appendix_image_data: editAppendixImageData,
        clear_appendix: editClearAppendix,
        hide_qty_price: editTableMode === 'simplified',
        manday_table_mode: editTableMode === 'manday',
      });
      setEditMetaDrawerOpen(false);
      await reloadData(updated.id);
      onToast(t('toastUpdated'));
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    } finally {
      setSavingDoc(false);
    }
  }

  async function handleCreateRevision() {
    if (!selectedDoc || creatingRevision) return;
    setCreatingRevision(true);
    try {
      const rev = await createDocumentRevision(selectedDoc.id);
      await reloadData(rev.id);
      onToast(t('toastRevision'));
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    } finally {
      setCreatingRevision(false);
    }
  }

  async function handleConvertToInvoice() {
    if (!selectedDoc || convertingInvoice) return;
    setConvertingInvoice(true);
    try {
      const inv = await convertQuotationToInvoice(selectedDoc.id);
      await syncDocToMandayQuota(inv, true);
      await reloadData(inv.id);
      onToast(t('toastConverted'));
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    } finally {
      setConvertingInvoice(false);
    }
  }

  function openPaymentDrawer() {
    if (!selectedDoc) return;
    setEditingPaymentId(null);
    const due = Math.max(0, parseFloat(selectedDoc.total_amount) - parseFloat(selectedDoc.paid_amount));
    const amtStr = (due > 0 ? due : parseFloat(selectedDoc.total_amount) || 0).toFixed(2);
    setPayDate(new Date().toISOString().slice(0, 10));
    setPayAmount(amtStr);
    setPayBankCharge('0.00');
    setPayNetAmount(amtStr);
    setPayMethod('bank_transfer');
    setPayRef('');
    setPayNotes('');
    setPayProofFile(null);
    setPayFormError(null);
    setPayDrawerOpen(true);
  }

  function openEditPaymentDrawer(pmt: Payment) {
    setEditingPaymentId(pmt.id);
    const gross = parseFloat(pmt.amount || '0') || 0;
    const fee = parseFloat(pmt.bank_charge || '0') || 0;
    const rawNet = parseFloat(pmt.net_amount || '0') || 0;
    const net = rawNet > 0 ? rawNet : Math.max(0, gross - fee);
    setPayDate(pmt.payment_date);
    setPayAmount(gross.toFixed(2));
    setPayBankCharge(fee.toFixed(2));
    setPayNetAmount(net.toFixed(2));
    const legacyMethodMap: Record<string, string> = {
      'Bank Transfer': 'bank_transfer',
      'TT Bank Transfer': 'wire_transfer',
      'FPS': 'instant_payment',
      'Instant Payment': 'instant_payment',
      'Cheque': 'cheque',
      'PayPal': 'paypal',
      'Bank Transfer / Cheque': 'bank_or_cheque',
    };
    setPayMethod(
      legacyMethodMap[pmt.payment_method] || pmt.payment_method || 'bank_transfer',
    );
    setPayRef(pmt.reference_no || '');
    setPayNotes(pmt.notes || '');
    setPayProofFile(null);
    setPayFormError(null);
    setPayDrawerOpen(true);
  }

  async function handleRecordPayment(e?: React.FormEvent) {
    if (e) e.preventDefault();
    if (!selectedDoc) return;
    if (!payDate.trim() || !payAmount.trim() || Number(payAmount) <= 0) {
      const msg = t('common:validation.fieldRequired', { field: t('fieldPayAmount', { currency: selectedDoc.currency }) });
      setPayFormError(msg);
      onToast(msg);
      return;
    }
    if (savingPayment) return;
    setPayFormError(null);
    setSavingPayment(true);
    try {
      if (editingPaymentId !== null) {
        await updateDocumentPayment(editingPaymentId, {
          payment_date: payDate,
          amount: payAmount,
          bank_charge: payBankCharge || '0.00',
          net_amount: payNetAmount || payAmount,
          payment_method: payMethod,
          reference_no: payRef.trim() || null,
          notes: payNotes.trim() || null,
        });
        if (payProofFile) {
          const staged = await stageAttachmentFile(payProofFile);
          await commitAttachment({
            client_id: selectedDoc.client_id,
            staging_token: staged.staging_token,
            category: 'PaymentProof',
            attachment_type: 'scanned_cheque',
            notes: `Payment proof for ${selectedDoc.doc_number}${payRef ? ` (${payRef})` : ''} · ${payDate}`,
          });
        }
        setPayDrawerOpen(false);
        setEditingPaymentId(null);
        setPayProofFile(null);
        const updatedPmts = await fetchDocumentPayments(selectedDoc.id);
        setDocPayments(updatedPmts);
        await reloadData(selectedDoc.id);
        onToast(t('toastPaymentUpdated'));
        return;
      }

      const res = await recordDocumentPayment(selectedDoc.id, {
        payment_date: payDate,
        amount: payAmount,
        bank_charge: payBankCharge || '0.00',
        net_amount: payNetAmount || payAmount,
        payment_method: payMethod,
        reference_no: payRef.trim() || null,
        generate_receipt: genReceipt,
        notes: payNotes.trim() || null,
      });
      if (payProofFile) {
        const staged = await stageAttachmentFile(payProofFile);
        await commitAttachment({
          client_id: selectedDoc.client_id,
          staging_token: staged.staging_token,
          category: 'PaymentProof',
          attachment_type: 'scanned_cheque',
          notes: `Payment proof for ${selectedDoc.doc_number}${payRef ? ` (${payRef})` : ''} · ${payDate}`,
        });
      }
      setPayDrawerOpen(false);
      setPayProofFile(null);
      await syncDocToMandayQuota(res.invoice, true);
      await reloadData(res.receipt ? res.receipt.id : res.invoice.id);
      onToast(t('toastPaid'));
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    } finally {
      setSavingPayment(false);
    }
  }

  async function handleCompilePdf() {
    if (!selectedDoc || compilingPdf || draftingOutlook) return;
    setCompilingPdf(true);
    try {
      const artifact = await compileDocumentFiles(selectedDoc.id);
      setCompiledInfo(artifact);
      await reloadData(selectedDoc.id);
      onToast(t('toastCompiled'));
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    } finally {
      setCompilingPdf(false);
    }
  }

  async function handleConfirmDelete() {
    if (!deleteTargetDoc) return;
    const deletedDocNo = deleteTargetDoc.doc_number;
    try {
      const res = await deleteDocument(deleteTargetDoc.id);
      setDeleteTargetDoc(null);
      if (res.restored_document) {
        await reloadData(res.restored_document.id);
        onToast(
          t('toastDeletedAndRestored', {
            docNo: deletedDocNo,
            restoredNo: res.restored_document.doc_number,
          })
        );
      } else {
        await reloadData(null);
        onToast(t('toastDeleted', { docNo: deletedDocNo }));
      }
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    }
  }

  const columns: DenseTableColumn<Document>[] = [
    {
      key: 'doc_number',
      header: t('colDocNo'),
      sortable: true,
      sortValue: (d) => d.doc_number,
      render: (d) => {
        const isSelected = selectedDoc?.id === d.id;
        return (
          <span
            className={`inline-flex items-center gap-1.5 whitespace-nowrap font-mono ${
              isSelected ? 'font-bold text-blue-700' : 'font-semibold text-blue-600'
            }`}
          >
            {isSelected && <span className="h-1.5 w-1.5 rounded-full bg-blue-600" />}
            <span>{d.doc_number}</span>
          </span>
        );
      },
    },
    {
      key: 'client',
      header: t('colClient'),
      sortable: true,
      sortValue: (d) => clientMap.get(d.client_id)?.company_name || `Client #${d.client_id}`,
      render: (d) => {
        const cName = clientMap.get(d.client_id)?.company_name || `Client #${d.client_id}`;
        return (
          <div className="flex max-w-[145px] items-center gap-2 xl:max-w-[205px]" title={cName}>
            <CompanyAvatar name={cName} />
            <span className="truncate font-medium text-slate-900">{cName}</span>
          </div>
        );
      },
    },
    {
      key: 'doc_type',
      header: t('colType'),
      sortable: true,
      sortValue: (d) => d.doc_type,
      render: (d) => <span className="whitespace-nowrap text-slate-600">{d.doc_type}</span>,
    },
    {
      key: 'issue_date',
      header: t('colIssueDate'),
      sortable: true,
      sortValue: (d) => d.issue_date,
      render: (d) => (
        <span className="whitespace-nowrap">
          <DateDisplay date={d.issue_date} />
        </span>
      ),
    },
    {
      key: 'total_amount',
      header: t('colTotal'),
      align: 'right',
      sortable: true,
      sortValue: (d) => Number(d.total_amount || 0),
      render: (d) => (
        <span className="whitespace-nowrap">
          <CurrencyDisplay amount={d.total_amount} currency={d.currency} className="font-semibold" />
        </span>
      ),
    },
    {
      key: 'status',
      header: t('colStatus'),
      sortable: true,
      sortValue: (d) => d.status,
      render: (d) => (
        <span className="inline-flex whitespace-nowrap">
          <StatusBadge status={d.status} />
        </span>
      ),
    },
  ];

  const selectedClientObj = selectedDoc ? clientMap.get(selectedDoc.client_id) : undefined;

  return (
    <div className="w-full space-y-4" data-testid="documents-view">
      <div className="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
        <div>
          <h2 className="text-lg font-semibold tracking-tight text-slate-900" data-testid="documents-heading">
            {t('title')}
          </h2>
          <p className="text-xs text-slate-600">{t('subtitle')}</p>
        </div>
        <ActionTooltip content={t('tooltipNewDoc')} align="right" side="bottom">
          <button
            type="button"
            data-testid="new-doc-btn"
            onClick={openNewDocDrawer}
            className="inline-flex items-center gap-1.5 rounded-md bg-blue-600 px-3.5 py-2 text-xs font-medium text-white shadow-sm hover:bg-blue-700"
          >
            <Plus className="h-3.5 w-3.5" />
            <span>{t('newDocBtn')}</span>
          </button>
        </ActionTooltip>
      </div>

      <div className="flex flex-wrap items-center justify-between gap-3">
        <FilterTabs
          testIdPrefix="doc-filter"
          activeTab={filterType}
          onChange={(id) => setFilterType(id as 'all' | 'Quotation' | 'Invoice' | 'Receipt')}
          tabs={[
            { id: 'all', label: t('filterAll'), count: baseVisibleDocs.length },
            {
              id: 'Quotation',
              label: t('docTypeQuotation'),
              count: baseVisibleDocs.filter((d) => d.doc_type === 'Quotation').length,
            },
            {
              id: 'Invoice',
              label: t('docTypeInvoice'),
              count: baseVisibleDocs.filter((d) => d.doc_type === 'Invoice').length,
            },
            {
              id: 'Receipt',
              label: t('docTypeReceipt'),
              count: baseVisibleDocs.filter((d) => d.doc_type === 'Receipt').length,
            },
          ]}
        />

        <div className="flex flex-wrap items-center gap-2">
          <div className="relative">
            <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-slate-400" />
            <input
              type="text"
              data-testid="documents-search-input"
              value={docSearch}
              onChange={(e) => setDocSearch(e.target.value)}
              placeholder={t('searchPlaceholder')}
              className="w-52 rounded-md border border-slate-200 bg-white py-1.5 pl-8 pr-2.5 text-xs text-slate-800 shadow-sm focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500"
            />
          </div>
          <select
            data-testid="documents-status-filter"
            value={statusFilter}
            onChange={(e) => setStatusFilter(e.target.value)}
            className="rounded-md border border-slate-200 bg-white px-2.5 py-1.5 text-xs font-medium text-slate-700 shadow-sm focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500"
          >
            <option value="all">{t('filterAllStatuses')}</option>
            <option value="Paid">{t('common:status.Paid')}</option>
            <option value="Accepted">{t('common:status.Accepted')}</option>
            <option value="Sent">{t('common:status.Sent')}</option>
            <option value="Superseded">{t('common:status.Superseded')}</option>
            <option value="Declined">{t('common:status.Declined')}</option>
            <option value="Void">{t('common:status.Void')}</option>
            <option value="Draft">{t('common:status.Draft')}</option>
          </select>
          <label className="inline-flex cursor-pointer select-none items-center gap-1.5 rounded-md border border-slate-200 bg-white px-2.5 py-1.5 text-xs font-medium text-slate-700 shadow-sm hover:bg-slate-50">
            <input
              type="checkbox"
              checked={hideSuperseded}
              onChange={(e) => setHideSuperseded(e.target.checked)}
              className="h-3.5 w-3.5 rounded border-slate-300 text-blue-600 focus:ring-blue-500"
              data-testid="hide-superseded-toggle"
            />
            <span>{t('hideSuperseded')}</span>
          </label>
        </div>
      </div>

      <ResizableSplitPane
        storageKey="documents_studio"
        defaultLeftPct={52}
        minLeftPct={32}
        maxLeftPct={72}
        testId="documents-split-pane"
        left={
          <div className="space-y-2">
            <div className="flex items-center justify-between gap-2 rounded-lg border border-slate-200/80 bg-white px-3 py-2 shadow-sm">
              <div className="flex items-center gap-2">
                <label
                  htmlFor="documents-year-filter"
                  className="text-xs font-medium text-slate-600"
                >
                  {t('filterYearLabel')}
                </label>
                <select
                  id="documents-year-filter"
                  data-testid="documents-year-filter"
                  value={yearFilter}
                  onChange={(e) => setYearFilter(e.target.value)}
                  className="rounded-md border border-slate-200 bg-slate-50 px-2.5 py-1 text-xs font-medium text-slate-700 focus:border-blue-500 focus:bg-white focus:outline-none focus:ring-1 focus:ring-blue-500"
                >
                  <option value="all">{t('filterAllYears')}</option>
                  {availableYears.map((yr) => (
                    <option key={yr} value={yr}>
                      {yr}
                    </option>
                  ))}
                </select>
              </div>
              <span className="font-mono text-xs text-slate-500 tabular-nums">
                {t('showingCount', { count: filteredDocs.length })}
              </span>
            </div>
            <DenseTable
              testId="documents-table"
              rows={filteredDocs}
              columns={columns}
              rowKey={(d) => d.id}
              selectedRowKey={selectedDoc?.id ?? null}
              defaultSortKey="doc_number"
              defaultSortDir="desc"
              onRowClick={(d) => setSelectedDoc(d)}
            />
          </div>
        }
        right={
          <div className="space-y-4">
          {selectedDoc ? (
            <>
              <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-slate-200/80 bg-white p-3 shadow-sm">
                <div className="flex flex-wrap items-center gap-2">
                  <div className="group relative">
                    <button
                      type="button"
                      data-testid="doc-create-revision-btn"
                      disabled={Boolean(selectedDoc.is_locked) || creatingRevision}
                      title={t('tooltipCreateRevision')}
                      onClick={handleCreateRevision}
                      className="inline-flex items-center gap-1.5 rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-800 hover:bg-slate-100 disabled:cursor-not-allowed disabled:opacity-60"
                    >
                      {creatingRevision ? (
                        <Loader2 className="h-3.5 w-3.5 animate-spin text-blue-600" />
                      ) : (
                        <GitBranch className="h-3.5 w-3.5 text-blue-600" />
                      )}
                      <span>{creatingRevision ? t('btnCreatingRevision') : t('btnCreateRevision')}</span>
                    </button>
                    <div className="pointer-events-none absolute bottom-full left-0 z-30 mb-2 hidden w-64 rounded-md bg-slate-900 px-2.5 py-1.5 text-[11px] font-normal leading-relaxed text-white shadow-lg group-hover:block">
                      {t('tooltipCreateRevision')}
                    </div>
                  </div>

                  {selectedDoc?.doc_type === 'Quotation' && (
                    <div className="group relative">
                      <button
                        type="button"
                        data-testid="doc-convert-invoice-btn"
                        disabled={convertingInvoice}
                        title={t('tooltipConvertInvoice')}
                        onClick={handleConvertToInvoice}
                        className="inline-flex items-center gap-1.5 rounded-md bg-blue-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-blue-700 disabled:cursor-not-allowed disabled:opacity-70"
                      >
                        {convertingInvoice ? (
                          <Loader2 className="h-3.5 w-3.5 animate-spin" />
                        ) : (
                          <ArrowRightLeft className="h-3.5 w-3.5" />
                        )}
                        <span>{convertingInvoice ? t('btnConvertingInvoice') : t('btnConvertInvoice')}</span>
                      </button>
                      <div className="pointer-events-none absolute bottom-full left-0 z-30 mb-2 hidden w-64 rounded-md bg-slate-900 px-2.5 py-1.5 text-[11px] font-normal leading-relaxed text-white shadow-lg group-hover:block">
                        {t('tooltipConvertInvoice')}
                      </div>
                    </div>
                  )}

                  {selectedDoc.doc_type === 'Invoice' && selectedDoc.status !== 'Paid' && (
                    <div className="group relative">
                      <button
                        type="button"
                        data-testid="doc-record-payment-btn"
                        title={t('tooltipRecordPayment')}
                        onClick={openPaymentDrawer}
                        className="inline-flex items-center gap-1.5 rounded-md bg-emerald-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-emerald-700"
                      >
                        <CreditCard className="h-3.5 w-3.5" />
                        <span>{t('btnRecordPayment')}</span>
                      </button>
                      <div className="pointer-events-none absolute bottom-full left-0 z-30 mb-2 hidden w-64 rounded-md bg-slate-900 px-2.5 py-1.5 text-[11px] font-normal leading-relaxed text-white shadow-lg group-hover:block">
                        {t('tooltipRecordPayment')}
                      </div>
                    </div>
                  )}

                  {selectedDoc.doc_type === 'Invoice' && selectedDocMandayInfo && (
                    selectedDocLinkedPkg ? (
                      <span
                        data-testid="doc-manday-linked-badge"
                        className="inline-flex items-center gap-1 rounded-md border border-emerald-200 bg-emerald-50 px-2.5 py-1.5 text-xs font-medium text-emerald-800"
                      >
                        <CheckCircle2 className="h-3.5 w-3.5 text-emerald-600" />
                        <span>
                          {t('badgeMandayLinked')} ({Number(selectedDocLinkedPkg.purchased_days).toFixed(2)}d)
                        </span>
                      </span>
                    ) : (
                      <div className="group relative">
                        <button
                          type="button"
                          data-testid="doc-sync-manday-btn"
                          title={t('tooltipSyncMandayQuota')}
                          onClick={() => void syncDocToMandayQuota(selectedDoc, false)}
                          className="inline-flex items-center gap-1.5 rounded-md border border-blue-200 bg-blue-50 px-3 py-1.5 text-xs font-medium text-blue-700 hover:bg-blue-100"
                        >
                          <Clock className="h-3.5 w-3.5 text-blue-600" />
                          <span>{t('btnSyncMandayQuota')}</span>
                        </button>
                        <div className="pointer-events-none absolute bottom-full left-0 z-30 mb-2 hidden w-64 rounded-md bg-slate-900 px-2.5 py-1.5 text-[11px] font-normal leading-relaxed text-white shadow-lg group-hover:block">
                          {t('tooltipSyncMandayQuota')}
                        </div>
                      </div>
                    )
                  )}

                  {selectedDoc.doc_type === 'Invoice' &&
                    selectedDoc.status !== 'Paid' &&
                    selectedDoc.status !== 'Void' &&
                    selectedDoc.status !== 'Superseded' &&
                    clientAvailableCredits.length > 0 && (
                      <div className="flex flex-wrap items-center gap-1.5 rounded-md border border-emerald-200 bg-emerald-50/70 px-2.5 py-1">
                        <span className="text-[11px] font-semibold text-emerald-900">
                          {t('creditsAvailableTitle')}:
                        </span>
                        {clientAvailableCredits.map((cr) => (
                          <button
                            key={cr.id}
                            type="button"
                            onClick={async () => {
                              try {
                                await applyOtherIncomeCreditsToInvoice(selectedDoc.id, [cr.id]);
                                onToast(
                                  t('creditAppliedToast', {
                                    channel: t(`otherIncome:channels.${cr.channel}`, {
                                      defaultValue: cr.channel,
                                    }),
                                    amount: `${cr.settlement_currency} ${Number(cr.net_settled_amount).toFixed(2)}`,
                                    docNo: selectedDoc.doc_number,
                                  }),
                                );
                                await reloadData(selectedDoc.id);
                              } catch (err) {
                                onToast(err instanceof Error ? err.message : String(err));
                              }
                            }}
                            className="inline-flex items-center gap-1 rounded border border-emerald-300 bg-white px-2 py-0.5 text-[11px] font-medium text-emerald-800 hover:bg-emerald-100"
                          >
                            <span>
                              + {t('applyCreditBtn')}:{' '}
                              {t(`otherIncome:channels.${cr.channel}`, {
                                defaultValue: cr.channel,
                              })}{' '}
                              ({cr.settlement_currency}{' '}
                              {Number(cr.net_settled_amount).toFixed(2)})
                            </span>
                          </button>
                        ))}
                      </div>
                    )}

                  <div className="group relative">
                    <button
                      type="button"
                      data-testid="doc-compile-pdf-btn"
                      disabled={Boolean(selectedDoc.is_locked) || compilingPdf || draftingOutlook}
                      title={
                        selectedDoc.is_locked
                          ? t('tooltipHistoricalLocked')
                          : t('tooltipCompilePdf')
                      }
                      onClick={handleCompilePdf}
                      className={`inline-flex items-center gap-1.5 rounded-md border px-3 py-1.5 text-xs font-medium disabled:cursor-not-allowed disabled:opacity-60 ${
                        compilingPdf
                          ? 'border-blue-300 bg-blue-50 text-blue-700'
                          : 'border-slate-300 bg-white text-slate-800 hover:bg-slate-100 disabled:hover:bg-white'
                      }`}
                    >
                      {compilingPdf ? (
                        <Loader2 className="h-3.5 w-3.5 animate-spin text-blue-600" />
                      ) : (
                        <FileOutput className="h-3.5 w-3.5 text-slate-700" />
                      )}
                      <span>{compilingPdf ? t('btnCompilingPdf') : t('btnCompilePdf')}</span>
                    </button>
                    <div className="pointer-events-none absolute bottom-full left-0 z-30 mb-2 hidden w-64 rounded-md bg-slate-900 px-2.5 py-1.5 text-[11px] font-normal leading-relaxed text-white shadow-lg group-hover:block">
                      {selectedDoc.is_locked
                        ? t('tooltipHistoricalLocked')
                        : t('tooltipCompilePdf')}
                    </div>
                  </div>

                  <div className="group relative">
                    <button
                      type="button"
                      data-testid="doc-draft-outlook-btn"
                      disabled={draftingOutlook || compilingPdf}
                      onClick={async () => {
                        if (draftingOutlook || compilingPdf) return;
                        setDraftingOutlook(true);
                        try {
                          const res = await draftOutlookEmail({ document_id: selectedDoc.id });
                          onToast(res.message);
                        } catch (err) {
                          onToast(err instanceof Error ? err.message : String(err));
                        } finally {
                          setDraftingOutlook(false);
                        }
                      }}
                      className={`inline-flex items-center gap-1.5 rounded-md border px-3 py-1.5 text-xs font-medium disabled:cursor-not-allowed disabled:opacity-60 ${
                        draftingOutlook
                          ? 'border-blue-300 bg-blue-50 text-blue-700'
                          : 'border-slate-300 bg-white text-slate-800 hover:bg-slate-100'
                      }`}
                    >
                      {draftingOutlook ? (
                        <Loader2 className="h-3.5 w-3.5 animate-spin text-blue-600" />
                      ) : (
                        <Mail className="h-3.5 w-3.5 text-blue-600" />
                      )}
                      <span>{draftingOutlook ? t('btnDraftingOutlook') : t('btnDraftOutlook')}</span>
                    </button>
                    <div className="pointer-events-none absolute bottom-full left-0 z-30 mb-2 hidden w-64 rounded-md bg-slate-900 px-2.5 py-1.5 text-[11px] font-normal leading-relaxed text-white shadow-lg group-hover:block">
                      {t('tooltipDraftOutlook')}
                    </div>
                  </div>

                  <div className="group relative">
                    <button
                      type="button"
                      data-testid="doc-edit-meta-btn"
                      disabled={Boolean(selectedDoc.is_locked)}
                      title={
                        selectedDoc.is_locked
                          ? t('tooltipHistoricalLocked')
                          : t('tooltipEditDocMeta')
                      }
                      onClick={openEditMetaDrawer}
                      className="inline-flex items-center gap-1.5 rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-800 hover:bg-slate-100 disabled:cursor-not-allowed disabled:opacity-50 disabled:hover:bg-white"
                    >
                      <Pencil className="h-3.5 w-3.5 text-blue-600" />
                      <span>{t('btnEditDocMeta')}</span>
                    </button>
                    <div className="pointer-events-none absolute bottom-full left-0 z-30 mb-2 hidden w-64 rounded-md bg-slate-900 px-2.5 py-1.5 text-[11px] font-normal leading-relaxed text-white shadow-lg group-hover:block">
                      {selectedDoc.is_locked
                        ? t('tooltipHistoricalLocked')
                        : t('tooltipEditDocMeta')}
                    </div>
                  </div>
                </div>

                <div className="group relative">
                  <button
                    type="button"
                    data-testid="doc-delete-btn"
                    title={t('tooltipDeleteDoc')}
                    onClick={() => setDeleteTargetDoc(selectedDoc)}
                    className="inline-flex items-center gap-1.5 rounded-md border border-rose-200 bg-rose-50/70 px-3 py-1.5 text-xs font-medium text-rose-700 hover:bg-rose-100"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                    <span>{t('btnDeleteDoc')}</span>
                  </button>
                  <div className="pointer-events-none absolute bottom-full right-0 z-30 mb-2 hidden w-64 rounded-md bg-slate-900 px-2.5 py-1.5 text-[11px] font-normal leading-relaxed text-white shadow-lg group-hover:block">
                    {t('tooltipDeleteDoc')}
                  </div>
                </div>
              </div>

              {(compilingPdf || draftingOutlook) && (
                <div
                  data-testid="doc-compiling-progress-banner"
                  role="status"
                  aria-live="polite"
                  className="flex items-center gap-3 rounded-lg border border-blue-200 border-l-4 border-l-blue-600 bg-blue-50/90 px-4 py-3 text-xs text-blue-950 shadow-sm"
                >
                  <Loader2 className="h-4 w-4 shrink-0 animate-spin text-blue-600" />
                  <div>
                    <div className="font-semibold">
                      {draftingOutlook
                        ? t('draftingOutlookProgressTitle', { docNo: selectedDoc.doc_number })
                        : t('compilingProgressTitle', { docNo: selectedDoc.doc_number })}
                    </div>
                    <div className="mt-0.5 text-[11px] text-blue-800">{t('compilingProgressHint')}</div>
                  </div>
                </div>
              )}

              {deleteTargetDoc && (
                <div
                  data-testid="doc-delete-confirm-banner"
                  className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-rose-200 border-l-4 border-l-rose-600 bg-rose-50 p-3 text-xs text-rose-900 shadow-sm"
                >
                  <div>
                    <div className="font-semibold">
                      {t('confirmDeletePrompt', { docNo: deleteTargetDoc.doc_number })}
                    </div>
                    {lineage.length > 1 && (
                      <div className="mt-0.5 text-[11px] text-rose-700">
                        {t('confirmDeleteRestoreHint')}
                      </div>
                    )}
                  </div>
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      onClick={() => setDeleteTargetDoc(null)}
                      className="rounded-md border border-slate-300 bg-white px-2.5 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50"
                    >
                      {t('cancelBtn')}
                    </button>
                    <button
                      type="button"
                      data-testid="doc-confirm-delete-btn"
                      onClick={handleConfirmDelete}
                      className="inline-flex items-center gap-1 rounded-md bg-rose-600 px-3 py-1 text-xs font-medium text-white hover:bg-rose-700"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                      <span>{t('confirmDeleteBtn')}</span>
                    </button>
                  </div>
                </div>
              )}

              {/* Interactive Revision Lineage Timeline */}
              {lineage.length > 0 && (
                <div
                  className="rounded-lg border border-slate-200/80 bg-white p-4 shadow-sm"
                  data-testid="revision-lineage-panel"
                >
                  <div className="text-xs font-semibold text-slate-900">{t('revisionTimelineTitle')}</div>
                  <div className="mt-2.5 space-y-2">
                    {lineage.map((rev) => (
                      <div
                        key={rev.id}
                        className={`flex w-full items-center justify-between rounded-md border px-3 py-2 text-xs ${
                          rev.id === selectedDoc.id
                            ? 'border-blue-500 bg-blue-50/60'
                            : 'border-slate-200 bg-slate-50 hover:bg-slate-100'
                        }`}
                      >
                        <button
                          type="button"
                          data-testid={`lineage-node-${rev.doc_number}`}
                          onClick={() => setSelectedDoc(rev)}
                          className="flex flex-1 items-center justify-between text-left"
                        >
                          <div className="flex items-center gap-2">
                            <span className="font-mono font-semibold text-slate-900">{rev.doc_number}</span>
                            <DateDisplay date={rev.issue_date} />
                          </div>
                          <div className="flex items-center gap-2 pr-2">
                            <CurrencyDisplay amount={rev.total_amount} currency={rev.currency} />
                            <StatusBadge status={rev.status} />
                          </div>
                        </button>
                        <button
                          type="button"
                          data-testid={`lineage-delete-${rev.doc_number}`}
                          title={t('tooltipDeleteDoc')}
                          onClick={(e) => {
                            e.stopPropagation();
                            setDeleteTargetDoc(rev);
                          }}
                          className="ml-1 rounded p-1 text-slate-400 hover:bg-rose-100 hover:text-rose-600"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </button>
                      </div>
                    ))}
                  </div>
                </div>
              )}

              {/* Realistic A4 Paper-Sheet Preview */}
              <div
                className="rounded-lg border border-slate-300 bg-white p-6 shadow-sm"
                data-testid="a4-preview-sheet"
              >
                <div className="flex items-start justify-between border-b border-slate-200 pb-4">
                  <div className="flex items-start gap-3">
                    {companyProfile?.logo_path && (
                      <img
                        src={getCompanyLogoUrl()}
                        alt={companyProfile.company_name_en}
                        className="mt-0.5 max-h-12 max-w-[110px] object-contain"
                      />
                    )}
                    <div>
                      <div className="text-xs font-semibold uppercase tracking-wider text-blue-600">
                        {selectedDoc.doc_type}
                      </div>
                      <div className="mt-1 font-mono text-lg font-bold text-slate-900" data-testid="a4-doc-number">
                        {selectedDoc.doc_number}
                      </div>
                      <div className="mt-1 font-mono text-xs text-slate-500 tabular-nums">
                        {formatDocDateStr(selectedDoc.issue_date)}
                        {selectedDoc.due_date && (
                          <span className="ml-2 text-slate-400">
                            · {t('fieldDueDate')}: {formatDocDateStr(selectedDoc.due_date)}
                          </span>
                        )}
                      </div>
                    </div>
                  </div>
                  <div className="text-right text-xs">
                    <div className="font-semibold text-slate-900">
                      {companyProfile?.company_name_en || 'Company Name'}
                    </div>
                    <div className="text-slate-500">
                      {companyProfile?.email || ''}
                    </div>
                    <div className="mt-1">
                      <StatusBadge status={selectedDoc.status} testId="a4-doc-status" />
                    </div>
                  </div>
                </div>

                {selectedDoc.doc_type === 'Quotation' &&
                (selectedDoc.prepared_for ||
                  selectedDoc.prepared_by ||
                  companyProfile?.prepared_by_name) ? (
                  <div className="mt-4 grid grid-cols-2 gap-4 text-xs">
                    <div>
                      <div className="font-medium text-slate-500">{t('a4PreparedForLabel')}</div>
                      {renderContactBlockLines(
                        selectedDoc.prepared_for || buildDefaultPreparedForText(selectedClientObj),
                      )}
                    </div>
                    <div>
                      <div className="font-medium text-slate-500">{t('a4PreparedByLabel')}</div>
                      {renderContactBlockLines(
                        selectedDoc.prepared_by || buildDefaultPreparedByText(companyProfile),
                      )}
                      {selectedDoc.reference && (
                        <div className="mt-1.5 font-mono text-[11px] text-slate-600">
                          {t('fieldReference')}: {selectedDoc.reference}
                        </div>
                      )}
                    </div>
                  </div>
                ) : (
                  <div className="mt-4 grid grid-cols-2 gap-4 text-xs">
                    <div>
                      <div className="font-medium text-slate-500">{t('a4BillToLabel')}</div>
                      {selectedClientObj?.contact_person && (
                        <div className="mt-1 font-semibold text-slate-900">
                          {selectedClientObj.contact_person}
                        </div>
                      )}
                      {selectedClientObj?.billing_address && (
                        <div className="text-slate-600">{selectedClientObj.billing_address}</div>
                      )}
                      <div className={selectedClientObj?.contact_person ? 'text-slate-700' : 'mt-1 font-semibold text-slate-900'}>
                        {selectedClientObj?.company_name || `Client #${selectedDoc.client_id}`}
                      </div>
                      {selectedClientObj?.phone && (
                        <div className="text-slate-500">Phone: {selectedClientObj.phone}</div>
                      )}
                      {selectedClientObj?.email && (
                        <div className="text-slate-500">Email: {selectedClientObj.email}</div>
                      )}
                    </div>
                    <div className="text-right">
                      <div className="font-medium text-slate-500">{t('fieldReference')}</div>
                      <div className="mt-1 whitespace-pre-line font-mono text-slate-800">{selectedDoc.reference || '—'}</div>
                      {selectedDoc.doc_type === 'Invoice' && (
                        <div
                          data-testid="a4-amount-due-box"
                          className="mt-2 inline-block rounded-md border-2 border-slate-800 bg-slate-50 px-3 py-1.5 text-center"
                        >
                          <div className="text-xs font-bold uppercase tracking-wide text-slate-800">
                            {t('a4AmountDueLabel')}:
                          </div>
                          <div className="mt-0.5 font-mono text-base font-extrabold tabular-nums text-slate-900">
                            ${(() => {
                              const formatted = Number(selectedDoc.total_amount || 0).toLocaleString('en-US', {
                                minimumFractionDigits: 2,
                                maximumFractionDigits: 2,
                              });
                              return docAmountDecimalMode === 'trim_zero' && formatted.endsWith('.00')
                                ? formatted.slice(0, -3)
                                : formatted;
                            })()}{' '}
                            {selectedDoc.currency === 'MANDAY' ? 'MANDAY' : primaryCurrency}
                          </div>
                        </div>
                      )}
                    </div>
                  </div>
                )}

                {(selectedDoc.is_locked || selectedDoc.notes === 'Migrated historical document') && (
                  <div
                    data-testid="imported-doc-banner"
                    className="mt-4 rounded-md border border-blue-200 border-l-4 border-l-blue-600 bg-blue-50/70 px-3 py-2 text-xs text-blue-900"
                  >
                    <div className="font-semibold">{t('importedDocBadge')}</div>
                    <div className="mt-0.5 text-[11px] text-blue-800">{t('importedDocHint')}</div>
                  </div>
                )}

                <table className="mt-5 w-full border-collapse text-left text-xs">
                  <thead>
                    <tr className="border-y border-slate-200 bg-slate-50 text-slate-600">
                      <th className="py-2 pl-2 pr-2 font-medium whitespace-nowrap">{t('colItemCode')}</th>
                      <th className="py-2 pl-2 pr-3 font-medium">{t('colItemDesc')}</th>
                      {!selectedDoc.hide_qty_price && !selectedDoc.manday_table_mode && (
                        <>
                          <th className="px-2 py-2 text-right font-medium whitespace-nowrap">{t('colItemQty')}</th>
                          <th className="px-2 py-2 text-right font-medium whitespace-nowrap">{t('colItemPrice')}</th>
                          <th className="px-2 py-2 text-right font-medium whitespace-nowrap">{t('colItemDiscountPct')}</th>
                        </>
                      )}
                      <th className="py-2 pl-3 pr-2 text-right font-medium whitespace-nowrap">
                        {selectedDoc.manday_table_mode ? t('a4ManDayCol') : t('colTotal')}
                      </th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-100">
                    {selectedDoc.items.map((item, itemIdx) => {
                      const discPct = parseFloat(item.discount_rate || '0') || 0;
                      const qtyNum = parseFloat(item.quantity || '0') || 0;
                      const explicitCode = (item.item_code || '').trim();
                      const tagMatch = !explicitCode
                        ? item.description.trimStart().match(/^\[([^\]]+)\]\s*([\s\S]+)$/)
                        : null;
                      const displayItemCol =
                        explicitCode ||
                        (tagMatch
                          ? tagMatch[1].trim()
                          : selectedDoc.manday_table_mode && qtyNum === 0
                            ? ''
                            : String(itemIdx + 1));
                      const displayDesc = tagMatch ? tagMatch[2] : item.description;
                      return (
                        <tr key={item.id}>
                          <td className="py-2 pl-2 pr-2 align-top font-mono text-[11px] text-slate-600">
                            {displayItemCol}
                          </td>
                          <td className="py-2 pl-2 pr-3 text-slate-900">
                            {renderBoldDescription(displayDesc, Boolean(selectedDoc.manday_table_mode))}
                          </td>
                          {!selectedDoc.hide_qty_price && !selectedDoc.manday_table_mode && (
                            <>
                              <td className="px-2 py-2 text-right font-mono tabular-nums text-slate-700 whitespace-nowrap">
                                {item.quantity} {item.unit}
                              </td>
                              <td className="px-2 py-2 text-right font-mono tabular-nums text-slate-700 whitespace-nowrap">
                                {selectedDoc.currency === 'MANDAY'
                                  ? '—'
                                  : Number(item.unit_price || 0).toLocaleString('en-US', {
                                      minimumFractionDigits: 2,
                                      maximumFractionDigits: 2,
                                    })}
                              </td>
                              <td className="px-2 py-2 text-right font-mono tabular-nums text-slate-400 whitespace-nowrap">
                                {discPct > 0 ? `${discPct.toFixed(0)}%` : ''}
                              </td>
                            </>
                          )}
                          <td className="py-2 pl-3 pr-2 text-right font-mono font-semibold tabular-nums text-slate-900 whitespace-nowrap">
                            {selectedDoc.manday_table_mode
                              ? formatTrimmedManDay(item.quantity)
                              : selectedDoc.currency === 'MANDAY'
                                ? `${item.line_total} ${t('mandayUnitLabel')}`
                                : Number(item.line_total || 0).toLocaleString('en-US', {
                                    minimumFractionDigits: 2,
                                    maximumFractionDigits: 2,
                                  })}
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>

                {selectedDoc.manday_table_mode ? (
                  <div className="mt-4 space-y-1 border-t border-slate-200 pt-3 text-right text-xs">
                    <div className="text-slate-700">
                      {t('a4ManDayTotalDays')}:{' '}
                      <span className="font-mono font-semibold tabular-nums">
                        {formatTrimmedManDay(
                          selectedDoc.items.reduce((acc, it) => acc + (parseFloat(it.quantity || '0') || 0), 0),
                        ) || '0'}
                      </span>
                    </div>
                    <div className="text-slate-600">
                      {t('a4ManDayTotalAmount', { currency: selectedDoc.currency })}:{' '}
                      <CurrencyDisplay amount={selectedDoc.subtotal} currency={selectedDoc.currency} />
                    </div>
                    {parseFloat(selectedDoc.discount_amount || '0') > 0 && (
                      <div className="text-slate-600">
                        {(selectedDoc.discount_label || t('a4DiscountLabel'))}:{' '}
                        -<CurrencyDisplay amount={selectedDoc.discount_amount} currency={selectedDoc.currency} />
                      </div>
                    )}
                    <div className="text-base font-extrabold text-slate-900">
                      {parseFloat(selectedDoc.discount_amount || '0') > 0
                        ? t('a4ManDayAfterDiscount', { currency: selectedDoc.currency })
                        : t('a4ManDayTotalAmount', { currency: selectedDoc.currency })}
                      :{' '}
                      <CurrencyDisplay amount={selectedDoc.total_amount} currency={selectedDoc.currency} />
                    </div>
                  </div>
                ) : (
                  <div className="mt-4 space-y-1 border-t border-slate-200 pt-3 text-right text-xs">
                    <div className="text-slate-600">
                      {t('a4SubtotalLabel')}:{' '}
                      <CurrencyDisplay amount={selectedDoc.subtotal} currency={selectedDoc.currency} />
                    </div>
                    <div className="text-slate-600">
                      {(selectedDoc.discount_label || t('a4DiscountLabel'))}:{' '}
                      <CurrencyDisplay amount={selectedDoc.discount_amount} currency={selectedDoc.currency} />
                    </div>
                    <div className="text-base font-extrabold text-slate-900">
                      {selectedDoc.doc_type === 'Invoice' ? t('a4AmountDueLabel') : t('a4TotalLabel')}:{' '}
                      <CurrencyDisplay amount={selectedDoc.total_amount} currency={selectedDoc.currency} />
                    </div>
                  </div>
                )}

                {(() => {
                  const visibleLines = [selectedDoc.terms_conditions, selectedDoc.notes]
                    .filter(Boolean)
                    .join('\n')
                    .split(/\r?\n/)
                    .map((l) => l.trim())
                    .filter((l) => {
                      if (!l) return false;
                      if (
                        selectedDoc.doc_type !== 'Invoice' &&
                        selectedDoc.doc_type !== 'Receipt'
                      ) {
                        return true;
                      }
                      const lower = l.toLowerCase();
                      if (
                        lower === 'auto-recorded on status paid' ||
                        lower === 'recorded on status paid'
                      ) {
                        return false;
                      }
                      if (selectedDoc.doc_type === 'Invoice') {
                        if (lower.startsWith('generated from recurring schedule:')) {
                          return false;
                        }
                        if (
                          selectedDoc.recurring_schedule_id != null &&
                          lower === 'recurring maintenance & retainer'
                        ) {
                          return false;
                        }
                      }
                      return true;
                    });
                  if (visibleLines.length === 0) return null;
                  return (
                    <div className="mt-4 rounded-md border border-slate-200 bg-slate-50/70 p-3 text-xs">
                      <div className="font-semibold text-slate-800">{t('a4RemarksHeading')}</div>
                      <div className="mt-1 space-y-0.5 text-slate-700">
                        {visibleLines.map((line, i) => {
                          const colonIdx = line.indexOf(':');
                          if (colonIdx > 0 && colonIdx <= 32) {
                            return (
                              <div key={i}>
                                <strong className="font-semibold text-slate-900">{line.slice(0, colonIdx + 1)}</strong>
                                {line.slice(colonIdx + 1)}
                              </div>
                            );
                          }
                          return <div key={i}>{line}</div>;
                        })}
                      </div>
                    </div>
                  );
                })()}

                {selectedDoc.doc_type === 'Invoice' && docPayments.length > 0 && (
                  <div
                    className="mt-4 rounded-lg border border-slate-200 bg-slate-50/70 p-3 text-xs"
                    data-testid="doc-payment-records-panel"
                  >
                    <div className="flex items-center justify-between gap-2 pb-2">
                      <span className="font-semibold text-slate-900">{t('paymentRecordsHeading')}</span>
                      {docPayments.length === 1 && (
                        <button
                          type="button"
                          data-testid={`edit-payment-btn-${docPayments[0].id}`}
                          onClick={() => openEditPaymentDrawer(docPayments[0])}
                          className="inline-flex items-center gap-1 rounded border border-slate-300 bg-white px-2 py-0.5 text-[11px] font-medium text-blue-700 hover:bg-blue-50"
                        >
                          <Pencil className="h-3 w-3 text-blue-600" />
                          <span>{t('editPaymentBtn')}</span>
                        </button>
                      )}
                    </div>
                    <div className="overflow-x-auto">
                      <table className="w-full border-collapse text-left text-xs">
                        <thead>
                          <tr className="border-y border-slate-200 bg-white text-[11px] text-slate-500">
                            <th className="py-1.5 pl-2 pr-2 font-medium whitespace-nowrap">{t('colPayDate')}</th>
                            <th className="py-1.5 px-2 font-medium">{t('colPayMethod')}</th>
                            <th className="py-1.5 px-2 text-right font-medium whitespace-nowrap">{t('colPayGross')}</th>
                            <th className="py-1.5 px-2 text-right font-medium whitespace-nowrap">{t('colPayFee')}</th>
                            <th className="py-1.5 pl-2 pr-2 text-right font-medium whitespace-nowrap">{t('colPayNet')}</th>
                            {docPayments.length > 1 && <th className="py-1.5 pr-2 text-right font-medium" />}
                          </tr>
                        </thead>
                        <tbody className="divide-y divide-slate-200/70">
                          {docPayments.map((pmt) => {
                            const feeNum = parseFloat(pmt.bank_charge || '0') || 0;
                            const netNum = parseFloat(pmt.net_amount || '0') || 0;
                            return (
                              <tr key={pmt.id} className="bg-white/60">
                                <td className="py-1.5 pl-2 pr-2 font-mono tabular-nums text-slate-700 whitespace-nowrap">
                                  {formatDocDateStr(pmt.payment_date)}
                                </td>
                                <td className="py-1.5 px-2 text-slate-800">
                                  <div className="font-medium text-slate-900">
                                    {t(`paymentMethods.${pmt.payment_method}`, {
                                      defaultValue: pmt.payment_method,
                                    })}
                                    {pmt.reference_no && (
                                      <span className="ml-1.5 font-mono text-[11px] text-slate-500">
                                        ({pmt.reference_no})
                                      </span>
                                    )}
                                  </div>
                                  {pmt.notes && pmt.notes !== 'Migrated payment record' && (
                                    <div className="text-[11px] text-slate-500">{pmt.notes}</div>
                                  )}
                                </td>
                                <td className="py-1.5 px-2 text-right font-mono tabular-nums text-slate-700 whitespace-nowrap">
                                  <CurrencyDisplay amount={pmt.amount} currency={selectedDoc.currency} />
                                </td>
                                <td className="py-1.5 px-2 text-right font-mono tabular-nums whitespace-nowrap">
                                  {feeNum > 0 ? (
                                    <span className="text-amber-700">
                                      -<CurrencyDisplay amount={pmt.bank_charge} currency={selectedDoc.currency} />
                                    </span>
                                  ) : (
                                    <span className="text-slate-400">—</span>
                                  )}
                                </td>
                                <td className="py-1.5 pl-2 pr-2 text-right font-mono font-semibold tabular-nums text-emerald-700 whitespace-nowrap">
                                  <CurrencyDisplay
                                    amount={netNum > 0 ? pmt.net_amount : pmt.amount}
                                    currency={selectedDoc.currency}
                                  />
                                </td>
                                {docPayments.length > 1 && (
                                  <td className="py-1.5 pr-2 text-right">
                                    <button
                                      type="button"
                                      onClick={() => openEditPaymentDrawer(pmt)}
                                      className="rounded p-1 text-slate-500 hover:bg-blue-50 hover:text-blue-600"
                                      title={t('editPaymentBtn')}
                                    >
                                      <Pencil className="h-3 w-3" />
                                    </button>
                                  </td>
                                )}
                              </tr>
                            );
                          })}
                        </tbody>
                      </table>
                    </div>
                  </div>
                )}

                {selectedDoc.appendix_image_data && (
                  <div
                    data-testid="a4-appendix-block"
                    className="mt-5 overflow-hidden rounded-md border border-slate-300"
                  >
                    {selectedDoc.appendix_title && (
                      <div className="border-b border-slate-300 bg-slate-100 px-3 py-1.5 text-xs font-semibold text-slate-900">
                        {selectedDoc.appendix_title}
                      </div>
                    )}
                    <div className="bg-white p-2">
                      <img
                        src={selectedDoc.appendix_image_data}
                        alt={selectedDoc.appendix_title || 'Appendix'}
                        className="mx-auto max-h-[420px] w-full object-contain"
                      />
                    </div>
                  </div>
                )}

                {(compiledInfo || selectedDoc.pdf_path) && (
                  <div
                    className="mt-4 rounded-md border border-emerald-200 bg-emerald-50/70 p-3 text-xs text-emerald-900"
                    data-testid="doc-compiled-banner"
                  >
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div>
                        <div className="font-semibold">{t('compiledFilesLabel')}</div>
                        <div className="mt-1 flex flex-wrap items-center gap-2 font-mono text-[11px] text-emerald-800">
                          {(compiledInfo?.docx_path || selectedDoc.docx_path) && (
                            <span
                              className="inline-flex items-center rounded border border-emerald-200 bg-white/80 px-1.5 py-0.5"
                              title={(compiledInfo?.docx_path || selectedDoc.docx_path) ?? ''}
                            >
                              {((compiledInfo?.docx_path || selectedDoc.docx_path) ?? '')
                                .split(/[\\/]/)
                                .pop()}
                            </span>
                          )}
                          {(compiledInfo?.pdf_path || selectedDoc.pdf_path) && (
                            <span
                              className="inline-flex items-center rounded border border-emerald-200 bg-white/80 px-1.5 py-0.5"
                              title={(compiledInfo?.pdf_path || selectedDoc.pdf_path) ?? ''}
                            >
                              {((compiledInfo?.pdf_path || selectedDoc.pdf_path) ?? '')
                                .split(/[\\/]/)
                                .pop()}
                            </span>
                          )}
                        </div>
                      </div>
                      <div className="flex flex-wrap items-center gap-1.5">
                        {(compiledInfo?.pdf_path || selectedDoc.pdf_path) && (
                          <ActionTooltip content={t('tooltipPreviewPdf')} align="right" side="top">
                            <button
                              type="button"
                              onClick={() =>
                                setPdfPreviewPath(compiledInfo?.pdf_path || selectedDoc.pdf_path || null)
                              }
                              className="inline-flex items-center gap-1 rounded-md bg-blue-600 px-2.5 py-1 text-xs font-medium text-white hover:bg-blue-700"
                            >
                              <Eye className="h-3.5 w-3.5" />
                              <span>{t('previewPdfBtn')}</span>
                            </button>
                          </ActionTooltip>
                        )}
                        {(compiledInfo?.docx_path || selectedDoc.docx_path) && (
                          <ActionTooltip content={t('tooltipOpenWord')} align="right" side="top">
                            <button
                              type="button"
                              onClick={() =>
                                openLocalFile(
                                  (compiledInfo?.docx_path || selectedDoc.docx_path) as string,
                                  false
                                ).catch((err) => onToast(String(err)))
                              }
                              className="inline-flex items-center gap-1 rounded-md border border-slate-300 bg-white px-2.5 py-1 text-xs font-medium text-slate-800 hover:bg-slate-50"
                            >
                              <FileText className="h-3.5 w-3.5 text-blue-600" />
                              <span>{t('openWordBtn')}</span>
                            </button>
                          </ActionTooltip>
                        )}
                        {(compiledInfo?.pdf_path || selectedDoc.pdf_path) && (
                          <ActionTooltip content={t('tooltipOpenFolder')} align="right" side="top">
                            <button
                              type="button"
                              onClick={() =>
                                openLocalFile(
                                  (compiledInfo?.pdf_path || selectedDoc.pdf_path) as string,
                                  true
                                ).catch((err) => onToast(String(err)))
                              }
                              className="inline-flex items-center gap-1 rounded-md border border-slate-300 bg-white px-2.5 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50"
                            >
                              <FolderOpen className="h-3.5 w-3.5" />
                              <span>{t('openFolderBtn')}</span>
                            </button>
                          </ActionTooltip>
                        )}
                      </div>
                    </div>
                  </div>
                )}
              </div>
            </>
          ) : (
            <div className="rounded-lg border border-dashed border-slate-300 bg-white p-10 text-center text-xs text-slate-500">
              {t('selectDocPrompt')}
            </div>
          )}
          </div>
        }
      />

      {/* In-App PDF Preview Dialog */}
      {pdfPreviewPath && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/60 p-4"
          data-testid="doc-pdf-preview-dialog"
        >
          <div className="flex h-[88vh] w-full max-w-5xl flex-col overflow-hidden rounded-lg border border-slate-200 bg-white shadow-xl">
            <div className="flex items-center justify-between border-b border-slate-200 bg-slate-50 px-5 py-3">
              <div className="font-mono text-xs font-semibold text-slate-900">
                {selectedDoc?.doc_number} — PDF
              </div>
              <button
                type="button"
                onClick={() => setPdfPreviewPath(null)}
                className="inline-flex items-center gap-1 rounded-md bg-slate-800 px-3 py-1.5 text-xs font-medium text-white hover:bg-slate-900"
              >
                <X className="h-3.5 w-3.5" />
                <span>{t('closePreviewBtn')}</span>
              </button>
            </div>
            <div className="flex-1 bg-slate-100 p-3">
              <iframe
                title={selectedDoc?.doc_number || 'PDF'}
                src={getLocalFileViewUrl(pdfPreviewPath)}
                className="h-full w-full rounded border border-slate-300 bg-white"
              />
            </div>
          </div>
        </div>
      )}

      {/* Create Document Drawer */}
      <DrawerModal
        open={newDrawerOpen}
        onClose={() => setNewDrawerOpen(false)}
        title={t('drawerNewTitle')}
        subtitle={t('drawerNewSubtitle')}
        footer={
          <>
            <button
              type="button"
              onClick={() => setNewDrawerOpen(false)}
              className="rounded-md border border-slate-300 bg-white px-3.5 py-1.5 text-xs font-medium text-slate-700"
            >
              {t('cancelBtn')}
            </button>
            <button
              type="button"
              disabled={savingDoc}
              onClick={() => handleCreateDocument()}
              data-testid="save-doc-submit-btn"
              className="inline-flex items-center gap-1.5 rounded-md bg-blue-600 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-blue-700 disabled:cursor-not-allowed disabled:opacity-60"
            >
              {savingDoc && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
              <span>{savingDoc ? t('savingDocBtn') : t('saveDocBtn')}</span>
            </button>
          </>
        }
      >
        <form id="new-doc-form" onSubmit={handleCreateDocument} className="space-y-3">
          <p className="text-[11px] text-slate-500">{t('common:validation.requiredHint')}</p>
          {docFormError && (
            <div
              data-testid="doc-validation-error"
              className="rounded-md border border-rose-200 border-l-4 border-l-rose-600 bg-rose-50 px-3 py-2 text-xs font-medium text-rose-800"
            >
              {docFormError}
            </div>
          )}
          <div>
            <label className="block text-xs font-medium text-slate-700">
              {t('fieldClient')}
              <span className="ml-0.5 text-rose-600">*</span>
            </label>
            <select
              data-testid="doc-input-client"
              value={docClientId}
              onChange={(e) => {
                setDocClientId(Number(e.target.value));
                if (docFormError) setDocFormError(null);
              }}
              className={`mt-1 w-full rounded-md border ${
                docFormError && clients.length === 0 ? 'border-rose-500 bg-rose-50/30' : 'border-slate-300 bg-white'
              } px-3 py-1.5 text-xs text-slate-900`}
            >
              {drawerClients.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.customer_no ? `[${c.customer_no}] ` : ''}
                  {c.company_name}
                </option>
              ))}
            </select>
          </div>
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="block text-xs font-medium text-slate-700">
                {t('fieldDocType')}
                <span className="ml-0.5 text-rose-600">*</span>
              </label>
              <select
                data-testid="doc-input-type"
                value={docType}
                onChange={(e) => setDocType(e.target.value as 'Quotation' | 'Invoice' | 'Receipt')}
                className="mt-1 w-full rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs text-slate-900"
              >
                <option value="Quotation">{t('docTypeQuotation')}</option>
                <option value="Invoice">{t('docTypeInvoice')}</option>
                <option value="Receipt">{t('docTypeReceipt')}</option>
              </select>
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('fieldCustomNo')}</label>
              <input
                type="text"
                data-testid="doc-input-custom-no"
                value={customDocNo}
                onChange={(e) => setCustomDocNo(e.target.value)}
                placeholder="2026_001"
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 font-mono text-xs text-slate-900"
              />
            </div>
          </div>
          <div className={`grid gap-3 ${docType === 'Invoice' ? 'grid-cols-3' : 'grid-cols-2'}`}>
            <div>
              <label className="block text-xs font-medium text-slate-700">
                {t('fieldIssueDate')}
                <span className="ml-0.5 text-rose-600">*</span>
              </label>
              <input
                type="date"
                data-testid="doc-input-issue-date"
                value={issueDate}
                onChange={(e) => setIssueDate(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 font-mono text-xs"
              />
            </div>
            {docType === 'Invoice' && (
              <div>
                <label className="block text-xs font-medium text-slate-700">
                  {t('fieldDueDate')}
                </label>
                <input
                  type="date"
                  data-testid="doc-input-due-date"
                  value={dueDate}
                  onChange={(e) => {
                    setDueDateManuallyEdited(true);
                    setDueDate(e.target.value);
                  }}
                  className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 font-mono text-xs"
                />
              </div>
            )}
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('fieldDiscount')}</label>
              <input
                type="number"
                step="0.01"
                value={discountAmount}
                onChange={(e) => setDiscountAmount(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 font-mono text-xs"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('fieldDiscountLabel')}</label>
              <input
                type="text"
                value={discountLabel}
                onChange={(e) => setDiscountLabel(e.target.value)}
                placeholder={t('discountLabelPlaceholder')}
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 text-xs"
              />
            </div>
          </div>

          {docType === 'Quotation' && (
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <div>
                <label className="block text-xs font-medium text-slate-700">{t('fieldPreparedFor')}</label>
                <textarea
                  rows={4}
                  data-testid="doc-input-prepared-for"
                  value={preparedFor}
                  onChange={(e) => {
                    setPreparedForTouched(true);
                    setPreparedFor(e.target.value);
                  }}
                  placeholder={t('preparedForPlaceholder')}
                  className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 text-xs"
                />
              </div>
              <div>
                <label className="block text-xs font-medium text-slate-700">{t('fieldPreparedBy')}</label>
                <textarea
                  rows={4}
                  data-testid="doc-input-prepared-by"
                  value={preparedBy}
                  onChange={(e) => {
                    setPreparedByTouched(true);
                    setPreparedBy(e.target.value);
                  }}
                  placeholder={t('preparedByPlaceholder')}
                  className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 text-xs"
                />
              </div>
            </div>
          )}

          <div className="border-t border-slate-200 pt-3">
            <div className="flex items-center justify-between">
              <span className="text-xs font-semibold text-slate-900">
                {t('itemsHeading')}
                <span className="ml-0.5 text-rose-600">*</span>
              </span>
              <div className="flex items-center gap-3">
                <button
                  type="button"
                  data-testid="add-manday-item-btn"
                  onClick={() =>
                    setItems((prev) => [
                      ...prev,
                      {
                        description: t('defaultMandayItemDesc'),
                        quantity: '5.00',
                        unit: 'man-days',
                        unit_price: '6000.00',
                        discount_rate: '0.00',
                      },
                    ])
                  }
                  className="text-xs font-medium text-emerald-700 hover:underline"
                >
                  + {t('btnAddMandayItem')}
                </button>
                <button
                  type="button"
                  onClick={() =>
                    setItems((prev) => [
                      ...prev,
                      {
                        description: 'Support Service',
                        quantity: '1.00',
                        unit: 'lot',
                        unit_price: '2000.00',
                        discount_rate: '0.00',
                      },
                    ])
                  }
                  className="text-xs font-medium text-blue-600 hover:underline"
                >
                  + {t('addItemBtn')}
                </button>
              </div>
            </div>

            <datalist id="doc-item-unit-options">
              <option value="man-days" />
              <option value="lot" />
              <option value="item" />
              <option value="month" />
              <option value="year" />
              <option value="hour" />
            </datalist>

            <div className="mt-2 space-y-2">
              {items.map((it, idx) => (
                <div key={idx} className="space-y-2 rounded-md border border-slate-200 bg-slate-50 p-2.5">
                  <div className="flex items-center justify-between gap-2">
                    <input
                      type="text"
                      data-testid={`new-item-code-${idx}`}
                      value={it.item_code || ''}
                      onChange={(e) => {
                        const copy = [...items];
                        copy[idx].item_code = e.target.value;
                        setItems(copy);
                      }}
                      placeholder={t('itemCodePlaceholder')}
                      className="w-full rounded border border-slate-300 bg-white px-2 py-1 font-mono text-xs"
                    />
                    {items.length > 1 && (
                      <button
                        type="button"
                        onClick={() => setItems((prev) => prev.filter((_, i) => i !== idx))}
                        className="text-slate-400 hover:text-rose-600"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </button>
                    )}
                  </div>
                  <div>
                    <textarea
                      rows={2}
                      value={it.description}
                      onChange={(e) => {
                        const copy = [...items];
                        copy[idx].description = e.target.value;
                        setItems(copy);
                      }}
                      placeholder={t('colItemDesc')}
                      className="w-full rounded border border-slate-300 bg-white px-2 py-1 text-xs"
                    />
                  </div>
                  <div className="grid grid-cols-4 gap-2">
                    <div>
                      <label className="mb-0.5 block text-[10px] text-slate-500">{t('colItemQty')}</label>
                      <input
                        type="number"
                        step="0.01"
                        value={it.quantity}
                        onChange={(e) => {
                          const copy = [...items];
                          copy[idx].quantity = e.target.value;
                          setItems(copy);
                        }}
                        className="w-full rounded border border-slate-300 bg-white px-2 py-1 font-mono text-xs"
                      />
                    </div>
                    <div>
                      <label className="mb-0.5 block text-[10px] text-slate-500">{t('colItemUnit')}</label>
                      <input
                        type="text"
                        list="doc-item-unit-options"
                        value={it.unit}
                        onChange={(e) => {
                          const copy = [...items];
                          copy[idx].unit = e.target.value;
                          setItems(copy);
                        }}
                        className="w-full rounded border border-slate-300 bg-white px-2 py-1 text-xs"
                      />
                    </div>
                    <div>
                      <label className="mb-0.5 block text-[10px] text-slate-500">{t('colItemPrice')}</label>
                      <input
                        type="number"
                        step="0.01"
                        value={it.unit_price}
                        onChange={(e) => {
                          const copy = [...items];
                          copy[idx].unit_price = e.target.value;
                          setItems(copy);
                        }}
                        className="w-full rounded border border-slate-300 bg-white px-2 py-1 font-mono text-xs"
                      />
                    </div>
                    <div>
                      <label className="mb-0.5 block text-[10px] text-slate-500">{t('colItemDiscountPct')}</label>
                      <input
                        type="number"
                        step="0.01"
                        min="0"
                        max="100"
                        value={it.discount_rate}
                        onChange={(e) => {
                          const copy = [...items];
                          copy[idx].discount_rate = e.target.value;
                          setItems(copy);
                        }}
                        className="w-full rounded border border-slate-300 bg-white px-2 py-1 font-mono text-xs"
                      />
                    </div>
                  </div>
                </div>
              ))}
            <p className="text-[11px] text-slate-500">{t('descBoldHint')}</p>
            <div className="rounded-md border border-slate-200 bg-slate-50 p-2.5">
              <label className="block text-xs font-medium text-slate-800">{t('tableModeLabel')}</label>
              <select
                data-testid="new-doc-table-mode"
                value={tableMode}
                onChange={(e) => setTableMode(e.target.value as 'standard' | 'simplified' | 'manday')}
                className="mt-1 w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs text-slate-900"
              >
                <option value="standard">{t('tableModeStandard')}</option>
                <option value="simplified">{t('tableModeSimplified')}</option>
                <option value="manday">{t('tableModeManday')}</option>
              </select>
              {tableMode === 'simplified' && (
                <p className="mt-1 text-[11px] text-slate-500">{t('hideQtyPriceHint', { currency: primaryCurrency })}</p>
              )}
              {tableMode === 'manday' && (
                <p className="mt-1 text-[11px] text-slate-500">{t('tableModeMandayHint')}</p>
              )}
            </div>
            </div>
          </div>

          {docType === 'Quotation' && (
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('fieldTermsConditions')}</label>
              <textarea
                rows={3}
                data-testid="doc-input-terms"
                value={termsConditions}
                onChange={(e) => setTermsConditions(e.target.value)}
                placeholder={t('termsConditionsPlaceholder')}
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 text-xs"
              />
            </div>
          )}

          <div>
            <label className="block text-xs font-medium text-slate-700">{t('fieldNotes')}</label>
            <textarea
              rows={2}
              value={createNotes}
              onChange={(e) => setCreateNotes(e.target.value)}
              className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 text-xs"
            />
          </div>

          {renderAppendixEditor(
            appendixTitle,
            setAppendixTitle,
            appendixImageData,
            setAppendixImageData,
            () => setAppendixImageData(null),
            'new-doc-appendix',
          )}
        </form>
      </DrawerModal>

      {/* Record / Edit Payment Drawer */}
      <DrawerModal
        open={payDrawerOpen}
        onClose={() => {
          setPayDrawerOpen(false);
          setEditingPaymentId(null);
        }}
        title={editingPaymentId !== null ? t('paymentDrawerEditTitle') : t('paymentDrawerTitle')}
        subtitle={t('paymentDrawerSubtitle')}
        footer={
          <>
            <button
              type="button"
              onClick={() => {
                setPayDrawerOpen(false);
                setEditingPaymentId(null);
              }}
              className="rounded-md border border-slate-300 bg-white px-3.5 py-1.5 text-xs font-medium text-slate-700"
            >
              {t('cancelBtn')}
            </button>
            <button
              type="button"
              disabled={savingPayment}
              onClick={() => handleRecordPayment()}
              data-testid="confirm-payment-submit-btn"
              className="inline-flex items-center gap-1.5 rounded-md bg-emerald-600 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-emerald-700 disabled:cursor-not-allowed disabled:opacity-60"
            >
              {savingPayment && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
              <span>
                {savingPayment
                  ? t('savingPaymentBtn')
                  : editingPaymentId !== null
                    ? t('updatePaymentBtn')
                    : t('savePaymentBtn')}
              </span>
            </button>
          </>
        }
      >
        <form id="payment-form" onSubmit={handleRecordPayment} className="space-y-3">
          <p className="text-[11px] text-slate-500">{t('common:validation.requiredHint')}</p>
          {payFormError && (
            <div
              data-testid="payment-validation-error"
              className="rounded-md border border-rose-200 border-l-4 border-l-rose-600 bg-rose-50 px-3 py-2 text-xs font-medium text-rose-800"
            >
              {payFormError}
            </div>
          )}
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="block text-xs font-medium text-slate-700">
                {t('fieldPayDate')}
                <span className="ml-0.5 text-rose-600">*</span>
              </label>
              <input
                type="date"
                value={payDate}
                onChange={(e) => setPayDate(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 font-mono text-xs"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700">
                {t('fieldPayMethod')}
                <span className="ml-0.5 text-rose-600">*</span>
              </label>
              <select
                value={payMethod}
                onChange={(e) => setPayMethod(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs"
              >
                <option value="bank_transfer">{t('paymentMethods.bank_transfer')}</option>
                <option value="wire_transfer">{t('paymentMethods.wire_transfer')}</option>
                <option value="instant_payment">{t('paymentMethods.instant_payment')}</option>
                <option value="cheque">{t('paymentMethods.cheque')}</option>
                <option value="paypal">{t('paymentMethods.paypal')}</option>
                <option value="bank_or_cheque">{t('paymentMethods.bank_or_cheque')}</option>
              </select>
            </div>
          </div>

          <div className="rounded-lg border border-slate-200 bg-slate-50/70 p-3 space-y-2.5">
            <div className="grid grid-cols-3 gap-2.5">
              <div>
                <label className="block text-[11px] font-medium text-slate-700">
                  {t('fieldPayAmount', { currency: selectedDoc?.currency || primaryCurrency })}
                  <span className="ml-0.5 text-rose-600">*</span>
                </label>
                <input
                  type="number"
                  step="0.01"
                  data-testid="payment-input-amount"
                  value={payAmount}
                  onChange={(e) => {
                    const nextGrossStr = e.target.value;
                    setPayAmount(nextGrossStr);
                    const g = parseFloat(nextGrossStr || '0') || 0;
                    const f = parseFloat(payBankCharge || '0') || 0;
                    setPayNetAmount(Math.max(0, g - f).toFixed(2));
                    if (payFormError) setPayFormError(null);
                  }}
                  className={`mt-1 w-full rounded-md border bg-white ${
                    payFormError ? 'border-rose-500 bg-rose-50/30' : 'border-slate-300'
                  } px-2.5 py-1.5 font-mono text-xs`}
                />
              </div>
              <div>
                <label className="block text-[11px] font-medium text-slate-700">
                  {t('fieldPayBankCharge', { currency: selectedDoc?.currency || primaryCurrency })}
                </label>
                <input
                  type="number"
                  step="0.01"
                  min="0"
                  data-testid="payment-input-bank-charge"
                  value={payBankCharge}
                  onChange={(e) => {
                    const nextFeeStr = e.target.value;
                    setPayBankCharge(nextFeeStr);
                    const g = parseFloat(payAmount || '0') || 0;
                    const f = parseFloat(nextFeeStr || '0') || 0;
                    setPayNetAmount(Math.max(0, g - f).toFixed(2));
                  }}
                  className="mt-1 w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 font-mono text-xs text-amber-800"
                />
              </div>
              <div>
                <label className="block text-[11px] font-medium text-slate-700">
                  {t('fieldPayNetAmount', { currency: selectedDoc?.currency || primaryCurrency })}
                </label>
                <input
                  type="number"
                  step="0.01"
                  min="0"
                  data-testid="payment-input-net-amount"
                  value={payNetAmount}
                  onChange={(e) => {
                    const nextNetStr = e.target.value;
                    setPayNetAmount(nextNetStr);
                    const g = parseFloat(payAmount || '0') || 0;
                    const n = parseFloat(nextNetStr || '0') || 0;
                    setPayBankCharge(Math.max(0, g - n).toFixed(2));
                  }}
                  className="mt-1 w-full rounded-md border border-emerald-300 bg-white px-2.5 py-1.5 font-mono text-xs font-semibold text-emerald-800"
                />
              </div>
            </div>
            <p className="text-[11px] text-slate-500">{t('payFeeHint')}</p>
          </div>

          <div>
            <label className="block text-xs font-medium text-slate-700">{t('fieldPayRef')}</label>
            <input
              type="text"
              data-testid="payment-input-ref"
              value={payRef}
              onChange={(e) => setPayRef(e.target.value)}
              placeholder="TRAN ID / BANK-REF-001"
              className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 font-mono text-xs"
            />
          </div>
          <div>
            <label className="block text-xs font-medium text-slate-700">{t('fieldPayNotes')}</label>
            <input
              type="text"
              data-testid="payment-input-notes"
              value={payNotes}
              onChange={(e) => setPayNotes(e.target.value)}
              placeholder="e.g. PayPal fee deducted / TT bank charge"
              className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 text-xs"
            />
          </div>
          {editingPaymentId === null && (
            <label className="flex items-center gap-2 pt-1 text-xs text-slate-700">
              <input
                type="checkbox"
                data-testid="payment-input-gen-receipt"
                checked={genReceipt}
                onChange={(e) => setGenReceipt(e.target.checked)}
              />
              <span>{t('fieldGenReceipt')}</span>
            </label>
          )}
          <div className="space-y-1.5">
            <label className="block text-xs font-semibold text-slate-800">
              {t('payProofLabel')}
            </label>
            <AttachmentDropzone
              file={payProofFile}
              onFileSelect={(f) => setPayProofFile(f)}
              onClear={() => setPayProofFile(null)}
              makePasteFileName={(mime) => {
                const ext = mime.includes('jpeg') ? 'jpg' : 'png';
                return `IN_${payDate.replace(/-/g, '')}_${selectedDoc?.doc_number?.replace(/[^A-Za-z0-9_-]/g, '_') || 'payment'}.${ext}`;
              }}
              chooseLabel={t('payProofChooseBtn')}
              hintText={t('payProofHint')}
              clearLabel={t('appendixClearBtn')}
              accept="image/*,.pdf,.txt"
              testId="payment-proof-paste-zone"
            />
          </div>
        </form>
      </DrawerModal>

      {/* Edit Document Amount / Status Drawer */}
      <DrawerModal
        open={editMetaDrawerOpen}
        onClose={() => setEditMetaDrawerOpen(false)}
        title={t('editDocDrawerTitle')}
        footer={
          <>
            <button
              type="button"
              onClick={() => setEditMetaDrawerOpen(false)}
              className="rounded-md border border-slate-300 bg-white px-3.5 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-100"
            >
              {t('cancelBtn')}
            </button>
            <button
              type="button"
              disabled={savingDoc}
              onClick={() => handleSaveDocMeta()}
              data-testid="save-doc-meta-btn"
              className="inline-flex items-center gap-1.5 rounded-md bg-blue-600 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-blue-700 disabled:cursor-not-allowed disabled:opacity-60"
            >
              {savingDoc && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
              <span>{savingDoc ? t('savingDocBtn') : t('saveDocBtn')}</span>
            </button>
          </>
        }
      >
        <form onSubmit={handleSaveDocMeta} className="space-y-3">
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="block text-xs font-medium text-slate-700">
                {t('fieldIssueDate')}
              </label>
              <input
                type="date"
                value={editIssueDate}
                onChange={(e) => setEditIssueDate(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 font-mono text-xs"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700">
                {t('fieldDueDate')}
              </label>
              <input
                type="date"
                value={editDueDate}
                onChange={(e) => setEditDueDate(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 font-mono text-xs"
              />
            </div>
          </div>

          {selectedDoc?.doc_type === 'Quotation' && (
            <div>
              <label className="block text-xs font-medium text-slate-700">
                {t('fieldTargetCompletionDate')}
              </label>
              <input
                type="date"
                value={editTargetCompletionDate}
                onChange={(e) => setEditTargetCompletionDate(e.target.value)}
                data-testid="edit-target-completion-date-input"
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 font-mono text-xs"
              />
            </div>
          )}

          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="block text-xs font-medium text-slate-700">
                {t('fieldStatus')}
              </label>
              <select
                value={editStatus}
                onChange={(e) => setEditStatus(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs"
              >
                <option value="Draft">{t('common:status.Draft')}</option>
                <option value="Sent">{t('common:status.Sent')}</option>
                <option value="Accepted">{t('common:status.Accepted')}</option>
                <option value="Declined">{t('common:status.Declined')}</option>
                <option value="Paid">{t('common:status.Paid')}</option>
                <option value="Overdue">{t('common:status.Overdue')}</option>
                <option value="Superseded">{t('common:status.Superseded')}</option>
                <option value="Void">{t('common:status.Void')}</option>
              </select>
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700">
                {t('fieldDiscount')}
              </label>
              <input
                type="number"
                step="0.01"
                value={editDiscountAmount}
                onChange={(e) => {
                  const val = e.target.value;
                  setEditDiscountAmount(val);
                  recalcEditTotal(editItems, val);
                }}
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 font-mono text-xs"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700">
                {t('fieldDiscountLabel')}
              </label>
              <input
                type="text"
                value={editDiscountLabel}
                onChange={(e) => setEditDiscountLabel(e.target.value)}
                placeholder={t('discountLabelPlaceholder')}
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 text-xs"
              />
            </div>
          </div>

          {selectedDoc?.doc_type === 'Quotation' && (
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <div>
                <label className="block text-xs font-medium text-slate-700">{t('fieldPreparedFor')}</label>
                <textarea
                  rows={4}
                  data-testid="edit-doc-prepared-for"
                  value={editPreparedFor}
                  onChange={(e) => setEditPreparedFor(e.target.value)}
                  placeholder={t('preparedForPlaceholder')}
                  className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 text-xs"
                />
              </div>
              <div>
                <label className="block text-xs font-medium text-slate-700">{t('fieldPreparedBy')}</label>
                <textarea
                  rows={4}
                  data-testid="edit-doc-prepared-by"
                  value={editPreparedBy}
                  onChange={(e) => setEditPreparedBy(e.target.value)}
                  placeholder={t('preparedByPlaceholder')}
                  className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 text-xs"
                />
              </div>
            </div>
          )}

          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="block text-xs font-medium text-slate-700">
                {t('fieldTotalAmount')}
              </label>
              <input
                type="number"
                step="0.01"
                value={editTotalAmount}
                onChange={(e) => setEditTotalAmount(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 font-mono text-xs"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700">
                {t('fieldReference')}
              </label>
              <textarea
                rows={2}
                value={editReference}
                onChange={(e) => setEditReference(e.target.value)}
                placeholder="Q#2026_001, PO#12345..."
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 font-mono text-xs"
              />
            </div>
          </div>

          <div className="border-t border-slate-200 pt-3">
            <div className="flex items-center justify-between">
              <span className="text-xs font-semibold text-slate-900">
                {t('itemsHeading')}
              </span>
              <div className="flex items-center gap-3">
                <button
                  type="button"
                  onClick={() => {
                    const next = [
                      ...editItems,
                      {
                        description: t('defaultMandayItemDesc'),
                        quantity: '5.00',
                        unit: 'man-days',
                        unit_price: '6000.00',
                        discount_rate: '0.00',
                      },
                    ];
                    setEditItems(next);
                    recalcEditTotal(next, editDiscountAmount);
                  }}
                  className="text-xs font-medium text-emerald-700 hover:underline"
                >
                  + {t('btnAddMandayItem')}
                </button>
                <button
                  type="button"
                  onClick={() => {
                    const next = [
                      ...editItems,
                      {
                        description: '',
                        quantity: '1.00',
                        unit: 'lot',
                        unit_price: '0.00',
                        discount_rate: '0.00',
                      },
                    ];
                    setEditItems(next);
                    recalcEditTotal(next, editDiscountAmount);
                  }}
                  className="text-xs font-medium text-blue-600 hover:underline"
                >
                  + {t('addItemBtn')}
                </button>
              </div>
            </div>

            <div className="mt-2 space-y-2">
              {editItems.map((it, idx) => (
                <div key={idx} className="space-y-2 rounded-md border border-slate-200 bg-slate-50 p-2.5">
                  <div className="flex items-center justify-between gap-2">
                    <input
                      type="text"
                      data-testid={`edit-item-code-${idx}`}
                      value={it.item_code || ''}
                      onChange={(e) => {
                        const copy = editItems.map((row, i) =>
                          i === idx ? { ...row, item_code: e.target.value } : row,
                        );
                        setEditItems(copy);
                      }}
                      placeholder={t('itemCodePlaceholder')}
                      className="w-full rounded border border-slate-300 bg-white px-2 py-1 font-mono text-xs"
                    />
                    <button
                      type="button"
                      onClick={() => {
                        const next = editItems.filter((_, i) => i !== idx);
                        setEditItems(next);
                        recalcEditTotal(next, editDiscountAmount);
                      }}
                      className="text-slate-400 hover:text-rose-600"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                  <div>
                    <textarea
                      rows={2}
                      value={it.description}
                      onChange={(e) => {
                        const copy = editItems.map((row, i) =>
                          i === idx ? { ...row, description: e.target.value } : row,
                        );
                        setEditItems(copy);
                      }}
                      placeholder={t('colItemDesc')}
                      className="w-full rounded border border-slate-300 bg-white px-2 py-1 text-xs"
                    />
                  </div>
                  <div className="grid grid-cols-4 gap-2">
                    <div>
                      <label className="mb-0.5 block text-[10px] text-slate-500">{t('colItemQty')}</label>
                      <input
                        type="number"
                        step="0.01"
                        value={it.quantity}
                        onChange={(e) => {
                          const copy = editItems.map((row, i) =>
                            i === idx ? { ...row, quantity: e.target.value } : row,
                          );
                          setEditItems(copy);
                          recalcEditTotal(copy, editDiscountAmount);
                        }}
                        className="w-full rounded border border-slate-300 bg-white px-2 py-1 font-mono text-xs"
                      />
                    </div>
                    <div>
                      <label className="mb-0.5 block text-[10px] text-slate-500">{t('colItemUnit')}</label>
                      <input
                        type="text"
                        list="doc-item-unit-options"
                        value={it.unit}
                        onChange={(e) => {
                          const copy = editItems.map((row, i) =>
                            i === idx ? { ...row, unit: e.target.value } : row,
                          );
                          setEditItems(copy);
                        }}
                        className="w-full rounded border border-slate-300 bg-white px-2 py-1 text-xs"
                      />
                    </div>
                    <div>
                      <label className="mb-0.5 block text-[10px] text-slate-500">{t('colItemPrice')}</label>
                      <input
                        type="number"
                        step="0.01"
                        value={it.unit_price}
                        onChange={(e) => {
                          const copy = editItems.map((row, i) =>
                            i === idx ? { ...row, unit_price: e.target.value } : row,
                          );
                          setEditItems(copy);
                          recalcEditTotal(copy, editDiscountAmount);
                        }}
                        className="w-full rounded border border-slate-300 bg-white px-2 py-1 font-mono text-xs"
                      />
                    </div>
                    <div>
                      <label className="mb-0.5 block text-[10px] text-slate-500">{t('colItemDiscountPct')}</label>
                      <input
                        type="number"
                        step="0.01"
                        min="0"
                        max="100"
                        value={it.discount_rate}
                        onChange={(e) => {
                          const copy = editItems.map((row, i) =>
                            i === idx ? { ...row, discount_rate: e.target.value } : row,
                          );
                          setEditItems(copy);
                          recalcEditTotal(copy, editDiscountAmount);
                        }}
                        className="w-full rounded border border-slate-300 bg-white px-2 py-1 font-mono text-xs"
                      />
                    </div>
                  </div>
                </div>
              ))}
              <p className="text-[11px] text-slate-500">{t('descBoldHint')}</p>
            </div>
          </div>

          <div className="rounded-md border border-slate-200 bg-slate-50 p-2.5">
            <label className="block text-xs font-medium text-slate-800">{t('tableModeLabel')}</label>
            <select
              data-testid="edit-doc-table-mode"
              value={editTableMode}
              onChange={(e) => setEditTableMode(e.target.value as 'standard' | 'simplified' | 'manday')}
              className="mt-1 w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs text-slate-900"
            >
              <option value="standard">{t('tableModeStandard')}</option>
              <option value="simplified">{t('tableModeSimplified')}</option>
              <option value="manday">{t('tableModeManday')}</option>
            </select>
            {editTableMode === 'simplified' && (
              <p className="mt-1 text-[11px] text-slate-500">{t('hideQtyPriceHint', { currency: selectedDoc?.currency || primaryCurrency })}</p>
            )}
            {editTableMode === 'manday' && (
              <p className="mt-1 text-[11px] text-slate-500">{t('tableModeMandayHint')}</p>
            )}
          </div>

          {selectedDoc?.doc_type === 'Quotation' && (
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('fieldTermsConditions')}</label>
              <textarea
                rows={3}
                data-testid="edit-doc-terms"
                value={editTermsConditions}
                onChange={(e) => setEditTermsConditions(e.target.value)}
                placeholder={t('termsConditionsPlaceholder')}
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 text-xs"
              />
            </div>
          )}

          <div>
            <label className="block text-xs font-medium text-slate-700">
              {t('fieldNotes')}
            </label>
            <textarea
              rows={2}
              value={editNotes}
              onChange={(e) => setEditNotes(e.target.value)}
              className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 text-xs"
            />
          </div>
          {renderAppendixEditor(
            editAppendixTitle,
            setEditAppendixTitle,
            editAppendixImageData,
            (dataUrl) => {
              setEditAppendixImageData(dataUrl);
              setEditClearAppendix(false);
            },
            () => {
              setEditAppendixImageData(null);
              setEditClearAppendix(true);
            },
            'edit-doc-appendix',
          )}
        </form>
      </DrawerModal>
    </div>
  );
}
