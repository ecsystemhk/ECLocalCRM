import React, { useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import {
  CalendarClock,
  Clock,
  Eye,
  ExternalLink,
  FilePlus2,
  FileText,
  FolderOpen,
  LifeBuoy,
  Link2Off,
  Loader2,
  Paperclip,
  Pencil,
  Plus,
  Receipt,
  RotateCw,
  Search,
  ShieldCheck,
  Trash2,
  Upload,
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
  PaymentTermSelect,
  QuotaProgressBar,
  ResizableSplitPane,
  StatusBadge,
} from '../components/ui';
import { MandayPackageDrawer } from '../components/mandays/MandayPackageDrawer';
import {
  cancelStagedAttachment,
  Client,
  ClientAttachment,
  ClientAttachmentWithClient,
  ClientDomainSslEntry,
  ClientMandaySummary,
  ClientProjectEntry,
  commitAttachment,
  createClient,
  createClientDomainSsl,
  CustomExtensionsConfig,
  deductMandayTask,
  deleteAttachment,
  deleteClient,
  deleteClientDomainSsl,
  deleteMandayLog,
  deleteMandayPackage,
  deleteRecurringSchedule,
  Document,
  fetchAttachmentsByCategory,
  fetchClientAttachments,
  fetchClientDomainSsl,
  fetchClientMandays,
  fetchClients,
  fetchCustomExtensions,
  fetchDocuments,
  fetchOtherIncome,
  fetchRecurringScheduleItems,
  fetchRecurringSchedules,
  fetchSupportCases,
  generateRecurringScheduleInvoice,
  MandayLog,
  MandayPackage,
  openLocalFile,
  OtherIncomeEntry,
  RecurringSchedule,
  RecurringScheduleItemInput,
  renewClientDomainSsl,
  StagedAttachment,
  stageAttachmentFile,
  SupportCase,
  toggleRecurringSchedule,
  updateClient,
  updateClientDomainSsl,
  updateDocumentMetadata,
  updateMandayLog,
  updateMandayPackage,
  updateRecurringSchedule,
} from '../services/api';
import { usePrimaryCurrency } from '../services/currencyStore';
import { BUILD_IT_PACK_ENABLED } from '../packs/buildFlags';

interface ClientsViewProps {
  onToast: (msg: string) => void;
  onInspectDocument?: (docNo: string) => void;
  onInspectSupportCase?: (caseId: number) => void;
  onNewDocumentForClient?: (clientId: number) => void;
  onNewRecurringForClient?: (clientId: number, projectName?: string) => void;
  onNewSupportCaseForClient?: (clientId: number, projectName?: string) => void;
  openCreateTrigger?: number;
  onConsumeOpenCreate?: () => void;
  openIncomeRecordsTrigger?: number;
  onConsumeOpenIncomeRecords?: () => void;
  exitIncomeRecordsTrigger?: number;
  onConsumeExitIncomeRecords?: () => void;
}

const DEFAULT_TYPES_BY_CATEGORY: Record<string, string[]> = {
  Agreement: [
    'software_license',
    'sla',
    'maintenance_agreement',
    'nda',
    'other_document',
  ],
  PaymentProof: [
    'payment_proof',
    'scanned_cheque',
    'bank_in_txt',
    'payment_ack',
    'other_document',
  ],
  PurchaseOrder: ['purchase_order', 'signed_quotation', 'other_document'],
  Termination: ['project_termination', 'other_document'],
  Proposal: ['proposal', 'signed_quotation', 'other_document'],
  JobStatement: ['manday_statement', 'other_document'],
  NDA: ['nda', 'other_document'],
  SLA: ['sla', 'other_document'],
  General: [
    'software_license',
    'project_termination',
    'signed_quotation',
    'scanned_cheque',
    'bank_in_txt',
    'payment_ack',
    'manday_statement',
    'nda',
    'sla',
    'purchase_order',
    'proposal',
    'other_document',
  ],
};

export function ClientsView({
  onToast,
  onInspectDocument,
  onInspectSupportCase,
  onNewDocumentForClient,
  onNewRecurringForClient,
  onNewSupportCaseForClient,
  openCreateTrigger = 0,
  onConsumeOpenCreate,
  openIncomeRecordsTrigger = 0,
  onConsumeOpenIncomeRecords,
  exitIncomeRecordsTrigger = 0,
  onConsumeExitIncomeRecords,
}: ClientsViewProps) {
  const { t } = useTranslation('clients');
  const primaryCurrency = usePrimaryCurrency();
  const savedClientState = useMemo(() => {
    try {
      return JSON.parse(sessionStorage.getItem('ec_crm_clients_state') || '{}') as {
        selectedClientId?: number | null;
        detailTab?:
          | 'profile'
          | 'documents'
          | 'recurring'
          | 'mandays'
          | 'support'
          | 'domain_ssl'
          | 'attachments';
        filterTab?: 'active' | 'archived' | 'all';
        docSubFilter?: 'all' | 'Quotation' | 'Invoice' | 'Receipt';
        selectedProjectFilter?: string;
      };
    } catch {
      return {};
    }
  }, []);

  const [clients, setClients] = useState<Client[]>([]);
  const [customExt, setCustomExt] = useState<CustomExtensionsConfig | null>(null);
  const itPackOn = BUILD_IT_PACK_ENABLED && Boolean(customExt?.enable_it_industry_pack);
  const [filterTab, setFilterTab] = useState<'active' | 'archived' | 'all'>(
    savedClientState.filterTab || 'active',
  );
  const [searchQuery, setSearchQuery] = useState('');
  const [selectedClient, setSelectedClient] = useState<Client | null>(null);
  const [detailTab, setDetailTab] = useState<
    | 'profile'
    | 'documents'
    | 'recurring'
    | 'mandays'
    | 'support'
    | 'domain_ssl'
    | 'attachments'
  >(savedClientState.detailTab || 'profile');

  // Client 360° Linked Data
  const [attachments, setAttachments] = useState<ClientAttachment[]>([]);
  const [allDocuments, setAllDocuments] = useState<Document[]>([]);
  const [docSubFilter, setDocSubFilter] = useState<'all' | 'Quotation' | 'Invoice' | 'Receipt'>(
    savedClientState.docSubFilter || 'Invoice',
  );
  const [allRecurring, setAllRecurring] = useState<RecurringSchedule[]>([]);
  const [clientMandays, setClientMandays] = useState<ClientMandaySummary | null>(null);
  const [clientCases, setClientCases] = useState<SupportCase[]>([]);
  const [clientOtherIncome, setClientOtherIncome] = useState<OtherIncomeEntry[]>([]);
  const [clientCasesScope, setClientCasesScope] = useState<'active' | 'all'>('active');
  const [clientDomainSsl, setClientDomainSsl] = useState<ClientDomainSslEntry[]>([]);
  const [domainSslFormOpen, setDomainSslFormOpen] = useState(false);
  const [editingDomainSslId, setEditingDomainSslId] = useState<number | null>(null);
  const [dsProject, setDsProject] = useState('');
  const [dsType, setDsType] = useState<'Domain' | 'SSL' | 'Web Hosting'>('Domain');
  const [dsName, setDsName] = useState('');
  const [dsProvider, setDsProvider] = useState('');
  const [dsRefLink, setDsRefLink] = useState('');
  const [dsExpiry, setDsExpiry] = useState(() => new Date().toISOString().slice(0, 10));
  const [dsNotes, setDsNotes] = useState('');
  const [deleteDomainSslTarget, setDeleteDomainSslTarget] =
    useState<ClientDomainSslEntry | null>(null);

  // Client Create / Edit Drawer
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [editingClient, setEditingClient] = useState<Client | null>(null);
  const [formCustomerNo, setFormCustomerNo] = useState('');
  const [formCompanyName, setFormCompanyName] = useState('');
  const [formContact, setFormContact] = useState('');
  const [formEmail, setFormEmail] = useState('');
  const [formPhone, setFormPhone] = useState('');
  const [formAddress, setFormAddress] = useState('');
  const [formStatus, setFormStatus] = useState('Active');
  const [formVisible, setFormVisible] = useState(true);
  const [formNotes, setFormNotes] = useState('');
  const [formCasePattern, setFormCasePattern] = useState('');
  const [formPaymentTerm, setFormPaymentTerm] = useState('SYSTEM_DEFAULT');
  const [formProjects, setFormProjects] = useState<ClientProjectEntry[]>([]);
  const [formError, setFormError] = useState<string | null>(null);

  // Attachment Upload & Drag-and-Drop
  const [isDraggingOver, setIsDraggingOver] = useState(false);
  const [stagedFile, setStagedFile] = useState<StagedAttachment | null>(null);
  const [attachCategory, setAttachCategory] = useState('Agreement');
  const [attachType, setAttachType] = useState('software_license');
  const [customAttachType, setCustomAttachType] = useState('');
  const [attachProject, setAttachProject] = useState('');
  const [attachNotes, setAttachNotes] = useState('');

  // Attachment Deletion Confirmation
  const [deleteTargetAttach, setDeleteTargetAttach] = useState<ClientAttachment | null>(null);
  const [deletePhysicalFile, setDeletePhysicalFile] = useState(false);
  const [deleteTargetMa, setDeleteTargetMa] = useState<RecurringSchedule | null>(null);
  const [deleteTargetIncomeRec, setDeleteTargetIncomeRec] =
    useState<ClientAttachmentWithClient | null>(null);
  const [deleteDrawerProjIdx, setDeleteDrawerProjIdx] = useState<number | null>(null);

  // Central Income Records View
  const [incomeMode, setIncomeMode] = useState(false);
  const [incomeRecords, setIncomeRecords] = useState<ClientAttachmentWithClient[]>([]);
  const [incomeSearch, setIncomeSearch] = useState('');
  const [incomeTypeFilter, setIncomeTypeFilter] = useState('all');

  // Attachment & Document Sub-filters
  const [attachFilterCat, setAttachFilterCat] = useState('all');
  const [attachFilterType, setAttachFilterType] = useState('all');
  const [attachSearch, setAttachSearch] = useState('');
  const [docStatusSubFilter, setDocStatusSubFilter] = useState('all');
  const [hideClientSuperseded, setHideClientSuperseded] = useState(true);

  // Client Deletion Confirmation
  const [confirmDeleteClient, setConfirmDeleteClient] = useState(false);

  // Client Projects (Option B per-project lifecycle tracker)
  const [newProjOpen, setNewProjOpen] = useState(false);
  const [newProjName, setNewProjName] = useState('');
  const [newProjStatus, setNewProjStatus] = useState('Active');
  const [newProjNotes, setNewProjNotes] = useState('');
  const [newProjEmail, setNewProjEmail] = useState('');
  const [newProjPhone, setNewProjPhone] = useState('');
  const [editingProjIdx, setEditingProjIdx] = useState<number | null>(null);
  const [editProjName, setEditProjName] = useState('');
  const [editProjStatus, setEditProjStatus] = useState('Proj: Maintenance');
  const [editProjNotes, setEditProjNotes] = useState('');
  const [editProjEmail, setEditProjEmail] = useState('');
  const [editProjPhone, setEditProjPhone] = useState('');
  const [deletingProjIdx, setDeletingProjIdx] = useState<number | null>(null);
  const [selectedProjectFilter, setSelectedProjectFilter] = useState<string>(
    savedClientState.selectedProjectFilter || 'all',
  );
  const prevClientIdRef = useRef<number | null>(null);

  useEffect(() => {
    if (clients.length === 0 && !selectedClient) return;
    try {
      sessionStorage.setItem(
        'ec_crm_clients_state',
        JSON.stringify({
          selectedClientId: selectedClient?.id ?? null,
          detailTab,
          filterTab,
          docSubFilter,
          selectedProjectFilter,
        }),
      );
    } catch {}
  }, [clients.length, selectedClient?.id, detailTab, filterTab, docSubFilter, selectedProjectFilter]);

  // Client 360° Direct Edit Document Metadata Drawer
  const [editingClientDoc, setEditingClientDoc] = useState<Document | null>(null);
  const [editDocDate, setEditDocDate] = useState('');
  const [editDocStatus, setEditDocStatus] = useState('Sent');
  const [editDocAmount, setEditDocAmount] = useState('0.00');
  const [editDocNotes, setEditDocNotes] = useState('');
  const [editDocProject, setEditDocProject] = useState('');

  // Client 360° Direct Edit Recurring MA Drawer
  const [editingClientMa, setEditingClientMa] = useState<RecurringSchedule | null>(null);
  const [editMaProject, setEditMaProject] = useState('');
  const [editMaTitle, setEditMaTitle] = useState('');
  const [editMaFreq, setEditMaFreq] = useState('Yearly');
  const [editMaBillingDay, setEditMaBillingDay] = useState('1');
  const [editMaNextDate, setEditMaNextDate] = useState('');
  const [editMaAmount, setEditMaAmount] = useState('0.00');
  const [editMaYearAmount, setEditMaYearAmount] = useState('0.00');
  const [editMaWithHosting, setEditMaWithHosting] = useState(false);
  const [editMaHostingProvider, setEditMaHostingProvider] = useState('');
  const [editMaCustomHostingProvider, setEditMaCustomHostingProvider] = useState('');
  const [editMaHostingCost, setEditMaHostingCost] = useState('0.00');
  const [editMaDomainUrl, setEditMaDomainUrl] = useState('');
  const [editMaRef, setEditMaRef] = useState('');
  const [editMaStatus, setEditMaStatus] = useState('Active');
  const [editMaItems, setEditMaItems] = useState<RecurringScheduleItemInput[]>([]);
  const [editMaHideQtyPrice, setEditMaHideQtyPrice] = useState(false);

  // Client Man-Day Package & Task Drawers
  const [pkgDrawerOpen, setPkgDrawerOpen] = useState(false);

  const [taskDrawerOpen, setTaskDrawerOpen] = useState(false);
  const [taskTitle, setTaskTitle] = useState('');
  const [taskDays, setTaskDays] = useState('1.00');
  const [taskStaff, setTaskStaff] = useState('');
  const [taskDate, setTaskDate] = useState(() => new Date().toISOString().slice(0, 10));
  const [taskRef, setTaskRef] = useState('');
  const [taskScope, setTaskScope] = useState('auto');
  const [allowOverage, setAllowOverage] = useState(false);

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
  const [deleteTargetPkg, setDeleteTargetPkg] = useState<MandayPackage | null>(null);

  const [editingLog, setEditingLog] = useState<MandayLog | null>(null);
  const [editLogTitle, setEditLogTitle] = useState('');
  const [editLogPackageId, setEditLogPackageId] = useState('');
  const [editLogDays, setEditLogDays] = useState('1.00');
  const [editLogStaff, setEditLogStaff] = useState('');
  const [editLogDate, setEditLogDate] = useState('');
  const [editLogRef, setEditLogRef] = useState('');
  const [deleteTargetLog, setDeleteTargetLog] = useState<MandayLog | null>(null);
  const [generatingClientMaId, setGeneratingClientMaId] = useState<number | null>(null);

  async function refreshClientMandays() {
    if (!selectedClient) return;
    try {
      const data = await fetchClientMandays(selectedClient.id);
      setClientMandays(data);
    } catch {
      // ignore
    }
  }

  async function handleClientLogTask(e: React.FormEvent) {
    e.preventDefault();
    if (!selectedClient || !taskTitle.trim()) return;
    try {
      const deductPackageId = taskScope.startsWith('pkg:')
        ? Number(taskScope.slice(4))
        : null;
      const deductProjectName = taskScope.startsWith('proj:')
        ? taskScope.slice(5)
        : null;
      await deductMandayTask({
        client_id: selectedClient.id,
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
      onToast(t('manday:toastTaskLogged'));
      await refreshClientMandays();
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    }
  }

  function openClientEditPkg(pkg: MandayPackage) {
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

  async function handleClientSaveEditPkg(e: React.FormEvent) {
    e.preventDefault();
    if (!editingPkg) return;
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
      onToast(t('manday:toastPkgUpdated'));
      await refreshClientMandays();
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleClientDeletePkg() {
    if (!deleteTargetPkg) return;
    try {
      await deleteMandayPackage(deleteTargetPkg.id);
      setDeleteTargetPkg(null);
      onToast(t('manday:toastPkgDeleted'));
      await refreshClientMandays();
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    }
  }

  function openClientEditLog(log: MandayLog) {
    setEditingLog(log);
    setEditLogTitle(log.task_title);
    setEditLogPackageId(log.package_id != null ? String(log.package_id) : '');
    setEditLogDays(Number(log.days_spent).toFixed(2));
    setEditLogStaff(log.performed_by ?? '');
    setEditLogDate(log.task_date);
    setEditLogRef(log.reference_no ?? '');
  }

  async function handleClientSaveEditLog(e: React.FormEvent) {
    e.preventDefault();
    if (!editingLog) return;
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
      onToast(t('manday:toastTaskUpdated'));
      await refreshClientMandays();
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleClientDeleteLog() {
    if (!deleteTargetLog) return;
    try {
      await deleteMandayLog(deleteTargetLog.id);
      setDeleteTargetLog(null);
      onToast(t('manday:toastTaskDeleted'));
      await refreshClientMandays();
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    }
  }

  async function openIncomeRecordsView() {
    setIncomeMode(true);
    try {
      const rows = await fetchAttachmentsByCategory('PaymentProof');
      setIncomeRecords(rows);
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    }
  }

  function formatAttachSize(bytes: number): string {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
  }

  const distinctIncomeTypes = useMemo(() => {
    const s = new Set<string>();
    for (const r of incomeRecords) {
      if (r.attachment_type) s.add(r.attachment_type);
    }
    return Array.from(s).sort();
  }, [incomeRecords]);

  function extractIncomeRecordDate(rec: ClientAttachmentWithClient): string {
    const fn = rec.file_name || '';
    const m8 = fn.match(/(?:^|IN_|Payment_)(20\d{2})(0[1-9]|1[0-2])(0[1-9]|[12]\d|3[01]|[xX]{2})/i);
    if (m8) {
      return `${m8[1]}-${m8[2]}-${m8[3].toUpperCase()}`;
    }
    const m7 = fn.match(/(?:^|IN_)(20\d{2})([1-9])(0[1-9]|[12]\d|3[01])/i);
    if (m7) {
      return `${m7[1]}-0${m7[2]}-${m7[3]}`;
    }
    if (rec.created_at && rec.created_at.length >= 10) {
      return rec.created_at.slice(0, 10);
    }
    return '—';
  }

  const filteredIncomeRecords = useMemo(() => {
    const q = incomeSearch.trim().toLowerCase();
    return incomeRecords
      .filter((r) => {
        if (incomeTypeFilter !== 'all' && r.attachment_type !== incomeTypeFilter) return false;
        if (!q) return true;
        const dStr = extractIncomeRecordDate(r).toLowerCase();
        return (
          r.file_name.toLowerCase().includes(q) ||
          r.company_name.toLowerCase().includes(q) ||
          (r.customer_no || '').toLowerCase().includes(q) ||
          (r.notes || '').toLowerCase().includes(q) ||
          r.attachment_type.toLowerCase().includes(q) ||
          dStr.includes(q)
        );
      })
      .sort((a, b) => {
        const da = extractIncomeRecordDate(a);
        const db = extractIncomeRecordDate(b);
        return db.localeCompare(da) || b.id - a.id;
      });
  }, [incomeRecords, incomeSearch, incomeTypeFilter]);

  async function reloadClients(selectId?: number) {
    const [all, docs, schedules, ext] = await Promise.all([
      fetchClients(),
      fetchDocuments().catch(() => [] as Document[]),
      fetchRecurringSchedules(false).catch(() => [] as RecurringSchedule[]),
      fetchCustomExtensions().catch(() => null),
    ]);
    setClients(all);
    setAllDocuments(docs);
    setAllRecurring(schedules);
    if (ext) setCustomExt(ext);
    if (selectId) {
      const found = all.find((c) => c.id === selectId) || null;
      setSelectedClient(found);
    } else if (selectedClient) {
      const found = all.find((c) => c.id === selectedClient.id) || null;
      setSelectedClient(found);
    } else if (all.length > 0) {
      const restored =
        savedClientState.selectedClientId
          ? all.find((c) => c.id === savedClientState.selectedClientId)
          : undefined;
      const firstActive = all.find((c) => c.is_visible && c.status !== 'Declined');
      setSelectedClient(restored || firstActive || all[0]);
    }
  }

  useEffect(() => {
    reloadClients();
  }, []);

  useEffect(() => {
    setDeleteTargetAttach(null);
    setDeletePhysicalFile(false);
    setDeleteTargetMa(null);
    setConfirmDeleteClient(false);
    setEditingProjIdx(null);
    setDeletingProjIdx(null);
    setDomainSslFormOpen(false);
    setEditingDomainSslId(null);
    setDeleteDomainSslTarget(null);
    if (prevClientIdRef.current !== null && prevClientIdRef.current !== (selectedClient?.id ?? null)) {
      setSelectedProjectFilter('all');
    }
    prevClientIdRef.current = selectedClient?.id ?? null;
    if (!selectedClient) {
      setAttachments([]);
      setClientMandays(null);
      setClientCases([]);
      setClientDomainSsl([]);
      setClientOtherIncome([]);
      return;
    }
    fetchClientAttachments(selectedClient.id)
      .then(setAttachments)
      .catch(() => setAttachments([]));
    fetchClientMandays(selectedClient.id)
      .then(setClientMandays)
      .catch(() => setClientMandays(null));
    fetchSupportCases({ client_id: selectedClient.id })
      .then(setClientCases)
      .catch(() => setClientCases([]));
    fetchOtherIncome({ clientId: selectedClient.id })
      .then(setClientOtherIncome)
      .catch(() => setClientOtherIncome([]));
    if (BUILD_IT_PACK_ENABLED) {
      fetchClientDomainSsl(selectedClient.id)
        .then(setClientDomainSsl)
        .catch(() => setClientDomainSsl([]));
    }
  }, [selectedClient?.id]);

  function openNewDomainSslForm() {
    setEditingDomainSslId(null);
    setDsProject(selectedProjectFilter !== 'all' ? selectedProjectFilter : '');
    setDsType('Domain');
    setDsName('');
    setDsProvider('Cloudflare');
    setDsRefLink('');
    setDsExpiry(new Date(Date.now() + 365 * 86400000).toISOString().slice(0, 10));
    setDsNotes('');
    setDomainSslFormOpen(true);
  }

  function openEditDomainSslForm(entry: ClientDomainSslEntry) {
    setEditingDomainSslId(entry.id);
    setDsProject(entry.project_name || '');
    setDsType(
      (entry.item_type === 'SSL' || entry.item_type === 'Web Hosting'
        ? entry.item_type
        : 'Domain') as 'Domain' | 'SSL' | 'Web Hosting',
    );
    setDsName(entry.domain_name);
    setDsProvider(entry.provider);
    setDsRefLink(entry.reference_link || '');
    setDsExpiry(entry.expiry_date);
    setDsNotes(entry.notes || '');
    setDomainSslFormOpen(true);
  }

  async function handleRenewDomainSsl(entry: ClientDomainSslEntry) {
    if (!selectedClient) return;
    try {
      const updated = await renewClientDomainSsl(entry.id, 1);
      const list = await fetchClientDomainSsl(selectedClient.id);
      setClientDomainSsl(list);
      onToast(t('domainSslRenewedToast', { date: updated.expiry_date }));
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleSaveDomainSsl(e: React.FormEvent) {
    e.preventDefault();
    if (!selectedClient || !dsName.trim()) return;
    try {
      const payload = {
        client_id: selectedClient.id,
        project_name: dsProject.trim() || null,
        item_type: dsType,
        domain_name: dsName.trim(),
        provider: dsProvider.trim(),
        reference_link: dsRefLink.trim() || null,
        expiry_date: dsExpiry.trim(),
        notes: dsNotes.trim() || null,
      };
      if (editingDomainSslId) {
        await updateClientDomainSsl(editingDomainSslId, payload);
      } else {
        await createClientDomainSsl(payload);
      }
      const list = await fetchClientDomainSsl(selectedClient.id);
      setClientDomainSsl(list);
      setDomainSslFormOpen(false);
      setEditingDomainSslId(null);
      onToast(t('domainSslSavedToast'));
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleConfirmDeleteDomainSsl() {
    if (!deleteDomainSslTarget || !selectedClient) return;
    try {
      await deleteClientDomainSsl(deleteDomainSslTarget.id);
      const list = await fetchClientDomainSsl(selectedClient.id);
      setClientDomainSsl(list);
      setDeleteDomainSslTarget(null);
      onToast(t('domainSslDeletedToast'));
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    }
  }

  function extractProjectTokens(projectName: string): string[] {
    const pLower = projectName.toLowerCase().trim();
    const tokens = new Set<string>([pLower]);
    const beforeParen = pLower.split('(')[0]?.trim();
    if (beforeParen && beforeParen.length >= 2) {
      tokens.add(beforeParen);
    }
    const parenMatch = pLower.match(/\(([^)]+)\)/);
    if (parenMatch) {
      const inner = parenMatch[1].trim();
      if (inner.length >= 3) {
        tokens.add(inner);
      }
      const words = inner
        .split(/[\s/&,-]+/)
        .filter((w) => w.length >= 2 && !['and', 'the', 'for', 'system'].includes(w));
      if (words.length >= 2) {
        tokens.add(words.slice(0, 2).join(' '));
      }
      const acronym = inner
        .split(/[\s/&,-]+/)
        .filter((w) => w.length > 0 && !['and', 'of', 'the', 'for'].includes(w))
        .map((w) => w[0])
        .join('');
      if (acronym.length >= 2) {
        tokens.add(acronym);
      }
    }
    return Array.from(tokens);
  }

  function resolveDocProject(client: Client | null, doc: Document): string | null {
    if (doc.reference && doc.reference.trim()) return doc.reference.trim();
    if (!client) return null;
    const projs = client.projects || [];
    if (projs.length === 0) return null;
    const path = (doc.docx_path || doc.pdf_path || '').toLowerCase();
    for (const p of projs) {
      for (const tok of extractProjectTokens(p.name)) {
        if (path.includes(`\\${tok}\\`) || path.includes(`/${tok}/`) || (tok.length >= 4 && path.includes(tok))) {
          return p.name;
        }
      }
    }
    return projs[0]?.name || null;
  }

  function resolveMaProject(client: Client | null, sched: RecurringSchedule): string | null {
    if (sched.project_name && sched.project_name.trim()) return sched.project_name.trim();
    if (!client) return null;
    const projs = client.projects || [];
    if (projs.length === 0) return null;
    const tLower = sched.title.toLowerCase();
    for (const p of projs) {
      const pLower = p.name.toLowerCase();
      if (tLower === pLower || pLower.includes(tLower) || tLower.includes(pLower)) return p.name;
    }
    return projs[0]?.name || null;
  }

  function resolveAttachProject(client: Client | null, att: ClientAttachment): string | null {
    if (!client) return null;
    const projs = client.projects || [];
    if (projs.length === 0) return null;
    const rawNotes = att.notes || '';
    const tagMatch = rawNotes.match(/\[Project:\s*([^\]]+)\]/i);
    if (tagMatch) {
      const tagged = tagMatch[1].trim().toLowerCase();
      const matched = projs.find(
        (p) =>
          p.name.toLowerCase() === tagged ||
          p.name.toLowerCase().includes(tagged) ||
          tagged.includes(p.name.toLowerCase()),
      );
      if (matched) return matched.name;
    }

    const path = (att.file_path || '').toLowerCase();
    const fname = ` ${(att.file_name || '').toLowerCase()} `;
    const notes = rawNotes.toLowerCase();
    const hay = `${path} ${fname} ${notes}`;

    for (const p of projs) {
      const pLower = p.name.toLowerCase();
      if (path.includes(`\\${pLower}\\`) || path.includes(`/${pLower}/`)) return p.name;
      if (notes.includes(`folder: ${pLower}`)) return p.name;
      for (const tok of extractProjectTokens(p.name)) {
        if (tok.length >= 4 && hay.includes(tok)) return p.name;
        if (tok.length >= 2 && (fname.includes(` ${tok} `) || path.includes(`\\${tok}\\`) || path.includes(`/${tok}/`))) {
          return p.name;
        }
      }
    }
    return projs[0]?.name || null;
  }

  function resolvePkgProject(client: Client | null, pkg: MandayPackage): string | null {
    if (!client) return null;
    const projs = client.projects || [];
    if (projs.length === 0) return null;
    const pName = (pkg.package_name || '').toLowerCase();
    for (const p of projs) {
      for (const tok of extractProjectTokens(p.name)) {
        if (tok.length >= 3 && pName.includes(tok)) return p.name;
      }
    }
    if (pkg.invoice_id) {
      const doc = allDocuments.find(
        (d) => d.id === pkg.invoice_id && d.client_id === client.id,
      );
      if (doc) return resolveDocProject(client, doc);
    }
    return projs[0]?.name || null;
  }

  function resolveLogProject(
    client: Client | null,
    log: MandayLog,
    pkgs: MandayPackage[],
  ): string | null {
    if (!client) return null;
    const projs = client.projects || [];
    if (projs.length === 0) return null;
    if (log.package_id) {
      const parentPkg = pkgs.find((p) => p.id === log.package_id);
      if (parentPkg) return resolvePkgProject(client, parentPkg);
    }
    const tName = `${log.task_title || ''} ${log.reference_no || ''}`.toLowerCase();
    for (const p of projs) {
      for (const tok of extractProjectTokens(p.name)) {
        if (tok.length >= 3 && tName.includes(tok)) return p.name;
      }
    }
    return projs[0]?.name || null;
  }

  const allClientDocuments = useMemo(() => {
    if (!selectedClient) return [];
    return allDocuments.filter((d) => d.client_id === selectedClient.id);
  }, [allDocuments, selectedClient?.id]);

  const clientDocuments = useMemo(() => {
    if (!selectedClient) return [];
    if (selectedProjectFilter === 'all') return allClientDocuments;
    return allClientDocuments.filter(
      (d) => resolveDocProject(selectedClient, d) === selectedProjectFilter,
    );
  }, [allClientDocuments, selectedClient, selectedProjectFilter]);

  const baseClientDocuments = useMemo(() => {
    if (hideClientSuperseded && docStatusSubFilter !== 'Superseded') {
      return clientDocuments.filter((d) => d.status !== 'Superseded');
    }
    return clientDocuments;
  }, [clientDocuments, hideClientSuperseded, docStatusSubFilter]);

  const filteredClientDocuments = useMemo(() => {
    return baseClientDocuments.filter((d) => {
      if (docSubFilter !== 'all' && d.doc_type !== docSubFilter) return false;
      if (docStatusSubFilter !== 'all' && d.status !== docStatusSubFilter) return false;
      return true;
    });
  }, [baseClientDocuments, docSubFilter, docStatusSubFilter]);

  async function handleDeleteSelectedClient() {
    if (!selectedClient) return;
    try {
      await deleteClient(selectedClient.id);
      setConfirmDeleteClient(false);
      setSelectedClient(null);
      await reloadClients();
      onToast(t('toastClientDeleted'));
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    }
  }

  async function saveClientProjects(nextProjects: ClientProjectEntry[]) {
    if (!selectedClient) return;
    const activeProjs = nextProjects.filter(
      (p) => !/Closed|Declined|Void|N\/A|Inactive|Cancelled/i.test(p.status),
    );
    const derivedStatus =
      activeProjs.find((p) => p.status.includes('Maintenance'))?.status ||
      activeProjs[0]?.status ||
      nextProjects[0]?.status ||
      selectedClient.status;
    try {
      await updateClient(selectedClient.id, {
        customer_no: selectedClient.customer_no,
        company_name: selectedClient.company_name,
        contact_person: selectedClient.contact_person,
        email: selectedClient.email,
        phone: selectedClient.phone,
        billing_address: selectedClient.billing_address,
        is_visible: selectedClient.is_visible,
        status: derivedStatus,
        notes: selectedClient.notes,
        projects: nextProjects,
      });
      await reloadClients(selectedClient.id);
      onToast(t('toastProjectsUpdated'));
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleAddClientProject(e: React.FormEvent) {
    e.preventDefault();
    if (!selectedClient || !newProjName.trim()) return;
    const current = selectedClient.projects || [];
    const next: ClientProjectEntry[] = [
      ...current,
      {
        name: newProjName.trim(),
        status: newProjStatus,
        notes: newProjNotes.trim() || null,
        owner_email: newProjEmail.trim() || null,
        owner_phone: newProjPhone.trim() || null,
      },
    ];
    setNewProjName('');
    setNewProjNotes('');
    setNewProjEmail('');
    setNewProjPhone('');
    setNewProjOpen(false);
    await saveClientProjects(next);
  }

  function renderClientStatusRollup(c: Client) {
    const projs = c.projects || [];
    if (projs.length === 0) {
      return <StatusBadge status={c.status} />;
    }
    const activeProjs = projs.filter(
      (p) => !/Closed|Declined|Void|N\/A|Inactive|Cancelled/i.test(p.status),
    );
    const source = activeProjs.length > 0 ? activeProjs : projs;
    const counts = new Map<string, number>();
    for (const p of source) {
      counts.set(p.status, (counts.get(p.status) || 0) + 1);
    }
    const tooltip = projs
      .map((p) => `${p.name}: ${p.status}${p.notes ? ` (${p.notes})` : ''}`)
      .join(' • ');
    return (
      <div className="flex flex-wrap items-center gap-1" title={tooltip}>
        {Array.from(counts.entries()).map(([st, cnt]) => (
          <StatusBadge key={st} status={cnt > 1 ? `${st} (${cnt})` : st} />
        ))}
      </div>
    );
  }

  function openEditClientDocDrawer(doc: Document) {
    setEditingClientDoc(doc);
    setEditDocDate(doc.issue_date);
    setEditDocStatus(doc.status);
    setEditDocAmount(doc.total_amount);
    setEditDocNotes(doc.notes || '');
    setEditDocProject(resolveDocProject(selectedClient, doc) || '');
  }

  async function handleSaveClientDoc(e: React.FormEvent) {
    e.preventDefault();
    if (!editingClientDoc) return;
    try {
      await updateDocumentMetadata(editingClientDoc.id, {
        issue_date: editDocDate,
        status: editDocStatus,
        total_amount: editDocAmount || '0.00',
        notes: editDocNotes.trim() || null,
        reference: editDocProject.trim(),
      });
      setEditingClientDoc(null);
      await reloadClients(selectedClient?.id);
      onToast(t('documents:toastUpdated'));
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    }
  }

  function openEditClientMaDrawer(sched: RecurringSchedule) {
    setEditingClientMa(sched);
    setEditMaProject(sched.project_name || '');
    setEditMaTitle(sched.title);
    setEditMaFreq(sched.frequency === 'TwoYears' ? '2-Year' : sched.frequency);
    setEditMaBillingDay(String(sched.billing_day || 1));
    setEditMaNextDate(sched.next_billing_date);
    setEditMaAmount(String(sched.amount || '0.00'));
    setEditMaYearAmount(String(sched.year_amount || sched.amount || '0.00'));
    setEditMaWithHosting(sched.with_hosting);
    const presetProviders = customExt?.hosting_providers ?? [];
    const rawProvider = (sched.hosting_provider || presetProviders[0] || '').trim();
    if (presetProviders.includes(rawProvider)) {
      setEditMaHostingProvider(rawProvider);
      setEditMaCustomHostingProvider('');
    } else if (rawProvider) {
      setEditMaHostingProvider('Other');
      setEditMaCustomHostingProvider(rawProvider === 'Other' ? '' : rawProvider);
    } else {
      setEditMaHostingProvider(presetProviders[0] || 'Other');
      setEditMaCustomHostingProvider('');
    }
    setEditMaHostingCost(String(sched.hosting_cost || '0.00'));
    setEditMaDomainUrl(sched.domain_url || '');
    setEditMaRef(sched.external_id || '');
    setEditMaStatus(sched.status || (sched.is_active ? 'Active' : 'Void'));
    setEditMaItems([]);
    setEditMaHideQtyPrice(Boolean(sched.hide_qty_price));
    void fetchRecurringScheduleItems(sched.id)
      .then((items) => {
        setEditMaItems(
          items.map((it) => ({
            item_code: it.item_code || '',
            description: it.description,
            quantity: String(it.quantity || '1'),
            unit: it.unit || 'yr',
            unit_price: String(it.unit_price || '0.00'),
          })),
        );
      })
      .catch(() => {});
  }

  async function handleSaveClientMa(e: React.FormEvent) {
    e.preventDefault();
    if (!editingClientMa) return;
    try {
      const cleanedItems = editMaItems
        .map((it) => ({
          ...it,
          item_code: it.item_code?.trim() || null,
          description: it.description.trim(),
        }))
        .filter((it) => it.description.length > 0);
      const numAmt = parseFloat(editMaAmount || '0') || 0;
      const yearAmt =
        editMaFreq === 'Monthly'
          ? (numAmt * 12).toFixed(2)
          : editMaFreq === '2-Year'
          ? (numAmt / 2).toFixed(2)
          : numAmt.toFixed(2);
      const resolvedProvider =
        editMaHostingProvider === 'Other'
          ? editMaCustomHostingProvider.trim() || 'Other'
          : editMaHostingProvider;
      await updateRecurringSchedule(editingClientMa.id, {
        title: editMaTitle.trim(),
        frequency: editMaFreq,
        billing_day: Number(editMaBillingDay || 1),
        next_billing_date: editMaNextDate,
        with_hosting: editMaWithHosting,
        hosting_provider: editMaWithHosting ? resolvedProvider || null : null,
        hosting_cost: editMaWithHosting ? editMaHostingCost || '0.00' : '0.00',
        amount: editMaAmount || '0.00',
        year_amount: yearAmt,
        is_active: editMaStatus === 'Active',
        status: editMaStatus,
        domain_url: editMaDomainUrl.trim() || null,
        external_id: editMaRef.trim() || null,
        items: cleanedItems,
        hide_qty_price: editMaHideQtyPrice,
        project_name: editMaProject.trim() || null,
      });
      setEditingClientMa(null);
      await reloadClients(selectedClient?.id);
      onToast(t('recurring:toastUpdated'));
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleToggleClientMa(sched: RecurringSchedule) {
    try {
      await toggleRecurringSchedule(sched.id, !sched.is_active);
      await reloadClients(selectedClient?.id);
      onToast(t('recurring:toastUpdated'));
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    }
  }

  const distinctAttachCategories = useMemo(() => {
    const s = new Set<string>();
    for (const a of attachments) {
      if (a.category) s.add(a.category);
    }
    return Array.from(s).sort();
  }, [attachments]);

  const distinctAttachTypes = useMemo(() => {
    const s = new Set<string>();
    for (const a of attachments) {
      if (attachFilterCat !== 'all' && a.category !== attachFilterCat) continue;
      if (a.attachment_type) s.add(a.attachment_type);
    }
    return Array.from(s).sort();
  }, [attachments, attachFilterCat]);

  const projectFilteredAttachments = useMemo(() => {
    if (!selectedClient) return [];
    if (selectedProjectFilter === 'all') return attachments;
    return attachments.filter(
      (a) => resolveAttachProject(selectedClient, a) === selectedProjectFilter,
    );
  }, [attachments, selectedClient, selectedProjectFilter]);

  const filteredAttachments = useMemo(() => {
    const q = attachSearch.trim().toLowerCase();
    return projectFilteredAttachments.filter((a) => {
      if (attachFilterCat !== 'all' && a.category !== attachFilterCat) return false;
      if (attachFilterType !== 'all' && (a.attachment_type || 'other_document') !== attachFilterType)
        return false;
      if (q) {
        const hay = `${a.file_name} ${a.category} ${a.attachment_type || ''} ${a.notes || ''}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });
  }, [projectFilteredAttachments, attachFilterCat, attachFilterType, attachSearch]);

  const allClientRecurringSchedules = useMemo(() => {
    if (!selectedClient) return [];
    return allRecurring.filter((s) => s.client_id === selectedClient.id);
  }, [allRecurring, selectedClient?.id]);

  const clientRecurringSchedules = useMemo(() => {
    if (!selectedClient) return [];
    if (selectedProjectFilter === 'all') return allClientRecurringSchedules;
    return allClientRecurringSchedules.filter(
      (s) => resolveMaProject(selectedClient, s) === selectedProjectFilter,
    );
  }, [allClientRecurringSchedules, selectedClient, selectedProjectFilter]);

  const projectFilteredPackages = useMemo(() => {
    const pkgs = clientMandays?.packages ?? [];
    if (!selectedClient || selectedProjectFilter === 'all') return pkgs;
    return pkgs.filter(
      (pkg) => resolvePkgProject(selectedClient, pkg) === selectedProjectFilter,
    );
  }, [clientMandays?.packages, selectedClient, selectedProjectFilter, allDocuments]);

  const projectFilteredLogs = useMemo(() => {
    const logs = clientMandays?.logs ?? [];
    const pkgs = clientMandays?.packages ?? [];
    if (!selectedClient || selectedProjectFilter === 'all') return logs;
    return logs.filter(
      (log) => resolveLogProject(selectedClient, log, pkgs) === selectedProjectFilter,
    );
  }, [clientMandays?.logs, clientMandays?.packages, selectedClient, selectedProjectFilter, allDocuments]);

  const projectFilteredMandayBalance = useMemo(() => {
    if (selectedProjectFilter === 'all') {
      return clientMandays?.remaining_balance ?? '0.00';
    }
    const sum = projectFilteredPackages.reduce(
      (acc, pkg) => acc + (parseFloat(pkg.remaining_days) || 0),
      0,
    );
    return sum.toFixed(2);
  }, [selectedProjectFilter, clientMandays?.remaining_balance, projectFilteredPackages]);

  const projectFilteredOtherIncome = useMemo(() => {
    if (selectedProjectFilter === 'all') return clientOtherIncome;
    return clientOtherIncome.filter((e) => e.project_name === selectedProjectFilter);
  }, [clientOtherIncome, selectedProjectFilter]);

  const isClientInActiveTab = (c: Client) => c.is_visible && c.status !== 'Declined';

  const filteredClients = useMemo(() => {
    return clients.filter((c) => {
      if (filterTab === 'active' && !isClientInActiveTab(c)) return false;
      if (filterTab === 'archived' && isClientInActiveTab(c)) return false;
      const q = searchQuery.trim().toLowerCase();
      if (!q) return true;
      return (
        c.company_name.toLowerCase().includes(q) ||
        (c.customer_no || '').toLowerCase().includes(q) ||
        (c.contact_person || '').toLowerCase().includes(q)
      );
    });
  }, [clients, filterTab, searchQuery]);

  useEffect(() => {
    if (openCreateTrigger > 0) {
      openNewClientDrawer();
      onConsumeOpenCreate?.();
    }
  }, [openCreateTrigger]);

  useEffect(() => {
    if (openIncomeRecordsTrigger > 0) {
      void openIncomeRecordsView();
      onConsumeOpenIncomeRecords?.();
    }
  }, [openIncomeRecordsTrigger]);

  useEffect(() => {
    if (exitIncomeRecordsTrigger > 0) {
      setIncomeMode(false);
      onConsumeExitIncomeRecords?.();
    }
  }, [exitIncomeRecordsTrigger]);

  function openNewClientDrawer() {
    setEditingClient(null);
    setFormCustomerNo('');
    setFormCompanyName('');
    setFormContact('');
    setFormEmail('');
    setFormPhone('');
    setFormAddress('');
    setFormStatus('Active');
    setFormVisible(true);
    setFormNotes('');
    setFormCasePattern('');
    setFormPaymentTerm('SYSTEM_DEFAULT');
    setFormProjects([]);
    setDrawerOpen(true);
  }

  function openEditClientDrawer(c: Client) {
    setEditingClient(c);
    setFormCustomerNo(c.customer_no || '');
    setFormCompanyName(c.company_name);
    setFormContact(c.contact_person || '');
    setFormEmail(c.email || '');
    setFormPhone(c.phone || '');
    setFormAddress(c.billing_address || '');
    setFormStatus(c.status);
    setFormVisible(c.is_visible);
    setFormNotes(c.notes || '');
    setFormCasePattern(c.case_pattern || '');
    setFormPaymentTerm(c.payment_term || 'SYSTEM_DEFAULT');
    setFormProjects(c.projects ? c.projects.map((p) => ({ ...p })) : []);
    setDrawerOpen(true);
  }

  async function handleSaveClient(e?: React.FormEvent) {
    if (e) e.preventDefault();
    if (!formCompanyName.trim()) {
      const msg = t('common:validation.fieldRequired', { field: t('fieldCompanyName') });
      setFormError(msg);
      onToast(msg);
      return;
    }
    setFormError(null);
    const cleanedProjects = formProjects
      .map((p) => ({
        name: p.name.trim(),
        status: p.status,
        notes: p.notes?.trim() || null,
        owner_email: p.owner_email?.trim() || null,
        owner_phone: p.owner_phone?.trim() || null,
      }))
      .filter((p) => p.name.length > 0);
    const activeProjs = cleanedProjects.filter(
      (p) => !/Closed|Declined|Void|N\/A|Inactive|Cancelled/i.test(p.status),
    );
    const effectiveStatus =
      cleanedProjects.length > 0
        ? activeProjs.find((p) => p.status.includes('Maintenance'))?.status ||
          activeProjs[0]?.status ||
          cleanedProjects[0].status
        : formStatus;
    try {
      if (editingClient) {
        const effectiveVisible =
          effectiveStatus === 'Declined' && cleanedProjects.length === 0
            ? false
            : !isClientInActiveTab(editingClient) && effectiveStatus === 'Active'
            ? true
            : formVisible;
        const updated = await updateClient(editingClient.id, {
          customer_no: formCustomerNo.trim() || null,
          company_name: formCompanyName.trim(),
          contact_person: formContact.trim() || null,
          email: formEmail.trim() || null,
          phone: formPhone.trim() || null,
          billing_address: formAddress.trim() || null,
          is_visible: effectiveVisible,
          status: effectiveStatus,
          notes: formNotes.trim() || null,
          projects: cleanedProjects,
          case_pattern: formCasePattern.trim() || null,
          payment_term:
            formPaymentTerm === 'SYSTEM_DEFAULT' ? 'SYSTEM_DEFAULT' : formPaymentTerm,
        });
        setDrawerOpen(false);
        setFilterTab(isClientInActiveTab(updated) ? 'active' : 'archived');
        await reloadClients(updated.id);
      } else {
        const effectiveVisible =
          effectiveStatus === 'Declined' && cleanedProjects.length === 0
            ? false
            : formVisible;
        const created = await createClient({
          customer_no: formCustomerNo.trim() || null,
          company_name: formCompanyName.trim(),
          contact_person: formContact.trim() || null,
          email: formEmail.trim() || null,
          phone: formPhone.trim() || null,
          billing_address: formAddress.trim() || null,
          is_visible: effectiveVisible,
          status: effectiveStatus,
          notes: formNotes.trim() || null,
          projects: cleanedProjects,
          case_pattern: formCasePattern.trim() || null,
          payment_term:
            formPaymentTerm === 'SYSTEM_DEFAULT' ? 'SYSTEM_DEFAULT' : formPaymentTerm,
        });
        setDrawerOpen(false);
        setFilterTab(isClientInActiveTab(created) ? 'active' : 'archived');
        await reloadClients(created.id);
      }
      onToast(t('clientSavedToast'));
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    }
  }

  async function stageSelectedFile(file: File) {
    try {
      const staged = await stageAttachmentFile(file);
      setStagedFile(staged);
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleFileInputStage(e: React.ChangeEvent<HTMLInputElement>) {
    const file = e.target.files?.[0];
    if (!file) return;
    await stageSelectedFile(file);
    e.target.value = '';
  }

  async function handleDropFile(e: React.DragEvent<HTMLLabelElement>) {
    e.preventDefault();
    e.stopPropagation();
    setIsDraggingOver(false);
    const file = e.dataTransfer.files?.[0];
    if (!file) return;
    await stageSelectedFile(file);
  }

  function handleCategoryChange(newCat: string) {
    setAttachCategory(newCat);
    const types = DEFAULT_TYPES_BY_CATEGORY[newCat] || DEFAULT_TYPES_BY_CATEGORY.General;
    if (types.length > 0) {
      setAttachType(types[0]);
    }
  }

  useEffect(() => {
    setAttachProject(selectedProjectFilter !== 'all' ? selectedProjectFilter : '');
  }, [selectedProjectFilter, selectedClient?.id]);

  async function handleCommitAttachment() {
    if (!selectedClient || !stagedFile) return;
    const resolvedType =
      (attachType === 'other_document' || attachType === 'Other Document') &&
      customAttachType.trim()
        ? customAttachType.trim()
        : attachType;
    const trimmedNotes = attachNotes.trim();
    const effectiveProject = attachProject.trim();
    const finalNotes =
      effectiveProject && !/\[Project:\s*[^\]]+\]/i.test(trimmedNotes)
        ? trimmedNotes
          ? `[Project: ${effectiveProject}] ${trimmedNotes}`
          : `[Project: ${effectiveProject}]`
        : trimmedNotes || null;
    try {
      await commitAttachment({
        client_id: selectedClient.id,
        staging_token: stagedFile.staging_token,
        category: attachCategory,
        attachment_type: resolvedType,
        notes: finalNotes,
      });
      setStagedFile(null);
      setAttachNotes('');
      setCustomAttachType('');
      const list = await fetchClientAttachments(selectedClient.id);
      setAttachments(list);
      onToast(t('attachCommittedToast'));
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleCancelStaging() {
    if (!stagedFile) return;
    try {
      await cancelStagedAttachment(stagedFile.staging_token);
      setStagedFile(null);
      setAttachNotes('');
      setCustomAttachType('');
      onToast(t('attachCancelledToast'));
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleConfirmDeleteAttachment() {
    if (!deleteTargetAttach) return;
    try {
      await deleteAttachment(deleteTargetAttach.id, deletePhysicalFile);
      setDeleteTargetAttach(null);
      setDeletePhysicalFile(false);
      if (selectedClient) {
        const list = await fetchClientAttachments(selectedClient.id);
        setAttachments(list);
      }
      if (incomeMode) {
        const rows = await fetchAttachmentsByCategory('PaymentProof');
        setIncomeRecords(rows);
      }
      onToast(t('toastAttachDeleted'));
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleDeleteClientRecurring(sched: RecurringSchedule) {
    try {
      await deleteRecurringSchedule(sched.id);
      setDeleteTargetMa(null);
      const schedules = await fetchRecurringSchedules(false);
      setAllRecurring(schedules);
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    }
  }

  const columns: DenseTableColumn<Client>[] = [
    {
      key: 'customer_no',
      header: t('colCustomerNo'),
      sortable: true,
      sortValue: (c) => c.customer_no || 'ZZZ',
      render: (c) => {
        const isSelected = selectedClient?.id === c.id;
        return (
          <span
            className={`inline-flex items-center gap-1.5 whitespace-nowrap font-mono ${
              isSelected ? 'font-bold text-blue-700' : 'font-semibold text-blue-600'
            }`}
          >
            {isSelected && <span className="h-1.5 w-1.5 rounded-full bg-blue-600" />}
            <span>{c.customer_no || '—'}</span>
          </span>
        );
      },
    },
    {
      key: 'company_name',
      header: t('colCompany'),
      sortable: true,
      sortValue: (c) => c.company_name,
      render: (c) => (
        <div
          className="flex max-w-[155px] items-center gap-2.5 xl:max-w-[210px]"
          title={c.company_name}
        >
          <CompanyAvatar name={c.company_name} />
          <span className="truncate font-medium text-slate-900">{c.company_name}</span>
        </div>
      ),
    },
    {
      key: 'status',
      header: t('colStatus'),
      sortable: true,
      sortValue: (c) => c.status,
      render: (c) => renderClientStatusRollup(c),
    },
  ];

  const extractIncomeRecordProject = (rec: ClientAttachmentWithClient): string => {
    const m = (rec.notes || '').match(/\[Project:\s*([^\]]+)\]/i);
    return m ? m[1].trim() : '';
  };

  const stripIncomeProjectFromNotes = (notes: string | null | undefined): string => {
    if (!notes) return '';
    return notes
      .replace(/\s*·?\s*\[Project:\s*[^\]]+\]\s*·?\s*/gi, ' · ')
      .replace(/^\s*·\s*|\s*·\s*$/g, '')
      .trim();
  };

  const incomeColumns: DenseTableColumn<ClientAttachmentWithClient>[] = [
    {
      key: 'date',
      header: t('incomeColDate'),
      sortable: true,
      sortValue: (rec) => extractIncomeRecordDate(rec),
      render: (rec) => (
        <span className="whitespace-nowrap font-mono text-xs text-slate-700 tabular-nums">
          {extractIncomeRecordDate(rec)}
        </span>
      ),
    },
    {
      key: 'source_kind',
      header: t('incomeColSource'),
      sortable: true,
      sortValue: (rec) => rec.source_kind || 'Client',
      render: (rec) =>
        rec.source_kind === 'OtherIncome' ? (
          <span className="inline-flex whitespace-nowrap rounded-md bg-blue-50 px-2 py-0.5 text-[11px] font-medium text-blue-700 ring-1 ring-inset ring-blue-600/20">
            {t('incomeSourceOther')}
          </span>
        ) : (
          <span className="inline-flex whitespace-nowrap rounded-md bg-emerald-50 px-2 py-0.5 text-[11px] font-medium text-emerald-700 ring-1 ring-inset ring-emerald-600/20">
            {t('incomeSourceClient')}
          </span>
        ),
    },
    {
      key: 'client',
      header: t('incomeColClient'),
      sortable: true,
      sortValue: (rec) => `${rec.customer_no || 'ZZZ'}_${rec.company_name}`,
      render: (rec) =>
        rec.source_kind === 'OtherIncome' && !rec.client_id ? (
          <span className="italic text-slate-500">{t('incomeClientGeneral')}</span>
        ) : (
          <span className="font-medium text-slate-900">
            {rec.customer_no && (
              <span className="mr-1.5 font-mono text-blue-600">#{rec.customer_no}</span>
            )}
            {rec.company_name}
          </span>
        ),
    },
    {
      key: 'project',
      header: t('incomeColProject'),
      sortable: true,
      sortValue: (rec) => extractIncomeRecordProject(rec) || 'ZZZ',
      render: (rec) => {
        const proj = extractIncomeRecordProject(rec);
        return proj ? (
          <span className="inline-flex rounded bg-blue-50 px-2 py-0.5 text-[11px] font-medium text-blue-700">
            {proj}
          </span>
        ) : (
          <span className="text-slate-400">—</span>
        );
      },
    },
    {
      key: 'file_name',
      header: t('attachColFile'),
      sortable: true,
      sortValue: (rec) => rec.file_name,
      render: (rec) => <span className="font-mono text-slate-900">{rec.file_name}</span>,
    },
    {
      key: 'attachment_type',
      header: t('attachColType'),
      sortable: true,
      sortValue: (rec) => rec.attachment_type || '',
      render: (rec) => (
        <span className="text-slate-700">{formatAttachType(rec.attachment_type)}</span>
      ),
    },
    {
      key: 'notes',
      header: t('attachNotesLabel'),
      sortable: true,
      sortValue: (rec) => stripIncomeProjectFromNotes(rec.notes),
      render: (rec) => {
        const cleaned = stripIncomeProjectFromNotes(rec.notes);
        return <span className="block max-w-xs truncate text-slate-600">{cleaned || '—'}</span>;
      },
    },
    {
      key: 'file_size',
      header: t('attachColSize'),
      sortable: true,
      sortValue: (rec) => rec.file_size,
      render: (rec) => (
        <span className="whitespace-nowrap font-mono tabular-nums text-slate-600">
          {formatAttachSize(rec.file_size)}
        </span>
      ),
    },
    {
      key: 'actions',
      header: t('attachColActions'),
      align: 'right',
      render: (rec) => (
        <div className="inline-flex items-center gap-1.5">
          <ActionTooltip content={t('tooltipOpenAttach')} align="right">
            <button
              type="button"
              onClick={() => void openLocalFile(rec.file_path, false)}
              className="inline-flex items-center gap-1 rounded border border-slate-300 bg-white px-2 py-1 text-[11px] font-medium text-slate-700 hover:bg-slate-50"
            >
              <ExternalLink className="h-3 w-3 text-blue-600" />
              <span>{t('openFileBtn')}</span>
            </button>
          </ActionTooltip>
          <ActionTooltip content={t('tooltipFolderAttach')} align="right">
            <button
              type="button"
              onClick={() => void openLocalFile(rec.file_path, true)}
              className="inline-flex items-center gap-1 rounded border border-slate-300 bg-white px-2 py-1 text-[11px] font-medium text-slate-700 hover:bg-slate-50"
            >
              <FolderOpen className="h-3 w-3 text-slate-600" />
              <span>{t('showInFolderBtn')}</span>
            </button>
          </ActionTooltip>
          <ActionTooltip content={t('tooltipDeleteAttach')} align="right">
            <button
              type="button"
              onClick={() => setDeleteTargetIncomeRec(rec)}
              className="inline-flex items-center gap-1 rounded border border-rose-200 bg-rose-50 px-2 py-1 text-[11px] font-medium text-rose-700 hover:bg-rose-100"
            >
              <Trash2 className="h-3 w-3" />
            </button>
          </ActionTooltip>
        </div>
      ),
    },
  ];

  const clientDocColumns: DenseTableColumn<Document>[] = [
    {
      key: 'doc_number',
      header: t('colDocNo'),
      sortable: true,
      sortValue: (doc) => doc.doc_number,
      render: (doc) => (
        <button
          type="button"
          onClick={() => onInspectDocument?.(doc.doc_number)}
          title={t('previewInStudioTooltip')}
          className="inline-flex items-center gap-1 font-mono font-semibold text-blue-600 hover:text-blue-800 hover:underline tabular-nums"
        >
          <span>{doc.doc_number}</span>
          <ExternalLink className="h-3 w-3" />
        </button>
      ),
    },
    ...((selectedClient?.projects?.length ?? 0) > 1
      ? [
          {
            key: 'project',
            header: t('colProject'),
            sortable: true,
            sortValue: (doc: Document) => resolveDocProject(selectedClient, doc) || '',
            render: (doc: Document) => {
              const proj = resolveDocProject(selectedClient, doc);
              return proj ? (
                <span className="inline-flex items-center rounded-md border border-slate-200 bg-slate-50 px-2 py-0.5 text-[11px] font-medium text-slate-700">
                  {proj}
                </span>
              ) : (
                <span className="text-slate-400">—</span>
              );
            },
          },
        ]
      : []),
    {
      key: 'doc_type',
      header: t('colDocType'),
      sortable: true,
      sortValue: (doc) => doc.doc_type,
      render: (doc) => <span className="text-slate-700">{doc.doc_type}</span>,
    },
    {
      key: 'issue_date',
      header: t('colIssueDate'),
      sortable: true,
      sortValue: (doc) => doc.issue_date,
      render: (doc) => <DateDisplay date={doc.issue_date} />,
    },
    {
      key: 'total_amount',
      header: t('colAmount'),
      align: 'right',
      sortable: true,
      sortValue: (doc) => Number(doc.total_amount || 0),
      render: (doc) => (
        <CurrencyDisplay
          amount={doc.total_amount}
          currency={doc.currency}
          className="font-semibold"
        />
      ),
    },
    {
      key: 'status',
      header: t('colStatus'),
      sortable: true,
      sortValue: (doc) => doc.status,
      render: (doc) => (
        <div className="flex flex-wrap items-center gap-1.5">
          <StatusBadge status={doc.status} />
          {(Boolean(doc.settled_by_mandays) || /settled via.*man-day/i.test(doc.notes || '')) && (
            <span
              title={doc.notes || ''}
              className="inline-flex items-center rounded bg-amber-100 px-1.5 py-0.5 font-mono text-[10px] font-semibold text-amber-800"
            >
              {t('settledViaMandaysBadge')}
            </span>
          )}
        </div>
      ),
    },
    {
      key: 'actions',
      header: t('attachColActions'),
      align: 'right',
      render: (doc) => (
        <div className="inline-flex items-center gap-1">
          <button
            type="button"
            onClick={() => onInspectDocument?.(doc.doc_number)}
            title={t('previewInStudioTooltip')}
            className="inline-flex items-center gap-1 rounded border border-blue-200 bg-blue-50 px-2 py-0.5 text-[11px] font-medium text-blue-700 hover:bg-blue-100"
            data-testid={`client-preview-doc-${doc.id}`}
          >
            <Eye className="h-3 w-3 text-blue-600" />
            <span>{t('previewInStudioBtn')}</span>
          </button>
          <button
            type="button"
            onClick={() => onInspectDocument?.(doc.doc_number)}
            title={t('previewInStudioTooltip')}
            className="inline-flex items-center gap-1 rounded border border-slate-200 bg-white px-2 py-0.5 text-[11px] font-medium text-slate-700 hover:bg-slate-50"
            data-testid={`client-edit-doc-${doc.id}`}
          >
            <Pencil className="h-3 w-3 text-blue-600" />
            <span>{t('common:actions.edit')}</span>
          </button>
          {doc.pdf_path && (
            <button
              type="button"
              onClick={() => void openLocalFile(doc.pdf_path as string, false)}
              className="inline-flex items-center gap-1 rounded border border-slate-300 bg-white px-2 py-0.5 text-[11px] font-medium text-blue-700 hover:bg-blue-50"
            >
              <ExternalLink className="h-3 w-3" />
              <span>{t('previewPdfBtn')}</span>
            </button>
          )}
          {doc.docx_path && (
            <button
              type="button"
              onClick={() => void openLocalFile(doc.docx_path as string, false)}
              className="inline-flex items-center gap-1 rounded border border-slate-300 bg-white px-2 py-0.5 text-[11px] font-medium text-slate-700 hover:bg-slate-50"
            >
              <FileText className="h-3 w-3" />
              <span>{t('openWordBtn')}</span>
            </button>
          )}
          {(doc.pdf_path || doc.docx_path) && (
            <button
              type="button"
              onClick={() =>
                void openLocalFile((doc.pdf_path || doc.docx_path) as string, true)
              }
              className="inline-flex items-center rounded border border-slate-300 bg-white px-1.5 py-0.5 text-[11px] text-slate-600 hover:bg-slate-50"
              title={t('tooltipFolderAttach')}
            >
              <FolderOpen className="h-3 w-3" />
            </button>
          )}
        </div>
      ),
    },
  ];

  const clientRecurringColumns: DenseTableColumn<RecurringSchedule>[] = [
    {
      key: 'title',
      header: t('colMaTitle'),
      sortable: true,
      sortValue: (s) => s.title,
      render: (s) => <span className="font-medium text-slate-900">{s.title}</span>,
    },
    {
      key: 'frequency',
      header: t('colMaFreq'),
      sortable: true,
      nowrap: true,
      sortValue: (s) => s.frequency,
      render: (s) => (
        <span className="inline-block whitespace-nowrap font-mono text-slate-700">
          {s.frequency === 'Monthly'
            ? t('recurring:freqMonthly')
            : s.frequency === 'Yearly'
              ? t('recurring:freqYearly')
              : t('recurring:freqTwoYears')}
        </span>
      ),
    },
    {
      key: 'next_billing_date',
      header: t('colMaNextDate'),
      sortable: true,
      nowrap: true,
      sortValue: (s) => s.next_billing_date,
      render: (s) => <DateDisplay date={s.next_billing_date} />,
    },
    {
      key: 'amount',
      header: t('colMaAmount'),
      align: 'right',
      sortable: true,
      nowrap: true,
      sortValue: (s) => Number(s.amount || 0),
      render: (s) => <CurrencyDisplay amount={s.amount} className="whitespace-nowrap font-semibold" />,
    },
    {
      key: 'hosting_cost',
      header: t('colMaHosting'),
      align: 'right',
      sortable: true,
      nowrap: true,
      sortValue: (s) => (s.with_hosting ? Number(s.hosting_cost || 0) : -1),
      render: (s) =>
        s.with_hosting ? (
          <span className="whitespace-nowrap">
            <CurrencyDisplay amount={s.hosting_cost} />
            {Number(s.hosting_cost) > 0 && (
              <span className="ml-1 text-[10px] text-slate-400">/ yr</span>
            )}
          </span>
        ) : (
          <span className="text-slate-400">—</span>
        ),
    },
    {
      key: 'status',
      header: t('colStatus'),
      sortable: true,
      nowrap: true,
      sortValue: (s) => s.status || (s.is_active ? 'Active' : 'Void'),
      render: (s) => (
        <button
          type="button"
          onClick={() => void handleToggleClientMa(s)}
          className="cursor-pointer"
          title={t('common:actions.edit')}
        >
          <StatusBadge status={s.status || (s.is_active ? 'Active' : 'Void')} />
        </button>
      ),
    },
    {
      key: 'actions',
      header: t('attachColActions'),
      align: 'right',
      nowrap: true,
      render: (s) => (
        <div className="inline-flex items-center gap-1 whitespace-nowrap">
          {s.is_active && (
            <button
              type="button"
              data-testid={`client-create-ma-invoice-${s.id}`}
              disabled={generatingClientMaId !== null}
              onClick={async () => {
                if (generatingClientMaId !== null) return;
                setGeneratingClientMaId(s.id);
                try {
                  const res = await generateRecurringScheduleInvoice(s.id);
                  const formattedAmt = `${primaryCurrency} ${Number(res.invoice.total_amount || 0).toLocaleString('en-HK', {
                    minimumFractionDigits: 2,
                    maximumFractionDigits: 2,
                  })}`;
                  onToast(
                    t('recurring:toastInvoiceGenerated', {
                      docNumber: res.invoice.doc_number,
                      amount: formattedAmt,
                      nextDate: res.updated_schedule.next_billing_date,
                    }),
                  );
                  setAllRecurring((prev) =>
                    prev.map((item) =>
                      item.id === res.updated_schedule.id ? res.updated_schedule : item,
                    ),
                  );
                  setAllDocuments((prev) => [res.invoice, ...prev]);
                } catch (err) {
                  onToast(err instanceof Error ? err.message : String(err));
                } finally {
                  setGeneratingClientMaId(null);
                }
              }}
              className="inline-flex shrink-0 whitespace-nowrap items-center gap-1 rounded border border-blue-200 bg-blue-50 px-2 py-0.5 text-[11px] font-medium text-blue-700 hover:bg-blue-100 disabled:cursor-not-allowed disabled:opacity-60"
            >
              {generatingClientMaId === s.id ? (
                <Loader2 className="h-3 w-3 animate-spin text-blue-600" />
              ) : (
                <FilePlus2 className="h-3 w-3 text-blue-600" />
              )}
              <span className="whitespace-nowrap">
                {generatingClientMaId === s.id ? t('recurring:creatingInvoiceBtn') : t('recurring:createInvoiceBtn')}
              </span>
            </button>
          )}
          <button
            type="button"
            onClick={() => openEditClientMaDrawer(s)}
            className="inline-flex shrink-0 whitespace-nowrap items-center gap-1 rounded border border-slate-200 bg-white px-2 py-0.5 text-[11px] font-medium text-slate-700 hover:bg-slate-50"
            data-testid={`client-edit-ma-${s.id}`}
          >
            <Pencil className="h-3 w-3 text-blue-600" />
            <span className="whitespace-nowrap">{t('common:actions.edit')}</span>
          </button>
          <button
            type="button"
            data-testid={`client-delete-ma-${s.id}`}
            onClick={() => setDeleteTargetMa(s)}
            className="inline-flex shrink-0 whitespace-nowrap items-center gap-1 rounded border border-rose-200 bg-rose-50 px-2 py-0.5 text-[11px] font-medium text-rose-700 hover:bg-rose-100"
          >
            <Trash2 className="h-3 w-3" />
          </button>
        </div>
      ),
    },
  ];

  const KNOWN_ATTACH_CATEGORIES = [
    'Agreement',
    'PaymentProof',
    'PurchaseOrder',
    'Termination',
    'Proposal',
    'NDA',
    'SLA',
    'JobStatement',
    'General',
  ];

  const formatAttachCategory = (cat: string) =>
    KNOWN_ATTACH_CATEGORIES.includes(cat) ? t(`attachCategories.${cat}`) : cat;

  function formatAttachType(tp?: string | null) {
    const key = tp || 'other_document';
    const fromAttach = t(`attachmentTypes.${key}`, { defaultValue: '__MISSING__' });
    if (fromAttach !== '__MISSING__') return fromAttach;
    return t(`otherIncome:channels.${key}`, { defaultValue: key });
  }

  const getAttachCategoryClass = (cat: string) => {
    switch (cat) {
      case 'PaymentProof':
        return 'bg-emerald-50 text-emerald-700 ring-1 ring-inset ring-emerald-600/20';
      case 'JobStatement':
        return 'bg-blue-50 text-blue-700 ring-1 ring-inset ring-blue-600/20';
      case 'PurchaseOrder':
        return 'bg-amber-50 text-amber-700 ring-1 ring-inset ring-amber-600/20';
      case 'Termination':
        return 'bg-rose-50 text-rose-700 ring-1 ring-inset ring-rose-600/20';
      case 'Proposal':
        return 'bg-indigo-50 text-indigo-700 ring-1 ring-inset ring-indigo-600/20';
      default:
        return 'bg-slate-100 text-slate-700 ring-1 ring-inset ring-slate-500/15';
    }
  };

  const attachColumns: DenseTableColumn<ClientAttachment>[] = [
    {
      key: 'file_name',
      header: t('attachColFile'),
      sortable: true,
      sortValue: (att) => att.file_name,
      render: (att) => (
        <span className="font-mono font-medium text-slate-900">{att.file_name}</span>
      ),
    },
    {
      key: 'category',
      header: t('attachColCategory'),
      sortable: true,
      sortValue: (att) => formatAttachCategory(att.category),
      render: (att) => (
        <span
          className={`inline-flex whitespace-nowrap rounded-md px-2 py-0.5 text-[11px] font-medium ${getAttachCategoryClass(
            att.category
          )}`}
        >
          {formatAttachCategory(att.category)}
        </span>
      ),
    },
    {
      key: 'attachment_type',
      header: t('attachColType'),
      sortable: true,
      sortValue: (att) => att.attachment_type || 'other_document',
      render: (att) => (
        <span className="text-slate-700">{formatAttachType(att.attachment_type)}</span>
      ),
    },
    {
      key: 'file_size',
      header: t('attachColSize'),
      sortable: true,
      sortValue: (att) => att.file_size,
      render: (att) => (
        <span className="font-mono tabular-nums text-slate-600">
          {formatAttachSize(att.file_size)}
        </span>
      ),
    },
    {
      key: 'created_at',
      header: t('attachColDate'),
      sortable: true,
      sortValue: (att) => att.created_at,
      render: (att) => <DateDisplay date={att.created_at.slice(0, 10)} />,
    },
    {
      key: 'actions',
      header: t('attachColActions'),
      align: 'right',
      render: (att) => (
        <div className="inline-flex items-center gap-1">
          <ActionTooltip content={t('tooltipOpenAttach')} align="right">
            <button
              type="button"
              onClick={() => void openLocalFile(att.file_path, false)}
              className="inline-flex items-center gap-1 rounded border border-slate-300 bg-white px-2 py-0.5 text-[11px] font-medium text-slate-700 hover:bg-slate-50"
            >
              <ExternalLink className="h-3 w-3 text-blue-600" />
              <span>{t('openFileBtn')}</span>
            </button>
          </ActionTooltip>
          <ActionTooltip content={t('tooltipFolderAttach')} align="right">
            <button
              type="button"
              onClick={() => void openLocalFile(att.file_path, true)}
              className="inline-flex items-center gap-1 rounded border border-slate-300 bg-white px-2 py-0.5 text-[11px] font-medium text-slate-700 hover:bg-slate-50"
            >
              <FolderOpen className="h-3 w-3 text-slate-600" />
            </button>
          </ActionTooltip>
          <ActionTooltip content={t('tooltipDeleteAttach')} align="right">
            <button
              type="button"
              data-testid={`delete-attachment-${att.id}`}
              onClick={() => {
                setDeleteTargetAttach(att);
                setDeletePhysicalFile(false);
              }}
              className="inline-flex items-center gap-1 rounded border border-rose-200 bg-rose-50 px-2 py-0.5 text-[11px] font-medium text-rose-700 hover:bg-rose-100"
            >
              <Trash2 className="h-3 w-3" />
            </button>
          </ActionTooltip>
        </div>
      ),
    },
  ];

  const availableTypes =
    DEFAULT_TYPES_BY_CATEGORY[attachCategory] || DEFAULT_TYPES_BY_CATEGORY.General;

  return (
    <div className="w-full space-y-4" data-testid="clients-view">
      <div className="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
        <div>
          <h2 className="text-lg font-semibold tracking-tight text-slate-900" data-testid="clients-heading">
            {incomeMode ? t('incomeRecordsTitle') : t('title')}
          </h2>
          <p className="text-xs text-slate-600">{incomeMode ? t('incomeRecordsDesc') : t('subtitle')}</p>
        </div>
        <div className="flex items-center gap-2">
          {!incomeMode && (
            <>
              <ActionTooltip content={t('tooltipIncomeRecords')} align="right" side="bottom">
                <button
                  type="button"
                  data-testid="income-records-toggle-btn"
                  onClick={() => void openIncomeRecordsView()}
                  className="inline-flex items-center gap-1.5 rounded-md border border-slate-300 bg-white px-3 py-2 text-xs font-medium text-slate-700 shadow-sm hover:bg-slate-50"
                >
                  <Receipt className="h-3.5 w-3.5 text-blue-600" />
                  <span>{t('incomeRecordsBtn')}</span>
                </button>
              </ActionTooltip>
              <ActionTooltip content={t('tooltipNewClient')} align="right" side="bottom">
                <button
                  type="button"
                  data-testid="new-client-btn"
                  onClick={openNewClientDrawer}
                  className="inline-flex items-center gap-1.5 rounded-md bg-blue-600 px-3.5 py-2 text-xs font-medium text-white shadow-sm hover:bg-blue-700"
                >
                  <Plus className="h-3.5 w-3.5" />
                  <span>{t('newClientBtn')}</span>
                </button>
              </ActionTooltip>
            </>
          )}
        </div>
      </div>

      {incomeMode ? (
        <div className="space-y-4" data-testid="income-records-panel">
          <div className="flex flex-wrap items-center gap-2.5">
            <div className="relative w-72">
              <Search className="pointer-events-none absolute left-3 top-2.5 h-3.5 w-3.5 text-slate-400" />
              <input
                type="text"
                value={incomeSearch}
                onChange={(e) => setIncomeSearch(e.target.value)}
                placeholder={t('incomeSearchPlaceholder')}
                className="w-full rounded-md border border-slate-300 bg-white py-1.5 pl-8 pr-3 text-xs text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500"
              />
            </div>
            <select
              data-testid="income-type-filter"
              value={incomeTypeFilter}
              onChange={(e) => setIncomeTypeFilter(e.target.value)}
              className="rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs font-medium text-slate-700"
            >
              <option value="all">{t('filterAllTypes')}</option>
              {distinctIncomeTypes.map((tp) => (
                <option key={tp} value={tp}>
                  {formatAttachType(tp)}
                </option>
              ))}
            </select>
          </div>
          {deleteTargetIncomeRec && (
            <div
              data-testid="income-record-delete-confirm"
              className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-rose-200 border-l-4 border-l-rose-600 bg-rose-50 p-3 text-xs text-rose-900 shadow-sm"
            >
              <div className="font-semibold">
                {t('confirmDeleteAttachPrompt', { fileName: deleteTargetIncomeRec.file_name })}
              </div>
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={() => setDeleteTargetIncomeRec(null)}
                  className="rounded-md border border-slate-300 bg-white px-2.5 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50"
                >
                  {t('cancelBtn')}
                </button>
                <button
                  type="button"
                  onClick={() => {
                    const targetId = deleteTargetIncomeRec.id;
                    setDeleteTargetIncomeRec(null);
                    void deleteAttachment(targetId, false).then(() => openIncomeRecordsView());
                  }}
                  className="inline-flex items-center gap-1 rounded-md bg-rose-600 px-3 py-1 text-xs font-medium text-white hover:bg-rose-700"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                  <span>{t('confirmDeleteBtn')}</span>
                </button>
              </div>
            </div>
          )}
          <DenseTable
            testId="income-records-table"
            rows={filteredIncomeRecords}
            columns={incomeColumns}
            rowKey={(r) => r.id}
            emptyMessage={t('incomeEmpty')}
          />
        </div>
      ) : (
        <>
          <div className="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
            <FilterTabs
              testIdPrefix="client-filter"
              activeTab={filterTab}
              onChange={(id) => setFilterTab(id as 'active' | 'archived' | 'all')}
              tabs={[
                {
                  id: 'active',
                  label: t('filterActive'),
                  count: clients.filter(isClientInActiveTab).length,
                },
                {
                  id: 'archived',
                  label: t('filterProspects'),
                  count: clients.filter((c) => !isClientInActiveTab(c)).length,
                },
                {
                  id: 'all',
                  label: t('filterAll'),
                  count: clients.length,
                },
              ]}
            />
            <div className="relative w-full sm:w-72">
              <Search className="pointer-events-none absolute left-3 top-2.5 h-3.5 w-3.5 text-slate-400" />
              <input
                type="text"
                data-testid="client-search-input"
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                placeholder={t('searchPlaceholder')}
                className="w-full rounded-md border border-slate-300 bg-white py-1.5 pl-8 pr-3 text-xs text-slate-900 placeholder:text-slate-400 focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500"
              />
            </div>
          </div>

          <ResizableSplitPane
            storageKey="clients_hub"
            defaultLeftPct={35}
            minLeftPct={24}
            maxLeftPct={65}
            testId="clients-split-pane"
            left={
              <DenseTable
                testId="clients-table"
                rows={filteredClients}
                columns={columns}
                rowKey={(c) => c.id}
                selectedRowKey={selectedClient?.id ?? null}
                onRowClick={(c) => setSelectedClient(c)}
              />
            }
            right={
              selectedClient ? (
                <div
                  className="rounded-lg border border-slate-200/80 bg-white p-4 shadow-sm"
                  data-testid="client-detail-pane"
                >
                  <div className="flex items-start justify-between border-b border-slate-200 pb-3.5">
                    <div className="flex items-center gap-3">
                      <CompanyAvatar name={selectedClient.company_name} size="md" />
                      <div>
                        <div className="flex items-center gap-2">
                          {selectedClient.customer_no && (
                            <span className="rounded bg-blue-50 px-1.5 py-0.5 font-mono text-xs font-semibold text-blue-700">
                              #{selectedClient.customer_no}
                            </span>
                          )}
                          <h3 className="text-sm font-semibold text-slate-900" data-testid="detail-client-name">
                            {selectedClient.company_name}
                          </h3>
                        </div>
                        <div className="mt-1 flex flex-wrap items-center gap-2">
                          {renderClientStatusRollup(selectedClient)}
                          <span className="text-xs text-slate-500">{selectedClient.contact_person || '—'}</span>
                        </div>
                      </div>
                    </div>
                    <div className="flex items-center gap-2">
                      <ActionTooltip content={t('tooltipEditClient')} align="right" side="bottom">
                        <button
                          type="button"
                          data-testid="edit-client-btn"
                          onClick={() => openEditClientDrawer(selectedClient)}
                          className="inline-flex items-center gap-1 rounded-md border border-slate-300 bg-white px-2.5 py-1 text-xs font-medium text-slate-700 hover:bg-slate-100"
                        >
                          <Pencil className="h-3 w-3" />
                          <span>{t('editClientBtn')}</span>
                        </button>
                      </ActionTooltip>
                      <button
                        type="button"
                        data-testid="delete-client-btn"
                        onClick={() => setConfirmDeleteClient(true)}
                        className="inline-flex items-center gap-1 rounded-md border border-rose-200 bg-rose-50 px-2.5 py-1 text-xs font-medium text-rose-700 hover:bg-rose-100"
                      >
                        <Trash2 className="h-3 w-3" />
                        <span>{t('deleteClientBtn')}</span>
                      </button>
                    </div>
                  </div>

                  {confirmDeleteClient && (
                    <div
                      data-testid="client-delete-confirm-banner"
                      className="mt-3 flex flex-wrap items-center justify-between gap-3 rounded-lg border border-rose-200 border-l-4 border-l-rose-600 bg-rose-50 p-3 text-xs text-rose-900 shadow-sm"
                    >
                      <div className="font-semibold">
                        {t('confirmDeleteClientPrompt', { name: selectedClient.company_name })}
                      </div>
                      <div className="flex items-center gap-2">
                        <button
                          type="button"
                          onClick={() => setConfirmDeleteClient(false)}
                          className="rounded-md border border-slate-300 bg-white px-2.5 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50"
                        >
                          {t('common:actions.cancel')}
                        </button>
                        <button
                          type="button"
                          data-testid="confirm-delete-client-btn"
                          onClick={() => void handleDeleteSelectedClient()}
                          className="inline-flex items-center gap-1 rounded-md bg-rose-600 px-3 py-1 text-xs font-medium text-white hover:bg-rose-700"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                          <span>{t('common:actions.delete')}</span>
                        </button>
                      </div>
                    </div>
                  )}

                  {/* Project Scope Filter Bar for Multi-Project Clients */}
                  {(selectedClient.projects?.length ?? 0) > 1 && (
                    <div
                      className="mt-3 flex flex-wrap items-center gap-1.5 rounded-md border border-slate-200/80 bg-slate-50/80 px-2.5 py-2"
                      data-testid="client-project-filter-bar"
                    >
                      <span className="mr-1 text-[11px] font-semibold uppercase tracking-wide text-slate-500">
                        {t('colProject')}:
                      </span>
                      <button
                        type="button"
                        onClick={() => setSelectedProjectFilter('all')}
                        className={`rounded-md px-2.5 py-1 text-xs font-medium transition-colors ${
                          selectedProjectFilter === 'all'
                            ? 'bg-slate-800 text-white shadow-sm'
                            : 'bg-white text-slate-700 border border-slate-200 hover:bg-slate-100'
                        }`}
                      >
                        {t('filterAllProjects')}
                      </button>
                      {(selectedClient.projects || []).map((proj) => {
                        const active = selectedProjectFilter === proj.name;
                        const pillCnt =
                          detailTab === 'recurring'
                            ? allClientRecurringSchedules.filter(
                                (s) => resolveMaProject(selectedClient, s) === proj.name,
                              ).length
                            : detailTab === 'mandays'
                              ? (clientMandays?.packages ?? []).filter(
                                  (pkg) => resolvePkgProject(selectedClient, pkg) === proj.name,
                                ).length
                              : detailTab === 'attachments'
                                ? attachments.filter(
                                    (a) => resolveAttachProject(selectedClient, a) === proj.name,
                                  ).length
                                : allClientDocuments.filter(
                                    (d) =>
                                      (!hideClientSuperseded || d.status !== 'Superseded') &&
                                      resolveDocProject(selectedClient, d) === proj.name,
                                  ).length;
                        return (
                          <button
                            key={proj.name}
                            type="button"
                            onClick={() =>
                              setSelectedProjectFilter(active ? 'all' : proj.name)
                            }
                            className={`inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium transition-colors ${
                              active
                                ? 'bg-blue-600 text-white shadow-sm'
                                : 'border border-slate-200 bg-white text-slate-700 hover:bg-blue-50/60'
                            }`}
                          >
                            <span>{proj.name}</span>
                            <span
                              className={`rounded-full px-1.5 py-0.2 font-mono text-[10px] ${
                                active
                                  ? 'bg-blue-700 text-blue-100'
                                  : 'bg-slate-100 text-slate-600'
                              }`}
                            >
                              {pillCnt}
                            </span>
                          </button>
                        );
                      })}
                    </div>
                  )}

                  {/* 5-Tab Client 360° Bar */}
                  <div className="mt-3 flex flex-wrap gap-1.5 border-b border-slate-200 pb-3">
                    <button
                      type="button"
                      data-testid="client-tab-profile"
                      onClick={() => setDetailTab('profile')}
                      className={`rounded-md px-3 py-1.5 text-xs font-medium transition-colors ${
                        detailTab === 'profile'
                          ? 'bg-blue-600 text-white shadow-sm'
                          : 'text-slate-600 hover:bg-slate-100'
                      }`}
                    >
                      {t('tabProfile')}
                    </button>
                    <button
                      type="button"
                      data-testid="client-tab-documents"
                      onClick={() => setDetailTab('documents')}
                      className={`inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium transition-colors ${
                        detailTab === 'documents'
                          ? 'bg-blue-600 text-white shadow-sm'
                          : 'text-slate-600 hover:bg-slate-100'
                      }`}
                    >
                      <FileText className="h-3.5 w-3.5" />
                      <span>
                        {t('tabDocuments')} ({baseClientDocuments.length})
                      </span>
                    </button>
                    <button
                      type="button"
                      data-testid="client-tab-recurring"
                      onClick={() => setDetailTab('recurring')}
                      className={`inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium transition-colors ${
                        detailTab === 'recurring'
                          ? 'bg-blue-600 text-white shadow-sm'
                          : 'text-slate-600 hover:bg-slate-100'
                      }`}
                    >
                      <CalendarClock className="h-3.5 w-3.5" />
                      <span>
                        {t('tabRecurring')} ({clientRecurringSchedules.length})
                      </span>
                    </button>
                    <button
                      type="button"
                      data-testid="client-tab-mandays"
                      onClick={() => setDetailTab('mandays')}
                      className={`inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium transition-colors ${
                        detailTab === 'mandays'
                          ? 'bg-blue-600 text-white shadow-sm'
                          : 'text-slate-600 hover:bg-slate-100'
                      }`}
                    >
                      <Clock className="h-3.5 w-3.5" />
                      <span>
                        {t('tabMandays')} ({projectFilteredPackages.length})
                      </span>
                    </button>
                    <button
                      type="button"
                      data-testid="client-tab-support"
                      onClick={() => setDetailTab('support')}
                      className={`inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium transition-colors ${
                        detailTab === 'support'
                          ? 'bg-blue-600 text-white shadow-sm'
                          : 'text-slate-600 hover:bg-slate-100'
                      }`}
                    >
                      <LifeBuoy className="h-3.5 w-3.5" />
                      <span>
                        {t('tabSupportCases')} (
                        {
                          clientCases.filter((sc) =>
                            selectedProjectFilter === 'all'
                              ? true
                              : sc.project_name === selectedProjectFilter,
                          ).length
                        }
                        )
                      </span>
                    </button>
                    {itPackOn && (
                      <button
                        type="button"
                        data-testid="client-tab-domain-ssl"
                        onClick={() => setDetailTab('domain_ssl')}
                        className={`inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium transition-colors ${
                          detailTab === 'domain_ssl'
                            ? 'bg-blue-600 text-white shadow-sm'
                            : 'text-slate-600 hover:bg-slate-100'
                        }`}
                      >
                        <ShieldCheck className="h-3.5 w-3.5" />
                        <span>
                          {t('tabDomainSsl')} (
                          {
                            clientDomainSsl.filter((ds) =>
                              selectedProjectFilter === 'all'
                                ? true
                                : ds.project_name === selectedProjectFilter,
                            ).length
                          }
                          )
                        </span>
                      </button>
                    )}
                    <button
                      type="button"
                      data-testid="client-tab-attachments"
                      onClick={() => setDetailTab('attachments')}
                      className={`inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium transition-colors ${
                        detailTab === 'attachments'
                          ? 'bg-blue-600 text-white shadow-sm'
                          : 'text-slate-600 hover:bg-slate-100'
                      }`}
                    >
                      <Upload className="h-3.5 w-3.5" />
                      <span>
                        {t('tabAttachments')} ({projectFilteredAttachments.length})
                      </span>
                    </button>
                  </div>

                  {/* TAB 1: Overview & Profile */}
                  {detailTab === 'profile' && (
                    <div className="mt-4 space-y-4">
                      <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
                        <button
                          type="button"
                          onClick={() => setDetailTab('documents')}
                          className="rounded-md border border-slate-200 border-l-4 border-l-blue-600 bg-slate-50/70 p-3 text-left hover:bg-blue-50/40"
                        >
                          <div className="text-[11px] font-medium text-slate-500">{t('kpiTotalDocs')}</div>
                          <div className="mt-1 font-mono text-base font-bold tabular-nums text-slate-900">
                            {baseClientDocuments.length}
                          </div>
                        </button>
                        <button
                          type="button"
                          onClick={() => setDetailTab('recurring')}
                          className="rounded-md border border-slate-200 border-l-4 border-l-emerald-500 bg-slate-50/70 p-3 text-left hover:bg-blue-50/40"
                        >
                          <div className="text-[11px] font-medium text-slate-500">{t('kpiActiveMa')}</div>
                          <div className="mt-1 font-mono text-base font-bold tabular-nums text-slate-900">
                            {clientRecurringSchedules.filter((s) => s.is_active).length}
                          </div>
                        </button>
                        <button
                          type="button"
                          onClick={() => setDetailTab('mandays')}
                          className="rounded-md border border-slate-200 border-l-4 border-l-amber-500 bg-slate-50/70 p-3 text-left hover:bg-blue-50/40"
                        >
                          <div className="text-[11px] font-medium text-slate-500">{t('kpiMandayBalance')}</div>
                          <div className="mt-1 font-mono text-base font-bold tabular-nums text-slate-900">
                            {projectFilteredMandayBalance} days
                          </div>
                        </button>
                      </div>

                      {/* Client Projects & Per-Project Lifecycle Status */}
                      <div
                        className="rounded-lg border border-slate-200 bg-white p-3.5 shadow-sm"
                        data-testid="client-projects-card"
                      >
                        <div className="flex flex-wrap items-center justify-between gap-2">
                          <div>
                            <h4 className="text-xs font-semibold text-slate-900">
                              {t('projectsTitle')} ({selectedClient.projects?.length ?? 0})
                            </h4>
                            <p className="text-[11px] text-slate-500">{t('projectsSubtitle')}</p>
                          </div>
                          <button
                            type="button"
                            data-testid="add-client-project-btn"
                            onClick={() => setNewProjOpen((v) => !v)}
                            className="inline-flex items-center gap-1 rounded-md border border-blue-200 bg-blue-50 px-2.5 py-1 text-xs font-medium text-blue-700 hover:bg-blue-100"
                          >
                            <Plus className="h-3.5 w-3.5" />
                            <span>{t('addProjectBtn')}</span>
                          </button>
                        </div>

                        {newProjOpen && (
                          <form
                            onSubmit={handleAddClientProject}
                            className="mt-3 grid grid-cols-1 gap-2 rounded-md border border-blue-100 bg-blue-50/40 p-2.5 sm:grid-cols-12"
                          >
                            <input
                              type="text"
                              required
                              value={newProjName}
                              onChange={(e) => setNewProjName(e.target.value)}
                              placeholder={t('projectNamePlaceholder')}
                              className="rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs text-slate-900 sm:col-span-6"
                            />
                            <select
                              value={newProjStatus}
                              onChange={(e) => setNewProjStatus(e.target.value)}
                              className="rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs text-slate-900 sm:col-span-6"
                            >
                              <option value="Active">{t('common:status.Active')}</option>
                              <option value="Proj: Maintenance">{t('common:status.Proj: Maintenance')}</option>
                              <option value="Proj: SA&D + Dev">{t('common:status.Proj: SA&D + Dev')}</option>
                              <option value="Proj: UAT">{t('common:status.Proj: UAT')}</option>
                              <option value="Proj: Sales">{t('common:status.Proj: Sales')}</option>
                              <option value="Proj: Closed">{t('common:status.Proj: Closed')}</option>
                              <option value="Sales: Declined">{t('common:status.Sales: Declined')}</option>
                            </select>
                            <input
                              type="text"
                              value={newProjNotes}
                              onChange={(e) => setNewProjNotes(e.target.value)}
                              placeholder={t('projectNotesPlaceholder')}
                              className="rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs text-slate-900 sm:col-span-4"
                            />
                            <input
                              type="email"
                              value={newProjEmail}
                              onChange={(e) => setNewProjEmail(e.target.value)}
                              placeholder={t('projectEmailPlaceholder')}
                              className="rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs text-slate-900 sm:col-span-4"
                            />
                            <input
                              type="text"
                              value={newProjPhone}
                              onChange={(e) => setNewProjPhone(e.target.value)}
                              placeholder={t('projectPhonePlaceholder')}
                              className="rounded-md border border-slate-300 bg-white px-2.5 py-1.5 font-mono text-xs text-slate-900 sm:col-span-4"
                            />
                            <div className="flex items-center justify-end gap-1.5 sm:col-span-12">
                              <button
                                type="button"
                                onClick={() => setNewProjOpen(false)}
                                className="rounded-md border border-slate-300 bg-white px-2 py-1 text-xs text-slate-600 hover:bg-slate-50"
                              >
                                {t('common:actions.cancel')}
                              </button>
                              <button
                                type="submit"
                                className="rounded-md bg-blue-600 px-2.5 py-1 text-xs font-medium text-white hover:bg-blue-700"
                              >
                                {t('common:actions.save')}
                              </button>
                            </div>
                          </form>
                        )}

                        {selectedClient.projects && selectedClient.projects.length > 0 ? (
                          <div className="mt-3 divide-y divide-slate-100 rounded-md border border-slate-200/80">
                            {selectedClient.projects.map((proj, idx) => (
                              <div
                                key={`${proj.name}-${idx}`}
                                className="px-3 py-2 text-xs hover:bg-slate-50/80"
                              >
                                {editingProjIdx === idx ? (
                                  <form
                                    onSubmit={(e) => {
                                      e.preventDefault();
                                      if (!editProjName.trim()) return;
                                      const next = [...(selectedClient.projects || [])];
                                      next[idx] = {
                                        name: editProjName.trim(),
                                        status: editProjStatus,
                                        notes: editProjNotes.trim() || null,
                                        owner_email: editProjEmail.trim() || null,
                                        owner_phone: editProjPhone.trim() || null,
                                      };
                                      setEditingProjIdx(null);
                                      void saveClientProjects(next);
                                    }}
                                    className="grid grid-cols-1 gap-2 sm:grid-cols-12"
                                  >
                                    <input
                                      type="text"
                                      required
                                      value={editProjName}
                                      onChange={(e) => setEditProjName(e.target.value)}
                                      placeholder={t('projectNamePlaceholder')}
                                      className="rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs text-slate-900 sm:col-span-6"
                                    />
                                    <select
                                      value={editProjStatus}
                                      onChange={(e) => setEditProjStatus(e.target.value)}
                                      className="rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs text-slate-900 sm:col-span-6"
                                    >
                                      {![
                                        'Active',
                                        'Proj: Maintenance',
                                        'Proj: SA&D + Dev',
                                        'Proj: UAT',
                                        'Proj: Sales',
                                        'Proj: Closed',
                                        'Sales: Declined',
                                      ].includes(editProjStatus) && (
                                        <option value={editProjStatus}>{editProjStatus}</option>
                                      )}
                                      <option value="Active">{t('common:status.Active')}</option>
                                      <option value="Proj: Maintenance">{t('common:status.Proj: Maintenance')}</option>
                                      <option value="Proj: SA&D + Dev">{t('common:status.Proj: SA&D + Dev')}</option>
                                      <option value="Proj: UAT">{t('common:status.Proj: UAT')}</option>
                                      <option value="Proj: Sales">{t('common:status.Proj: Sales')}</option>
                                      <option value="Proj: Closed">{t('common:status.Proj: Closed')}</option>
                                      <option value="Sales: Declined">{t('common:status.Sales: Declined')}</option>
                                    </select>
                                    <input
                                      type="text"
                                      value={editProjNotes}
                                      onChange={(e) => setEditProjNotes(e.target.value)}
                                      placeholder={t('projectNotesPlaceholder')}
                                      className="rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs text-slate-900 sm:col-span-4"
                                    />
                                    <input
                                      type="email"
                                      value={editProjEmail}
                                      onChange={(e) => setEditProjEmail(e.target.value)}
                                      placeholder={t('projectEmailPlaceholder')}
                                      className="rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs text-slate-900 sm:col-span-4"
                                    />
                                    <input
                                      type="text"
                                      value={editProjPhone}
                                      onChange={(e) => setEditProjPhone(e.target.value)}
                                      placeholder={t('projectPhonePlaceholder')}
                                      className="rounded-md border border-slate-300 bg-white px-2.5 py-1.5 font-mono text-xs text-slate-900 sm:col-span-4"
                                    />
                                    <div className="flex items-center justify-end gap-1.5 sm:col-span-12">
                                      <button
                                        type="button"
                                        onClick={() => setEditingProjIdx(null)}
                                        className="rounded-md border border-slate-300 bg-white px-2 py-1 text-xs text-slate-600 hover:bg-slate-50"
                                      >
                                        {t('common:actions.cancel')}
                                      </button>
                                      <button
                                        type="submit"
                                        className="rounded-md bg-blue-600 px-2.5 py-1 text-xs font-medium text-white hover:bg-blue-700"
                                      >
                                        {t('common:actions.save')}
                                      </button>
                                    </div>
                                  </form>
                                ) : (
                                  <div className="flex flex-wrap items-center justify-between gap-2">
                                    <div className="min-w-0 flex-1">
                                      <div className="flex flex-wrap items-center gap-2">
                                        <button
                                          type="button"
                                          onClick={() => {
                                            setSelectedProjectFilter(proj.name);
                                            setDetailTab('documents');
                                          }}
                                          className="font-semibold text-slate-900 hover:text-blue-600 hover:underline"
                                        >
                                          {proj.name}
                                        </button>
                                        <StatusBadge status={proj.status} />
                                      </div>
                                      {(proj.notes || proj.owner_email || proj.owner_phone) && (
                                        <div className="mt-0.5 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[11px] text-slate-500">
                                          {proj.notes && <span>{proj.notes}</span>}
                                          {proj.owner_email && (
                                            <span className="font-mono text-blue-600">
                                              {proj.owner_email}
                                            </span>
                                          )}
                                          {proj.owner_phone && (
                                            <span className="font-mono text-slate-600">
                                              {proj.owner_phone}
                                            </span>
                                          )}
                                        </div>
                                      )}
                                    </div>
                                    <div className="flex items-center gap-1.5">
                                      <button
                                        type="button"
                                        onClick={() => {
                                          setEditingProjIdx(idx);
                                          setEditProjName(proj.name);
                                          setEditProjStatus(proj.status);
                                          setEditProjNotes(proj.notes || '');
                                          setEditProjEmail(proj.owner_email || '');
                                          setEditProjPhone(proj.owner_phone || '');
                                          setDeletingProjIdx(null);
                                        }}
                                        className="rounded p-1 text-slate-400 hover:bg-blue-50 hover:text-blue-600"
                                        title={t('common:actions.edit')}
                                      >
                                        <Pencil className="h-3.5 w-3.5" />
                                      </button>
                                      <button
                                        type="button"
                                        onClick={() => {
                                          setDeletingProjIdx(idx);
                                          setEditingProjIdx(null);
                                        }}
                                        className="rounded p-1 text-slate-400 hover:bg-rose-50 hover:text-rose-600"
                                        title={t('common:actions.delete')}
                                      >
                                        <Trash2 className="h-3.5 w-3.5" />
                                      </button>
                                    </div>
                                  </div>
                                )}

                                {deletingProjIdx === idx && (
                                  <div className="mt-2 flex flex-wrap items-center justify-between gap-2 rounded-md border border-rose-200 border-l-4 border-l-rose-600 bg-rose-50 px-3 py-2 text-xs text-rose-900">
                                    <span className="font-semibold">
                                      {t('confirmDeleteProject', { name: proj.name })}
                                    </span>
                                    <div className="flex items-center gap-1.5">
                                      <button
                                        type="button"
                                        onClick={() => setDeletingProjIdx(null)}
                                        className="rounded border border-slate-300 bg-white px-2.5 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50"
                                      >
                                        {t('common:actions.cancel')}
                                      </button>
                                      <button
                                        type="button"
                                        onClick={() => {
                                          const next = (selectedClient.projects || []).filter(
                                            (_, i) => i !== idx,
                                          );
                                          setDeletingProjIdx(null);
                                          void saveClientProjects(next);
                                        }}
                                        className="inline-flex items-center gap-1 rounded bg-rose-600 px-2.5 py-1 text-xs font-medium text-white hover:bg-rose-700"
                                      >
                                        <Trash2 className="h-3 w-3" />
                                        <span>{t('common:actions.delete')}</span>
                                      </button>
                                    </div>
                                  </div>
                                )}
                              </div>
                            ))}
                          </div>
                        ) : (
                          <div className="mt-2.5 rounded-md border border-dashed border-slate-200 bg-slate-50/50 px-3 py-2 text-xs text-slate-500">
                            {t('projectsEmpty')}
                          </div>
                        )}
                      </div>

                      {/* Linked Other / Platform Income & Credits */}
                      <div
                        className="rounded-lg border border-slate-200 bg-white p-3.5 shadow-sm"
                        data-testid="client-other-income-card"
                      >
                        <div className="flex flex-wrap items-center justify-between gap-2">
                          <div>
                            <h4 className="text-xs font-semibold text-slate-900">
                              {t('otherIncomeSectionTitle')} ({projectFilteredOtherIncome.length})
                            </h4>
                            <p className="text-[11px] text-slate-500">
                              {t('otherIncomeSectionSubtitle')}
                            </p>
                          </div>
                          {projectFilteredOtherIncome.length > 0 && (
                            <div className="flex flex-wrap items-center gap-2 text-[11px]">
                              <span className="rounded-md border border-slate-200 bg-slate-50 px-2 py-0.5 font-medium text-slate-700">
                                {t('otherIncomeTotalSettled')}:{' '}
                                <span className="font-mono font-semibold text-slate-900">
                                  <CurrencyDisplay
                                    amount={projectFilteredOtherIncome.reduce(
                                      (acc, e) => acc + Number(e.primary_currency_amount || 0),
                                      0,
                                    )}
                                    currency={primaryCurrency}
                                  />
                                </span>
                              </span>
                              {projectFilteredOtherIncome.some(
                                (e) =>
                                  e.is_client_credit &&
                                  !e.applied_invoice_number &&
                                  e.primary_currency_amount !== null,
                              ) && (
                                <span className="rounded-md border border-emerald-200 bg-emerald-50 px-2 py-0.5 font-medium text-emerald-800">
                                  {t('otherIncomeCreditsAvailable')}:{' '}
                                  <span className="font-mono font-semibold">
                                    <CurrencyDisplay
                                      amount={projectFilteredOtherIncome
                                        .filter(
                                          (e) =>
                                            e.is_client_credit &&
                                            !e.applied_invoice_number &&
                                            e.primary_currency_amount !== null,
                                        )
                                        .reduce(
                                          (acc, e) => acc + Number(e.primary_currency_amount || 0),
                                          0,
                                        )}
                                      currency={primaryCurrency}
                                    />
                                  </span>
                                </span>
                              )}
                            </div>
                          )}
                        </div>

                        {projectFilteredOtherIncome.length > 0 ? (
                          <div className="mt-2.5 divide-y divide-slate-100 rounded-md border border-slate-200">
                            {projectFilteredOtherIncome.map((entry) => (
                              <div
                                key={entry.id}
                                className="flex flex-wrap items-center justify-between gap-2 px-3 py-2 text-xs hover:bg-slate-50/70"
                              >
                                <div className="min-w-0 flex-1 space-y-0.5">
                                  <div className="flex flex-wrap items-center gap-1.5">
                                    <span className="font-mono text-[11px] tabular-nums text-slate-500">
                                      {entry.income_date}
                                    </span>
                                    <span className="inline-flex items-center rounded bg-slate-100 px-1.5 py-0.5 text-[10px] font-medium text-slate-700">
                                      {t(`otherIncome:channels.${entry.channel}`, {
                                        defaultValue: entry.channel,
                                      })}
                                    </span>
                                    <span className="truncate font-medium text-slate-900">
                                      {entry.title}
                                    </span>
                                    {entry.project_name && (
                                      <span className="rounded bg-blue-50 px-1.5 py-0.5 text-[10px] font-medium text-blue-700">
                                        {entry.project_name}
                                      </span>
                                    )}
                                  </div>
                                  {entry.reference_no && (
                                    <div className="font-mono text-[11px] text-slate-500">
                                      Ref: {entry.reference_no}
                                    </div>
                                  )}
                                </div>
                                <div className="flex shrink-0 items-center gap-2">
                                  <span className="font-mono text-xs font-semibold tabular-nums text-slate-900">
                                    <CurrencyDisplay
                                      amount={entry.net_settled_amount}
                                      currency={entry.settlement_currency}
                                    />
                                  </span>
                                  {entry.is_client_credit && (
                                    entry.applied_invoice_number ? (
                                      <span className="rounded-full bg-amber-50 px-2 py-0.5 text-[10px] font-medium text-amber-800">
                                        {t('otherIncome:badgeCreditApplied', {
                                          docNo: entry.applied_invoice_number,
                                        })}
                                      </span>
                                    ) : (
                                      <span className="rounded-full bg-emerald-50 px-2 py-0.5 text-[10px] font-medium text-emerald-700">
                                        {t('otherIncome:badgeCreditAvailable')}
                                      </span>
                                    )
                                  )}
                                  {entry.attachment_path && (
                                    <button
                                      type="button"
                                      title={t('otherIncome:viewAttachmentBtn')}
                                      onClick={() =>
                                        void openLocalFile(entry.attachment_path!, false)
                                      }
                                      className="rounded p-1 text-blue-600 hover:bg-blue-50"
                                    >
                                      <Paperclip className="h-3.5 w-3.5" />
                                    </button>
                                  )}
                                </div>
                              </div>
                            ))}
                          </div>
                        ) : (
                          <div className="mt-2.5 rounded-md border border-dashed border-slate-200 bg-slate-50/50 px-3 py-2 text-xs text-slate-500">
                            {t('otherIncomeEmpty')}
                          </div>
                        )}
                      </div>

                      <div className="grid grid-cols-1 gap-3 text-xs sm:grid-cols-2">
                        <div className="rounded-md border border-slate-200 bg-slate-50 p-3">
                          <div className="text-slate-500">{t('fieldEmail')}</div>
                          <div className="mt-1 font-medium text-slate-900">{selectedClient.email || '—'}</div>
                        </div>
                        <div className="rounded-md border border-slate-200 bg-slate-50 p-3">
                          <div className="text-slate-500">{t('fieldPhone')}</div>
                          <div className="mt-1 font-mono text-slate-900">{selectedClient.phone || '—'}</div>
                        </div>
                        <div className="rounded-md border border-slate-200 bg-slate-50 p-3 sm:col-span-2">
                          <div className="text-slate-500">{t('fieldBillingAddress')}</div>
                          <div className="mt-1 text-slate-900">{selectedClient.billing_address || '—'}</div>
                        </div>
                        <div className="rounded-md border border-slate-200 bg-slate-50 p-3 sm:col-span-2">
                          <div className="text-slate-500">{t('fieldNotes')}</div>
                          <div className="mt-1 text-slate-700">{selectedClient.notes || '—'}</div>
                        </div>
                      </div>
                    </div>
                  )}

                  {/* TAB 2: Client Documents (Quotations, Invoices, Receipts) */}
                  {detailTab === 'documents' && (
                    <div className="mt-4 space-y-3" data-testid="client-documents-panel">
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <FilterTabs
                          testIdPrefix="client-doc-filter"
                          activeTab={docSubFilter}
                          onChange={(id) =>
                            setDocSubFilter(id as 'all' | 'Quotation' | 'Invoice' | 'Receipt')
                          }
                          tabs={[
                            { id: 'all', label: t('docsFilterAll'), count: baseClientDocuments.length },
                            {
                              id: 'Quotation',
                              label: t('docsFilterQuotation'),
                              count: baseClientDocuments.filter((d) => d.doc_type === 'Quotation')
                                .length,
                            },
                            {
                              id: 'Invoice',
                              label: t('docsFilterInvoice'),
                              count: baseClientDocuments.filter((d) => d.doc_type === 'Invoice').length,
                            },
                            {
                              id: 'Receipt',
                              label: t('docsFilterReceipt'),
                              count: baseClientDocuments.filter((d) => d.doc_type === 'Receipt').length,
                            },
                          ]}
                        />

                        <div className="flex items-center gap-2">
                          <label className="inline-flex cursor-pointer select-none items-center gap-1.5 rounded-md border border-slate-200 bg-white px-2.5 py-1.5 text-xs font-medium text-slate-700 shadow-sm hover:bg-slate-50">
                            <input
                              type="checkbox"
                              checked={hideClientSuperseded}
                              onChange={(e) => setHideClientSuperseded(e.target.checked)}
                              className="h-3.5 w-3.5 rounded border-slate-300 text-blue-600 focus:ring-blue-500"
                            />
                            <span>{t('documents:hideSuperseded')}</span>
                          </label>
                          <select
                            data-testid="client-doc-status-filter"
                            value={docStatusSubFilter}
                            onChange={(e) => setDocStatusSubFilter(e.target.value)}
                            className="rounded-md border border-slate-200 bg-white px-2.5 py-1.5 text-xs font-medium text-slate-700 shadow-sm"
                          >
                            <option value="all">{t('filterAllStatuses')}</option>
                            <option value="Paid">{t('common:status.Paid')}</option>
                            <option value="Accepted">{t('common:status.Accepted')}</option>
                            <option value="Sent">{t('common:status.Sent')}</option>
                            <option value="Superseded">{t('common:status.Superseded')}</option>
                            <option value="Declined">{t('common:status.Declined')}</option>
                            <option value="Void">{t('common:status.Void')}</option>
                          </select>
                          {onNewDocumentForClient && selectedClient && (
                            <button
                              type="button"
                              data-testid="client-new-doc-btn"
                              onClick={() => onNewDocumentForClient(selectedClient.id)}
                              className="inline-flex items-center gap-1.5 rounded-md bg-blue-600 px-3 py-1.5 text-xs font-medium text-white shadow-sm hover:bg-blue-700"
                            >
                              <Plus className="h-3.5 w-3.5" />
                              <span>{t('documents:newDocBtn')}</span>
                            </button>
                          )}
                        </div>
                      </div>

                      <DenseTable
                        testId="client-documents-table"
                        rows={filteredClientDocuments}
                        columns={clientDocColumns}
                        rowKey={(doc) => doc.id}
                        emptyMessage={t('docsEmpty')}
                      />
                    </div>
                  )}

                  {/* TAB 3: Client Recurring MA */}
                  {detailTab === 'recurring' && (
                    <div className="mt-4 space-y-3" data-testid="client-recurring-panel">
                      <div className="flex items-center justify-end">
                        {onNewRecurringForClient && selectedClient && (
                          <button
                            type="button"
                            data-testid="client-new-recurring-btn"
                            onClick={() =>
                              onNewRecurringForClient(
                                selectedClient.id,
                                selectedProjectFilter !== 'all' ? selectedProjectFilter : undefined,
                              )
                            }
                            className="inline-flex items-center gap-1.5 rounded-md bg-blue-600 px-3 py-1.5 text-xs font-medium text-white shadow-sm hover:bg-blue-700"
                          >
                            <Plus className="h-3.5 w-3.5" />
                            <span>{t('recurring:newContractBtn')}</span>
                          </button>
                        )}
                      </div>
                      {deleteTargetMa && (
                        <div
                          data-testid="client-ma-delete-confirm"
                          className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-rose-200 border-l-4 border-l-rose-600 bg-rose-50 p-3 text-xs text-rose-900 shadow-sm"
                        >
                          <div className="font-semibold">
                            {t('recurring:confirmDeleteContract', { title: deleteTargetMa.title })}
                          </div>
                          <div className="flex items-center gap-2">
                            <button
                              type="button"
                              onClick={() => setDeleteTargetMa(null)}
                              className="rounded-md border border-slate-300 bg-white px-2.5 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50"
                            >
                              {t('cancelBtn')}
                            </button>
                            <button
                              type="button"
                              data-testid="client-ma-confirm-delete-btn"
                              onClick={() => void handleDeleteClientRecurring(deleteTargetMa)}
                              className="inline-flex items-center gap-1 rounded-md bg-rose-600 px-3 py-1 text-xs font-medium text-white hover:bg-rose-700"
                            >
                              <Trash2 className="h-3.5 w-3.5" />
                              <span>{t('confirmDeleteBtn')}</span>
                            </button>
                          </div>
                        </div>
                      )}
                      <DenseTable
                        testId="client-recurring-table"
                        rows={clientRecurringSchedules}
                        columns={clientRecurringColumns}
                        rowKey={(s) => s.id}
                        emptyMessage={t('recurringEmpty')}
                      />
                    </div>
                  )}

                  {/* TAB 4: Client Man-Day Quotas & Consumption History */}
                  {detailTab === 'mandays' && (
                    <div className="mt-4 space-y-4" data-testid="client-mandays-panel">
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <div className="text-xs font-semibold text-slate-900">
                          {t('mandayPackagesTitle')}
                        </div>
                        <div className="flex items-center gap-2">
                          <button
                            type="button"
                            data-testid="client-add-pkg-btn"
                            onClick={() => setPkgDrawerOpen(true)}
                            className="inline-flex items-center gap-1.5 rounded-md border border-slate-200 bg-white px-2.5 py-1.5 text-xs font-medium text-slate-700 shadow-sm hover:bg-slate-50"
                          >
                            <Plus className="h-3.5 w-3.5" />
                            <span>{t('manday:addPackageBtn')}</span>
                          </button>
                          <button
                            type="button"
                            data-testid="client-log-task-btn"
                            onClick={() => setTaskDrawerOpen(true)}
                            className="inline-flex items-center gap-1.5 rounded-md bg-blue-600 px-2.5 py-1.5 text-xs font-medium text-white shadow-sm hover:bg-blue-700"
                          >
                            <Clock className="h-3.5 w-3.5" />
                            <span>{t('manday:logTaskBtn')}</span>
                          </button>
                        </div>
                      </div>

                      {deleteTargetPkg && (
                        <div
                          data-testid="client-pkg-delete-confirm"
                          className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-rose-200 border-l-4 border-l-rose-600 bg-rose-50 p-3 text-xs text-rose-900 shadow-sm"
                        >
                          <div className="font-semibold">
                            {t('manday:confirmDeletePkg', { name: deleteTargetPkg.package_name })}
                          </div>
                          <div className="flex items-center gap-2">
                            <button
                              type="button"
                              onClick={() => setDeleteTargetPkg(null)}
                              className="rounded-md border border-slate-300 bg-white px-2.5 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50"
                            >
                              {t('manday:cancelBtn')}
                            </button>
                            <button
                              type="button"
                              onClick={handleClientDeletePkg}
                              className="inline-flex items-center gap-1 rounded-md bg-rose-600 px-3 py-1 text-xs font-medium text-white hover:bg-rose-700"
                            >
                              <Trash2 className="h-3.5 w-3.5" />
                              <span>{t('manday:confirmDeleteBtn')}</span>
                            </button>
                          </div>
                        </div>
                      )}

                      <div>
                        <DenseTable
                          testId="client-manday-packages-table"
                          rows={projectFilteredPackages}
                          rowKey={(pkg) => pkg.id}
                          emptyMessage={t('mandayPackagesEmpty')}
                          columns={[
                            {
                              key: 'package_name',
                              header: t('colPkgName'),
                              sortable: true,
                              sortValue: (pkg) => pkg.package_name,
                              render: (pkg) => {
                                const linkedDoc = pkg.invoice_id
                                  ? allDocuments.find((d) => d.id === pkg.invoice_id)
                                  : undefined;
                                const fallbackMatch = pkg.package_name.match(/\b(INV#\d{4}[-_]\d+[a-z0-9-]*)/i);
                                const docNo = linkedDoc?.doc_number ?? fallbackMatch?.[1];
                                return (
                                  <div className="space-y-1">
                                    <div className="font-medium text-slate-900">
                                      {pkg.package_name}
                                      {pkg.project_name && (
                                        <span className="ml-2 inline-flex items-center rounded bg-slate-100 px-1.5 py-0.5 text-[10px] font-medium text-slate-600">
                                          {pkg.project_name}
                                        </span>
                                      )}
                                    </div>
                                    {docNo && onInspectDocument && (
                                      <button
                                        type="button"
                                        onClick={() => onInspectDocument(docNo)}
                                        className="inline-flex items-center gap-1 rounded border border-blue-200 bg-blue-50/70 px-1.5 py-0.5 font-mono text-[11px] font-medium tabular-nums text-blue-700 transition hover:border-blue-300 hover:bg-blue-100"
                                      >
                                        <FileText className="h-2.5 w-2.5" />
                                        <span>{docNo}</span>
                                        <ExternalLink className="h-2.5 w-2.5 opacity-75" />
                                      </button>
                                    )}
                                  </div>
                                );
                              },
                            },
                            {
                              key: 'purchased_days',
                              header: t('colPkgPurchased'),
                              align: 'right',
                              sortable: true,
                              sortValue: (pkg) => Number(pkg.purchased_days),
                              render: (pkg) => (
                                <span className="font-mono tabular-nums">{pkg.purchased_days}</span>
                              ),
                            },
                            {
                              key: 'consumed_days',
                              header: t('colPkgConsumed'),
                              align: 'right',
                              sortable: true,
                              sortValue: (pkg) => Number(pkg.consumed_days),
                              render: (pkg) => (
                                <span className="font-mono tabular-nums">{pkg.consumed_days}</span>
                              ),
                            },
                            {
                              key: 'remaining_days',
                              header: t('colPkgRemaining'),
                              align: 'right',
                              sortable: true,
                              sortValue: (pkg) => Number(pkg.remaining_days),
                              render: (pkg) => (
                                <span className="font-mono font-semibold tabular-nums text-blue-700">
                                  {pkg.remaining_days}
                                </span>
                              ),
                            },
                            {
                              key: 'status',
                              header: t('colStatus'),
                              sortable: true,
                              sortValue: (pkg) => pkg.status,
                              render: (pkg) => (
                                <div className="min-w-[185px]">
                                  <QuotaProgressBar
                                    label={pkg.status}
                                    remaining={parseFloat(pkg.remaining_days)}
                                    total={parseFloat(pkg.purchased_days)}
                                    unitLabel="days"
                                  />
                                </div>
                              ),
                            },
                            {
                              key: 'actions',
                              header: t('manday:colActions'),
                              align: 'right',
                              render: (pkg) => (
                                <div className="flex items-center justify-end gap-1">
                                  <button
                                    type="button"
                                    title={t('manday:editBtn')}
                                    onClick={() => openClientEditPkg(pkg)}
                                    className="inline-flex items-center gap-1 rounded border border-slate-200 bg-white px-2 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50"
                                  >
                                    <Pencil className="h-3 w-3 text-blue-600" />
                                  </button>
                                  <button
                                    type="button"
                                    title={t('manday:deleteBtn')}
                                    onClick={() => setDeleteTargetPkg(pkg)}
                                    className="inline-flex items-center gap-1 rounded border border-rose-200 bg-rose-50/70 px-2 py-1 text-xs font-medium text-rose-700 hover:bg-rose-100"
                                  >
                                    <Trash2 className="h-3 w-3" />
                                  </button>
                                </div>
                              ),
                            },
                          ]}
                        />
                      </div>

                      <div>
                        <div className="mb-2 text-xs font-semibold text-slate-900">
                          {t('mandayLogsTitle')}
                        </div>
                        {deleteTargetLog && (
                          <div
                            data-testid="client-log-delete-confirm"
                            className="mb-2 flex flex-wrap items-center justify-between gap-3 rounded-lg border border-rose-200 border-l-4 border-l-rose-600 bg-rose-50 p-3 text-xs text-rose-900 shadow-sm"
                          >
                            <div className="font-semibold">
                              {t('manday:confirmDeleteLog', {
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
                                {t('manday:cancelBtn')}
                              </button>
                              <button
                                type="button"
                                onClick={handleClientDeleteLog}
                                className="inline-flex items-center gap-1 rounded-md bg-rose-600 px-3 py-1 text-xs font-medium text-white hover:bg-rose-700"
                              >
                                <Trash2 className="h-3.5 w-3.5" />
                                <span>{t('manday:confirmDeleteBtn')}</span>
                              </button>
                            </div>
                          </div>
                        )}
                        <DenseTable
                          testId="client-manday-logs-table"
                          rows={projectFilteredLogs}
                          rowKey={(log) => log.id}
                          emptyMessage={t('mandayLogsEmpty')}
                          columns={[
                            {
                              key: 'task_date',
                              header: t('colTaskDate'),
                              sortable: true,
                              sortValue: (log) => log.task_date,
                              render: (log) => <DateDisplay date={log.task_date} />,
                            },
                            {
                              key: 'task_title',
                              header: t('colTaskTitle'),
                              sortable: true,
                              sortValue: (log) => log.task_title,
                              render: (log) => (
                                <div>
                                  <div className="font-medium text-slate-900">{log.task_title}</div>
                                  {log.reference_no && (
                                    <div className="font-mono text-[11px] text-slate-500">
                                      {log.reference_no}
                                    </div>
                                  )}
                                </div>
                              ),
                            },
                            {
                              key: 'days_spent',
                              header: t('colTaskDays'),
                              align: 'right',
                              sortable: true,
                              sortValue: (log) => Number(log.days_spent),
                              render: (log) => (
                                <span className="font-mono tabular-nums text-rose-600">
                                  -{log.days_spent}
                                </span>
                              ),
                            },
                            {
                              key: 'balance_after',
                              header: t('colTaskBalanceAfter'),
                              align: 'right',
                              sortable: true,
                              sortValue: (log) => Number(log.balance_after),
                              render: (log) => (
                                <span className="font-mono font-semibold tabular-nums text-slate-900">
                                  {log.balance_after}
                                </span>
                              ),
                            },
                            {
                              key: 'actions',
                              header: t('manday:colActions'),
                              align: 'right',
                              render: (log) => (
                                <div className="flex items-center justify-end gap-1">
                                  <button
                                    type="button"
                                    title={t('manday:editBtn')}
                                    onClick={() => openClientEditLog(log)}
                                    className="inline-flex items-center gap-1 rounded border border-slate-200 bg-white px-2 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50"
                                  >
                                    <Pencil className="h-3 w-3 text-blue-600" />
                                  </button>
                                  <button
                                    type="button"
                                    title={t('manday:deleteBtn')}
                                    onClick={() => setDeleteTargetLog(log)}
                                    className="inline-flex items-center gap-1 rounded border border-rose-200 bg-rose-50/70 px-2 py-1 text-xs font-medium text-rose-700 hover:bg-rose-100"
                                  >
                                    <Trash2 className="h-3 w-3" />
                                  </button>
                                </div>
                              ),
                            },
                          ]}
                        />
                      </div>
                    </div>
                  )}

                  {/* TAB: Support Cases */}
                  {detailTab === 'support' && (
                    <div className="mt-4 space-y-3" data-testid="client-support-panel">
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <div className="inline-flex rounded-md border border-slate-200 bg-slate-50 p-0.5 text-xs">
                          <button
                            type="button"
                            onClick={() => setClientCasesScope('active')}
                            className={`rounded px-2.5 py-1 font-medium ${
                              clientCasesScope === 'active'
                                ? 'bg-white text-blue-700 shadow-sm'
                                : 'text-slate-600 hover:text-slate-900'
                            }`}
                          >
                            {t('support:tabActive')}
                          </button>
                          <button
                            type="button"
                            onClick={() => setClientCasesScope('all')}
                            className={`rounded px-2.5 py-1 font-medium ${
                              clientCasesScope === 'all'
                                ? 'bg-white text-blue-700 shadow-sm'
                                : 'text-slate-600 hover:text-slate-900'
                            }`}
                          >
                            {t('support:tabAll')}
                          </button>
                        </div>
                        {onNewSupportCaseForClient && selectedClient && (
                          <button
                            type="button"
                            data-testid="client-new-support-case-btn"
                            onClick={() =>
                              onNewSupportCaseForClient(
                                selectedClient.id,
                                selectedProjectFilter !== 'all' ? selectedProjectFilter : undefined,
                              )
                            }
                            className="inline-flex items-center gap-1.5 rounded-md bg-blue-600 px-3 py-1.5 text-xs font-medium text-white shadow-sm hover:bg-blue-700"
                          >
                            <Plus className="h-3.5 w-3.5" />
                            <span>{t('support:newCaseBtn')}</span>
                          </button>
                        )}
                      </div>
                      {(() => {
                        const visibleCases = clientCases.filter((sc) => {
                          if (
                            selectedProjectFilter !== 'all' &&
                            sc.project_name !== selectedProjectFilter
                          ) {
                            return false;
                          }
                          if (
                            clientCasesScope === 'active' &&
                            !['Open', 'InProgress', 'WaitingClient'].includes(sc.status)
                          ) {
                            return false;
                          }
                          return true;
                        });
                        if (visibleCases.length === 0) {
                          return (
                            <div className="rounded-lg border border-dashed border-slate-200 py-8 text-center text-xs text-slate-400">
                              {t('support:emptyTitle')}
                            </div>
                          );
                        }
                        return (
                          <div className="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">
                            {visibleCases.map((sc) => (
                              <button
                                key={sc.id}
                                type="button"
                                onClick={() => onInspectSupportCase?.(sc.id)}
                                className="flex w-full items-center justify-between gap-3 px-3.5 py-2.5 text-left transition hover:bg-blue-50/40"
                              >
                                <div className="min-w-0">
                                  <div className="flex items-center gap-2">
                                    <span className="font-mono text-xs font-semibold text-blue-700">
                                      {sc.case_number}
                                    </span>
                                    <span className="rounded bg-slate-100 px-1.5 py-0.5 text-[10px] font-medium text-slate-600">
                                      {sc.project_name || t('support:generalScope')}
                                    </span>
                                    {sc.deducted_log_id ? (
                                      <span className="rounded bg-emerald-50 px-1.5 py-0.5 font-mono text-[10px] font-medium text-emerald-700">
                                        {t('support:billingDeducted', { days: sc.deducted_days })}
                                      </span>
                                    ) : sc.is_chargeable ? (
                                      <span className="rounded bg-amber-50 px-1.5 py-0.5 text-[10px] font-medium text-amber-800">
                                        {t('support:billingChargeable')}
                                      </span>
                                    ) : null}
                                  </div>
                                  <div className="mt-0.5 truncate text-xs font-medium text-slate-900">
                                    {sc.title}
                                  </div>
                                </div>
                                <div className="flex shrink-0 items-center gap-2">
                                  <StatusBadge status={sc.status} />
                                  <ExternalLink className="h-3.5 w-3.5 text-slate-400" />
                                </div>
                              </button>
                            ))}
                          </div>
                        );
                      })()}
                    </div>
                  )}

                  {/* TAB 5: Polished Attachment Upload (Drag & Drop) + Repository */}
                  {detailTab === 'attachments' && (
                    <div className="mt-4 space-y-4" data-testid="attachments-panel">
                      <div className="rounded-lg border border-slate-200 bg-slate-50/70 p-4">
                        <div className="flex items-center gap-2 text-xs font-semibold text-slate-900">
                          <Upload className="h-3.5 w-3.5 text-blue-600" />
                          <span>{t('attachTitle')}</span>
                        </div>
                        <p className="mt-1 text-xs text-slate-600">{t('attachDesc')}</p>

                        {/* Drag & Drop + Click File Picker Dropzone */}
                        <AttachmentDropzone
                          variant="tall"
                          onFileSelect={(f) => void stageSelectedFile(f)}
                          titleText={t('attachDropzoneTitle')}
                          hintText={t('attachDropzoneSub')}
                          inputTestId="attachment-file-input"
                        />

                        {stagedFile && (
                          <div
                            className="mt-3 space-y-3 rounded-md border border-blue-200 bg-blue-50/50 p-3"
                            data-testid="staged-attachment-card"
                          >
                            <div className="flex items-center justify-between text-xs">
                              <span className="font-mono font-semibold text-slate-900">
                                {stagedFile.file_name} ({formatAttachSize(stagedFile.file_size)})
                              </span>
                              <span className="rounded bg-blue-100 px-2 py-0.5 text-[11px] font-medium text-blue-700">
                                {t('attachStagedBadge')}
                              </span>
                            </div>

                            <div
                              className={`grid grid-cols-1 gap-2.5 ${
                                (selectedClient.projects?.length ?? 0) > 0
                                  ? 'sm:grid-cols-4'
                                  : 'sm:grid-cols-3'
                              }`}
                            >
                              {(selectedClient.projects?.length ?? 0) > 0 && (
                                <div>
                                  <label className="mb-1 block text-[11px] font-medium text-slate-700">
                                    {t('attachProjectLabel')}
                                  </label>
                                  <select
                                    data-testid="attachment-project-select"
                                    value={attachProject}
                                    onChange={(e) => setAttachProject(e.target.value)}
                                    className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs text-slate-900"
                                  >
                                    <option value="">{t('attachProjectUnassigned')}</option>
                                    {(selectedClient.projects || []).map((proj) => (
                                      <option key={proj.name} value={proj.name}>
                                        {proj.name}
                                      </option>
                                    ))}
                                  </select>
                                </div>
                              )}
                              <div>
                                <label className="mb-1 block text-[11px] font-medium text-slate-700">
                                  {t('attachCategoryLabel')}
                                </label>
                                <select
                                  data-testid="attachment-category-select"
                                  value={attachCategory}
                                  onChange={(e) => handleCategoryChange(e.target.value)}
                                  className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs text-slate-900"
                                >
                                  {KNOWN_ATTACH_CATEGORIES.map((cat) => (
                                    <option key={cat} value={cat}>
                                      {formatAttachCategory(cat)}
                                    </option>
                                  ))}
                                </select>
                              </div>

                              <div>
                                <label className="mb-1 block text-[11px] font-medium text-slate-700">
                                  {t('attachTypeLabel')}
                                </label>
                                <select
                                  data-testid="attachment-type-select"
                                  value={attachType}
                                  onChange={(e) => setAttachType(e.target.value)}
                                  className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs text-slate-900"
                                >
                                  {availableTypes.map((tp) => (
                                    <option key={tp} value={tp}>
                                      {formatAttachType(tp)}
                                    </option>
                                  ))}
                                </select>
                              </div>

                              <div>
                                <label className="mb-1 block text-[11px] font-medium text-slate-700">
                                  {t('attachNotesLabel')}
                                </label>
                                <input
                                  type="text"
                                  value={attachNotes}
                                  onChange={(e) => setAttachNotes(e.target.value)}
                                  placeholder={t('attachNotesLabel')}
                                  className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs text-slate-900"
                                />
                              </div>
                            </div>

                            {(attachType === 'other_document' || attachType === 'Other Document') && (
                              <div>
                                <input
                                  type="text"
                                  value={customAttachType}
                                  onChange={(e) => setCustomAttachType(e.target.value)}
                                  placeholder={t('attachCustomTypePlaceholder')}
                                  className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs text-slate-900"
                                />
                              </div>
                            )}

                            <div className="flex items-center gap-2">
                              <button
                                type="button"
                                data-testid="attachment-save-btn"
                                onClick={handleCommitAttachment}
                                className="rounded-md bg-blue-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-blue-700"
                              >
                                {t('attachSaveBtn')}
                              </button>
                              <button
                                type="button"
                                data-testid="attachment-cancel-btn"
                                onClick={handleCancelStaging}
                                className="rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-100"
                              >
                                {t('attachCancelBtn')}
                              </button>
                            </div>
                          </div>
                        )}
                      </div>

                      {/* Delete Confirmation Dialog Banner */}
                      {deleteTargetAttach && (
                        <div
                          data-testid="attachment-delete-confirm-banner"
                          className="rounded-lg border border-rose-200 border-l-4 border-l-rose-600 bg-rose-50 p-3 text-xs text-rose-900 shadow-sm"
                        >
                          <div className="font-semibold">
                            {t('confirmDeleteAttachPrompt', {
                              fileName: deleteTargetAttach.file_name,
                            })}
                          </div>
                          <label className="mt-2 flex items-center gap-2 text-xs text-rose-800">
                            <input
                              type="checkbox"
                              checked={deletePhysicalFile}
                              onChange={(e) => setDeletePhysicalFile(e.target.checked)}
                              className="rounded border-rose-300 text-rose-600 focus:ring-rose-500"
                            />
                            <span>{t('confirmDeletePhysicalLabel')}</span>
                          </label>
                          <div className="mt-2.5 flex items-center gap-2">
                            <button
                              type="button"
                              onClick={() => {
                                setDeleteTargetAttach(null);
                                setDeletePhysicalFile(false);
                              }}
                              className="rounded-md border border-slate-300 bg-white px-2.5 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50"
                            >
                              {t('cancelBtn')}
                            </button>
                            <button
                              type="button"
                              data-testid="attachment-confirm-delete-btn"
                              onClick={handleConfirmDeleteAttachment}
                              className="inline-flex items-center gap-1 rounded-md bg-rose-600 px-3 py-1 text-xs font-medium text-white hover:bg-rose-700"
                            >
                              <Trash2 className="h-3.5 w-3.5" />
                              <span>{t('confirmDeleteBtn')}</span>
                            </button>
                          </div>
                        </div>
                      )}

                      {/* Attachments Filter Toolbar (Category + Type + Search) */}
                      <div className="flex flex-wrap items-center justify-between gap-2 rounded-md border border-slate-200 bg-slate-50/60 px-3 py-2">
                        <div className="flex flex-wrap items-center gap-2">
                          <select
                            data-testid="attachment-filter-category"
                            value={attachFilterCat}
                            onChange={(e) => {
                              setAttachFilterCat(e.target.value);
                              setAttachFilterType('all');
                            }}
                            className="rounded-md border border-slate-300 bg-white px-2.5 py-1 text-xs font-medium text-slate-700"
                          >
                            <option value="all">{t('filterAllCategories')}</option>
                            {distinctAttachCategories.map((cat) => (
                              <option key={cat} value={cat}>
                                {formatAttachCategory(cat)}
                              </option>
                            ))}
                          </select>

                          <select
                            data-testid="attachment-filter-type"
                            value={attachFilterType}
                            onChange={(e) => setAttachFilterType(e.target.value)}
                            className="rounded-md border border-slate-300 bg-white px-2.5 py-1 text-xs font-medium text-slate-700"
                          >
                            <option value="all">{t('filterAllTypes')}</option>
                            {distinctAttachTypes.map((tp) => (
                              <option key={tp} value={tp}>
                                {formatAttachType(tp)}
                              </option>
                            ))}
                          </select>
                        </div>

                        <div className="relative w-52">
                          <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-slate-400" />
                          <input
                            type="text"
                            data-testid="attachment-filter-search"
                            value={attachSearch}
                            onChange={(e) => setAttachSearch(e.target.value)}
                            placeholder={t('attachSearchPlaceholder')}
                            className="w-full rounded-md border border-slate-300 bg-white py-1 pl-8 pr-2.5 text-xs text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500"
                          />
                        </div>
                      </div>

                      {attachments.length === 0 ? (
                        <div
                          className="rounded-md border border-dashed border-slate-300 p-6 text-center text-xs text-slate-500"
                          data-testid="attachments-empty"
                        >
                          {t('attachEmpty')}
                        </div>
                      ) : (
                        <DenseTable
                          testId="attachments-table"
                          rows={filteredAttachments}
                          columns={attachColumns}
                          rowKey={(att) => att.id}
                          emptyMessage={t('attachEmpty')}
                        />
                      )}
                    </div>
                  )}

                  {/* TAB: Domain & SSL Certificate Expiry Ledger (IT Industry Pack) */}
                  {itPackOn && detailTab === 'domain_ssl' && (
                    <div className="mt-4 space-y-4" data-testid="client-domain-ssl-panel">
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <div>
                          <h3 className="text-sm font-semibold text-slate-900">
                            {t('domainSslTitle')}
                          </h3>
                          <p className="text-xs text-slate-500">{t('domainSslSubtitle')}</p>
                        </div>
                        <button
                          type="button"
                          onClick={openNewDomainSslForm}
                          className="inline-flex items-center gap-1.5 rounded-md bg-blue-600 px-3 py-1.5 text-xs font-medium text-white shadow-sm hover:bg-blue-700"
                        >
                          <Plus className="h-3.5 w-3.5" />
                          <span>{t('addDomainSslBtn')}</span>
                        </button>
                      </div>

                      {domainSslFormOpen && (
                        <form
                          onSubmit={handleSaveDomainSsl}
                          className="rounded-lg border border-blue-200 bg-blue-50/40 p-4 space-y-3"
                        >
                          <div className="flex items-center justify-between">
                            <span className="text-xs font-semibold text-slate-900">
                              {editingDomainSslId ? t('editDomainSslTitle') : t('addDomainSslBtn')}
                            </span>
                          </div>
                          <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
                            <div>
                              <label className="mb-1 block text-[11px] font-medium text-slate-700">
                                {t('colProject')}
                              </label>
                              <select
                                value={dsProject}
                                onChange={(e) => setDsProject(e.target.value)}
                                className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs text-slate-900"
                              >
                                <option value="">{t('filterAllProjects')}</option>
                                {(selectedClient.projects ?? []).map((p, idx) => (
                                  <option key={`${p.name}-${idx}`} value={p.name}>
                                    {p.name}
                                  </option>
                                ))}
                              </select>
                            </div>
                            <div>
                              <label className="mb-1 block text-[11px] font-medium text-slate-700">
                                {t('domainSslTypeLabel')}
                              </label>
                              <select
                                value={dsType}
                                onChange={(e) => {
                                  const nextType = e.target.value as
                                    | 'Domain'
                                    | 'SSL'
                                    | 'Web Hosting';
                                  setDsType(nextType);
                                  if (nextType === 'Web Hosting' && (!dsProvider || dsProvider === 'Cloudflare')) {
                                    setDsProvider(customExt?.hosting_providers?.[0] ?? '');
                                  }
                                }}
                                className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs text-slate-900"
                              >
                                <option value="Domain">{t('domainSslTypeDomain')}</option>
                                <option value="SSL">{t('domainSslTypeSsl')}</option>
                                <option value="Web Hosting">{t('domainSslTypeHosting')}</option>
                              </select>
                            </div>
                            <div>
                              <label className="mb-1 block text-[11px] font-medium text-slate-700">
                                {t('domainSslExpiryLabel')} *
                              </label>
                              <input
                                type="date"
                                required
                                value={dsExpiry}
                                onChange={(e) => setDsExpiry(e.target.value)}
                                className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 font-mono text-xs text-slate-900"
                              />
                            </div>
                          </div>

                          <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
                            <div>
                              <label className="mb-1 block text-[11px] font-medium text-slate-700">
                                {t('domainSslNameLabel')} *
                              </label>
                              <input
                                type="text"
                                required
                                value={dsName}
                                onChange={(e) => setDsName(e.target.value)}
                                placeholder={t('domainSslNamePlaceholder')}
                                className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 font-mono text-xs text-slate-900"
                              />
                            </div>
                            <div>
                              <label className="mb-1 block text-[11px] font-medium text-slate-700">
                                {t('domainSslProviderLabel')}
                              </label>
                              <input
                                type="text"
                                list="domain-ssl-providers-list"
                                value={dsProvider}
                                onChange={(e) => setDsProvider(e.target.value)}
                                placeholder={t('domainSslProviderPlaceholder')}
                                className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs text-slate-900"
                              />
                              <datalist id="domain-ssl-providers-list">
                                {Array.from(
                                  new Set(
                                    customExt?.hosting_providers?.length
                                      ? customExt.hosting_providers
                                      : [
                                          'Azure',
                                          'AWS',
                                          'Google Cloud (GCP)',
                                          'Cloudflare',
                                          'DigitalOcean',
                                          "Let's Encrypt",
                                          'Namecheap',
                                        ],
                                  ),
                                ).map((prov) => (
                                  <option key={prov} value={prov} />
                                ))}
                              </datalist>
                            </div>
                            <div>
                              <label className="mb-1 block text-[11px] font-medium text-slate-700">
                                {t('domainSslRefLinkLabel')}
                              </label>
                              <input
                                type="text"
                                value={dsRefLink}
                                onChange={(e) => setDsRefLink(e.target.value)}
                                placeholder={t('domainSslRefLinkPlaceholder')}
                                className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 font-mono text-xs text-slate-900"
                              />
                            </div>
                          </div>

                          <div className="flex items-center justify-end gap-2 pt-1">
                            <button
                              type="button"
                              onClick={() => {
                                setDomainSslFormOpen(false);
                                setEditingDomainSslId(null);
                              }}
                              className="rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50"
                            >
                              {t('common:actions.cancel')}
                            </button>
                            <button
                              type="submit"
                              className="rounded-md bg-blue-600 px-3.5 py-1.5 text-xs font-semibold text-white hover:bg-blue-700"
                            >
                              {t('common:actions.save')}
                            </button>
                          </div>
                        </form>
                      )}

                      {deleteDomainSslTarget && (
                        <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-rose-200 border-l-4 border-l-rose-600 bg-rose-50 px-3 py-2 text-xs text-rose-900">
                          <span className="font-semibold">
                            {t('confirmDeleteDomainSsl', {
                              name: deleteDomainSslTarget.domain_name,
                            })}
                          </span>
                          <div className="flex items-center gap-1.5">
                            <button
                              type="button"
                              onClick={() => setDeleteDomainSslTarget(null)}
                              className="rounded border border-slate-300 bg-white px-2.5 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50"
                            >
                              {t('common:actions.cancel')}
                            </button>
                            <button
                              type="button"
                              onClick={handleConfirmDeleteDomainSsl}
                              className="inline-flex items-center gap-1 rounded bg-rose-600 px-2.5 py-1 text-xs font-medium text-white hover:bg-rose-700"
                            >
                              <Trash2 className="h-3 w-3" />
                              <span>{t('common:actions.delete')}</span>
                            </button>
                          </div>
                        </div>
                      )}

                      {(() => {
                        const filteredDs = clientDomainSsl.filter((ds) =>
                          selectedProjectFilter === 'all'
                            ? true
                            : ds.project_name === selectedProjectFilter,
                        );
                        if (filteredDs.length === 0) {
                          return (
                            <div className="rounded-md border border-dashed border-slate-300 p-6 text-center text-xs text-slate-500">
                              {t('domainSslEmpty')}
                            </div>
                          );
                        }
                        return (
                          <div className="overflow-x-auto rounded-lg border border-slate-200">
                            <table className="w-full border-collapse text-left text-xs">
                              <thead>
                                <tr className="border-b border-slate-200 bg-slate-50/80 text-[11px] font-semibold uppercase tracking-wider text-slate-500">
                                  <th className="px-3 py-2">{t('domainSslTypeLabel')}</th>
                                  <th className="px-3 py-2">{t('domainSslNameLabel')}</th>
                                  <th className="px-3 py-2">{t('colProject')}</th>
                                  <th className="px-3 py-2">{t('domainSslProviderLabel')}</th>
                                  <th className="px-3 py-2">{t('domainSslRefLinkLabel')}</th>
                                  <th className="px-3 py-2">{t('domainSslExpiryLabel')}</th>
                                  <th className="px-3 py-2 text-right">{t('attachColActions')}</th>
                                </tr>
                              </thead>
                              <tbody className="divide-y divide-slate-100">
                                {filteredDs.map((item) => {
                                  const badgeStyle =
                                    item.status === 'Healthy'
                                      ? 'border-emerald-200 bg-emerald-50 text-emerald-700'
                                      : item.status === 'ExpiringSoon'
                                      ? 'border-amber-200 bg-amber-50 text-amber-700'
                                      : 'border-rose-200 bg-rose-50 text-rose-700';
                                  return (
                                    <tr key={item.id} className="hover:bg-blue-50/40">
                                      <td className="px-3 py-2">
                                        <span className="inline-flex whitespace-nowrap rounded-md border border-slate-200 bg-slate-100 px-2 py-0.5 text-[11px] font-medium text-slate-700">
                                          {item.item_type}
                                        </span>
                                      </td>
                                      <td className="px-3 py-2 font-mono font-semibold text-slate-900">
                                        {item.domain_name}
                                      </td>
                                      <td className="px-3 py-2 text-slate-700">
                                        {item.project_name || '—'}
                                      </td>
                                      <td className="px-3 py-2 text-slate-700">
                                        {item.provider || '—'}
                                      </td>
                                      <td className="px-3 py-2 font-mono text-slate-600">
                                        {item.reference_link ? (
                                          <a
                                            href={
                                              /^https?:\/\//i.test(item.reference_link)
                                                ? item.reference_link
                                                : `https://${item.reference_link}`
                                            }
                                            target="_blank"
                                            rel="noreferrer"
                                            className="inline-flex items-center gap-1 text-blue-600 hover:underline"
                                          >
                                            <span className="max-w-[180px] truncate">
                                              {item.reference_link}
                                            </span>
                                            <ExternalLink className="h-3 w-3 shrink-0" />
                                          </a>
                                        ) : (
                                          '—'
                                        )}
                                      </td>
                                      <td className="px-3 py-2">
                                        <div className="flex items-center gap-2 whitespace-nowrap">
                                          <DateDisplay date={item.expiry_date} />
                                          {item.days_remaining !== null && (
                                            <span
                                              className={`inline-flex whitespace-nowrap rounded border px-1.5 py-0.5 font-mono text-[10px] font-semibold tabular-nums ${badgeStyle}`}
                                            >
                                              {t('domainSslDaysLeft', {
                                                days: item.days_remaining,
                                              })}
                                            </span>
                                          )}
                                        </div>
                                      </td>
                                      <td className="px-3 py-2 text-right">
                                        <div className="inline-flex items-center gap-1 whitespace-nowrap">
                                          <button
                                            type="button"
                                            onClick={() => void handleRenewDomainSsl(item)}
                                            className="inline-flex items-center gap-1 whitespace-nowrap rounded border border-emerald-200 bg-emerald-50 px-2 py-0.5 text-[11px] font-medium text-emerald-700 hover:bg-emerald-100"
                                            title={t('tooltipRenewOneYear')}
                                          >
                                            <RotateCw className="h-3 w-3 shrink-0" />
                                            <span>{t('renewOneYearBtn')}</span>
                                          </button>
                                          <button
                                            type="button"
                                            onClick={() => openEditDomainSslForm(item)}
                                            className="rounded p-1 text-slate-400 hover:bg-blue-50 hover:text-blue-600"
                                            title={t('common:actions.edit')}
                                          >
                                            <Pencil className="h-3.5 w-3.5" />
                                          </button>
                                          <button
                                            type="button"
                                            onClick={() => setDeleteDomainSslTarget(item)}
                                            className="rounded p-1 text-slate-400 hover:bg-rose-50 hover:text-rose-600"
                                            title={t('common:actions.delete')}
                                          >
                                            <Trash2 className="h-3.5 w-3.5" />
                                          </button>
                                        </div>
                                      </td>
                                    </tr>
                                  );
                                })}
                              </tbody>
                            </table>
                          </div>
                        );
                      })()}
                    </div>
                  )}
                </div>
              ) : (
                <div className="rounded-lg border border-dashed border-slate-300 bg-white p-10 text-center text-xs text-slate-500">
                  {t('selectClientPrompt')}
                </div>
              )
            }
          />
        </>
      )}

      {/* Create / Edit Client DrawerModal */}
      <DrawerModal
        open={drawerOpen}
        onClose={() => setDrawerOpen(false)}
        title={editingClient ? t('editClientBtn') : t('newClientBtn')}
        footer={
          <>
            <button
              type="button"
              onClick={() => setDrawerOpen(false)}
              className="rounded-md border border-slate-300 bg-white px-3.5 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-100"
            >
              {t('cancelBtn')}
            </button>
            <button
              type="button"
              onClick={() => handleSaveClient()}
              data-testid="save-client-submit-btn"
              className="rounded-md bg-blue-600 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-blue-700"
            >
              {t('saveClientBtn')}
            </button>
          </>
        }
      >
        <form id="client-form" onSubmit={handleSaveClient} className="space-y-3">
          <p className="text-[11px] text-slate-500">{t('common:validation.requiredHint')}</p>
          {formError && (
            <div
              data-testid="client-validation-error"
              className="rounded-md border border-rose-200 border-l-4 border-l-rose-600 bg-rose-50 px-3 py-2 text-xs font-medium text-rose-800"
            >
              {formError}
            </div>
          )}
          <div>
            <label className="block text-xs font-medium text-slate-700">{t('fieldCustomerNo')}</label>
            <input
              type="text"
              data-testid="client-input-customer-no"
              value={formCustomerNo}
              onChange={(e) => setFormCustomerNo(e.target.value)}
              className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 font-mono text-xs text-slate-900"
            />
          </div>
          <div>
            <label className="block text-xs font-medium text-slate-700">
              {t('fieldCompanyName')}
              <span className="ml-0.5 text-rose-600">*</span>
            </label>
            <input
              type="text"
              required
              data-testid="client-input-company-name"
              value={formCompanyName}
              onChange={(e) => {
                setFormCompanyName(e.target.value);
                if (formError) setFormError(null);
              }}
              className={`mt-1 w-full rounded-md border ${
                formError ? 'border-rose-500 bg-rose-50/30' : 'border-slate-300'
              } px-3 py-1.5 text-xs text-slate-900`}
            />
          </div>
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('fieldContactPerson')}</label>
              <input
                type="text"
                data-testid="client-input-contact"
                value={formContact}
                onChange={(e) => setFormContact(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 text-xs text-slate-900"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('fieldPhone')}</label>
              <input
                type="text"
                value={formPhone}
                onChange={(e) => setFormPhone(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 font-mono text-xs text-slate-900"
              />
            </div>
          </div>
          <div>
            <label className="block text-xs font-medium text-slate-700">{t('fieldEmail')}</label>
            <input
              type="text"
              data-testid="client-input-email"
              value={formEmail}
              onChange={(e) => setFormEmail(e.target.value)}
              className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 text-xs text-slate-900"
            />
          </div>
          <div>
            <label className="block text-xs font-medium text-slate-700">{t('fieldBillingAddress')}</label>
            <input
              type="text"
              value={formAddress}
              onChange={(e) => setFormAddress(e.target.value)}
              className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 text-xs text-slate-900"
            />
          </div>
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('fieldCasePattern')}</label>
              <input
                type="text"
                data-testid="client-input-case-pattern"
                value={formCasePattern}
                onChange={(e) => setFormCasePattern(e.target.value)}
                placeholder={t('casePatternPlaceholder')}
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 font-mono text-xs text-slate-900"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('fieldPaymentTerm')}</label>
              <div className="mt-1">
                <PaymentTermSelect
                  value={formPaymentTerm}
                  onChange={setFormPaymentTerm}
                  allowSystemDefault
                  testId="client-input-payment-term"
                />
              </div>
            </div>
          </div>
          <div>
            <label className="block text-xs font-medium text-slate-700">{t('fieldNotes')}</label>
            <textarea
              rows={2}
              value={formNotes}
              onChange={(e) => setFormNotes(e.target.value)}
              className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 text-xs text-slate-900"
            />
          </div>
          {formProjects.length > 0 ? (
            <div className="space-y-2 rounded-md border border-slate-200 bg-slate-50/70 p-3">
              <div className="flex items-center justify-between">
                <label className="block text-xs font-semibold text-slate-800">
                  {t('projectsTitle')} ({formProjects.length})
                </label>
                <button
                  type="button"
                  onClick={() =>
                    setFormProjects((prev) => [
                      ...prev,
                      { name: '', status: 'Active', notes: '' },
                    ])
                  }
                  className="inline-flex items-center gap-1 rounded border border-blue-200 bg-blue-50 px-2 py-0.5 text-[11px] font-medium text-blue-700 hover:bg-blue-100"
                >
                  <Plus className="h-3 w-3" />
                  <span>{t('addProjectBtn')}</span>
                </button>
              </div>
              <div className="space-y-2">
                {formProjects.map((proj, idx) => (
                  <div
                    key={idx}
                    className="space-y-1.5 rounded border border-slate-200 bg-white p-2"
                  >
                    <div className="grid grid-cols-12 items-center gap-1.5">
                      <input
                        type="text"
                        value={proj.name}
                        onChange={(e) => {
                          const next = [...formProjects];
                          next[idx] = { ...next[idx], name: e.target.value };
                          setFormProjects(next);
                        }}
                        placeholder={t('projectNamePlaceholder')}
                        className="col-span-6 rounded border border-slate-300 px-2 py-1 text-xs text-slate-900"
                      />
                      <select
                        value={proj.status}
                        onChange={(e) => {
                          const next = [...formProjects];
                          next[idx] = { ...next[idx], status: e.target.value };
                          setFormProjects(next);
                        }}
                        className="col-span-5 rounded border border-slate-300 bg-white px-2 py-1 text-xs text-slate-900"
                      >
                        {![
                          'Active',
                          'Proj: Maintenance',
                          'Proj: SA&D + Dev',
                          'Proj: UAT',
                          'Proj: Sales',
                          'Proj: Closed',
                          'Sales: Declined',
                        ].includes(proj.status) && (
                          <option value={proj.status}>{proj.status}</option>
                        )}
                        <option value="Active">{t('common:status.Active')}</option>
                        <option value="Proj: Maintenance">{t('common:status.Proj: Maintenance')}</option>
                        <option value="Proj: SA&D + Dev">{t('common:status.Proj: SA&D + Dev')}</option>
                        <option value="Proj: UAT">{t('common:status.Proj: UAT')}</option>
                        <option value="Proj: Sales">{t('common:status.Proj: Sales')}</option>
                        <option value="Proj: Closed">{t('common:status.Proj: Closed')}</option>
                        <option value="Sales: Declined">{t('common:status.Sales: Declined')}</option>
                      </select>
                      <button
                        type="button"
                        onClick={() => {
                          if (!proj.name.trim()) {
                            setFormProjects((prev) => prev.filter((_, i) => i !== idx));
                            setDeleteDrawerProjIdx(null);
                          } else {
                            setDeleteDrawerProjIdx(idx);
                          }
                        }}
                        className="col-span-1 flex justify-center rounded p-1 text-slate-400 hover:bg-rose-50 hover:text-rose-600"
                        title={t('common:actions.delete')}
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </button>
                    </div>
                    <div className="grid grid-cols-1 gap-1.5 sm:grid-cols-3">
                      <input
                        type="text"
                        value={proj.notes || ''}
                        onChange={(e) => {
                          const next = [...formProjects];
                          next[idx] = { ...next[idx], notes: e.target.value };
                          setFormProjects(next);
                        }}
                        placeholder={t('projectNotesPlaceholder')}
                        className="rounded border border-slate-200 bg-slate-50/60 px-2 py-1 text-[11px] text-slate-700"
                      />
                      <input
                        type="email"
                        value={proj.owner_email || ''}
                        onChange={(e) => {
                          const next = [...formProjects];
                          next[idx] = { ...next[idx], owner_email: e.target.value };
                          setFormProjects(next);
                        }}
                        placeholder={t('projectEmailPlaceholder')}
                        className="rounded border border-slate-200 bg-slate-50/60 px-2 py-1 text-[11px] text-slate-700"
                      />
                      <input
                        type="text"
                        value={proj.owner_phone || ''}
                        onChange={(e) => {
                          const next = [...formProjects];
                          next[idx] = { ...next[idx], owner_phone: e.target.value };
                          setFormProjects(next);
                        }}
                        placeholder={t('projectPhonePlaceholder')}
                        className="rounded border border-slate-200 bg-slate-50/60 px-2 py-1 font-mono text-[11px] text-slate-700"
                      />
                    </div>
                    {deleteDrawerProjIdx === idx && (
                      <div className="flex flex-wrap items-center justify-between gap-2 rounded border border-rose-200 border-l-4 border-l-rose-600 bg-rose-50 px-2.5 py-1.5 text-[11px] text-rose-900">
                        <span className="font-semibold">
                          {t('confirmDeleteProject', { name: proj.name })}
                        </span>
                        <div className="flex items-center gap-1.5">
                          <button
                            type="button"
                            onClick={() => setDeleteDrawerProjIdx(null)}
                            className="rounded border border-slate-300 bg-white px-2 py-0.5 text-[11px] font-medium text-slate-700 hover:bg-slate-50"
                          >
                            {t('common:actions.cancel')}
                          </button>
                          <button
                            type="button"
                            onClick={() => {
                              setFormProjects((prev) => prev.filter((_, i) => i !== idx));
                              setDeleteDrawerProjIdx(null);
                            }}
                            className="inline-flex items-center gap-1 rounded bg-rose-600 px-2 py-0.5 text-[11px] font-medium text-white hover:bg-rose-700"
                          >
                            <Trash2 className="h-3 w-3" />
                            <span>{t('common:actions.delete')}</span>
                          </button>
                        </div>
                      </div>
                    )}
                  </div>
                ))}
              </div>
              <div className="pt-1">
                <label className="flex items-center gap-2 text-xs text-slate-700">
                  <input
                    type="checkbox"
                    data-testid="client-input-visible"
                    checked={formVisible}
                    onChange={(e) => setFormVisible(e.target.checked)}
                  />
                  <span>{t('fieldVisible')}</span>
                </label>
              </div>
            </div>
          ) : (
            <div className="space-y-2">
              <div className="grid grid-cols-2 gap-3">
                <div>
                  <div className="flex items-center justify-between">
                    <label className="block text-xs font-medium text-slate-700">
                      {t('fieldStatus')}
                      <span className="ml-0.5 text-rose-600">*</span>
                    </label>
                    <button
                      type="button"
                      onClick={() =>
                        setFormProjects([
                          { name: '', status: 'Active', notes: '' },
                        ])
                      }
                      className="text-[11px] font-medium text-blue-600 hover:underline"
                    >
                      + {t('addProjectBtn')}
                    </button>
                  </div>
                  <select
                    data-testid="client-input-status"
                    value={formStatus.startsWith('Proj: Sales') ? 'Proj: Sales' : formStatus}
                    onChange={(e) => {
                      const nextStatus = e.target.value;
                      if (nextStatus === 'Proj: Sales') {
                        const match = formStatus.match(/^Proj:\s*Sales\s*\((\d+)%\)/i);
                        setFormStatus(match ? `Proj: Sales (${match[1]}%)` : 'Proj: Sales');
                      } else {
                        setFormStatus(nextStatus);
                      }
                      if (nextStatus === 'Active' || nextStatus === 'Proj: Maintenance') {
                        setFormVisible(true);
                      } else if (
                        nextStatus === 'Declined' ||
                        nextStatus === 'Proj: Declined' ||
                        nextStatus === 'Sales: Declined' ||
                        nextStatus === 'Discontinued' ||
                        nextStatus === 'Cancelled' ||
                        nextStatus === 'Inactive' ||
                        nextStatus === 'Sales: N/A'
                      ) {
                        setFormVisible(false);
                      }
                    }}
                    className="mt-1 w-full rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs text-slate-900"
                  >
                    {editingClient &&
                      !editingClient.status.startsWith('Proj: Sales') &&
                      ![
                        'Active',
                        'Intermittent',
                        'Prospect',
                        'Proj: Maintenance',
                        'Proj: Sales',
                        'Proj: Declined',
                        'Sales: Declined',
                        'Sales: N/A',
                        'Discontinued',
                        'Cancelled',
                        'Inactive',
                        'Declined',
                      ].includes(editingClient.status) && (
                        <option value={editingClient.status}>{editingClient.status}</option>
                      )}
                    <option value="Active">{t('common:status.Active')}</option>
                    <option value="Proj: Maintenance">{t('common:status.Proj: Maintenance')}</option>
                    <option value="Proj: Sales">{t('common:status.Proj: Sales')}</option>
                    <option value="Proj: Declined">{t('common:status.Proj: Declined')}</option>
                    <option value="Sales: Declined">{t('common:status.Sales: Declined')}</option>
                    <option value="Sales: N/A">{t('common:status.Sales: N/A')}</option>
                    <option value="Intermittent">{t('common:status.Intermittent')}</option>
                    <option value="Prospect">{t('common:status.Prospect')}</option>
                    <option value="Discontinued">{t('common:status.Discontinued')}</option>
                    <option value="Cancelled">{t('common:status.Cancelled')}</option>
                    <option value="Inactive">{t('common:status.Inactive')}</option>
                    <option value="Declined">{t('common:status.Declined')}</option>
                  </select>
                </div>
                {formStatus.startsWith('Proj: Sales') && (
                  <div>
                    <label className="block text-xs font-medium text-slate-700">
                      {t('fieldSalesConfidence')}
                    </label>
                    <div className="mt-1 flex items-center gap-1.5">
                      <input
                        type="number"
                        min="0"
                        max="100"
                        step="1"
                        data-testid="client-input-confidence"
                        value={formStatus.match(/^Proj:\s*Sales\s*\((\d+)%\)/i)?.[1] ?? ''}
                        onChange={(e) => {
                          const raw = e.target.value.trim();
                          if (raw === '') {
                            setFormStatus('Proj: Sales');
                          } else {
                            const clamped = Math.max(0, Math.min(100, parseInt(raw, 10) || 0));
                            setFormStatus(`Proj: Sales (${clamped}%)`);
                          }
                        }}
                        placeholder={t('salesConfidencePlaceholder')}
                        className="w-full rounded-md border border-slate-300 bg-white px-3 py-1.5 font-mono text-xs tabular-nums text-slate-900"
                      />
                      <span className="font-mono text-xs text-slate-500">%</span>
                    </div>
                  </div>
                )}
                <div className="flex items-end pb-1.5">
                  <label className="flex items-center gap-2 text-xs text-slate-700">
                    <input
                      type="checkbox"
                      data-testid="client-input-visible"
                      checked={formVisible}
                      onChange={(e) => setFormVisible(e.target.checked)}
                    />
                    <span>{t('fieldVisible')}</span>
                  </label>
                </div>
              </div>
            </div>
          )}
        </form>
      </DrawerModal>

      {/* Client Man-Day Add Package Drawer */}
      <MandayPackageDrawer
        open={pkgDrawerOpen}
        onClose={() => setPkgDrawerOpen(false)}
        clientId={selectedClient?.id ?? null}
        clientInvoices={
          selectedClient
            ? allDocuments.filter(
                (d) =>
                  d.client_id === selectedClient.id &&
                  d.doc_type === 'Invoice' &&
                  d.status !== 'Void' &&
                  d.status !== 'Superseded',
              )
            : []
        }
        existingPackages={clientMandays?.packages ?? []}
        projectOptions={Array.from(
          new Set(
            [
              ...(selectedClient?.projects?.map((p) => p.name.trim()) ?? []),
              ...(clientMandays?.packages?.map((p) => p.project_name?.trim() ?? '') ?? []),
            ].filter(Boolean),
          ),
        )}
        onSaved={async () => {
          onToast(t('manday:toastPkgAdded'));
          await refreshClientMandays();
        }}
        onError={(msg) => onToast(msg)}
        testId="client-pkg-drawer"
      />

      {/* Client Man-Day Log Task Drawer */}
      <DrawerModal
        open={taskDrawerOpen}
        onClose={() => setTaskDrawerOpen(false)}
        title={t('manday:taskDrawerTitle')}
        testId="client-task-drawer"
      >
        <form onSubmit={handleClientLogTask} className="space-y-4">
          <p className="text-[11px] text-slate-500">{t('common:validation.requiredHint')}</p>
          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">
              {t('manday:taskFieldTitle')}
              <span className="ml-0.5 text-rose-600">*</span>
            </label>
            <input
              type="text"
              required
              value={taskTitle}
              onChange={(e) => setTaskTitle(e.target.value)}
              className="w-full rounded-md border border-slate-200 px-3 py-2 text-sm text-slate-900"
            />
          </div>
          {(() => {
            const projList = Array.from(
              new Set(
                [
                  ...(selectedClient?.projects?.map((p) => p.name.trim()) ?? []),
                  ...(clientMandays?.packages?.map((p) => p.project_name?.trim() ?? '') ?? []),
                ].filter(Boolean),
              ),
            );
            const allPkgs = clientMandays?.packages ?? [];
            if (allPkgs.length === 0 && projList.length === 0) return null;
            return (
              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">
                  {t('manday:taskFieldDeductScope')}
                </label>
                <select
                  data-testid="client-task-scope-select"
                  value={taskScope}
                  onChange={(e) => setTaskScope(e.target.value)}
                  className="w-full rounded-md border border-slate-200 bg-white px-3 py-2 text-xs text-slate-900"
                >
                  <option value="auto">{t('manday:taskScopeAutoFifo')}</option>
                  {projList.length > 0 && (
                    <optgroup label={t('manday:taskScopeProjectGroup')}>
                      {projList.map((proj) => (
                        <option key={`proj:${proj}`} value={`proj:${proj}`}>
                          {proj}
                        </option>
                      ))}
                    </optgroup>
                  )}
                  {allPkgs.length > 0 && (
                    <optgroup label={t('manday:taskScopePackageGroup')}>
                      {allPkgs.map((p) => {
                        const invNo =
                          p.invoice_id != null
                            ? allDocuments.find((d) => d.id === p.invoice_id)?.doc_number
                            : undefined;
                        const depletedSuffix =
                          p.status === 'Depleted' ? ` · ${t('manday:taskPackageDepletedTag')}` : '';
                        return (
                          <option key={`pkg:${p.id}`} value={`pkg:${p.id}`}>
                            {invNo ? `[${invNo}] ` : ''}
                            {p.package_name} ({Number(p.remaining_days).toFixed(2)}{' '}
                            {t('manday:daysUnit')}
                            {depletedSuffix})
                          </option>
                        );
                      })}
                    </optgroup>
                  )}
                </select>
              </div>
            );
          })()}
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('manday:taskFieldDays')}
                <span className="ml-0.5 text-rose-600">*</span>
              </label>
              <input
                type="number"
                step="0.01"
                min="0.01"
                required
                value={taskDays}
                onChange={(e) => setTaskDays(e.target.value)}
                className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm tabular-nums text-slate-900"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('manday:taskFieldDate')}
                <span className="ml-0.5 text-rose-600">*</span>
              </label>
              <input
                type="date"
                required
                value={taskDate}
                onChange={(e) => setTaskDate(e.target.value)}
                className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm tabular-nums text-slate-900"
              />
            </div>
          </div>
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('manday:taskFieldStaff')}
              </label>
              <input
                type="text"
                value={taskStaff}
                onChange={(e) => setTaskStaff(e.target.value)}
                className="w-full rounded-md border border-slate-200 px-3 py-2 text-sm text-slate-900"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('manday:taskFieldRef')}
              </label>
              <input
                type="text"
                value={taskRef}
                onChange={(e) => setTaskRef(e.target.value)}
                className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm tabular-nums text-slate-900"
              />
            </div>
          </div>
          <label className="flex items-center gap-2 text-xs text-slate-700">
            <input
              type="checkbox"
              checked={allowOverage}
              onChange={(e) => setAllowOverage(e.target.checked)}
              className="rounded border-slate-300 text-blue-600 focus:ring-blue-500"
            />
            {t('manday:taskFieldOverage')}
          </label>
          <div className="flex justify-end gap-2 pt-3">
            <button
              type="button"
              onClick={() => setTaskDrawerOpen(false)}
              className="rounded-md border border-slate-200 bg-white px-4 py-2 text-xs font-medium text-slate-700 hover:bg-slate-50"
            >
              {t('manday:cancelBtn')}
            </button>
            <button
              type="submit"
              className="rounded-md bg-blue-600 px-4 py-2 text-xs font-medium text-white hover:bg-blue-700"
            >
              {t('manday:saveBtn')}
            </button>
          </div>
        </form>
      </DrawerModal>

      {/* Client Edit Package Drawer */}
      <DrawerModal
        open={Boolean(editingPkg)}
        onClose={() => setEditingPkg(null)}
        title={t('manday:editPkgDrawerTitle')}
      >
        <form onSubmit={handleClientSaveEditPkg} className="space-y-4">
          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">
              {t('manday:pkgFieldName')}
              <span className="ml-0.5 text-rose-600">*</span>
            </label>
            <input
              type="text"
              required
              value={editPkgName}
              onChange={(e) => setEditPkgName(e.target.value)}
              className="w-full rounded-md border border-slate-200 px-3 py-2 text-sm text-slate-900"
            />
          </div>
          {(() => {
            const projList = Array.from(
              new Set(
                [
                  ...(selectedClient?.projects?.map((p) => p.name.trim()) ?? []),
                  ...(clientMandays?.packages?.map((p) => p.project_name?.trim() ?? '') ?? []),
                ].filter(Boolean),
              ),
            );
            if (projList.length === 0) return null;
            return (
              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">
                  {t('manday:pkgFieldProject')}
                </label>
                <select
                  data-testid="client-edit-pkg-project"
                  value={editPkgProject}
                  onChange={(e) => setEditPkgProject(e.target.value)}
                  className="w-full rounded-md border border-slate-200 bg-white px-3 py-2 text-xs text-slate-900"
                >
                  <option value="">{t('manday:pkgProjectUnassigned')}</option>
                  {projList.map((proj) => (
                    <option key={proj} value={proj}>
                      {proj}
                    </option>
                  ))}
                </select>
              </div>
            );
          })()}
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('manday:pkgFieldDays')}
              </label>
              <input
                type="number"
                step="0.01"
                min="0.01"
                required
                value={editPkgDays}
                onChange={(e) => setEditPkgDays(e.target.value)}
                className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm tabular-nums text-slate-900"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('manday:pkgFieldConsumedDays')}
              </label>
              <input
                type="number"
                step="0.01"
                min="0"
                required
                value={editPkgConsumed}
                onChange={(e) => setEditPkgConsumed(e.target.value)}
                className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm tabular-nums text-slate-900"
              />
            </div>
          </div>
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('manday:pkgFieldRate')}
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
                {t('manday:pkgFieldDate')}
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
              {t('manday:pkgFieldStatus')}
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
          {editingPkg?.invoice_id != null && (
            <div className="rounded-md border border-slate-200 bg-slate-50 p-3">
              <div className="flex items-center justify-between gap-2">
                <div className="min-w-0">
                  <div className="text-[11px] font-medium text-slate-500">
                    {t('manday:pkgSelectedInvoiceLabel')}
                  </div>
                  <div className="truncate font-mono text-xs font-semibold text-slate-800">
                    {unlinkEditPkgInvoice ? (
                      <span className="text-amber-700 line-through">
                        {allDocuments.find((d) => d.id === editingPkg.invoice_id)?.doc_number ??
                          `#${editingPkg.invoice_id}`}
                      </span>
                    ) : (
                      allDocuments.find((d) => d.id === editingPkg.invoice_id)?.doc_number ??
                        `#${editingPkg.invoice_id}`
                    )}
                  </div>
                </div>
                <button
                  type="button"
                  data-testid="client-edit-pkg-unlink-btn"
                  onClick={() => setUnlinkEditPkgInvoice((prev) => !prev)}
                  className={`inline-flex shrink-0 items-center gap-1.5 rounded-md border px-2.5 py-1 text-xs font-medium transition ${
                    unlinkEditPkgInvoice
                      ? 'border-slate-300 bg-white text-slate-700 hover:bg-slate-100'
                      : 'border-rose-200 bg-rose-50 text-rose-700 hover:bg-rose-100'
                  }`}
                >
                  <Link2Off className="h-3.5 w-3.5" />
                  <span>
                    {unlinkEditPkgInvoice
                      ? t('manday:pkgUndoUnlinkBtn')
                      : t('manday:pkgUnlinkInvoiceBtn')}
                  </span>
                </button>
              </div>
              {unlinkEditPkgInvoice && (
                <p className="mt-1.5 text-[11px] text-amber-700">
                  {t('manday:pkgUnlinkPendingNote')}
                </p>
              )}
            </div>
          )}
          <div className="flex justify-end gap-2 pt-3">
            <button
              type="button"
              onClick={() => setEditingPkg(null)}
              className="rounded-md border border-slate-200 bg-white px-4 py-2 text-xs font-medium text-slate-700 hover:bg-slate-50"
            >
              {t('manday:cancelBtn')}
            </button>
            <button
              type="submit"
              className="rounded-md bg-blue-600 px-4 py-2 text-xs font-medium text-white hover:bg-blue-700"
            >
              {t('manday:saveBtn')}
            </button>
          </div>
        </form>
      </DrawerModal>

      {/* Client Edit Log Drawer */}
      <DrawerModal
        open={Boolean(editingLog)}
        onClose={() => setEditingLog(null)}
        title={t('manday:editTaskDrawerTitle')}
      >
        <form onSubmit={handleClientSaveEditLog} className="space-y-4">
          <p className="text-[11px] text-slate-500">{t('common:validation.requiredHint')}</p>
          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">
              {t('manday:taskFieldTitle')}
              <span className="ml-0.5 text-rose-600">*</span>
            </label>
            <input
              type="text"
              required
              value={editLogTitle}
              onChange={(e) => setEditLogTitle(e.target.value)}
              className="w-full rounded-md border border-slate-200 px-3 py-2 text-sm text-slate-900"
            />
          </div>
          {(clientMandays?.packages?.length ?? 0) > 0 && (
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('manday:taskFieldDeductScope')}
              </label>
              <select
                data-testid="client-edit-log-package"
                value={editLogPackageId}
                onChange={(e) => setEditLogPackageId(e.target.value)}
                className="w-full rounded-md border border-slate-200 bg-white px-3 py-2 text-xs text-slate-900"
              >
                {(clientMandays?.packages ?? []).map((p) => {
                  const invNo =
                    p.invoice_id != null
                      ? allDocuments.find((d) => d.id === p.invoice_id)?.doc_number
                      : undefined;
                  const depletedSuffix =
                    p.status === 'Depleted' ? ` · ${t('manday:taskPackageDepletedTag')}` : '';
                  return (
                    <option key={p.id} value={String(p.id)}>
                      {invNo ? `[${invNo}] ` : ''}
                      {p.package_name} ({Number(p.remaining_days).toFixed(2)}{' '}
                      {t('manday:daysUnit')}
                      {depletedSuffix})
                    </option>
                  );
                })}
              </select>
              {editingLog?.package_id != null &&
                editLogPackageId !== '' &&
                Number(editLogPackageId) !== editingLog.package_id && (
                  <p className="mt-1 text-[11px] text-amber-700">
                    {t('manday:taskFieldPackageHint')}
                  </p>
                )}
            </div>
          )}
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('manday:taskFieldDays')}
                <span className="ml-0.5 text-rose-600">*</span>
              </label>
              <input
                type="number"
                step="0.01"
                min="0.01"
                required
                value={editLogDays}
                onChange={(e) => setEditLogDays(e.target.value)}
                className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm tabular-nums text-slate-900"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('manday:taskFieldDate')}
                <span className="ml-0.5 text-rose-600">*</span>
              </label>
              <input
                type="date"
                required
                value={editLogDate}
                onChange={(e) => setEditLogDate(e.target.value)}
                className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm tabular-nums text-slate-900"
              />
            </div>
          </div>
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('manday:taskFieldStaff')}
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
                {t('manday:taskFieldRef')}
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
              {t('manday:cancelBtn')}
            </button>
            <button
              type="submit"
              className="rounded-md bg-blue-600 px-4 py-2 text-xs font-medium text-white hover:bg-blue-700"
            >
              {t('manday:saveBtn')}
            </button>
          </div>
        </form>
      </DrawerModal>

      {/* Client 360° Edit Document Metadata Drawer */}
      <DrawerModal
        open={Boolean(editingClientDoc)}
        onClose={() => setEditingClientDoc(null)}
        title={t('documents:editMetaDrawerTitle')}
        subtitle={editingClientDoc?.doc_number}
      >
        <form onSubmit={handleSaveClientDoc} className="space-y-4">
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('documents:fieldIssueDate')}
              </label>
              <input
                type="date"
                required
                value={editDocDate}
                onChange={(e) => setEditDocDate(e.target.value)}
                className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm tabular-nums text-slate-900"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('documents:colStatus')}
              </label>
              <select
                value={editDocStatus}
                onChange={(e) => setEditDocStatus(e.target.value)}
                className="w-full rounded-md border border-slate-200 bg-white px-3 py-2 text-sm text-slate-900"
              >
                <option value="Paid">{t('common:status.Paid')}</option>
                <option value="Accepted">{t('common:status.Accepted')}</option>
                <option value="Sent">{t('common:status.Sent')}</option>
                <option value="Superseded">{t('common:status.Superseded')}</option>
                <option value="Declined">{t('common:status.Declined')}</option>
                <option value="Void">{t('common:status.Void')}</option>
                <option value="Draft">{t('common:status.Draft')}</option>
              </select>
            </div>
          </div>
          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">
              {t('documents:colTotal')}
            </label>
            <input
              type="number"
              step="0.01"
              min="0"
              required
              value={editDocAmount}
              onChange={(e) => setEditDocAmount(e.target.value)}
              className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm tabular-nums text-slate-900"
            />
          </div>
          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">
              {t('colProject')}
            </label>
            {(selectedClient?.projects?.length ?? 0) > 0 ? (
              <select
                value={editDocProject}
                onChange={(e) => setEditDocProject(e.target.value)}
                className="w-full rounded-md border border-slate-200 bg-white px-3 py-2 text-sm text-slate-900"
              >
                <option value="">—</option>
                {(selectedClient?.projects || []).map((p) => (
                  <option key={p.name} value={p.name}>
                    {p.name}
                  </option>
                ))}
              </select>
            ) : (
              <input
                type="text"
                value={editDocProject}
                onChange={(e) => setEditDocProject(e.target.value)}
                placeholder={t('projectNamePlaceholder')}
                className="w-full rounded-md border border-slate-200 px-3 py-2 text-sm text-slate-900"
              />
            )}
          </div>
          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">
              {t('fieldNotes')}
            </label>
            <textarea
              rows={3}
              value={editDocNotes}
              onChange={(e) => setEditDocNotes(e.target.value)}
              className="w-full rounded-md border border-slate-200 px-3 py-2 text-sm text-slate-900"
            />
          </div>
          <div className="flex justify-end gap-2 pt-3">
            <button
              type="button"
              onClick={() => setEditingClientDoc(null)}
              className="rounded-md border border-slate-200 bg-white px-4 py-2 text-xs font-medium text-slate-700 hover:bg-slate-50"
            >
              {t('common:actions.cancel')}
            </button>
            <button
              type="submit"
              className="rounded-md bg-blue-600 px-4 py-2 text-xs font-medium text-white hover:bg-blue-700"
            >
              {t('common:actions.save')}
            </button>
          </div>
        </form>
      </DrawerModal>

      {/* Client 360° Edit Recurring MA Drawer */}
      <DrawerModal
        open={Boolean(editingClientMa)}
        onClose={() => setEditingClientMa(null)}
        title={t('recurring:editDrawerTitle')}
        subtitle={editingClientMa?.title}
      >
        <form onSubmit={handleSaveClientMa} className="space-y-4">
          {(selectedClient?.projects?.length ?? 0) > 0 && (
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('recurring:fieldProject')}
              </label>
              <select
                value={editMaProject}
                onChange={(e) => setEditMaProject(e.target.value)}
                className="w-full rounded-md border border-slate-200 bg-white px-3 py-2 text-sm text-slate-900"
              >
                <option value="">{t('recurring:projectGeneral')}</option>
                {(selectedClient?.projects ?? []).map((p, idx) => (
                  <option key={`${p.name}-${idx}`} value={p.name}>
                    {p.name}
                  </option>
                ))}
              </select>
            </div>
          )}

          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">
              {t('recurring:fieldTitle')}
              <span className="ml-0.5 text-rose-600">*</span>
            </label>
            <input
              type="text"
              required
              value={editMaTitle}
              onChange={(e) => setEditMaTitle(e.target.value)}
              className="w-full rounded-md border border-slate-200 px-3 py-2 text-sm text-slate-900"
            />
          </div>

          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('recurring:fieldFrequency')}
              </label>
              <select
                value={editMaFreq}
                onChange={(e) => setEditMaFreq(e.target.value)}
                className="w-full rounded-md border border-slate-200 bg-white px-3 py-2 text-sm text-slate-900"
              >
                <option value="Monthly">{t('recurring:freqMonthly')}</option>
                <option value="Yearly">{t('recurring:freqYearly')}</option>
                <option value="2-Year">{t('recurring:freqTwoYear')}</option>
              </select>
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('recurring:fieldBillingDay')}
              </label>
              <input
                type="number"
                min="1"
                max="28"
                value={editMaBillingDay}
                onChange={(e) => setEditMaBillingDay(e.target.value)}
                className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm tabular-nums text-slate-900"
              />
            </div>
          </div>

          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('recurring:fieldNextDate')}
              </label>
              <input
                type="date"
                required
                value={editMaNextDate}
                onChange={(e) => setEditMaNextDate(e.target.value)}
                className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm tabular-nums text-slate-900"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('recurring:fieldAmount', { currency: primaryCurrency })}
                <span className="ml-0.5 text-rose-600">*</span>
              </label>
              <input
                type="number"
                step="0.01"
                min="0"
                required
                value={editMaAmount}
                onChange={(e) => setEditMaAmount(e.target.value)}
                className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm tabular-nums text-slate-900"
              />
            </div>
          </div>

          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">
              {t('recurring:fieldStatus')}
            </label>
            <select
              value={editMaStatus}
              onChange={(e) => setEditMaStatus(e.target.value)}
              className="w-full rounded-md border border-slate-200 bg-white px-3 py-2 text-sm text-slate-900"
            >
              <option value="Active">{t('recurring:statusOptions.Active')}</option>
              <option value="Pending">{t('recurring:statusOptions.Pending')}</option>
              <option value="Paused">{t('recurring:statusOptions.Paused')}</option>
              <option value="Void">{t('recurring:statusOptions.Void')}</option>
            </select>
          </div>

          {itPackOn && (
            <>
              <label className="flex items-center gap-2 text-xs text-slate-700">
                <input
                  type="checkbox"
                  checked={editMaWithHosting}
                  onChange={(e) => setEditMaWithHosting(e.target.checked)}
                  className="rounded border-slate-300 text-blue-600 focus:ring-blue-500"
                />
                {t('recurring:fieldWithHosting')}
              </label>
              {editMaWithHosting && (
                <div className="grid grid-cols-2 gap-3">
                  <div>
                    <label className="mb-1 block text-xs font-medium text-slate-700">
                      {t('recurring:fieldProvider')}
                    </label>
                    <select
                      value={editMaHostingProvider}
                      onChange={(e) => setEditMaHostingProvider(e.target.value)}
                      className="w-full rounded-md border border-slate-200 bg-white px-3 py-2 text-sm text-slate-900"
                    >
                      {(customExt?.hosting_providers ?? []).map((p) => (
                        <option key={p} value={p}>
                          {p}
                        </option>
                      ))}
                      <option value="Other">{t('recurring:otherProviderOption')}</option>
                    </select>
                    {editMaHostingProvider === 'Other' && (
                      <input
                        type="text"
                        value={editMaCustomHostingProvider}
                        onChange={(e) => setEditMaCustomHostingProvider(e.target.value)}
                        placeholder={t('recurring:customProviderPlaceholder')}
                        className="mt-2 w-full rounded-md border border-slate-200 px-3 py-1.5 text-sm text-slate-900"
                      />
                    )}
                  </div>
                  <div>
                    <label className="mb-1 block text-xs font-medium text-slate-700">
                      {t('recurring:fieldHostingCost')}
                    </label>
                    <input
                      type="number"
                      step="0.01"
                      min="0"
                      value={editMaHostingCost}
                      onChange={(e) => setEditMaHostingCost(e.target.value)}
                      className="w-full rounded-md border border-slate-200 px-3 py-2 font-mono text-sm tabular-nums text-slate-900"
                    />
                  </div>
                </div>
              )}
              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">
                  {t('recurring:fieldDomain')}
                </label>
                <input
                  type="text"
                  value={editMaDomainUrl}
                  onChange={(e) => setEditMaDomainUrl(e.target.value)}
                  placeholder="https://example.com"
                  className="w-full rounded-md border border-slate-200 px-3 py-2 text-sm text-slate-900"
                />
              </div>
            </>
          )}

          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">
              {t('recurring:fieldReference')}
            </label>
            <textarea
              rows={3}
              value={editMaRef}
              onChange={(e) => setEditMaRef(e.target.value)}
              placeholder="Q#2025_001, PO#12345..."
              className="w-full rounded-md border border-slate-200 px-3 py-2 text-sm text-slate-900"
            />
          </div>

          {/* Invoice Line Items Breakdown */}
          <div className="space-y-2 rounded-md border border-slate-200 bg-slate-50/70 p-3">
            <div className="flex items-center justify-between">
              <div>
                <div className="text-xs font-semibold text-slate-800">
                  {t('recurring:itemsHeading')}
                </div>
                <div className="text-[11px] text-slate-500">{t('recurring:itemsHint')}</div>
                <div className="mt-0.5 text-[10px] text-slate-400">
                  {t('recurring:itemsPlaceholderHint')}
                </div>
              </div>
              <button
                type="button"
                onClick={() =>
                  setEditMaItems((prev) => [
                    ...prev,
                    {
                      item_code: '',
                      description: '',
                      quantity: '1',
                      unit: editMaFreq === 'Monthly' ? 'mo' : 'yr',
                      unit_price: '0.00',
                    },
                  ])
                }
                className="inline-flex items-center gap-1 rounded border border-blue-200 bg-blue-50 px-2 py-1 text-[11px] font-medium text-blue-700 hover:bg-blue-100"
              >
                <Plus className="h-3 w-3" />
                <span>{t('recurring:addItemBtn')}</span>
              </button>
            </div>

            <label className="flex cursor-pointer items-center gap-2 pt-1 text-[11px] text-slate-700">
              <input
                type="checkbox"
                checked={editMaHideQtyPrice}
                onChange={(e) => setEditMaHideQtyPrice(e.target.checked)}
                className="rounded border-slate-300 text-blue-600 focus:ring-blue-500"
              />
              <span>{t('recurring:hideQtyPriceToggle')}</span>
            </label>

            {editMaItems.map((item, idx) => (
              <div
                key={idx}
                className="space-y-1.5 rounded border border-slate-200 bg-white p-2"
              >
                <div className="flex items-center gap-1.5">
                  <input
                    type="text"
                    value={item.item_code || ''}
                    onChange={(e) => {
                      const next = [...editMaItems];
                      next[idx] = { ...next[idx], item_code: e.target.value };
                      setEditMaItems(next);
                    }}
                    placeholder={t('recurring:lineItemCodePlaceholder')}
                    className="flex-1 rounded border border-slate-300 px-2 py-1 font-mono text-xs text-slate-900"
                  />
                  <button
                    type="button"
                    onClick={() =>
                      setEditMaItems((prev) => prev.filter((_, i) => i !== idx))
                    }
                    className="rounded p-1 text-slate-400 hover:bg-rose-50 hover:text-rose-600"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>
                <textarea
                  rows={2}
                  value={item.description}
                  onChange={(e) => {
                    const next = [...editMaItems];
                    next[idx] = { ...next[idx], description: e.target.value };
                    setEditMaItems(next);
                  }}
                  placeholder={t('recurring:itemDescPlaceholder')}
                  className="w-full rounded border border-slate-300 px-2 py-1 text-xs text-slate-900"
                />
                <div className="grid grid-cols-3 gap-1.5">
                  <input
                    type="number"
                    step="0.01"
                    min="0"
                    value={item.quantity}
                    onChange={(e) => {
                      const next = [...editMaItems];
                      next[idx] = { ...next[idx], quantity: e.target.value };
                      setEditMaItems(next);
                    }}
                    placeholder={t('documents:colItemQty')}
                    className="rounded border border-slate-300 px-2 py-1 font-mono text-xs text-slate-900"
                  />
                  <input
                    type="text"
                    value={item.unit}
                    onChange={(e) => {
                      const next = [...editMaItems];
                      next[idx] = { ...next[idx], unit: e.target.value };
                      setEditMaItems(next);
                    }}
                    placeholder={t('documents:colItemUnit')}
                    className="rounded border border-slate-300 px-2 py-1 text-xs text-slate-900"
                  />
                  <input
                    type="number"
                    step="0.01"
                    value={item.unit_price}
                    onChange={(e) => {
                      const next = [...editMaItems];
                      next[idx] = { ...next[idx], unit_price: e.target.value };
                      setEditMaItems(next);
                    }}
                    placeholder={t('documents:colItemPrice')}
                    className="rounded border border-slate-300 px-2 py-1 font-mono text-xs text-slate-900"
                  />
                </div>
              </div>
            ))}
          </div>

          <div className="flex justify-end gap-2 pt-3">
            <button
              type="button"
              onClick={() => setEditingClientMa(null)}
              className="rounded-md border border-slate-200 bg-white px-4 py-2 text-xs font-medium text-slate-700 hover:bg-slate-50"
            >
              {t('common:actions.cancel')}
            </button>
            <button
              type="submit"
              className="rounded-md bg-blue-600 px-4 py-2 text-xs font-medium text-white hover:bg-blue-700"
            >
              {t('common:actions.save')}
            </button>
          </div>
        </form>
      </DrawerModal>
    </div>
  );
}
