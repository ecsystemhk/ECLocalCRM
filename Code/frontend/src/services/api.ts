export interface SchemaRevisionInfo {
  rev_code: string;
  rev_number: number;
  description: string;
  core_version: string;
  applied_at: string;
}

export interface SystemStatusReport {
  ok: boolean;
  environment: string;
  backend_version: string;
  sql_revision: string;
  sql_revisions: SchemaRevisionInfo[];
  database_url: string;
  vault_root: string;
  journal_mode: string;
  foreign_keys_enabled: boolean;
  table_count: number;
  tables: string[];
  client_count: number;
  document_count: number;
  manday_package_count: number;
  quote_preview: string;
  invoice_preview: string;
  receipt_preview: string;
}

export interface SystemPreferences {
  id: number;
  default_language: string;
  default_currency: string;
  default_payment_terms_days: number;
  default_payment_term?: string;
  quote_pattern: string;
  invoice_pattern: string;
  receipt_pattern: string;
  sequence_reset_policy: string;
  pdf_converter_type: string;
  export_root_path: string | null;
  export_file_naming: string;
  income_record_root_path: string | null;
  date_format?: string;
  amount_decimal_mode?: string;
}

import { setPrimaryCurrency } from './currencyStore';

const API_BASE = 'http://127.0.0.1:3721/api';

function appendApiTokenQuery(url: string): string {
  const win = globalThis as unknown as { __EC_CRM_API_TOKEN__?: string };
  const tok = win.__EC_CRM_API_TOKEN__?.trim();
  if (!tok) return url;
  const sep = url.includes('?') ? '&' : '?';
  return `${url}${sep}token=${encodeURIComponent(tok)}`;
}

let cachedApiTokenPromise: Promise<string | null> | null = null;
export function resolveSessionApiToken(): Promise<string | null> {
  const win = globalThis as unknown as {
    __EC_CRM_API_TOKEN__?: string;
    __TAURI_INTERNALS__?: { invoke?: (cmd: string) => Promise<string> };
  };
  if (win.__EC_CRM_API_TOKEN__) {
    return Promise.resolve(win.__EC_CRM_API_TOKEN__);
  }
  if (win.__TAURI_INTERNALS__?.invoke) {
    if (!cachedApiTokenPromise) {
      cachedApiTokenPromise = win.__TAURI_INTERNALS__
        .invoke('get_api_token')
        .then((tok) => {
          const clean = (tok || '').trim();
          if (clean) win.__EC_CRM_API_TOKEN__ = clean;
          return clean || null;
        })
        .catch(() => null);
    }
    return cachedApiTokenPromise;
  }
  return Promise.resolve(null);
}

if (
  typeof globalThis.fetch === 'function' &&
  !(globalThis as unknown as { __ecFetchWrapped?: boolean }).__ecFetchWrapped
) {
  const nativeFetch = globalThis.fetch.bind(globalThis);
  (globalThis as unknown as { __ecFetchWrapped?: boolean }).__ecFetchWrapped = true;
  globalThis.fetch = async (input: RequestInfo | URL, init?: RequestInit): Promise<Response> => {
    const urlStr =
      typeof input === 'string' ? input : input instanceof URL ? input.toString() : input.url;
    if (urlStr.startsWith(API_BASE)) {
      const tok = await resolveSessionApiToken();
      if (tok) {
        const headers = new Headers(init?.headers);
        if (!headers.has('X-API-Token') && !headers.has('Authorization')) {
          headers.set('X-API-Token', tok);
        }
        return nativeFetch(input, { ...init, headers });
      }
    }
    return nativeFetch(input, init);
  };
}

let initialPrefsFetched = false;
export function ensurePreferencesSynced(): void {
  if (initialPrefsFetched) return;
  initialPrefsFetched = true;
  void fetchPreferences().catch(() => {
    initialPrefsFetched = false;
  });
}

export async function fetchSystemStatus(): Promise<SystemStatusReport> {
  const res = await fetch(`${API_BASE}/status`);
  if (!res.ok) throw new Error(`Status check failed: ${res.status}`);
  return res.json();
}

export async function fetchPreferences(): Promise<SystemPreferences> {
  const res = await fetch(`${API_BASE}/preferences`);
  if (!res.ok) throw new Error(`Preferences fetch failed: ${res.status}`);
  const data: SystemPreferences = await res.json();
  setPrimaryCurrency(data.default_currency);
  return data;
}

export async function previewNumberingPattern(
  docType: string,
  pattern: string,
  resetPolicy: string
): Promise<{ ok: boolean; preview: string; period_key: string }> {
  const res = await fetch(`${API_BASE}/numbering/preview`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      doc_type: docType,
      pattern,
      reset_policy: resetPolicy,
    }),
  });
  if (!res.ok) throw new Error(`Preview failed: ${res.status}`);
  return res.json();
}

