import React, { useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import {
  CheckCircle2,
  Clock,
  ExternalLink,
  FolderOpen,
  LifeBuoy,
  MessageSquare,
  Paperclip,
  Pencil,
  Plus,
  Search,
  Send,
  ShieldAlert,
  Trash2,
  X,
} from 'lucide-react';
import {
  ActionTooltip,
  CompanyAvatar,
  DateDisplay,
  DenseTable,
  DenseTableColumn,
  DrawerModal,
  FilterTabs,
  KpiCard,
  ResizableSplitPane,
  StatusBadge,
} from '../components/ui';
import {
  addSupportCaseMessage,
  Client,
  ClientMandaySummary,
  createSupportCase,
  deleteSupportCase,
  deleteSupportCaseMessage,
  deductSupportCaseMandays,
  fetchClientMandays,
  fetchClients,
  fetchSupportCaseDetail,
  fetchSupportCases,
  getSupportCaseAttachmentContentUrl,
  openLocalFile,
  stageAttachmentFile,
  StagedAttachment,
  SupportCase,
  SupportCaseDetail,
  SupportCaseMessage,
  updateSupportCase,
  updateSupportCaseMessage,
} from '../services/api';

interface SupportCasesViewProps {
  onToast: (msg: string) => void;
  initialCaseId?: number | null;
  onConsumeInitialCase?: () => void;
  initialCreateClientId?: number | null;
  initialCreateProjectName?: string | null;
  onConsumeCreateClient?: () => void;
  openNewTrigger?: number;
  onConsumeOpenNew?: () => void;
}

function isImageMime(mime: string, fileName: string): boolean {
  if (mime.startsWith('image/')) return true;
  return /\.(png|jpe?g|gif|webp|bmp)$/i.test(fileName);
}

interface StagedCaseAttachment extends StagedAttachment {
  display_name: string;
  preview_url?: string;
  is_image: boolean;
}

function buildSmartStagedFileName(
  rawName: string,
  mimeType: string,
  seqIndex: number,
  prefixLabel?: string,
  existingNames?: Set<string>,
): string {
  const dotIdx = rawName.lastIndexOf('.');
  const rawBase = dotIdx > 0 ? rawName.slice(0, dotIdx).trim() : rawName.trim();
  const rawExt =
    dotIdx > 0
      ? rawName.slice(dotIdx + 1).toLowerCase()
      : mimeType.startsWith('image/')
        ? mimeType.split('/')[1]?.replace('jpeg', 'jpg') || 'png'
        : 'bin';

  const isGeneric = /^(image|clipboard|screenshot|pasted_image|untitled|blob)$/i.test(rawBase);
  const seqStr = String(seqIndex).padStart(2, '0');
  const dateCompact = new Date().toISOString().slice(0, 10).replace(/-/g, '');
  const cleanPrefix = (prefixLabel || '')
    .trim()
    .replace(/[^a-zA-Z0-9_-]+/g, '-')
    .replace(/^-+|-+$/g, '');

  let candidate = rawName;
  if (isGeneric) {
    const baseTag = cleanPrefix ? `${cleanPrefix}_img` : `screenshot_${dateCompact}`;
    candidate = `${baseTag}_${seqStr}.${rawExt}`;
  }

  if (existingNames && existingNames.has(candidate.toLowerCase())) {
    const basePart = candidate.slice(0, candidate.lastIndexOf('.')) || rawBase;
    candidate = `${basePart}_${seqStr}.${rawExt}`;
  }
  return candidate;
}

function StagedAttachmentsGrid({
  items,
  onRename,
  onRemove,
}: {
  items: StagedCaseAttachment[];
  onRename: (token: string, newName: string) => void;
  onRemove: (token: string) => void;
}) {
  if (items.length === 0) return null;
  return (
    <div className="mt-2 flex flex-wrap gap-2">
      {items.map((s) =>
        s.is_image && s.preview_url ? (
          <div
            key={s.staging_token}
            className="group relative flex w-36 flex-col rounded-md border border-blue-200 bg-white p-1.5 shadow-sm"
          >
            <button
              type="button"
              onClick={() => onRemove(s.staging_token)}
              className="absolute right-1 top-1 z-10 inline-flex h-5 w-5 items-center justify-center rounded-full bg-slate-900/75 text-white hover:bg-rose-600"
              title="Remove"
            >
              <X className="h-3 w-3" />
            </button>
            <img
              src={s.preview_url}
              alt={s.display_name}
              className="h-20 w-full rounded bg-slate-50 object-cover"
            />
            <input
              type="text"
              value={s.display_name}
              onChange={(e) => onRename(s.staging_token, e.target.value)}
              className="mt-1 w-full rounded border border-slate-200 bg-slate-50 px-1.5 py-0.5 font-mono text-[10px] text-slate-700 focus:border-blue-500 focus:bg-white focus:outline-none"
            />
          </div>
        ) : (
          <div
            key={s.staging_token}
            className="inline-flex items-center gap-1.5 rounded-md border border-blue-200 bg-blue-50/70 px-2 py-1 text-[11px] text-blue-900"
          >
            <Paperclip className="h-3 w-3 shrink-0 text-blue-600" />
            <input
              type="text"
              value={s.display_name}
              onChange={(e) => onRename(s.staging_token, e.target.value)}
              className="w-40 rounded border border-blue-200 bg-white px-1.5 py-0.5 font-mono text-[11px] text-slate-800 focus:border-blue-500 focus:outline-none"
            />
            <button
              type="button"
              onClick={() => onRemove(s.staging_token)}
              className="text-slate-500 hover:text-rose-600"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        ),
      )}
    </div>
  );
}

function resolveProjectReporter(client: Client | undefined, projectName: string): string {
  if (!client) return '';
  if (projectName) {
    const proj = (client.projects || []).find((p) => p.name === projectName);
    const notes = (proj?.notes || '').trim();
    if (notes) {
      const ownerPart = notes.split(/[·|,(]|Q#|INV#/i)[0]?.trim();
      if (ownerPart && !/^(Q|INV|REC)#/i.test(ownerPart)) {
        return ownerPart;
      }
    }
  }
  return client.contact_person || '';
}

function PriorityBadge({ priority }: { priority: string }) {
  const { t } = useTranslation('support');
  const cls =
    priority === 'Urgent'
      ? 'bg-rose-100 text-rose-800 border-rose-200'
      : priority === 'High'
        ? 'bg-amber-100 text-amber-800 border-amber-200'
        : priority === 'Low'
          ? 'bg-slate-100 text-slate-600 border-slate-200'
          : 'bg-blue-50 text-blue-700 border-blue-200';
  return (
    <span className={`inline-flex items-center rounded-md border px-2 py-0.5 text-[11px] font-medium ${cls}`}>
      {t(`priorities.${priority}`, { defaultValue: priority })}
    </span>
  );
}

export function SupportCasesView({
  onToast,
  initialCaseId = null,
  onConsumeInitialCase,
  initialCreateClientId = null,
  initialCreateProjectName = null,
  onConsumeCreateClient,
  openNewTrigger = 0,
  onConsumeOpenNew,
}: SupportCasesViewProps) {
  const { t } = useTranslation('support');

  const savedSupportState = useMemo(() => {
    try {
      return JSON.parse(sessionStorage.getItem('ec_crm_support_cases_state') || '{}') as {
        selectedCaseId?: number | null;
        filterTab?: 'active' | 'chargeable' | 'resolved' | 'all';
      };
    } catch {
      return {};
    }
  }, []);

  const [cases, setCases] = useState<SupportCase[]>([]);
  const [clients, setClients] = useState<Client[]>([]);
  const [selectedCaseId, setSelectedCaseId] = useState<number | null>(
    savedSupportState.selectedCaseId ?? null,
  );
  const [detail, setDetail] = useState<SupportCaseDetail | null>(null);

  // Filters — Default to Active Support Cases
  const [filterTab, setFilterTab] = useState<'active' | 'chargeable' | 'resolved' | 'all'>(
    savedSupportState.filterTab || 'active',
  );

  useEffect(() => {
    if (cases.length === 0 && !selectedCaseId) return;
    try {
      sessionStorage.setItem(
        'ec_crm_support_cases_state',
        JSON.stringify({
          selectedCaseId,
          filterTab,
        }),
      );
    } catch {}
  }, [cases.length, selectedCaseId, filterTab]);
  const [clientFilter, setClientFilter] = useState<string>('all');
  const [projectFilter, setProjectFilter] = useState<string>('all');
  const [searchQuery, setSearchQuery] = useState('');

  // Inline detail edit state
  const [editProject, setEditProject] = useState('');
  const [editTitle, setEditTitle] = useState('');
  const [editCategory, setEditCategory] = useState('Bug');
  const [editPriority, setEditPriority] = useState('Medium');
  const [editStatus, setEditStatus] = useState('Open');
  const [editReportedBy, setEditReportedBy] = useState('');
  const [editAssignedTo, setEditAssignedTo] = useState('');
  const [editChargeable, setEditChargeable] = useState(false);
  const [editEstDays, setEditEstDays] = useState('0.00');
  const [editTimeSpent, setEditTimeSpent] = useState('0.00');
  const [savingMeta, setSavingMeta] = useState(false);

  // Reply composer state
  const [replyRole, setReplyRole] = useState<'Client' | 'Staff' | 'InternalNote'>('Staff');
  const [replySender, setReplySender] = useState('');
  const [replyBody, setReplyBody] = useState('');
  const [replyStaged, setReplyStaged] = useState<StagedCaseAttachment[]>([]);
  const [postingReply, setPostingReply] = useState(false);
  const replyFileInputRef = useRef<HTMLInputElement | null>(null);

  // Inline Message Edit state
  const [editingMsgId, setEditingMsgId] = useState<number | null>(null);
  const [editMsgRole, setEditMsgRole] = useState<'Client' | 'Staff' | 'InternalNote'>('Staff');
  const [editMsgSender, setEditMsgSender] = useState('');
  const [editMsgBody, setEditMsgBody] = useState('');
  const [editMsgStaged, setEditMsgStaged] = useState<StagedCaseAttachment[]>([]);
  const [editMsgRemovedAttIds, setEditMsgRemovedAttIds] = useState<number[]>([]);
  const [savingEditMsg, setSavingEditMsg] = useState(false);
  const [replyDragOver, setReplyDragOver] = useState(false);
  const [newDragOver, setNewDragOver] = useState(false);
  const [editMsgDragOver, setEditMsgDragOver] = useState(false);
  const editMsgFileInputRef = useRef<HTMLInputElement | null>(null);

  // New Case Drawer state
  const [newDrawerOpen, setNewDrawerOpen] = useState(false);
  const [newClientId, setNewClientId] = useState<number>(0);
  const [newProject, setNewProject] = useState('');
  const [newCustomCaseNo, setNewCustomCaseNo] = useState('');
  const [newTitle, setNewTitle] = useState('');
  const [newCategory, setNewCategory] = useState('Bug');
  const [newPriority, setNewPriority] = useState('Medium');
  const [newReportedBy, setNewReportedBy] = useState('');
  const [newAssignedTo, setNewAssignedTo] = useState('');
  const [newChargeable, setNewChargeable] = useState(false);
  const [newEstDays, setNewEstDays] = useState('0.00');
  const [newTimeSpent, setNewTimeSpent] = useState('0.00');
  const [newOpenedDate, setNewOpenedDate] = useState(() => new Date().toISOString().slice(0, 10));
  const [newInitialMsg, setNewInitialMsg] = useState('');
  const [newStaged, setNewStaged] = useState<StagedCaseAttachment[]>([]);
  const [creatingCase, setCreatingCase] = useState(false);
  const newFileInputRef = useRef<HTMLInputElement | null>(null);

  // Deduct Man-Days Drawer state
  const [deductDrawerOpen, setDeductDrawerOpen] = useState(false);
  const [clientMandaySummary, setClientMandaySummary] = useState<ClientMandaySummary | null>(null);
  const [deductPkgId, setDeductPkgId] = useState<string>('');
  const [deductDays, setDeductDays] = useState('0.50');
  const [deductDate, setDeductDate] = useState(() => new Date().toISOString().slice(0, 10));
  const [deductStaff, setDeductStaff] = useState('');
  const [deductNotes, setDeductNotes] = useState('');
  const [deductAllowOverage, setDeductAllowOverage] = useState(true);
  const [deducting, setDeducting] = useState(false);

  // Delete confirmation
  const [deleteTarget, setDeleteTarget] = useState<SupportCase | null>(null);

  const activeClients = useMemo(
    () => clients.filter((c) => c.is_visible && c.status !== 'Declined'),
    [clients],
  );

  const clientMap = useMemo(() => {
    const m = new Map<number, Client>();
    clients.forEach((c) => m.set(c.id, c));
    return m;
  }, [clients]);

  async function reloadCases(selectId?: number | null) {
    const [cList, caseList] = await Promise.all([fetchClients(), fetchSupportCases()]);
    setClients(cList);
    setCases(caseList);
    const firstActive = cList.find((c) => c.is_visible && c.status !== 'Declined') || cList[0];
    if (newClientId === 0 && firstActive) {
      setNewClientId(firstActive.id);
    }
    if (selectId) {
      setSelectedCaseId(selectId);
    } else if (selectId === null) {
      setSelectedCaseId(null);
    }
  }

  useEffect(() => {
    void reloadCases();
  }, []);

  useEffect(() => {
    if (initialCaseId) {
      setFilterTab('all');
      setSelectedCaseId(initialCaseId);
      onConsumeInitialCase?.();
    }
  }, [initialCaseId]);

  useEffect(() => {
    if (openNewTrigger > 0) {
      openNewCaseDrawer();
      onConsumeOpenNew?.();
    }
  }, [openNewTrigger]);

  useEffect(() => {
    if (initialCreateClientId && clients.length > 0) {
      openNewCaseDrawer(initialCreateClientId, initialCreateProjectName || undefined);
      onConsumeCreateClient?.();
    }
  }, [initialCreateClientId, initialCreateProjectName, clients.length]);

  useEffect(() => {
    if (!selectedCaseId) {
      setDetail(null);
      return;
    }
    void fetchSupportCaseDetail(selectedCaseId)
      .then((d) => {
        setDetail(d);
        setEditProject(d.case_info.project_name || '');
        setEditTitle(d.case_info.title);
        setEditCategory(d.case_info.category);
        setEditPriority(d.case_info.priority);
        setEditStatus(d.case_info.status);
        setEditReportedBy(d.case_info.reported_by || '');
        setEditAssignedTo(d.case_info.assigned_to || '');
        setEditChargeable(d.case_info.is_chargeable);
        setEditEstDays(d.case_info.estimated_days || '0.00');
        setEditTimeSpent(d.case_info.time_spent_hours || '0.00');
      })
      .catch(() => setDetail(null));
  }, [selectedCaseId]);

  const activeCount = useMemo(
    () => cases.filter((c) => ['Open', 'InProgress', 'WaitingClient'].includes(c.status)).length,
    [cases],
  );
  const waitingCount = useMemo(() => cases.filter((c) => c.status === 'WaitingClient').length, [cases]);
  const chargeablePendingCount = useMemo(
    () => cases.filter((c) => c.is_chargeable && !c.deducted_log_id).length,
    [cases],
  );
  const totalDeductedDays = useMemo(
    () => cases.reduce((acc, c) => acc + Number(c.deducted_days || 0), 0),
    [cases],
  );

  const availableProjectsForFilter = useMemo(() => {
    if (clientFilter === 'all') return [];
    const c = clientMap.get(Number(clientFilter));
    return c?.projects || [];
  }, [clientFilter, clientMap]);

  const filteredCases = useMemo(() => {
    return cases.filter((c) => {
      if (filterTab === 'active' && !['Open', 'InProgress', 'WaitingClient'].includes(c.status)) {
        return false;
      }
      if (filterTab === 'chargeable' && !c.is_chargeable) {
        return false;
      }
      if (filterTab === 'resolved' && !['Resolved', 'Closed'].includes(c.status)) {
        return false;
      }
      if (clientFilter !== 'all' && c.client_id !== Number(clientFilter)) {
        return false;
      }
      if (projectFilter === '__GENERAL__' && c.project_name) {
        return false;
      }
      if (projectFilter !== 'all' && projectFilter !== '__GENERAL__' && c.project_name !== projectFilter) {
        return false;
      }
      if (searchQuery.trim()) {
        const q = searchQuery.trim().toLowerCase();
        const clientName = clientMap.get(c.client_id)?.company_name.toLowerCase() || '';
        const hay = `${c.case_number} ${c.title} ${c.project_name || ''} ${clientName}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });
  }, [cases, filterTab, clientFilter, projectFilter, searchQuery, clientMap]);

  // Auto-select first filtered case if current selection is absent
  useEffect(() => {
    if (filteredCases.length === 0) {
      if (selectedCaseId !== null) setSelectedCaseId(null);
      return;
    }
    if (!selectedCaseId || !filteredCases.some((c) => c.id === selectedCaseId)) {
      setSelectedCaseId(filteredCases[0].id);
    }
  }, [filteredCases]);

  async function stageFilesList(
    files: FileList | File[],
    currentStaged: StagedCaseAttachment[],
    setter: React.Dispatch<React.SetStateAction<StagedCaseAttachment[]>>,
    prefixLabel?: string,
    baseOffset = 0,
  ) {
    const arr = Array.from(files);
    const existingNames = new Set(currentStaged.map((s) => s.display_name.toLowerCase()));
    let nextSeq = baseOffset + currentStaged.length + 1;

    for (const f of arr) {
      try {
        const smartName = buildSmartStagedFileName(
          f.name,
          f.type || '',
          nextSeq,
          prefixLabel,
          existingNames,
        );
        nextSeq += 1;
        existingNames.add(smartName.toLowerCase());

        const isImg = isImageMime(f.type || '', smartName);
        const previewUrl = isImg ? URL.createObjectURL(f) : undefined;
        const staged = await stageAttachmentFile(f, smartName);
        setter((prev) => [
          ...prev,
          {
            ...staged,
            display_name: smartName,
            preview_url: previewUrl,
            is_image: isImg,
          },
        ]);
      } catch (err) {
        onToast(err instanceof Error ? err.message : String(err));
      }
    }
  }

  function handlePasteFiles(
    e: React.ClipboardEvent,
    currentStaged: StagedCaseAttachment[],
    setter: React.Dispatch<React.SetStateAction<StagedCaseAttachment[]>>,
    prefixLabel?: string,
    baseOffset = 0,
  ) {
    const items = e.clipboardData?.items;
    if (!items) return;
    const files: File[] = [];
    for (let i = 0; i < items.length; i++) {
      if (items[i].kind === 'file') {
        const f = items[i].getAsFile();
        if (f) files.push(f);
      }
    }
    if (files.length > 0) {
      e.preventDefault();
      void stageFilesList(files, currentStaged, setter, prefixLabel, baseOffset);
    }
  }

  function handleDropFiles(
    e: React.DragEvent,
    setDragOver: React.Dispatch<React.SetStateAction<boolean>>,
    currentStaged: StagedCaseAttachment[],
    setter: React.Dispatch<React.SetStateAction<StagedCaseAttachment[]>>,
    prefixLabel?: string,
    baseOffset = 0,
  ) {
    e.preventDefault();
    e.stopPropagation();
    setDragOver(false);
    const files = e.dataTransfer?.files;
    if (files && files.length > 0) {
      void stageFilesList(files, currentStaged, setter, prefixLabel, baseOffset);
    }
  }

  function openNewCaseDrawer(overrideClientId?: number, overrideProjectName?: string) {
    const defaultClient =
      (overrideClientId ? clientMap.get(overrideClientId) : undefined) ||
      (clientFilter !== 'all' ? clientMap.get(Number(clientFilter)) : undefined) ||
      activeClients[0] ||
      clients[0];
    const proj = overrideProjectName || '';
    setNewClientId(defaultClient?.id || 0);
    setNewProject(proj);
    setNewCustomCaseNo('');
    setNewTitle('');
    setNewCategory('Bug');
    setNewPriority('Medium');
    setNewReportedBy(resolveProjectReporter(defaultClient, proj));
    setNewAssignedTo('');
    setNewChargeable(false);
    setNewEstDays('0.00');
    setNewTimeSpent('0.00');
    setNewOpenedDate(new Date().toISOString().slice(0, 10));
    setNewInitialMsg('');
    setNewStaged([]);
    setNewDrawerOpen(true);
  }

  async function handleCreateCase(e: React.FormEvent) {
    e.preventDefault();
    if (!newClientId || !newTitle.trim()) return;
    setCreatingCase(true);
    try {
      const created = await createSupportCase({
        client_id: newClientId,
        project_name: newProject.trim() || null,
        custom_case_number: newCustomCaseNo.trim() || null,
        title: newTitle.trim(),
        category: newCategory,
        priority: newPriority,
        status: 'Open',
        reported_by: newReportedBy.trim() || null,
        assigned_to: newAssignedTo.trim() || null,
        is_chargeable: newChargeable,
        estimated_days: newEstDays || '0.00',
        time_spent_hours: newTimeSpent || '0.00',
        opened_date: newOpenedDate,
        initial_message: newInitialMsg.trim() || null,
        initial_sender_role: 'Client',
        initial_sender_name: newReportedBy.trim() || clientMap.get(newClientId)?.company_name || 'Client',
        staged_file_ids: newStaged.map(
          (s) => `${s.staging_token}||${s.display_name.trim() || s.file_name}`,
        ),
      });
      setNewDrawerOpen(false);
      await reloadCases(created.case_info.id);
      setFilterTab('active');
      onToast(t('toastCreated', { caseNo: created.case_info.case_number }));
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    } finally {
      setCreatingCase(false);
    }
  }

  async function handleSaveCaseMeta() {
    if (!detail) return;
    setSavingMeta(true);
    try {
      const updated = await updateSupportCase(detail.case_info.id, {
        project_name: editProject.trim() || null,
        title: editTitle.trim(),
        category: editCategory,
        priority: editPriority,
        status: editStatus,
        reported_by: editReportedBy.trim() || null,
        assigned_to: editAssignedTo.trim() || null,
        is_chargeable: editChargeable,
        estimated_days: editEstDays || '0.00',
        time_spent_hours: editTimeSpent || '0.00',
        opened_date: detail.case_info.opened_date,
        resolved_date: detail.case_info.resolved_date,
      });
      setDetail(updated);
      await reloadCases(updated.case_info.id);
      onToast(t('toastUpdated'));
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    } finally {
      setSavingMeta(false);
    }
  }

  async function handlePostReply(e: React.FormEvent) {
    e.preventDefault();
    if (!detail) return;
    if (!replyBody.trim() && replyStaged.length === 0) return;
    setPostingReply(true);
    try {
      const fallbackSender =
        replyRole === 'Client'
          ? detail.case_info.reported_by || clientMap.get(detail.case_info.client_id)?.company_name || 'Client'
          : detail.case_info.assigned_to || 'Staff';
      await addSupportCaseMessage(detail.case_info.id, {
        sender_role: replyRole,
        sender_name: replySender.trim() || fallbackSender,
        body: replyBody.trim(),
        staged_file_ids: replyStaged.map(
          (s) => `${s.staging_token}||${s.display_name.trim() || s.file_name}`,
        ),
      });
      setReplyBody('');
      setReplyStaged([]);
      const refreshed = await fetchSupportCaseDetail(detail.case_info.id);
      setDetail(refreshed);
      await reloadCases(detail.case_info.id);
      onToast(t('toastMessageAdded'));
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    } finally {
      setPostingReply(false);
    }
  }

  function startEditMessage(msg: SupportCaseMessage) {
    setEditingMsgId(msg.id);
    setEditMsgRole(
      msg.sender_role === 'Client' || msg.sender_role === 'InternalNote'
        ? msg.sender_role
        : 'Staff',
    );
    setEditMsgSender(msg.sender_name);
    setEditMsgBody(msg.body === 'Attached files' && (msg.attachments?.length || 0) > 0 ? '' : msg.body);
    setEditMsgStaged([]);
    setEditMsgRemovedAttIds([]);
  }

  function cancelEditMessage() {
    setEditingMsgId(null);
    setEditMsgStaged([]);
    setEditMsgRemovedAttIds([]);
  }

  async function handleSaveEditedMessage(msgId: number) {
    if (!detail) return;
    setSavingEditMsg(true);
    try {
      await updateSupportCaseMessage(msgId, {
        sender_role: editMsgRole,
        sender_name: editMsgSender.trim() || editMsgRole,
        body: editMsgBody.trim(),
        staged_file_ids: editMsgStaged.map(
          (s) => `${s.staging_token}||${s.display_name.trim() || s.file_name}`,
        ),
        delete_attachment_ids: editMsgRemovedAttIds,
      });
      setEditingMsgId(null);
      setEditMsgStaged([]);
      setEditMsgRemovedAttIds([]);
      const refreshed = await fetchSupportCaseDetail(detail.case_info.id);
      setDetail(refreshed);
      await reloadCases(detail.case_info.id);
      onToast(t('toastMessageUpdated'));
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    } finally {
      setSavingEditMsg(false);
    }
  }

  async function openDeductDrawer() {
    if (!detail) return;
    setDeductDays(
      Number(detail.case_info.estimated_days || 0) > 0 ? detail.case_info.estimated_days : '0.50',
    );
    setDeductDate(new Date().toISOString().slice(0, 10));
    setDeductStaff(detail.case_info.assigned_to || '');
    setDeductNotes(detail.case_info.title);
    setDeductPkgId('');
    setDeductAllowOverage(true);
    try {
      const sum = await fetchClientMandays(detail.case_info.client_id);
      setClientMandaySummary(sum);
    } catch {
      setClientMandaySummary(null);
    }
    setDeductDrawerOpen(true);
  }

  async function handleConfirmDeduct(e: React.FormEvent) {
    e.preventDefault();
    if (!detail) return;
    setDeducting(true);
    try {
      const updated = await deductSupportCaseMandays(detail.case_info.id, {
        package_id: deductPkgId ? Number(deductPkgId) : null,
        task_date: deductDate,
        task_title: `[${detail.case_info.case_number}] ${detail.case_info.title}`,
        task_description: deductNotes.trim() || null,
        performed_by: deductStaff.trim() || null,
        days_spent: deductDays,
        allow_overage: deductAllowOverage,
      });
      setDetail(updated);
      setDeductDrawerOpen(false);
      await reloadCases(updated.case_info.id);
      onToast(t('toastDeducted', { days: deductDays, caseNo: updated.case_info.case_number }));
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    } finally {
      setDeducting(false);
    }
  }

  const columns: DenseTableColumn<SupportCase>[] = [
    {
      key: 'case_number',
      header: t('colCaseNo'),
      sortable: true,
      sortValue: (c) => c.case_number,
      render: (c) => (
        <span className="font-mono text-xs font-semibold text-blue-700">{c.case_number}</span>
      ),
    },
    {
      key: 'client_id',
      header: t('colClient'),
      sortable: true,
      sortValue: (c) => clientMap.get(c.client_id)?.company_name || '',
      render: (c) => {
        const cl = clientMap.get(c.client_id);
        return (
          <div className="flex items-center gap-2">
            <CompanyAvatar name={cl?.company_name || '?'} size="sm" />
            <div className="min-w-0">
              <div className="truncate text-xs font-medium text-slate-900">
                {cl?.company_name || `#${c.client_id}`}
              </div>
              <div className="truncate text-[11px] text-slate-500">
                {c.project_name || t('generalScope')}
              </div>
            </div>
          </div>
        );
      },
    },
    {
      key: 'title',
      header: t('colTitle'),
      sortable: true,
      sortValue: (c) => c.title,
      render: (c) => (
        <div className="max-w-[230px]">
          <div className="truncate text-xs font-medium text-slate-900" title={c.title}>
            {c.title}
          </div>
          <div className="mt-0.5 flex items-center gap-2 text-[11px] text-slate-500">
            <span className="inline-flex items-center gap-0.5">
              <MessageSquare className="h-3 w-3" />
              {c.message_count}
            </span>
            {c.attachment_count > 0 && (
              <span className="inline-flex items-center gap-0.5">
                <Paperclip className="h-3 w-3" />
                {c.attachment_count}
              </span>
            )}
          </div>
        </div>
      ),
    },
    {
      key: 'priority',
      header: t('colPriority'),
      sortable: true,
      sortValue: (c) => c.priority,
      render: (c) => <PriorityBadge priority={c.priority} />,
    },
    {
      key: 'status',
      header: t('colStatus'),
      sortable: true,
      sortValue: (c) => c.status,
      render: (c) => <StatusBadge status={c.status} />,
    },
    {
      key: 'opened_date',
      header: t('colDates'),
      sortable: true,
      sortValue: (c) => c.opened_date,
      render: (c) => (
        <div className="font-mono text-[11px] leading-tight">
          <div className="text-slate-700">{c.opened_date}</div>
          <div className="text-slate-400">{c.resolved_date ? c.resolved_date : '—'}</div>
        </div>
      ),
    },
    {
      key: 'time_spent_hours',
      header: t('colTimeSpent'),
      sortable: true,
      sortValue: (c) => Number(c.time_spent_hours || 0),
      render: (c) => (
        <span className="font-mono text-[11px] text-slate-700">
          {Number(c.time_spent_hours || 0) > 0
            ? `${Number(c.time_spent_hours).toFixed(2)} ${t('hoursUnit')}`
            : '—'}
        </span>
      ),
    },
    {
      key: 'is_chargeable',
      header: t('colBilling'),
      render: (c) =>
        c.deducted_log_id ? (
          <span className="inline-flex items-center gap-1 rounded-md border border-emerald-200 bg-emerald-50 px-2 py-0.5 font-mono text-[11px] font-medium text-emerald-700">
            <CheckCircle2 className="h-3 w-3" />
            {t('billingDeducted', { days: c.deducted_days })}
          </span>
        ) : c.is_chargeable ? (
          <span className="inline-flex items-center gap-1 rounded-md border border-amber-200 bg-amber-50 px-2 py-0.5 text-[11px] font-medium text-amber-800">
            {t('billingChargeable')}
          </span>
        ) : (
          <span className="text-[11px] text-slate-500">{t('billingMaCovered')}</span>
        ),
    },
  ];

  const selectedClientObj = detail ? clientMap.get(detail.case_info.client_id) : undefined;
  const newDrawerClientObj = clientMap.get(newClientId);

  return (
    <div className="space-y-5" data-testid="support-cases-view">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-lg font-semibold text-slate-900">{t('title')}</h2>
          <p className="text-xs text-slate-500">{t('subtitle')}</p>
        </div>
        <button
          type="button"
          onClick={() => openNewCaseDrawer()}
          data-testid="new-support-case-btn"
          className="inline-flex items-center gap-1.5 rounded-md bg-blue-600 px-3.5 py-2 text-xs font-medium text-white shadow-sm hover:bg-blue-700"
        >
          <Plus className="h-3.5 w-3.5" />
          <span>{t('newCaseBtn')}</span>
        </button>
      </div>

      {/* KPI Strip */}
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <KpiCard
          label={t('kpiActiveCases')}
          value={String(activeCount)}
          icon={LifeBuoy}
          accent="blue"
        />
        <KpiCard
          label={t('kpiWaitingClient')}
          value={String(waitingCount)}
          icon={Clock}
          accent="amber"
        />
        <KpiCard
          label={t('kpiChargeablePending')}
          value={String(chargeablePendingCount)}
          icon={ShieldAlert}
          accent="rose"
        />
        <KpiCard
          label={t('kpiDeductedDays')}
          value={`${totalDeductedDays.toFixed(2)} d`}
          icon={CheckCircle2}
          accent="emerald"
        />
      </div>

      {/* Filter Bar */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <FilterTabs
          activeTab={filterTab}
          onChange={(id) => setFilterTab(id as 'active' | 'chargeable' | 'resolved' | 'all')}
          tabs={[
            { id: 'active', label: t('tabActive'), count: activeCount },
            {
              id: 'chargeable',
              label: t('tabChargeable'),
              count: cases.filter((c) => c.is_chargeable).length,
            },
            {
              id: 'resolved',
              label: t('tabResolved'),
              count: cases.filter((c) => ['Resolved', 'Closed'].includes(c.status)).length,
            },
            { id: 'all', label: t('tabAll'), count: cases.length },
          ]}
        />
        <div className="flex flex-wrap items-center gap-2">
          <select
            value={clientFilter}
            onChange={(e) => {
              setClientFilter(e.target.value);
              setProjectFilter('all');
            }}
            className="rounded-md border border-slate-200 bg-white px-2.5 py-1.5 text-xs text-slate-800 shadow-sm"
          >
            <option value="all">{t('allClients')}</option>
            {activeClients.map((c) => (
              <option key={c.id} value={c.id}>
                {c.customer_no ? `${c.customer_no} · ` : ''}
                {c.company_name}
              </option>
            ))}
          </select>
          {clientFilter !== 'all' && (
            <select
              value={projectFilter}
              onChange={(e) => setProjectFilter(e.target.value)}
              className="rounded-md border border-slate-200 bg-white px-2.5 py-1.5 text-xs text-slate-800 shadow-sm"
            >
              <option value="all">{t('allProjects')}</option>
              <option value="__GENERAL__">{t('generalScope')}</option>
              {availableProjectsForFilter.map((p) => (
                <option key={p.name} value={p.name}>
                  {p.name}
                </option>
              ))}
            </select>
          )}
          <div className="relative">
            <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-slate-400" />
            <input
              type="text"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder={t('searchPlaceholder')}
              className="w-52 rounded-md border border-slate-200 bg-white py-1.5 pl-8 pr-2.5 text-xs text-slate-800 shadow-sm focus:border-blue-500 focus:outline-none"
            />
          </div>
        </div>
      </div>

      {/* Master-Detail Split Workspace */}
      <ResizableSplitPane
        storageKey="support_cases_split"
        defaultLeftPct={48}
        minLeftPct={32}
        maxLeftPct={68}
        left={
          <DenseTable
            columns={columns}
            rows={filteredCases}
            rowKey={(c) => c.id}
            selectedRowKey={selectedCaseId}
            onRowClick={(c) => setSelectedCaseId(c.id)}
            emptyMessage={`${t('emptyTitle')} — ${t('emptyHint')}`}
          />
        }
        right={
          detail ? (
            <div className="flex h-full flex-col gap-3 rounded-lg border border-slate-200/80 bg-white p-4 shadow-sm">
              {/* Case Header & Quick Edit */}
              <div className="flex flex-wrap items-start justify-between gap-2 border-b border-slate-200 pb-3">
                <div className="min-w-0 flex-1 space-y-2">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="rounded bg-blue-50 px-2 py-0.5 font-mono text-xs font-bold text-blue-700">
                      {detail.case_info.case_number}
                    </span>
                    <span className="text-xs font-medium text-slate-600">
                      {selectedClientObj?.company_name || `Client #${detail.case_info.client_id}`}
                    </span>
                    <span className="text-[11px] text-slate-400">
                      · {t('colOpenedDate')}: <DateDisplay date={detail.case_info.opened_date} />
                    </span>
                  </div>
                  <input
                    type="text"
                    value={editTitle}
                    onChange={(e) => setEditTitle(e.target.value)}
                    className="w-full rounded-md border border-slate-200 px-2.5 py-1.5 text-sm font-semibold text-slate-900 focus:border-blue-500 focus:outline-none"
                  />
                </div>
                <div className="flex shrink-0 items-center gap-1.5">
                  <button
                    type="button"
                    disabled={savingMeta}
                    onClick={handleSaveCaseMeta}
                    className="rounded-md bg-blue-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-blue-700 disabled:opacity-50"
                  >
                    {t('saveCaseBtn')}
                  </button>
                  <ActionTooltip content={t('deleteCaseBtn')} align="right" side="bottom">
                    <button
                      type="button"
                      onClick={() => setDeleteTarget(detail.case_info)}
                      className="rounded-md border border-rose-200 bg-rose-50 p-1.5 text-rose-600 hover:bg-rose-100"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </ActionTooltip>
                </div>
              </div>

              {/* Metadata Grid */}
              <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-4">
                <div>
                  <label className="block text-[11px] font-medium text-slate-500">{t('fieldProject')}</label>
                  <select
                    value={editProject}
                    onChange={(e) => setEditProject(e.target.value)}
                    className="mt-0.5 w-full rounded border border-slate-200 bg-white px-2 py-1 text-xs"
                  >
                    <option value="">{t('generalScope')}</option>
                    {(selectedClientObj?.projects || []).map((p) => (
                      <option key={p.name} value={p.name}>
                        {p.name}
                      </option>
                    ))}
                  </select>
                </div>
                <div>
                  <label className="block text-[11px] font-medium text-slate-500">{t('fieldCategory')}</label>
                  <select
                    value={editCategory}
                    onChange={(e) => setEditCategory(e.target.value)}
                    className="mt-0.5 w-full rounded border border-slate-200 bg-white px-2 py-1 text-xs"
                  >
                    {(['Bug', 'ChangeRequest', 'Inquiry', 'Deployment', 'Maintenance', 'Other'] as const).map((cat) => (
                      <option key={cat} value={cat}>
                        {t(`categories.${cat}`)}
                      </option>
                    ))}
                  </select>
                </div>
                <div>
                  <label className="block text-[11px] font-medium text-slate-500">{t('fieldPriority')}</label>
                  <select
                    value={editPriority}
                    onChange={(e) => setEditPriority(e.target.value)}
                    className="mt-0.5 w-full rounded border border-slate-200 bg-white px-2 py-1 text-xs"
                  >
                    {(['Low', 'Medium', 'High', 'Urgent'] as const).map((p) => (
                      <option key={p} value={p}>
                        {t(`priorities.${p}`)}
                      </option>
                    ))}
                  </select>
                </div>
                <div>
                  <label className="block text-[11px] font-medium text-slate-500">{t('fieldStatus')}</label>
                  <select
                    value={editStatus}
                    onChange={(e) => setEditStatus(e.target.value)}
                    className="mt-0.5 w-full rounded border border-slate-200 bg-white px-2 py-1 text-xs"
                  >
                    {(['Open', 'InProgress', 'WaitingClient', 'Resolved', 'Closed'] as const).map((st) => (
                      <option key={st} value={st}>
                        {t(`statuses.${st}`)}
                      </option>
                    ))}
                  </select>
                </div>
              </div>

              <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-3">
                <div>
                  <label className="block text-[11px] font-medium text-slate-500">{t('fieldReportedBy')}</label>
                  <input
                    type="text"
                    value={editReportedBy}
                    onChange={(e) => setEditReportedBy(e.target.value)}
                    className="mt-0.5 w-full rounded border border-slate-200 px-2 py-1 text-xs"
                  />
                </div>
                <div>
                  <label className="block text-[11px] font-medium text-slate-500">{t('fieldAssignedTo')}</label>
                  <input
                    type="text"
                    value={editAssignedTo}
                    onChange={(e) => setEditAssignedTo(e.target.value)}
                    className="mt-0.5 w-full rounded border border-slate-200 px-2 py-1 text-xs"
                  />
                </div>
                <div>
                  <label className="block text-[11px] font-medium text-slate-500">{t('fieldEstimatedDays')}</label>
                  <input
                    type="number"
                    step="0.25"
                    min="0"
                    value={editEstDays}
                    onChange={(e) => setEditEstDays(e.target.value)}
                    className="mt-0.5 w-full rounded border border-slate-200 px-2 py-1 font-mono text-xs"
                  />
                </div>
                <div>
                  <label className="block text-[11px] font-medium text-slate-500">{t('fieldTimeSpentHours')}</label>
                  <input
                    type="number"
                    step="0.1"
                    min="0"
                    value={editTimeSpent}
                    onChange={(e) => setEditTimeSpent(e.target.value)}
                    data-testid="case-time-spent-input"
                    className="mt-0.5 w-full rounded border border-slate-200 px-2 py-1 font-mono text-xs"
                  />
                </div>
              </div>

              {/* Billing & Man-Day Deduction Bar */}
              <div className="flex flex-wrap items-center justify-between gap-2 rounded-md border border-slate-200 bg-slate-50 px-3 py-2">
                <label className="flex cursor-pointer items-center gap-2 text-xs font-medium text-slate-800">
                  <input
                    type="checkbox"
                    checked={editChargeable}
                    onChange={(e) => setEditChargeable(e.target.checked)}
                    className="h-3.5 w-3.5 rounded border-slate-300 text-blue-600"
                  />
                  <span>{t('fieldChargeable')}</span>
                </label>

                {detail.case_info.deducted_log_id ? (
                  <span className="inline-flex items-center gap-1.5 rounded-md border border-emerald-200 bg-emerald-50 px-2.5 py-1 font-mono text-xs font-medium text-emerald-800">
                    <CheckCircle2 className="h-3.5 w-3.5" />
                    {t('deductedSummary', {
                      days: detail.case_info.deducted_days,
                      balance: detail.deducted_log?.balance_after ?? '—',
                    })}
                  </span>
                ) : (
                  editChargeable && (
                    <button
                      type="button"
                      onClick={openDeductDrawer}
                      data-testid="case-deduct-mandays-btn"
                      className="inline-flex items-center gap-1.5 rounded-md bg-amber-600 px-3 py-1 text-xs font-medium text-white shadow-sm hover:bg-amber-700"
                    >
                      <span>{t('deductMandaysBtn')}</span>
                    </button>
                  )
                )}
              </div>

              {/* Conversation Timeline */}
              <div className="flex-1 space-y-2.5 overflow-y-auto rounded-md border border-slate-200 bg-slate-50/50 p-3 max-h-[380px]">
                <div className="text-xs font-semibold text-slate-700">{t('conversationHeading')}</div>
                {detail.messages.length === 0 ? (
                  <p className="py-6 text-center text-xs text-slate-400">{t('noMessagesYet')}</p>
                ) : (
                  detail.messages.map((msg) => {
                    const cardCls =
                      msg.sender_role === 'Staff'
                        ? 'border-blue-200 bg-blue-50/60'
                        : msg.sender_role === 'InternalNote'
                          ? 'border-amber-200 bg-amber-50/70'
                          : 'border-slate-200 bg-white';
                    const roleBadge =
                      msg.sender_role === 'Staff'
                        ? t('senderRoleStaff')
                        : msg.sender_role === 'InternalNote'
                          ? t('senderRoleInternal')
                          : t('senderRoleClient');
                    return (
                      <div key={msg.id} className={`rounded-md border p-3 text-xs ${cardCls}`}>
                        <div className="flex items-center justify-between gap-2">
                          <div className="flex items-center gap-2">
                            <span className="font-semibold text-slate-900">{msg.sender_name}</span>
                            <span className="rounded bg-white/80 px-1.5 py-0.5 text-[10px] font-medium text-slate-600 border border-slate-200/80">
                              {roleBadge}
                            </span>
                          </div>
                          <div className="flex items-center gap-2 text-[11px] text-slate-400">
                            <span className="font-mono">{msg.created_at}</span>
                            <button
                              type="button"
                              onClick={() => startEditMessage(msg)}
                              title={t('editMessageBtn')}
                              className="text-slate-400 hover:text-blue-600"
                            >
                              <Pencil className="h-3 w-3" />
                            </button>
                            <button
                              type="button"
                              onClick={async () => {
                                await deleteSupportCaseMessage(msg.id);
                                const refreshed = await fetchSupportCaseDetail(detail.case_info.id);
                                setDetail(refreshed);
                              }}
                              className="text-slate-400 hover:text-rose-600"
                            >
                              <Trash2 className="h-3 w-3" />
                            </button>
                          </div>
                        </div>
                        {editingMsgId === msg.id ? (
                          <div
                            onDragOver={(e) => {
                              e.preventDefault();
                              setEditMsgDragOver(true);
                            }}
                            onDragLeave={() => setEditMsgDragOver(false)}
                            onDrop={(e) =>
                              handleDropFiles(
                                e,
                                setEditMsgDragOver,
                                editMsgStaged,
                                setEditMsgStaged,
                                detail.case_info.case_number,
                                detail.attachments.length,
                              )
                            }
                            className={`mt-2 space-y-2 rounded border p-2.5 transition-colors ${
                              editMsgDragOver
                                ? 'border-blue-400 bg-blue-50/50 ring-2 ring-blue-300'
                                : 'border-blue-200 bg-white'
                            }`}
                          >
                            <div className="flex flex-wrap items-center gap-2">
                              <select
                                value={editMsgRole}
                                onChange={(e) =>
                                  setEditMsgRole(e.target.value as 'Client' | 'Staff' | 'InternalNote')
                                }
                                className="rounded border border-slate-200 bg-white px-2 py-1 text-xs font-medium text-slate-800"
                              >
                                <option value="Staff">{t('senderRoleStaff')}</option>
                                <option value="Client">{t('senderRoleClient')}</option>
                                <option value="InternalNote">{t('senderRoleInternal')}</option>
                              </select>
                              <input
                                type="text"
                                value={editMsgSender}
                                onChange={(e) => setEditMsgSender(e.target.value)}
                                placeholder={t('senderNamePlaceholder')}
                                className="w-44 rounded border border-slate-200 px-2 py-1 text-xs text-slate-900"
                              />
                              <input
                                ref={editMsgFileInputRef}
                                type="file"
                                multiple
                                className="hidden"
                                onChange={(e) => {
                                  if (e.target.files) {
                                    void stageFilesList(
                                      e.target.files,
                                      editMsgStaged,
                                      setEditMsgStaged,
                                      detail.case_info.case_number,
                                      detail.attachments.length,
                                    );
                                  }
                                  e.target.value = '';
                                }}
                              />
                              <button
                                type="button"
                                onClick={() => editMsgFileInputRef.current?.click()}
                                className="inline-flex items-center gap-1 rounded border border-slate-200 bg-white px-2 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50"
                              >
                                <Paperclip className="h-3 w-3" />
                                <span>{t('attachFilesBtn')}</span>
                              </button>
                            </div>
                            <textarea
                              rows={3}
                              value={editMsgBody}
                              onChange={(e) => setEditMsgBody(e.target.value)}
                              onPaste={(e) =>
                                handlePasteFiles(
                                  e,
                                  editMsgStaged,
                                  setEditMsgStaged,
                                  detail.case_info.case_number,
                                  detail.attachments.length,
                                )
                              }
                              placeholder={t('replyPlaceholder')}
                              className="w-full rounded border border-slate-200 px-2.5 py-1.5 text-xs text-slate-900 focus:border-blue-500 focus:outline-none"
                            />
                            {msg.attachments && msg.attachments.length > 0 && (
                              <div className="flex flex-wrap gap-2">
                                {msg.attachments
                                  .filter((att) => !editMsgRemovedAttIds.includes(att.id))
                                  .map((att) =>
                                    isImageMime(att.mime_type, att.file_name) ? (
                                      <div
                                        key={att.id}
                                        className="relative flex w-36 flex-col rounded border border-slate-200 bg-slate-50 p-1"
                                      >
                                        <button
                                          type="button"
                                          onClick={() =>
                                            setEditMsgRemovedAttIds((prev) => [...prev, att.id])
                                          }
                                          className="absolute right-1 top-1 z-10 inline-flex h-5 w-5 items-center justify-center rounded-full bg-slate-900/75 text-white hover:bg-rose-600"
                                          title="Remove"
                                        >
                                          <X className="h-3 w-3" />
                                        </button>
                                        <img
                                          src={getSupportCaseAttachmentContentUrl(att.id)}
                                          crossOrigin="anonymous"
                                          alt={att.file_name}
                                          className="h-20 w-full rounded object-cover"
                                        />
                                        <div className="mt-0.5 truncate text-[10px] text-slate-600">
                                          {att.file_name}
                                        </div>
                                      </div>
                                    ) : (
                                      <div
                                        key={att.id}
                                        className="inline-flex items-center gap-1.5 rounded border border-slate-200 bg-slate-50 px-2 py-1 text-[11px] text-slate-700"
                                      >
                                        <Paperclip className="h-3 w-3 text-slate-400" />
                                        <span>{att.file_name}</span>
                                        <button
                                          type="button"
                                          onClick={() =>
                                            setEditMsgRemovedAttIds((prev) => [...prev, att.id])
                                          }
                                          className="text-slate-400 hover:text-rose-600"
                                        >
                                          <X className="h-3 w-3" />
                                        </button>
                                      </div>
                                    ),
                                  )}
                              </div>
                            )}
                            <StagedAttachmentsGrid
                              items={editMsgStaged}
                              onRename={(tok, name) =>
                                setEditMsgStaged((prev) =>
                                  prev.map((x) =>
                                    x.staging_token === tok ? { ...x, display_name: name } : x,
                                  ),
                                )
                              }
                              onRemove={(tok) =>
                                setEditMsgStaged((prev) =>
                                  prev.filter((x) => x.staging_token !== tok),
                                )
                              }
                            />
                            <div className="flex justify-end gap-2">
                              <button
                                type="button"
                                onClick={cancelEditMessage}
                                className="rounded border border-slate-300 bg-white px-2.5 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50"
                              >
                                {t('cancelBtn')}
                              </button>
                              <button
                                type="button"
                                disabled={savingEditMsg}
                                onClick={() => void handleSaveEditedMessage(msg.id)}
                                className="rounded bg-blue-600 px-3 py-1 text-xs font-medium text-white hover:bg-blue-700 disabled:opacity-50"
                              >
                                {t('saveMessageBtn')}
                              </button>
                            </div>
                          </div>
                        ) : (
                          <>
                            <div className="mt-1.5 whitespace-pre-line text-slate-800">{msg.body}</div>
                            {msg.attachments && msg.attachments.length > 0 && (
                              <div className="mt-2 flex flex-wrap gap-2">
                                {msg.attachments.map((att) =>
                                  isImageMime(att.mime_type, att.file_name) ? (
                                    <button
                                      key={att.id}
                                      type="button"
                                      onClick={() => void openLocalFile(att.file_path, false)}
                                      className="group relative overflow-hidden rounded border border-slate-200 bg-white p-1 hover:border-blue-400"
                                      title={att.file_name}
                                    >
                                      <img
                                        src={getSupportCaseAttachmentContentUrl(att.id)}
                                        crossOrigin="anonymous"
                                        alt={att.file_name}
                                        className="h-20 max-w-[140px] rounded object-cover"
                                      />
                                      <div className="mt-0.5 max-w-[140px] truncate text-[10px] text-slate-600">
                                        {att.file_name}
                                      </div>
                                    </button>
                                  ) : (
                                    <div
                                      key={att.id}
                                      className="inline-flex items-center gap-1.5 rounded border border-slate-200 bg-white px-2 py-1 text-[11px] text-slate-700"
                                    >
                                      <Paperclip className="h-3 w-3 text-slate-400" />
                                      <button
                                        type="button"
                                        onClick={() => void openLocalFile(att.file_path, false)}
                                        className="font-medium text-blue-700 hover:underline"
                                      >
                                        {att.file_name}
                                      </button>
                                      <button
                                        type="button"
                                        onClick={() => void openLocalFile(att.file_path, true)}
                                        className="text-slate-400 hover:text-slate-700"
                                        title="Show in Folder"
                                      >
                                        <FolderOpen className="h-3 w-3" />
                                      </button>
                                    </div>
                                  ),
                                )}
                              </div>
                            )}
                          </>
                        )}
                      </div>
                    );
                  })
                )}
              </div>

              {/* Reply Composer */}
              <form
                onSubmit={handlePostReply}
                onDragOver={(e) => {
                  e.preventDefault();
                  setReplyDragOver(true);
                }}
                onDragLeave={() => setReplyDragOver(false)}
                onDrop={(e) =>
                  handleDropFiles(
                    e,
                    setReplyDragOver,
                    replyStaged,
                    setReplyStaged,
                    detail.case_info.case_number,
                    detail.attachments.length,
                  )
                }
                className={`space-y-2 border-t border-slate-200 pt-3 rounded-md transition-colors ${
                  replyDragOver ? 'bg-blue-50/60 ring-2 ring-blue-400 p-2' : ''
                }`}
              >
                <div className="flex flex-wrap items-center gap-2">
                  <select
                    value={replyRole}
                    onChange={(e) => setReplyRole(e.target.value as 'Client' | 'Staff' | 'InternalNote')}
                    className="rounded border border-slate-200 bg-white px-2.5 py-1 text-xs font-medium text-slate-800"
                  >
                    <option value="Staff">{t('senderRoleStaff')}</option>
                    <option value="Client">{t('senderRoleClient')}</option>
                    <option value="InternalNote">{t('senderRoleInternal')}</option>
                  </select>
                  <input
                    type="text"
                    value={replySender}
                    onChange={(e) => setReplySender(e.target.value)}
                    placeholder={t('senderNamePlaceholder')}
                    className="w-44 rounded border border-slate-200 px-2.5 py-1 text-xs"
                  />
                  <input
                    ref={replyFileInputRef}
                    type="file"
                    multiple
                    className="hidden"
                    onChange={(e) => {
                      if (e.target.files) {
                        void stageFilesList(
                          e.target.files,
                          replyStaged,
                          setReplyStaged,
                          detail.case_info.case_number,
                          detail.attachments.length,
                        );
                      }
                      e.target.value = '';
                    }}
                  />
                  <button
                    type="button"
                    onClick={() => replyFileInputRef.current?.click()}
                    className="inline-flex items-center gap-1 rounded border border-slate-200 bg-white px-2.5 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50"
                  >
                    <Paperclip className="h-3.5 w-3.5" />
                    <span>{t('attachFilesBtn')}</span>
                  </button>
                </div>
                <textarea
                  rows={4}
                  value={replyBody}
                  onChange={(e) => setReplyBody(e.target.value)}
                  onPaste={(e) =>
                    handlePasteFiles(
                      e,
                      replyStaged,
                      setReplyStaged,
                      detail.case_info.case_number,
                      detail.attachments.length,
                    )
                  }
                  placeholder={t('replyPlaceholder')}
                  className="w-full rounded-md border border-slate-200 px-3 py-2 text-xs text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
                />
                <StagedAttachmentsGrid
                  items={replyStaged}
                  onRename={(tok, name) =>
                    setReplyStaged((prev) =>
                      prev.map((x) => (x.staging_token === tok ? { ...x, display_name: name } : x)),
                    )
                  }
                  onRemove={(tok) =>
                    setReplyStaged((prev) => prev.filter((x) => x.staging_token !== tok))
                  }
                />
                <div className="flex justify-end">
                  <button
                    type="submit"
                    disabled={postingReply || (!replyBody.trim() && replyStaged.length === 0)}
                    className="inline-flex items-center gap-1.5 rounded-md bg-blue-600 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-blue-700 disabled:opacity-50"
                  >
                    <Send className="h-3.5 w-3.5" />
                    <span>{t('sendReplyBtn')}</span>
                  </button>
                </div>
              </form>
            </div>
          ) : (
            <div className="flex h-64 items-center justify-center rounded-lg border border-dashed border-slate-300 bg-white p-6 text-xs text-slate-400">
              {t('selectCaseHint')}
            </div>
          )
        }
      />

      {/* New Support Case Drawer */}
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
              className="rounded-md border border-slate-300 bg-white px-3.5 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-100"
            >
              {t('cancelBtn')}
            </button>
            <button
              type="button"
              disabled={creatingCase || !newClientId || !newTitle.trim()}
              onClick={handleCreateCase}
              data-testid="submit-new-case-btn"
              className="rounded-md bg-blue-600 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-blue-700 disabled:opacity-50"
            >
              {t('createCaseBtn')}
            </button>
          </>
        }
      >
        <form onSubmit={handleCreateCase} className="space-y-3">
          <div>
            <label className="block text-xs font-medium text-slate-700">
              {t('fieldClient')} <span className="text-rose-600">*</span>
            </label>
            <select
              value={newClientId}
              onChange={(e) => {
                const cid = Number(e.target.value);
                setNewClientId(cid);
                setNewProject('');
                setNewReportedBy(clientMap.get(cid)?.contact_person || '');
              }}
              className="mt-1 w-full rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs"
            >
              {activeClients.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.customer_no ? `${c.customer_no} · ` : ''}
                  {c.company_name}
                </option>
              ))}
            </select>
          </div>
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('fieldProject')}</label>
              <select
                value={newProject}
                onChange={(e) => {
                  const projName = e.target.value;
                  setNewProject(projName);
                  setNewReportedBy(resolveProjectReporter(newDrawerClientObj, projName));
                }}
                className="mt-1 w-full rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs"
              >
                <option value="">{t('generalScope')}</option>
                {(newDrawerClientObj?.projects || []).map((p) => (
                  <option key={p.name} value={p.name}>
                    {p.name}
                  </option>
                ))}
              </select>
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('fieldCustomCaseNo')}</label>
              <input
                type="text"
                value={newCustomCaseNo}
                onChange={(e) => setNewCustomCaseNo(e.target.value)}
                placeholder={t('customCaseNoPlaceholder')}
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 font-mono text-xs"
              />
            </div>
          </div>
          <div>
            <label className="block text-xs font-medium text-slate-700">
              {t('fieldTitle')} <span className="text-rose-600">*</span>
            </label>
            <input
              type="text"
              value={newTitle}
              onChange={(e) => setNewTitle(e.target.value)}
              placeholder={t('titlePlaceholder')}
              className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 text-xs"
            />
          </div>
          <div className="grid grid-cols-3 gap-2">
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('fieldCategory')}</label>
              <select
                value={newCategory}
                onChange={(e) => setNewCategory(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs"
              >
                {(['Bug', 'ChangeRequest', 'Inquiry', 'Deployment', 'Maintenance', 'Other'] as const).map((cat) => (
                  <option key={cat} value={cat}>
                    {t(`categories.${cat}`)}
                  </option>
                ))}
              </select>
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('fieldPriority')}</label>
              <select
                value={newPriority}
                onChange={(e) => setNewPriority(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs"
              >
                {(['Low', 'Medium', 'High', 'Urgent'] as const).map((p) => (
                  <option key={p} value={p}>
                    {t(`priorities.${p}`)}
                  </option>
                ))}
              </select>
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('fieldOpenedDate')}</label>
              <input
                type="date"
                value={newOpenedDate}
                onChange={(e) => setNewOpenedDate(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 px-2.5 py-1.5 font-mono text-xs"
              />
            </div>
          </div>
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('fieldReportedBy')}</label>
              <input
                type="text"
                value={newReportedBy}
                onChange={(e) => setNewReportedBy(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 text-xs"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('fieldAssignedTo')}</label>
              <input
                type="text"
                value={newAssignedTo}
                onChange={(e) => setNewAssignedTo(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 text-xs"
              />
            </div>
          </div>
          <div className="rounded-md border border-slate-200 bg-slate-50 p-2.5 space-y-2">
            <label className="flex cursor-pointer items-center gap-2 text-xs font-medium text-slate-800">
              <input
                type="checkbox"
                checked={newChargeable}
                onChange={(e) => setNewChargeable(e.target.checked)}
                className="h-3.5 w-3.5 rounded border-slate-300 text-blue-600"
              />
              <span>{t('fieldChargeable')}</span>
            </label>
            <div className="flex flex-wrap items-center gap-4">
              <div>
                <label className="block text-[11px] font-medium text-slate-600">{t('fieldTimeSpentHours')}</label>
                <input
                  type="number"
                  step="0.1"
                  min="0"
                  value={newTimeSpent}
                  onChange={(e) => setNewTimeSpent(e.target.value)}
                  className="mt-0.5 w-36 rounded border border-slate-300 bg-white px-2.5 py-1 font-mono text-xs"
                />
              </div>
              {newChargeable && (
                <div>
                  <label className="block text-[11px] font-medium text-slate-600">{t('fieldEstimatedDays')}</label>
                  <input
                    type="number"
                    step="0.25"
                    min="0"
                    value={newEstDays}
                    onChange={(e) => setNewEstDays(e.target.value)}
                    className="mt-0.5 w-36 rounded border border-slate-300 bg-white px-2.5 py-1 font-mono text-xs"
                  />
                </div>
              )}
            </div>
          </div>
          <div>
            <div className="flex items-center justify-between">
              <label className="block text-xs font-medium text-slate-700">{t('fieldInitialMessage')}</label>
              <input
                ref={newFileInputRef}
                type="file"
                multiple
                className="hidden"
                onChange={(e) => {
                  if (e.target.files) {
                    void stageFilesList(
                      e.target.files,
                      newStaged,
                      setNewStaged,
                      newCustomCaseNo || newProject,
                      0,
                    );
                  }
                  e.target.value = '';
                }}
              />
              <button
                type="button"
                onClick={() => newFileInputRef.current?.click()}
                className="inline-flex items-center gap-1 text-[11px] font-medium text-blue-600 hover:underline"
              >
                <Paperclip className="h-3 w-3" />
                <span>{t('attachFilesBtn')}</span>
              </button>
            </div>
            <div
              onDragOver={(e) => {
                e.preventDefault();
                setNewDragOver(true);
              }}
              onDragLeave={() => setNewDragOver(false)}
              onDrop={(e) =>
                handleDropFiles(
                  e,
                  setNewDragOver,
                  newStaged,
                  setNewStaged,
                  newCustomCaseNo || newProject,
                  0,
                )
              }
              className={`mt-1 rounded-md transition-colors ${
                newDragOver ? 'ring-2 ring-blue-400 bg-blue-50/40 p-1' : ''
              }`}
            >
              <textarea
                rows={6}
                value={newInitialMsg}
                onChange={(e) => setNewInitialMsg(e.target.value)}
                onPaste={(e) =>
                  handlePasteFiles(
                    e,
                    newStaged,
                    setNewStaged,
                    newCustomCaseNo || newProject,
                    0,
                  )
                }
                placeholder={t('initialMessagePlaceholder')}
                className="min-h-[130px] w-full resize-y rounded-md border border-slate-300 px-3 py-2 text-xs"
              />
              <div className="mt-1 text-[10px] text-slate-400">{t('dragDropHint')}</div>
            </div>
            <StagedAttachmentsGrid
              items={newStaged}
              onRename={(tok, name) =>
                setNewStaged((prev) =>
                  prev.map((x) => (x.staging_token === tok ? { ...x, display_name: name } : x)),
                )
              }
              onRemove={(tok) =>
                setNewStaged((prev) => prev.filter((x) => x.staging_token !== tok))
              }
            />
          </div>
        </form>
      </DrawerModal>

      {/* Deduct Man-Days Drawer */}
      <DrawerModal
        open={deductDrawerOpen}
        onClose={() => setDeductDrawerOpen(false)}
        title={t('deductDrawerTitle')}
        subtitle={t('deductDrawerSubtitle', { caseNo: detail?.case_info.case_number || '' })}
        footer={
          <>
            <button
              type="button"
              onClick={() => setDeductDrawerOpen(false)}
              className="rounded-md border border-slate-300 bg-white px-3.5 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-100"
            >
              {t('cancelBtn')}
            </button>
            <button
              type="button"
              disabled={deducting}
              onClick={handleConfirmDeduct}
              className="rounded-md bg-amber-600 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-amber-700 disabled:opacity-50"
            >
              {t('deductConfirmBtn')}
            </button>
          </>
        }
      >
        <form onSubmit={handleConfirmDeduct} className="space-y-3">
          <div>
            <label className="block text-xs font-medium text-slate-700">{t('deductPackageLabel')}</label>
            <select
              value={deductPkgId}
              onChange={(e) => setDeductPkgId(e.target.value)}
              className="mt-1 w-full rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs"
            >
              <option value="">{t('deductPackageFifo')}</option>
              {(clientMandaySummary?.packages || [])
                .filter((p) => p.status === 'Active')
                .map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.package_name} ({t('pkgDaysLeft', { days: p.remaining_days })})
                  </option>
                ))}
            </select>
          </div>
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('deductDaysLabel')}</label>
              <input
                type="number"
                step="0.25"
                min="0.25"
                value={deductDays}
                onChange={(e) => setDeductDays(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 font-mono text-xs"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('deductDateLabel')}</label>
              <input
                type="date"
                value={deductDate}
                onChange={(e) => setDeductDate(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 font-mono text-xs"
              />
            </div>
          </div>
          <div>
            <label className="block text-xs font-medium text-slate-700">{t('deductStaffLabel')}</label>
            <input
              type="text"
              value={deductStaff}
              onChange={(e) => setDeductStaff(e.target.value)}
              className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 text-xs"
            />
          </div>
          <div>
            <label className="block text-xs font-medium text-slate-700">{t('deductNotesLabel')}</label>
            <textarea
              rows={2}
              value={deductNotes}
              onChange={(e) => setDeductNotes(e.target.value)}
              className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 text-xs"
            />
          </div>
          <label className="flex cursor-pointer items-center gap-2 text-xs text-slate-700">
            <input
              type="checkbox"
              checked={deductAllowOverage}
              onChange={(e) => setDeductAllowOverage(e.target.checked)}
              className="h-3.5 w-3.5 rounded border-slate-300 text-blue-600"
            />
            <span>{t('deductAllowOverage')}</span>
          </label>
        </form>
      </DrawerModal>

      {/* Delete Confirmation */}
      <DrawerModal
        open={Boolean(deleteTarget)}
        onClose={() => setDeleteTarget(null)}
        title={t('confirmDeleteTitle')}
        footer={
          <>
            <button
              type="button"
              onClick={() => setDeleteTarget(null)}
              className="rounded-md border border-slate-300 bg-white px-3.5 py-1.5 text-xs font-medium text-slate-700"
            >
              {t('cancelBtn')}
            </button>
            <button
              type="button"
              onClick={async () => {
                if (!deleteTarget) return;
                const no = deleteTarget.case_number;
                await deleteSupportCase(deleteTarget.id);
                setDeleteTarget(null);
                await reloadCases(null);
                onToast(t('toastDeleted', { caseNo: no }));
              }}
              className="rounded-md bg-rose-600 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-rose-700"
            >
              {t('deleteCaseBtn')}
            </button>
          </>
        }
      >
        <p className="text-xs text-slate-700">
          {t('confirmDeleteMsg', { caseNo: deleteTarget?.case_number || '' })}
        </p>
      </DrawerModal>
    </div>
  );
}