export async function saveNumberingPatterns(payload: {
  quote_pattern: string;
  invoice_pattern: string;
  receipt_pattern: string;
  sequence_reset_policy: string;
}): Promise<SystemPreferences> {
  const res = await fetch(`${API_BASE}/preferences/numbering`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
  if (!res.ok) throw new Error(`Save patterns failed: ${res.status}`);
  return res.json();
}

export async function saveExportPreferences(payload: {
  export_root_path: string | null;
  export_file_naming: string;
  income_record_root_path: string | null;
  date_format?: string;
  amount_decimal_mode?: string;
  default_currency?: string;
  default_payment_term?: string;
}): Promise<SystemPreferences> {
  const res = await fetch(`${API_BASE}/preferences/export`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
  if (!res.ok) throw new Error(`Save export preferences failed: ${res.status}`);
  const data: SystemPreferences = await res.json();
  setPrimaryCurrency(data.default_currency);
  return data;
}

export async function pickSystemFolder(): Promise<string | null> {
  const res = await fetch(`${API_BASE}/system/pick-folder`, { method: 'POST' });
  if (!res.ok) throw new Error(`Pick folder failed: ${res.status}`);
  const data: { path: string | null } = await res.json();
  return data.path;
}

export interface DocumentTemplate {
  id: number;
  template_name: string;
  doc_type: string;
  language: string;
  file_name: string;
  file_path: string;
  is_default: boolean;
  placeholders: string[];
}

export interface PdfConverterTierInfo {
  tier: number;
  id: string;
  name: string;
  available: boolean;
  executable_path: string | null;
}

export interface PdfConverterDiagnostics {
  selected_tier_id: string;
  selected_tier_name: string;
  tiers: PdfConverterTierInfo[];
}

export interface CompiledDocumentArtifact {
  ok: boolean;
  doc_type: string;
  doc_number: string;
  template_name: string;
  docx_path: string;
  docx_size_bytes: number;
  pdf_path: string;
  pdf_size_bytes: number;
  converter_tier_used: string;
  placeholders_replaced: string[];
}

export async function fetchTemplates(): Promise<DocumentTemplate[]> {
  const res = await fetch(`${API_BASE}/templates`);
  if (!res.ok) throw new Error(`Templates fetch failed: ${res.status}`);
  return res.json();
}

export interface PortableLibreOfficeSetupStatus {
  state: 'idle' | 'downloading' | 'extracting' | 'installer_wizard' | 'completed' | 'failed';
  progress_pct: number;
  downloaded_mb: number;
  total_mb: number;
  error: string | null;
  tier3_available: boolean;
  tools_dir: string;
  target_dir: string;
}

export async function fetchPdfConverters(): Promise<PdfConverterDiagnostics> {
  const res = await fetch(`${API_BASE}/pdf-converters`);
  if (!res.ok) throw new Error(`PDF converters fetch failed: ${res.status}`);
  return res.json();
}

export async function fetchPortableLibreOfficeStatus(): Promise<PortableLibreOfficeSetupStatus> {
  const res = await fetch(`${API_BASE}/pdf-converters/portable-libreoffice/status`);
  if (!res.ok) throw new Error(`Portable LibreOffice status fetch failed: ${res.status}`);
  return res.json();
}

export async function startPortableLibreOfficeSetup(): Promise<PortableLibreOfficeSetupStatus> {
  const res = await fetch(`${API_BASE}/pdf-converters/portable-libreoffice/setup`, {
    method: 'POST',
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function testGenerateSampleDocument(
  docType: 'Invoice' | 'Quotation' | 'Receipt'
): Promise<CompiledDocumentArtifact> {
  const res = await fetch(`${API_BASE}/templates/test-generate`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ doc_type: docType }),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function previewTemplateById(
  templateId: number
): Promise<CompiledDocumentArtifact> {
  const res = await fetch(`${API_BASE}/templates/${templateId}/preview`, {
    method: 'POST',
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function openLocalFile(
  path: string,
  revealInFolder = false
): Promise<void> {
  const res = await fetch(`${API_BASE}/files/open`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ path, reveal_in_folder: revealInFolder }),
  });
  if (!res.ok) throw new Error(await res.text());
}

export function getLocalFileViewUrl(path: string): string {
  return appendApiTokenQuery(`${API_BASE}/files/view?path=${encodeURIComponent(path)}&t=${Date.now()}`);
}

// ============================================================================
// Phase 4: Clients, 2-Step Attachments, Documents/Revisions/Payments, Man-Days
// ============================================================================

export interface ClientProjectEntry {
  name: string;
  status: string;
  notes?: string | null;
  owner_email?: string | null;
  owner_phone?: string | null;
}

export interface Client {
  id: number;
  customer_no: string | null;
  customer_code: string | null;
  company_name: string;
  contact_person: string | null;
  email: string | null;
  phone: string | null;
  billing_address: string | null;
  is_visible: boolean;
  status: string;
  notes: string | null;
  projects?: ClientProjectEntry[];
  case_pattern?: string | null;
  payment_term?: string | null;
}

export interface CreateClientInput {
  customer_no?: string | null;
  company_name: string;
  contact_person?: string | null;
  email?: string | null;
  phone?: string | null;
  billing_address?: string | null;
  is_visible?: boolean;
  status?: string;
  notes?: string | null;
  projects?: ClientProjectEntry[] | null;
  case_pattern?: string | null;
  payment_term?: string | null;
}

export interface UpdateClientInput {
  customer_no?: string | null;
  company_name: string;
  contact_person?: string | null;
  email?: string | null;
  phone?: string | null;
  billing_address?: string | null;
  is_visible: boolean;
  status: string;
  notes?: string | null;
  projects?: ClientProjectEntry[];
  case_pattern?: string | null;
  payment_term?: string | null;
}

export interface StagedAttachment {
  staging_token: string;
  file_name: string;
  staging_path: string;
  file_size: number;
}

export interface ClientAttachment {
  id: number;
  client_id: number;
  file_name: string;
  category: string;
  attachment_type: string;
  file_path: string;
  file_size: number;
  notes: string | null;
  created_at: string;
}

export interface ClientAttachmentWithClient extends ClientAttachment {
  customer_no: string | null;
  company_name: string;
  source_kind?: 'Client' | 'OtherIncome' | string;
}

export interface DocumentItemInput {
  item_code?: string | null;
  description: string;
  quantity: string;
  unit: string;
  unit_price: string;
  discount_rate: string;
}

export interface DocumentItem {
  id: number;
  document_id: number;
  sort_order: number;
  item_code?: string | null;
  description: string;
  quantity: string;
  unit: string;
  unit_price: string;
  discount_rate: string;
  line_total: string;
}

export interface Document {
  id: number;
  client_id: number;
  doc_type: string;
  doc_number: string;
  base_number: string;
  variant_tag: string;
  revision_parent_id: number | null;
  is_latest_revision: boolean;
  reference: string | null;
  parent_id: number | null;
  issue_date: string;
  due_date: string | null;
  currency: string;
  subtotal: string;
  discount_amount: string;
  total_amount: string;
  paid_amount: string;
  status: string;
  terms_conditions: string | null;
  notes: string | null;
  docx_path: string | null;
  pdf_path: string | null;
  items: DocumentItem[];
  appendix_title?: string | null;
  appendix_image_data?: string | null;
  hide_qty_price?: boolean;
  manday_table_mode?: boolean;
  discount_label?: string | null;
  prepared_for?: string | null;
  prepared_by?: string | null;
  target_completion_date?: string | null;
  is_locked?: boolean;
  recurring_schedule_id?: number | null;
  settled_by_mandays?: boolean;
}

export interface CreateDocumentInput {
  client_id: number;
  doc_type: string;
  custom_doc_number?: string | null;
  reference?: string | null;
  issue_date: string;
  due_date?: string | null;
  currency?: string;
  discount_amount?: string;
  discount_label?: string | null;
  terms_conditions?: string | null;
  notes?: string | null;
  prepared_for?: string | null;
  prepared_by?: string | null;
  items: DocumentItemInput[];
  appendix_title?: string | null;
  appendix_image_data?: string | null;
  hide_qty_price?: boolean;
  manday_table_mode?: boolean;
  target_completion_date?: string | null;
  is_locked?: boolean;
  recurring_schedule_id?: number | null;
  settled_by_mandays?: boolean;
}

export interface Payment {
  id: number;
  invoice_id: number;
  payment_date: string;
  amount: string;
  bank_charge: string;
  net_amount: string;
  payment_method: string;
  reference_no: string | null;
  receipt_doc_id: number | null;
  notes: string | null;
}

export interface RecordPaymentInput {
  payment_date: string;
  amount: string;
  bank_charge?: string | null;
  net_amount?: string | null;
  payment_method: string;
  reference_no?: string | null;
  generate_receipt: boolean;
  notes?: string | null;
}

export interface UpdatePaymentInput {
  payment_date: string;
  amount: string;
  bank_charge?: string | null;
  net_amount?: string | null;
  payment_method: string;
  reference_no?: string | null;
  notes?: string | null;
}

export interface RecordPaymentResult {
  invoice: Document;
  payment: Payment;
  receipt: Document | null;
}

export interface MandayPackage {
  id: number;
  client_id: number;
  package_name: string;
  project_name: string | null;
  invoice_id: number | null;
  purchased_days: string;
  consumed_days: string;
  remaining_days: string;
  unit_rate: string;
  total_amount: string;
  purchase_date: string;
  expiry_date: string | null;
  status: string;
  notes: string | null;
  created_at: string;
}

export interface CreateMandayPackageInput {
  client_id: number;
  package_name: string;
  project_name?: string | null;
  invoice_id?: number | null;
  purchased_days: string;
  unit_rate: string;
  purchase_date: string;
  expiry_date?: string | null;
  notes?: string | null;
}

export interface UpdateMandayPackageInput {
  package_name: string;
  project_name?: string | null;
  purchased_days: string;
  consumed_days?: string | null;
  unit_rate: string;
  purchase_date: string;
  status?: string | null;
  notes?: string | null;
  invoice_id?: number | null;
  unlink_invoice?: boolean;
}

export interface MandayLog {
  id: number;
  package_id: number | null;
  client_id: number;
  project_name: string | null;
  task_date: string;
  task_title: string;
  task_description: string | null;
  performed_by: string | null;
  days_spent: string;
  balance_after: string;
  reference_no: string | null;
  created_at: string;
}

export interface UpdateMandayLogInput {
  package_id?: number | null;
  task_date: string;
  task_title: string;
  performed_by?: string | null;
  days_spent: string;
  reference_no?: string | null;
}

export interface DeductMandayInput {
  client_id: number;
  package_id?: number | null;
  project_name?: string | null;
  task_date: string;
  task_title: string;
  task_description?: string | null;
  performed_by?: string | null;
  days_spent: string;
  reference_no?: string | null;
  allow_overage: boolean;
  dry_run: boolean;
}

export interface DeductMandayResult {
  dry_run: boolean;
  client_id: number;
  days_spent: string;
  balance_before: string;
  balance_after: string;
  logs_created: MandayLog[];
}

export interface ClientMandaySummary {
  client_id: number;
  total_purchased: string;
  total_consumed: string;
  remaining_balance: string;
  is_low_balance: boolean;
  packages: MandayPackage[];
  logs: MandayLog[];
}

export async function fetchClients(params?: {
  search?: string;
  status?: string;
  only_visible?: boolean;
}): Promise<Client[]> {
  const qs = new URLSearchParams();
  if (params?.search) qs.set('search', params.search);
  if (params?.status) qs.set('status', params.status);
  if (typeof params?.only_visible === 'boolean') {
    qs.set('only_visible', String(params.only_visible));
  }
  const suffix = qs.toString() ? `?${qs.toString()}` : '';
  const res = await fetch(`${API_BASE}/clients${suffix}`);
  if (!res.ok) throw new Error(`Clients fetch failed: ${res.status}`);
  return res.json();
}

export async function createClient(input: CreateClientInput): Promise<Client> {
  const res = await fetch(`${API_BASE}/clients`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(input),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function updateClient(id: number, input: UpdateClientInput): Promise<Client> {
  const res = await fetch(`${API_BASE}/clients/${id}`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(input),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function deleteClient(id: number): Promise<void> {
  const res = await fetch(`${API_BASE}/clients/${id}`, {
    method: 'DELETE',
  });
  if (!res.ok) throw new Error(await res.text());
}

export async function fetchClientAttachments(clientId: number): Promise<ClientAttachment[]> {
  const res = await fetch(`${API_BASE}/clients/${clientId}/attachments`);
  if (!res.ok) throw new Error(`Attachments fetch failed: ${res.status}`);
  return res.json();
}

export async function stageAttachment(
  fileName: string,
  contentText: string,
  contentBase64?: string
): Promise<StagedAttachment> {
  const res = await fetch(`${API_BASE}/attachments/stage`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      file_name: fileName,
      content_text: contentText,
      content_base64: contentBase64,
    }),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function stageAttachmentFile(
  file: File,
  overrideFileName?: string
): Promise<StagedAttachment> {
  const buf = await file.arrayBuffer();
  const bytes = new Uint8Array(buf);
  let binary = '';
  const chunkSize = 0x8000;
  for (let i = 0; i < bytes.length; i += chunkSize) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunkSize));
  }
  const b64 = btoa(binary);
  return stageAttachment(overrideFileName || file.name, '', b64);
}

export async function deleteAttachment(
  id: number,
  deleteFile = false
): Promise<{ ok: boolean; id: number }> {
  const res = await fetch(
    `${API_BASE}/attachments/${id}?delete_file=${deleteFile ? 'true' : 'false'}`,
    { method: 'DELETE' }
  );
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function commitAttachment(payload: {
  client_id: number;
  staging_token: string;
  category: string;
  attachment_type?: string;
  notes?: string | null;
}): Promise<ClientAttachment> {
  const res = await fetch(`${API_BASE}/attachments/commit`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function fetchAttachmentsByCategory(
  category = 'PaymentProof'
): Promise<ClientAttachmentWithClient[]> {
  const res = await fetch(`${API_BASE}/attachments?category=${encodeURIComponent(category)}`);
  if (!res.ok) throw new Error(`Fetch attachments failed: ${res.status}`);
  return res.json();
}

export async function cancelStagedAttachment(stagingToken: string): Promise<void> {
  await fetch(`${API_BASE}/attachments/cancel`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ staging_token: stagingToken }),
  });
}

export async function fetchDocuments(): Promise<Document[]> {
  const res = await fetch(`${API_BASE}/documents`);
  if (!res.ok) throw new Error(`Documents fetch failed: ${res.status}`);
  return res.json();
}

export async function createDocument(input: CreateDocumentInput): Promise<Document> {
  const res = await fetch(`${API_BASE}/documents`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(input),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function createDocumentRevision(docId: number): Promise<Document> {
  const res = await fetch(`${API_BASE}/documents/${docId}/revision`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({}),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function fetchDocumentLineage(baseNumber: string): Promise<Document[]> {
  const res = await fetch(`${API_BASE}/documents/lineage/${encodeURIComponent(baseNumber)}`);
  if (!res.ok) throw new Error(`Lineage fetch failed: ${res.status}`);
  return res.json();
}

export async function convertQuotationToInvoice(docId: number): Promise<Document> {
  const res = await fetch(`${API_BASE}/documents/${docId}/convert-to-invoice`, {
    method: 'POST',
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function fetchDocumentPayments(docId: number): Promise<Payment[]> {
  const res = await fetch(`${API_BASE}/documents/${docId}/payments`);
  if (!res.ok) throw new Error(`Payments fetch failed: ${res.status}`);
  return res.json();
}

export async function recordDocumentPayment(
  docId: number,
  input: RecordPaymentInput
): Promise<RecordPaymentResult> {
  const res = await fetch(`${API_BASE}/documents/${docId}/payments`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(input),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function updateDocumentPayment(
  paymentId: number,
  input: UpdatePaymentInput
): Promise<Payment> {
  const res = await fetch(`${API_BASE}/payments/${paymentId}`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(input),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function compileDocumentFiles(docId: number): Promise<CompiledDocumentArtifact> {
  const res = await fetch(`${API_BASE}/documents/${docId}/compile`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({}),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function deleteDocument(
  docId: number
): Promise<{ ok: boolean; restored_document: Document | null }> {
  const res = await fetch(`${API_BASE}/documents/${docId}`, {
    method: 'DELETE',
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function updateDocumentMetadata(
  docId: number,
  payload: {
    issue_date: string;
    status: string;
    total_amount: string;
    notes: string | null;
    due_date?: string | null;
    discount_amount?: string;
    discount_label?: string | null;
    terms_conditions?: string | null;
    prepared_for?: string | null;
    prepared_by?: string | null;
    items?: DocumentItemInput[];
    reference?: string | null;
    appendix_title?: string | null;
    appendix_image_data?: string | null;
    clear_appendix?: boolean;
    hide_qty_price?: boolean;
    manday_table_mode?: boolean;
    target_completion_date?: string | null;
    recurring_schedule_id?: number | null;
    settled_by_mandays?: boolean;
  }
): Promise<Document> {
  const res = await fetch(`${API_BASE}/documents/${docId}`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function fetchClientMandays(clientId: number): Promise<ClientMandaySummary> {
  const res = await fetch(`${API_BASE}/clients/${clientId}/mandays`);
  if (!res.ok) throw new Error(`Mandays fetch failed: ${res.status}`);
  return res.json();
}

export async function createMandayPackage(
  input: CreateMandayPackageInput
): Promise<MandayPackage> {
  const res = await fetch(`${API_BASE}/mandays/packages`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(input),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function updateMandayPackage(
  id: number,
  input: UpdateMandayPackageInput
): Promise<MandayPackage> {
  const res = await fetch(`${API_BASE}/mandays/packages/${id}`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(input),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function deleteMandayPackage(id: number): Promise<void> {
  const res = await fetch(`${API_BASE}/mandays/packages/${id}`, {
    method: 'DELETE',
  });
  if (!res.ok) throw new Error(await res.text());
}

export async function deductMandayTask(input: DeductMandayInput): Promise<DeductMandayResult> {
  const res = await fetch(`${API_BASE}/mandays/deduct`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(input),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function updateMandayLog(
  id: number,
  input: UpdateMandayLogInput
): Promise<MandayLog> {
  const res = await fetch(`${API_BASE}/mandays/logs/${id}`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(input),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function deleteMandayLog(id: number): Promise<void> {
  const res = await fetch(`${API_BASE}/mandays/logs/${id}`, {
    method: 'DELETE',
  });
  if (!res.ok) throw new Error(await res.text());
}

export interface RecurringScheduleItemInput {
  item_code?: string | null;
  description: string;
  quantity: string;
  unit: string;
  unit_price: string;
}

export interface RecurringScheduleItem {
  id: number;
  schedule_id: number;
  sort_order: number;
  item_code?: string | null;
  description: string;
  quantity: string;
  unit: string;
  unit_price: string;
}

export interface RecurringSchedule {
  id: number;
  client_id: number;
  title: string;
  frequency: string;
  billing_day: number;
  advance_notice_days: number;
  next_billing_date: string;
  next_bill_year: string | null;
  with_hosting: boolean;
  hosting_provider: string | null;
  hosting_cost: string;
  amount: string;
  year_amount: string;
  net_margin: string;
  is_active: boolean;
  status: string;
  domain_url: string | null;
  ssl_expiry_date: string | null;
  domain_expiry_date: string | null;
  external_source: string | null;
  external_id: string | null;
  hide_qty_price?: boolean;
  project_name?: string | null;
  billing_month_offset?: number;
}

export interface CreateRecurringScheduleInput {
  client_id: number;
  title: string;
  frequency: string;
  billing_day: number;
  advance_notice_days?: number;
  next_billing_date: string;
  next_bill_year?: string | null;
  with_hosting: boolean;
  hosting_provider?: string | null;
  hosting_cost: string;
  amount: string;
  year_amount: string;
  domain_url?: string | null;
  ssl_expiry_date?: string | null;
  domain_expiry_date?: string | null;
  external_id?: string | null;
  status?: string;
  items?: RecurringScheduleItemInput[];
  hide_qty_price?: boolean;
  project_name?: string | null;
  billing_month_offset?: number;
}

export interface BatchGenerateInvoicesResult {
  generated_count: number;
  invoices: Document[];
  updated_schedules: RecurringSchedule[];
}

export interface GenerateScheduleInvoiceResult {
  invoice: Document;
  updated_schedule: RecurringSchedule;
}

export interface LowMandayClientAlert {
  client_id: number;
  customer_no: string | null;
  company_name: string;
  remaining_balance: string;
}

export interface CashflowPoint {
  label: string;
  invoiced: string;
  received: string;
}

export interface UnbilledArItem {
  client_id: number;
  customer_no: string | null;
  company_name: string;
  title: string;
  reference: string;
  amount: string;
  target_completion_date?: string | null;
}

export interface DashboardSummary {
  as_of_date: string;
  outstanding_ar: string;
  mrr: string;
  ytd_invoiced: string;
  ytd_collected: string;
  fy_start_date?: string;
  fy_invoiced?: string;
  fy_collected?: string;
  open_quotes_value: string;
  due_schedules: RecurringSchedule[];
  upcoming_renewals: RecurringSchedule[];
  low_manday_clients: LowMandayClientAlert[];
  overdue_invoices: Document[];
  unbilled_ar_items?: UnbilledArItem[];
  recent_documents: Document[];
  cashflow_series: CashflowPoint[];
}

export async function fetchDashboardSummary(asOf?: string): Promise<DashboardSummary> {
  const qs = asOf ? `?as_of=${encodeURIComponent(asOf)}` : '';
  const res = await fetch(`${API_BASE}/dashboard${qs}`);
  if (!res.ok) throw new Error(`Dashboard fetch failed: ${res.status}`);
  return res.json();
}

export async function fetchRecurringSchedules(onlyActive = false): Promise<RecurringSchedule[]> {
  const res = await fetch(`${API_BASE}/recurring?only_active=${onlyActive}`);
  if (!res.ok) throw new Error(`Recurring fetch failed: ${res.status}`);
  return res.json();
}

export async function createRecurringSchedule(
  input: CreateRecurringScheduleInput
): Promise<RecurringSchedule> {
  const res = await fetch(`${API_BASE}/recurring`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(input),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function batchGenerateRecurringInvoices(
  asOfDate?: string
): Promise<BatchGenerateInvoicesResult> {
  const res = await fetch(`${API_BASE}/recurring/batch-generate`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ as_of_date: asOfDate ?? null }),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function generateRecurringScheduleInvoice(
  id: number,
  issueDate?: string
): Promise<GenerateScheduleInvoiceResult> {
  const res = await fetch(`${API_BASE}/recurring/${id}/generate-invoice`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ issue_date: issueDate ?? null }),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function fetchRecurringScheduleItems(
  id: number
): Promise<RecurringScheduleItem[]> {
  const res = await fetch(`${API_BASE}/recurring/${id}/items`);
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function toggleRecurringSchedule(
  id: number,
  isActive: boolean
): Promise<RecurringSchedule> {
  const res = await fetch(`${API_BASE}/recurring/${id}/toggle`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ is_active: isActive }),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function updateRecurringSchedule(
  id: number,
  payload: {
    title: string;
    frequency: string;
    billing_day?: number;
    next_billing_date: string;
    with_hosting: boolean;
    hosting_provider: string | null;
    hosting_cost: string;
    amount: string;
    year_amount: string;
    is_active: boolean;
    status?: string;
    domain_url?: string | null;
    external_id?: string | null;
    items?: RecurringScheduleItemInput[];
    hide_qty_price?: boolean;
    project_name?: string | null;
    billing_month_offset?: number;
  }
): Promise<RecurringSchedule> {
  const res = await fetch(`${API_BASE}/recurring/${id}`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function deleteRecurringSchedule(id: number): Promise<void> {
  const res = await fetch(`${API_BASE}/recurring/${id}`, {
    method: 'DELETE',
  });
  if (!res.ok) throw new Error(await res.text());
}

export interface UploadTemplateInput {
  template_name: string;
  doc_type: string;
  language: string;
  file_name: string;
  content_base64: string;
}

export interface UpdateCompanyProfileInput {
  company_name_en: string;
  company_name_tc?: string | null;
  br_number?: string | null;
  address_en?: string | null;
  address_tc?: string | null;
  phone?: string | null;
  email?: string | null;
  bank_name?: string | null;
  bank_account_no?: string | null;
  bank_account_name?: string | null;
  fps_id?: string | null;
  payment_instructions_en?: string | null;
  payment_instructions_tc?: string | null;
  logo_path?: string | null;
  clear_logo?: boolean;
  prepared_by_name?: string | null;
  prepared_by_title?: string | null;
  prepared_by_phone?: string | null;
  prepared_by_email?: string | null;
}

export interface BackupSnapshot {
  filename: string;
  file_path: string;
  size_bytes: number;
  created_at: string;
}

export interface AuditLog {
  id: number;
  actor_source: string;
  action: string;
  entity_type: string;
  entity_id: number | null;
  payload_json: string | null;
  created_at: string;
}

export async function uploadTemplate(input: UploadTemplateInput): Promise<DocumentTemplate> {
  const res = await fetch(`${API_BASE}/templates/upload`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(input),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function setDefaultTemplate(templateId: number): Promise<DocumentTemplate> {
  const res = await fetch(`${API_BASE}/templates/${templateId}/default`, {
    method: 'PUT',
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export interface CompanyProfile {
  id: number;
  company_name_en: string;
  company_name_tc: string;
  br_number: string;
  email: string;
  phone: string;
  address_en: string;
  address_tc: string;
  logo_path: string | null;
  bank_name: string;
  bank_account_no: string;
  bank_account_name: string;
  fps_id: string;
  payment_instructions_en: string;
  payment_instructions_tc: string;
  prepared_by_name: string;
  prepared_by_title: string;
  prepared_by_phone: string;
  prepared_by_email: string;
}

export async function fetchCompanyProfile(): Promise<CompanyProfile> {
  const res = await fetch(`${API_BASE}/company-profile`);
  if (!res.ok) throw new Error(`Company profile fetch failed: ${res.status}`);
  return res.json();
}

export async function updateCompanyProfile(
  input: UpdateCompanyProfileInput
): Promise<CompanyProfile> {
  const res = await fetch(`${API_BASE}/company-profile`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(input),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function uploadCompanyLogo(
  fileName: string,
  contentBase64: string
): Promise<CompanyProfile> {
  const res = await fetch(`${API_BASE}/company-profile/logo`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ file_name: fileName, content_base64: contentBase64 }),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export function getCompanyLogoUrl(cacheBust?: number): string {
  return appendApiTokenQuery(`${API_BASE}/company-profile/logo${cacheBust ? `?v=${cacheBust}` : ''}`);
}

export async function fetchBackups(): Promise<BackupSnapshot[]> {
  const res = await fetch(`${API_BASE}/backups`);
  if (!res.ok) throw new Error(`Backups fetch failed: ${res.status}`);
  return res.json();
}

export async function createBackup(): Promise<BackupSnapshot> {
  const res = await fetch(`${API_BASE}/backups`, {
    method: 'POST',
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function fetchAuditLogs(limit = 50): Promise<AuditLog[]> {
  const res = await fetch(`${API_BASE}/audit-logs?limit=${limit}`);
  if (!res.ok) throw new Error(`Audit logs fetch failed: ${res.status}`);
  return res.json();
}

export interface SupportCase {
  id: number;
  case_number: string;
  client_id: number;
  project_name: string | null;
  title: string;
  category: string;
  priority: string;
  status: string;
  reported_by: string | null;
  assigned_to: string | null;
  is_chargeable: boolean;
  estimated_days: string;
  time_spent_hours: string;
  deducted_log_id: number | null;
  deducted_days: string;
  opened_date: string;
  resolved_date: string | null;
  created_at: string;
  updated_at: string;
  message_count: number;
  attachment_count: number;
}

export interface SupportCaseAttachment {
  id: number;
  case_id: number;
  message_id: number | null;
  file_name: string;
  file_path: string;
  file_size_bytes: number;
  mime_type: string;
  created_at: string;
}

export interface SupportCaseMessage {
  id: number;
  case_id: number;
  sender_role: string;
  sender_name: string;
  body: string;
  created_at: string;
  attachments: SupportCaseAttachment[];
}

export interface SupportCaseDetail {
  case_info: SupportCase;
  messages: SupportCaseMessage[];
  attachments: SupportCaseAttachment[];
  deducted_log: MandayLog | null;
}

export async function fetchSupportCases(params?: {
  client_id?: number;
  project_name?: string;
  status?: string;
  only_active?: boolean;
  only_chargeable?: boolean;
  search?: string;
}): Promise<SupportCase[]> {
  const qs = new URLSearchParams();
  if (params?.client_id !== undefined) qs.set('client_id', String(params.client_id));
  if (params?.project_name) qs.set('project_name', params.project_name);
  if (params?.status && params.status !== 'all') qs.set('status', params.status);
  if (params?.only_active) qs.set('only_active', 'true');
  if (params?.only_chargeable) qs.set('only_chargeable', 'true');
  if (params?.search) qs.set('search', params.search);
  const query = qs.toString();
  const res = await fetch(`${API_BASE}/support-cases${query ? `?${query}` : ''}`);
  if (!res.ok) throw new Error(`Support cases fetch failed: ${res.status}`);
  return res.json();
}

export async function fetchSupportCaseDetail(caseId: number): Promise<SupportCaseDetail> {
  const res = await fetch(`${API_BASE}/support-cases/${caseId}`);
  if (!res.ok) throw new Error(`Support case detail fetch failed: ${res.status}`);
  return res.json();
}

export async function createSupportCase(payload: {
  client_id: number;
  project_name?: string | null;
  custom_case_number?: string | null;
  title: string;
  category?: string;
  priority?: string;
  status?: string;
  reported_by?: string | null;
  assigned_to?: string | null;
  is_chargeable?: boolean;
  estimated_days?: string;
  time_spent_hours?: string;
  opened_date?: string;
  initial_message?: string | null;
  initial_sender_role?: string;
  initial_sender_name?: string;
  staged_file_ids?: string[];
}): Promise<SupportCaseDetail> {
  const res = await fetch(`${API_BASE}/support-cases`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function updateSupportCase(
  caseId: number,
  payload: {
    project_name?: string | null;
    title: string;
    category: string;
    priority: string;
    status: string;
    reported_by?: string | null;
    assigned_to?: string | null;
    is_chargeable: boolean;
    estimated_days: string;
    time_spent_hours?: string;
    opened_date: string;
    resolved_date?: string | null;
  }
): Promise<SupportCaseDetail> {
  const res = await fetch(`${API_BASE}/support-cases/${caseId}`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function deleteSupportCase(caseId: number): Promise<void> {
  const res = await fetch(`${API_BASE}/support-cases/${caseId}`, {
    method: 'DELETE',
  });
  if (!res.ok) throw new Error(await res.text());
}

export async function addSupportCaseMessage(
  caseId: number,
  payload: {
    sender_role: string;
    sender_name: string;
    body: string;
    staged_file_ids?: string[];
  }
): Promise<SupportCaseMessage> {
  const res = await fetch(`${API_BASE}/support-cases/${caseId}/messages`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function updateSupportCaseMessage(
  messageId: number,
  payload: {
    sender_role: string;
    sender_name: string;
    body: string;
    staged_file_ids?: string[];
    delete_attachment_ids?: number[];
  }
): Promise<SupportCaseMessage> {
  const res = await fetch(`${API_BASE}/support-cases/messages/${messageId}`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function deleteSupportCaseMessage(messageId: number): Promise<void> {
  const res = await fetch(`${API_BASE}/support-cases/messages/${messageId}`, {
    method: 'DELETE',
  });
  if (!res.ok) throw new Error(await res.text());
}

export async function deductSupportCaseMandays(
  caseId: number,
  payload: {
    package_id?: number | null;
    task_date: string;
    task_title?: string | null;
    task_description?: string | null;
    performed_by?: string | null;
    days_spent: string;
    allow_overage?: boolean;
  }
): Promise<SupportCaseDetail> {
  const res = await fetch(`${API_BASE}/support-cases/${caseId}/deduct-mandays`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export function getSupportCaseAttachmentContentUrl(attId: number): string {
  return appendApiTokenQuery(`${API_BASE}/support-cases/attachments/${attId}/content`);
}

// ---------------------------------------------------------------------------
// Opt-In Pluggable 3rd-Party Integration Hub (Phase 6 — Tier 1 Local Tools)
// ---------------------------------------------------------------------------

export interface IntegrationConfig {
  id: number;
  provider: string;
  is_enabled: boolean;
  config_json: string | null;
  has_secret: boolean;
  last_sync_at: string | null;
}

export interface DomainSslCheckItem {
  schedule_id: number;
  client_id: number;
  title: string;
  domain_url: string;
  ssl_expiry_date: string | null;
  domain_expiry_date: string | null;
  days_remaining: number | null;
  status: string; // 'Healthy' | 'ExpiringSoon' | 'Expired' | 'Unconfigured'
}

export async function fetchIntegrations(): Promise<IntegrationConfig[]> {
  const res = await fetch(`${API_BASE}/integrations`);
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function updateIntegrationConfig(
  provider: string,
  payload: {
    is_enabled: boolean;
    config_json?: string | null;
  }
): Promise<IntegrationConfig> {
  const res = await fetch(`${API_BASE}/integrations/${encodeURIComponent(provider)}`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function fetchDomainSsl(): Promise<DomainSslCheckItem[]> {
  const res = await fetch(`${API_BASE}/integrations/domain-ssl`);
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function probeDomainSsl(): Promise<DomainSslCheckItem[]> {
  const res = await fetch(`${API_BASE}/integrations/domain-ssl/probe`, {
    method: 'POST',
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function draftOutlookEmail(payload: {
  document_id?: number | null;
  client_id?: number | null;
  project_name?: string | null;
  recipient_email?: string | null;
  subject?: string | null;
  body?: string | null;
}): Promise<{ status: string; message: string }> {
  const res = await fetch(`${API_BASE}/integrations/outlook/draft`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export interface MessageTemplatesConfig {
  outlook_doc_subject: string;
  outlook_doc_body: string;
  outlook_general_subject: string;
  outlook_general_body: string;
  whatsapp_invoice_body: string;
  whatsapp_quote_body: string;
  whatsapp_general_body: string;
}

export async function fetchMessageTemplates(): Promise<MessageTemplatesConfig> {
  const res = await fetch(`${API_BASE}/message-templates`);
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function updateMessageTemplates(
  payload: MessageTemplatesConfig
): Promise<MessageTemplatesConfig> {
  const res = await fetch(`${API_BASE}/message-templates`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export interface CustomExtensionsConfig {
  enable_it_industry_pack: boolean;
  fiscal_year_start_month: number;
  hosting_providers: string[];
  other_income_channels?: string[];
  unbilled_ar_items?: UnbilledArItem[];
}

export async function fetchCustomExtensions(): Promise<CustomExtensionsConfig> {
  const res = await fetch(`${API_BASE}/extensions`);
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function updateCustomExtensions(
  payload: CustomExtensionsConfig
): Promise<CustomExtensionsConfig> {
  const res = await fetch(`${API_BASE}/extensions`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export interface ClientDomainSslEntry {
  id: number;
  client_id: number;
  project_name: string | null;
  item_type: string; // 'Domain' | 'SSL' | 'Domain & SSL'
  domain_name: string;
  provider: string;
  reference_link: string | null;
  expiry_date: string;
  days_remaining: number | null;
  status: string; // 'Healthy' | 'ExpiringSoon' | 'Expired'
  notes: string | null;
  created_at: string;
}

export async function fetchClientDomainSsl(
  clientId?: number
): Promise<ClientDomainSslEntry[]> {
  const qs = clientId ? `?client_id=${clientId}` : '';
  const res = await fetch(`${API_BASE}/domain-ssl${qs}`);
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function createClientDomainSsl(payload: {
  client_id: number;
  project_name?: string | null;
  item_type: string;
  domain_name: string;
  provider: string;
  reference_link?: string | null;
  expiry_date: string;
  notes?: string | null;
}): Promise<ClientDomainSslEntry> {
  const res = await fetch(`${API_BASE}/domain-ssl`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function updateClientDomainSsl(
  id: number,
  payload: {
    client_id: number;
    project_name?: string | null;
    item_type: string;
    domain_name: string;
    provider: string;
    reference_link?: string | null;
    expiry_date: string;
    notes?: string | null;
  }
): Promise<ClientDomainSslEntry> {
  const res = await fetch(`${API_BASE}/domain-ssl/${id}`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function deleteClientDomainSsl(id: number): Promise<void> {
  const res = await fetch(`${API_BASE}/domain-ssl/${id}`, {
    method: 'DELETE',
  });
  if (!res.ok) throw new Error(await res.text());
}

export async function renewClientDomainSsl(
  id: number,
  years = 1
): Promise<ClientDomainSslEntry> {
  const res = await fetch(`${API_BASE}/domain-ssl/${id}/renew`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ years }),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function openExternalUrl(url: string): Promise<void> {
  const res = await fetch(`${API_BASE}/system/open-url`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ url }),
  });
  if (!res.ok) throw new Error(await res.text());
}

export interface VaultConfigResponse {
  vault_root: string;
  vault_root_override: string | null;
  default_vault_root: string;
  restart_required: boolean;
  copied_files: number;
}

export async function fetchVaultConfig(): Promise<VaultConfigResponse> {
  const res = await fetch(`${API_BASE}/preferences/vault`);
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function saveVaultConfig(
  vault_root_override: string | null,
  copy_existing = false
): Promise<VaultConfigResponse> {
  const res = await fetch(`${API_BASE}/preferences/vault`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ vault_root_override, copy_existing }),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}


export interface OtherIncomeEntry {
  id: number;
  income_date: string;
  channel: string;
  title: string;
  original_currency: string;
  gross_amount: string;
  platform_fee: string;
  net_original_amount: string;
  exchange_rate: string | null;
  settlement_currency: string;
  net_settled_amount: string;
  primary_currency_amount: string | null;
  reference_no: string | null;
  client_id: number | null;
  client_name: string | null;
  project_name: string | null;
  is_client_credit: boolean;
  applied_invoice_id: number | null;
  applied_invoice_number: string | null;
  applied_at: string | null;
  attachment_path: string | null;
  notes: string | null;
  created_at: string;
}

export interface UpsertOtherIncomeInput {
  income_date: string;
  channel: string;
  title: string;
  original_currency: string;
  gross_amount: string;
  platform_fee: string;
  exchange_rate?: string | null;
  settlement_currency?: string | null;
  net_settled_amount: string;
  reference_no?: string | null;
  client_id?: number | null;
  project_name?: string | null;
  is_client_credit: boolean;
  attachment_staging_token?: string | null;
  attachment_path?: string | null;
  notes?: string | null;
}

export async function fetchOtherIncome(params?: {
  clientId?: number;
  unappliedOnly?: boolean;
}): Promise<OtherIncomeEntry[]> {
  const sp = new URLSearchParams();
  if (params?.clientId !== undefined) sp.set('client_id', String(params.clientId));
  if (params?.unappliedOnly) sp.set('unapplied_only', 'true');
  const qs = sp.toString();
  const res = await fetch(`${API_BASE}/other-income${qs ? `?${qs}` : ''}`);
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function createOtherIncome(
  payload: UpsertOtherIncomeInput,
): Promise<OtherIncomeEntry> {
  const res = await fetch(`${API_BASE}/other-income`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function updateOtherIncome(
  id: number,
  payload: UpsertOtherIncomeInput,
): Promise<OtherIncomeEntry> {
  const res = await fetch(`${API_BASE}/other-income/${id}`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function deleteOtherIncome(id: number): Promise<void> {
  const res = await fetch(`${API_BASE}/other-income/${id}`, {
    method: 'DELETE',
  });
  if (!res.ok) throw new Error(await res.text());
}

export async function applyOtherIncomeCreditsToInvoice(
  invoiceId: number,
  creditIds: number[],
): Promise<Document> {
  const res = await fetch(`${API_BASE}/documents/${invoiceId}/apply-credits`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ credit_ids: creditIds }),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}
