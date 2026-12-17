import React, { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import {
  Check,
  Copy,
  Download,
  ExternalLink,
  Eye,
  FileSpreadsheet,
  FileText,
  FolderOpen,
  Mail,
  MessageCircle,
  Save,
  Upload,
  X,
} from 'lucide-react';
import {
  CompiledDocumentArtifact,
  DocumentTemplate,
  fetchMessageTemplates,
  fetchPortableLibreOfficeStatus,
  getLocalFileViewUrl,
  MessageTemplatesConfig,
  openLocalFile,
  PdfConverterDiagnostics,
  PortableLibreOfficeSetupStatus,
  previewTemplateById,
  setDefaultTemplate,
  startPortableLibreOfficeSetup,
  updateMessageTemplates,
  uploadTemplate,
} from '../services/api';
import { ActionTooltip, FilterTabs } from '../components/ui';

interface TemplatesEngineViewProps {
  templates: DocumentTemplate[];
  pdfDiag: PdfConverterDiagnostics | null;
  compiledArtifact: CompiledDocumentArtifact | null;
  onTestGenerate: (docType: 'Invoice' | 'Quotation' | 'Receipt') => void;
  onRefreshTemplates?: () => Promise<void> | void;
  onRefreshPdfDiag?: () => Promise<void> | void;
  onToast?: (msg: string) => void;
}

const PLACEHOLDER_CHEAT_SHEET = [
  '{{CompanyName}}',
  '{{CompanyNameTC}}',
  '{{CompanyBR}}',
  '{{CustomerNo}}',
  '{{ClientName}}',
  '{{ClientContact}}',
  '{{ClientAddress}}',
  '{{DocNumber}}',
  '{{IssueDate}}',
  '{{DueDate}}',
  '{{ItemTable}}',
  '{{Subtotal}}',
  '{{Discount}}',
  '{{GrandTotal}}',
  '{{BankName}}',
  '{{BankAccountNo}}',
  '{{FpsId}}',
];

const MSG_TEMPLATE_TAGS = [
  '{{CompanyName}}',
  '{{CompanyNameTC}}',
  '{{ClientName}}',
  '{{ContactName}}',
  '{{ProjectName}}',
  '{{DocType}}',
  '{{DocNumber}}',
  '{{Currency}}',
  '{{Amount}}',
  '{{Reference}}',
];

function arrayBufferToBase64(buffer: ArrayBuffer): string {
  const bytes = new Uint8Array(buffer);
  let binary = '';
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunk));
  }
  return btoa(binary);
}

export function TemplatesEngineView({
  templates,
  pdfDiag,
  compiledArtifact,
  onTestGenerate,
  onRefreshTemplates,
  onRefreshPdfDiag,
  onToast,
}: TemplatesEngineViewProps) {
  const { t } = useTranslation('templates');

  const [uploadName, setUploadName] = useState('');
  const [uploadDocType, setUploadDocType] = useState<'Invoice' | 'Quotation' | 'Receipt'>('Invoice');
  const [uploadLang, setUploadLang] = useState<'en' | 'zh-HK'>('en');
  const [uploadFile, setUploadFile] = useState<File | null>(null);
  const [uploading, setUploading] = useState(false);
  const [copiedTag, setCopiedTag] = useState<string | null>(null);
  const [showTechDetails, setShowTechDetails] = useState(false);
  const [previewLoadingId, setPreviewLoadingId] = useState<number | null>(null);
  const [previewArtifact, setPreviewArtifact] = useState<CompiledDocumentArtifact | null>(null);
  const [msgTemplates, setMsgTemplates] = useState<MessageTemplatesConfig | null>(null);
  const [savingMsgTpl, setSavingMsgTpl] = useState(false);
  const [activeTab, setActiveTab] = useState<'all' | 'documents' | 'messages'>('all');
  const [loStatus, setLoStatus] = useState<PortableLibreOfficeSetupStatus | null>(null);
  const [startingLoSetup, setStartingLoSetup] = useState(false);

  const isLoSetupActive =
    loStatus?.state === 'downloading' ||
    loStatus?.state === 'extracting' ||
    loStatus?.state === 'installer_wizard';

  useEffect(() => {
    fetchMessageTemplates()
      .then(setMsgTemplates)
      .catch(() => {});
    fetchPortableLibreOfficeStatus()
      .then(setLoStatus)
      .catch(() => {});
  }, []);

  useEffect(() => {
    if (!isLoSetupActive) return;
    const timer = window.setInterval(() => {
      void (async () => {
        try {
          const next = await fetchPortableLibreOfficeStatus();
          setLoStatus(next);
          if (next.state === 'completed') {
            await onRefreshPdfDiag?.();
            onToast?.(t('portableLoReadyToast'));
          } else if (next.state === 'failed' && next.error) {
            onToast?.(next.error);
          }
        } catch {
          // Ignore transient poll errors
        }
      })();
    }, 1200);
    return () => window.clearInterval(timer);
  }, [isLoSetupActive, onRefreshPdfDiag, onToast, t]);

  async function handleStartPortableLoSetup() {
    setStartingLoSetup(true);
    setShowTechDetails(true);
    try {
      const next = await startPortableLibreOfficeSetup();
      setLoStatus(next);
      if (next.state === 'completed') {
        await onRefreshPdfDiag?.();
        onToast?.(t('portableLoReadyToast'));
      }
    } catch (err) {
      onToast?.(err instanceof Error ? err.message : String(err));
    } finally {
      setStartingLoSetup(false);
    }
  }

  async function handleSaveMessageTemplates(e: React.FormEvent) {
    e.preventDefault();
    if (!msgTemplates) return;
    setSavingMsgTpl(true);
    try {
      const saved = await updateMessageTemplates(msgTemplates);
      setMsgTemplates(saved);
      onToast?.(t('msgTplSavedToast'));
    } catch (err) {
      onToast?.(err instanceof Error ? err.message : String(err));
    } finally {
      setSavingMsgTpl(false);
    }
  }

  async function handleUpload(e: React.FormEvent) {
    e.preventDefault();
    if (!uploadName.trim()) {
      onToast?.(t('common:validation.fieldRequired', { field: t('uploadNameLabel') }));
      return;
    }
    if (!uploadFile) {
      onToast?.(t('common:validation.fileRequired'));
      return;
    }
    setUploading(true);
    try {
      const buf = await uploadFile.arrayBuffer();
      const b64 = arrayBufferToBase64(buf);
      await uploadTemplate({
        template_name: uploadName.trim(),
        doc_type: uploadDocType,
        language: uploadLang,
        file_name: uploadFile.name,
        content_base64: b64,
      });
      setUploadName('');
      setUploadFile(null);
      onToast?.(t('uploadedToast'));
      await onRefreshTemplates?.();
    } catch (err) {
      onToast?.(err instanceof Error ? err.message : String(err));
    } finally {
      setUploading(false);
    }
  }

  async function handleSetDefault(id: number) {
    try {
      await setDefaultTemplate(id);
      onToast?.(t('defaultSetToast'));
      await onRefreshTemplates?.();
    } catch (err) {
      onToast?.(err instanceof Error ? err.message : String(err));
    }
  }

  async function handlePreviewTemplate(tpl: DocumentTemplate) {
    setPreviewLoadingId(tpl.id);
    try {
      const artifact = await previewTemplateById(tpl.id);
      setPreviewArtifact(artifact);
    } catch (err) {
      onToast?.(err instanceof Error ? err.message : String(err));
    } finally {
      setPreviewLoadingId(null);
    }
  }

  async function handleOpenFile(path: string, revealInFolder = false) {
    try {
      await openLocalFile(path, revealInFolder);
      if (!revealInFolder) {
        onToast?.(t('openedWordToast'));
      }
    } catch (err) {
      onToast?.(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleCopyTag(tag: string) {
    try {
      await navigator.clipboard?.writeText(tag);
    } catch {
      // Clipboard may be unavailable in headless environments
    }
    setCopiedTag(tag);
    onToast?.(t('copiedToast', { tag }));
    setTimeout(() => setCopiedTag((prev) => (prev === tag ? null : prev)), 1500);
  }

  const activeArtifact = previewArtifact ?? compiledArtifact;

  return (
    <div className="mx-auto max-w-6xl space-y-5" data-testid="templates-view">
      {/* Page Header & Tab Bar (matching Settings layout) */}
      <div className="flex flex-wrap items-center justify-between gap-4 border-b border-slate-200 pb-4">
        <div>
          <h2 className="text-lg font-semibold text-slate-900" data-testid="phase2-heading">
            {t('phase2Title')}
          </h2>
          <p className="text-xs text-slate-500">{t('phase2Desc')}</p>
        </div>

        <FilterTabs
          activeTab={activeTab}
          onChange={(id) => setActiveTab(id as 'all' | 'documents' | 'messages')}
          tabs={[
            { id: 'all', label: t('tabAll') },
            { id: 'documents', label: t('tabDocuments'), count: templates.length },
            { id: 'messages', label: t('tabMessages') },
          ]}
        />
      </div>

      {(activeTab === 'all' || activeTab === 'documents') && (
        <>
          {/* Document Templates Inventory */}
          <section
            className="rounded-lg border border-slate-200/80 bg-white p-5 shadow-sm"
            data-testid="phase2-section"
          >
            <div className="flex flex-col justify-between gap-3 border-b border-slate-200 pb-3 sm:flex-row sm:items-center">
              <div className="flex items-center gap-2">
                <FileText className="h-4 w-4 text-blue-600" />
                <div>
                  <h3 className="text-sm font-semibold text-slate-900">
                    {t('templateInventoryHeading')}
                  </h3>
                  <p className="text-xs text-slate-500">{t('testGenHeading')}</p>
                </div>
              </div>
              <div className="flex flex-wrap items-center gap-2">
                <ActionTooltip content={t('tooltipPreviewSample', { docType: 'Invoice' })} align="right">
                  <button
                    type="button"
                    data-testid="test-gen-invoice-btn"
                    onClick={() => onTestGenerate('Invoice')}
                    className="inline-flex items-center gap-1.5 rounded-md bg-blue-600 px-3 py-1.5 text-xs font-medium text-white shadow-sm hover:bg-blue-700"
                  >
                    <Eye className="h-3.5 w-3.5" />
                    <span>{t('testGenInvoiceBtn')}</span>
                  </button>
                </ActionTooltip>
                <ActionTooltip content={t('tooltipPreviewSample', { docType: 'Quotation' })} align="right">
                  <button
                    type="button"
                    data-testid="test-gen-quote-btn"
                    onClick={() => onTestGenerate('Quotation')}
                    className="inline-flex items-center gap-1.5 rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-800 hover:bg-slate-50"
                  >
                    <Eye className="h-3.5 w-3.5 text-blue-600" />
                    <span>{t('testGenQuoteBtn')}</span>
                  </button>
                </ActionTooltip>
                <ActionTooltip content={t('tooltipPreviewSample', { docType: 'Receipt' })} align="right">
                  <button
                    type="button"
                    data-testid="test-gen-receipt-btn"
                    onClick={() => onTestGenerate('Receipt')}
                    className="inline-flex items-center gap-1.5 rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-800 hover:bg-slate-50"
                  >
                    <Eye className="h-3.5 w-3.5 text-blue-600" />
                    <span>{t('testGenReceiptBtn')}</span>
                  </button>
                </ActionTooltip>
              </div>
            </div>

            <div className="mt-4 overflow-x-auto rounded-lg border border-slate-200">
            <table className="w-full border-collapse text-left text-xs" data-testid="templates-table">
              <thead>
                <tr className="border-b border-slate-200 bg-slate-50/80 text-slate-600">
                  <th className="px-3.5 py-2.5 font-medium">{t('colTemplateName')}</th>
                  <th className="px-3.5 py-2.5 font-medium">{t('colDocType')}</th>
                  <th className="px-3.5 py-2.5 font-medium">{t('colLang')}</th>
                  <th className="px-3.5 py-2.5 font-medium">{t('colDefault')}</th>
                  <th className="px-3.5 py-2.5 text-right font-medium">{t('colActions')}</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-200 bg-white">
                {templates.map((tpl) => (
                  <tr
                    key={tpl.id}
                    data-testid={`template-row-${tpl.file_name}`}
                    className="hover:bg-blue-50/40"
                  >
                    <td className="px-3.5 py-3">
                      <div className="font-semibold text-slate-900">{tpl.template_name}</div>
                      <div className="mt-0.5 flex items-center gap-2 font-mono text-[11px] text-slate-500">
                        <span>{tpl.file_name}</span>
                        <span>•</span>
                        <span>{t('variablesCount', { count: tpl.placeholders.length })}</span>
                      </div>
                      <span className="sr-only">{tpl.placeholders.join(', ')}</span>
                    </td>
                    <td className="px-3.5 py-3">
                      <span className="inline-flex items-center rounded-md border border-slate-200 bg-slate-50 px-2 py-0.5 font-medium text-slate-800">
                        {tpl.doc_type}
                      </span>
                    </td>
                    <td className="px-3.5 py-3 text-slate-700">
                      <span className="sr-only">{tpl.language}</span>
                      {t(tpl.language)}
                    </td>
                    <td className="px-3.5 py-3">
                      <span
                        className={`inline-flex items-center rounded-md border px-2 py-0.5 text-xs font-medium ${
                          tpl.is_default
                            ? 'border-blue-200 bg-blue-50 text-blue-700'
                            : 'border-slate-200 bg-slate-100 text-slate-600'
                        }`}
                      >
                        {tpl.is_default ? t('badgeDefault') : t('badgeStarter')}
                      </span>
                    </td>
                    <td className="px-3.5 py-3 text-right">
                      <div className="inline-flex flex-wrap items-center justify-end gap-1.5">
                        <ActionTooltip content={t('tooltipPreviewTpl')} align="right">
                          <button
                            type="button"
                            data-testid={`preview-tpl-${tpl.id}`}
                            disabled={previewLoadingId === tpl.id}
                            onClick={() => handlePreviewTemplate(tpl)}
                            className="inline-flex items-center gap-1 rounded-md border border-blue-200 bg-blue-50 px-2.5 py-1 text-xs font-medium text-blue-700 hover:bg-blue-100 disabled:opacity-50"
                          >
                            <Eye className="h-3.5 w-3.5" />
                            <span>
                              {previewLoadingId === tpl.id ? '...' : t('previewPdfBtn')}
                            </span>
                          </button>
                        </ActionTooltip>
                        <ActionTooltip content={t('tooltipOpenWordTpl')} align="right">
                          <button
                            type="button"
                            data-testid={`open-word-tpl-${tpl.id}`}
                            onClick={() => handleOpenFile(tpl.file_path, false)}
                            className="inline-flex items-center gap-1 rounded-md border border-slate-300 bg-white px-2.5 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50"
                          >
                            <FileText className="h-3.5 w-3.5 text-blue-600" />
                            <span>{t('openWordBtn')}</span>
                          </button>
                        </ActionTooltip>
                        <ActionTooltip content={t('tooltipOpenFolderTpl')} align="right">
                          <button
                            type="button"
                            onClick={() => handleOpenFile(tpl.file_path, true)}
                            className="inline-flex items-center rounded-md border border-slate-200 bg-white p-1 text-slate-500 hover:bg-slate-50 hover:text-slate-800"
                          >
                            <FolderOpen className="h-3.5 w-3.5" />
                          </button>
                        </ActionTooltip>
                        {!tpl.is_default && (
                          <ActionTooltip
                            content={t('tooltipSetDefaultTpl', { docType: tpl.doc_type })}
                            align="right"
                          >
                            <button
                              type="button"
                              data-testid={`set-default-tpl-${tpl.id}`}
                              onClick={() => handleSetDefault(tpl.id)}
                              className="rounded-md border border-slate-300 bg-white px-2.5 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50"
                            >
                              {t('setDefaultBtn')}
                            </button>
                          </ActionTooltip>
                        )}
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          {/* Compiled Artifact Action Card */}
        {compiledArtifact && (
          <div
            className="mt-5 rounded-lg border border-blue-200 border-l-4 border-l-blue-600 bg-blue-50/40 p-4"
            data-testid="compiled-artifact-card"
          >
            <div className="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
              <div>
                <div className="text-xs font-semibold text-slate-900">
                  {t('compiledResultHeading')}
                </div>
                <div className="mt-1 flex flex-wrap items-center gap-4 text-xs text-slate-600">
                  <span>
                    {t('compiledDocNoLabel')}:{' '}
                    <strong className="font-mono text-slate-900" data-testid="compiled-doc-number">
                      {compiledArtifact.doc_number}
                    </strong>
                  </span>
                  <span>
                    {t('compiledTemplateLabel')}:{' '}
                    <strong className="text-slate-900" data-testid="compiled-template-name">
                      {compiledArtifact.template_name}
                    </strong>
                  </span>
                  <span className="sr-only" data-testid="compiled-tier-used">
                    {compiledArtifact.converter_tier_used}
                  </span>
                  <span className="sr-only" data-testid="compiled-docx-path">
                    {compiledArtifact.docx_path} ({compiledArtifact.docx_size_bytes} {t('bytesUnit')})
                  </span>
                  <span className="sr-only" data-testid="compiled-pdf-path">
                    {compiledArtifact.pdf_path} ({compiledArtifact.pdf_size_bytes} {t('bytesUnit')})
                  </span>
                </div>
              </div>
              <div className="flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  data-testid="open-pdf-preview-modal-btn"
                  onClick={() => setPreviewArtifact(compiledArtifact)}
                  className="inline-flex items-center gap-1.5 rounded-md bg-blue-600 px-3 py-1.5 text-xs font-medium text-white shadow-sm hover:bg-blue-700"
                >
                  <Eye className="h-3.5 w-3.5" />
                  <span>{t('previewPdfBtn')}</span>
                </button>
                <button
                  type="button"
                  onClick={() => handleOpenFile(compiledArtifact.docx_path, false)}
                  className="inline-flex items-center gap-1.5 rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50"
                >
                  <FileText className="h-3.5 w-3.5 text-blue-600" />
                  <span>{t('openWordBtn')}</span>
                </button>
                <button
                  type="button"
                  onClick={() => handleOpenFile(compiledArtifact.pdf_path, true)}
                  className="inline-flex items-center gap-1.5 rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50"
                >
                  <FolderOpen className="h-3.5 w-3.5 text-slate-600" />
                  <span>{t('openFolderBtn')}</span>
                </button>
              </div>
            </div>
          </div>
        )}
      </section>

      {/* Upload Custom Template & Engine Diagnostics */}
      <section className="rounded-lg border border-slate-200/80 bg-white p-5 shadow-sm">
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-200 pb-3">
          <div className="flex items-center gap-2">
            <Upload className="h-4 w-4 text-blue-600" />
            <div>
              <h3 className="text-sm font-semibold text-slate-900">{t('uploadHeading')}</h3>
              <p className="text-xs text-slate-500">{t('uploadDesc')}</p>
            </div>
          </div>
          <span className="text-[11px] text-slate-500">{t('common:validation.requiredHint')}</span>
        </div>
        <form onSubmit={handleUpload} className="mt-4 grid grid-cols-1 gap-3 sm:grid-cols-5">
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('uploadNameLabel')}
                <span className="ml-0.5 text-rose-600">*</span>
              </label>
              <input
                type="text"
                required
                data-testid="upload-template-name-input"
                placeholder={t('uploadNameLabel')}
                value={uploadName}
                onChange={(e) => setUploadName(e.target.value)}
                className="w-full rounded-md border border-slate-300 px-3 py-1.5 text-xs text-slate-900 focus:border-blue-500 focus:outline-none"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('uploadDocTypeLabel')}
                <span className="ml-0.5 text-rose-600">*</span>
              </label>
              <select
                data-testid="upload-template-doctype-select"
                value={uploadDocType}
                onChange={(e) =>
                  setUploadDocType(e.target.value as 'Invoice' | 'Quotation' | 'Receipt')
                }
                className="w-full rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs text-slate-900 focus:border-blue-500 focus:outline-none"
              >
                <option value="Invoice">Invoice</option>
                <option value="Quotation">Quotation</option>
                <option value="Receipt">Receipt</option>
              </select>
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('uploadLangLabel')}
                <span className="ml-0.5 text-rose-600">*</span>
              </label>
              <select
                data-testid="upload-template-lang-select"
                value={uploadLang}
                onChange={(e) => setUploadLang(e.target.value as 'en' | 'zh-HK')}
                className="w-full rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs text-slate-900 focus:border-blue-500 focus:outline-none"
              >
                <option value="en">en</option>
                <option value="zh-HK">zh-HK</option>
              </select>
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                {t('uploadFileLabel')}
                <span className="ml-0.5 text-rose-600">*</span>
              </label>
              <input
                type="file"
                accept=".docx,.dotx"
                required
                data-testid="template-file-input"
                onChange={(e) => setUploadFile(e.target.files?.[0] ?? null)}
                className="w-full rounded-md border border-slate-300 bg-white px-2 py-1 text-xs text-slate-700"
              />
            </div>
            <div className="flex items-end">
              <ActionTooltip content={t('tooltipUploadTpl')} align="right" side="top" className="w-full">
                <button
                  type="submit"
                  disabled={uploading}
                  data-testid="upload-template-submit-btn"
                  className="inline-flex w-full items-center justify-center gap-1.5 rounded-md bg-blue-600 px-3 py-1.5 text-xs font-medium text-white shadow-sm hover:bg-blue-700 disabled:opacity-50"
                >
                  <Upload className="h-3.5 w-3.5" />
                  {t('uploadSubmitBtn')}
                </button>
              </ActionTooltip>
            </div>
          </form>

          <div className="mt-5 flex flex-wrap items-center justify-between gap-3 border-t border-slate-200 pt-4">
            <div className="flex flex-wrap items-center gap-2.5">
              {pdfDiag && (
                <div className="inline-flex items-center gap-2 rounded-md border border-emerald-200 bg-emerald-50/70 px-3 py-1.5 text-xs font-medium text-emerald-900">
                  <span className="h-2 w-2 rounded-full bg-emerald-600" />
                  <span>{t('activeConverterLabel')}:</span>
                  <span className="font-semibold">{pdfDiag.selected_tier_name}</span>
                  <span className="sr-only" data-testid="selected-pdf-tier">
                    {pdfDiag.selected_tier_id}
                  </span>
                </div>
              )}
              {pdfDiag?.selected_tier_id === 'builtin_fallback' && (
                isLoSetupActive && loStatus ? (
                  <button
                    type="button"
                    disabled
                    className="inline-flex items-center gap-1.5 rounded-md border border-blue-200 bg-blue-50 px-3 py-1.5 font-mono text-xs font-medium text-blue-700 tabular-nums"
                  >
                    <Download className="h-3.5 w-3.5 animate-pulse" />
                    <span>{t('portableLoInstallingShort', { pct: loStatus.progress_pct })}</span>
                  </button>
                ) : (
                  <button
                    type="button"
                    disabled={startingLoSetup}
                    onClick={() => void handleStartPortableLoSetup()}
                    className="inline-flex items-center gap-1.5 rounded-md bg-blue-600 px-3 py-1.5 text-xs font-medium text-white shadow-sm hover:bg-blue-700 disabled:opacity-50"
                  >
                    <Download className="h-3.5 w-3.5" />
                    <span>{t('setupPortableLoBtn')}</span>
                  </button>
                )
              )}
            </div>
            <label
              data-testid="toggle-tech-details-checkbox-label"
              className="inline-flex cursor-pointer select-none items-center gap-2 rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50"
            >
              <input
                type="checkbox"
                data-testid="toggle-tech-details-checkbox"
                checked={showTechDetails}
                onChange={(e) => setShowTechDetails(e.target.checked)}
                className="h-3.5 w-3.5 rounded border-slate-300 text-blue-600 focus:ring-blue-500"
              />
              <span>{t('toggleTechDetailsBtn')}</span>
            </label>
          </div>

        {/* Collapsible Variable Tags & PDF Tier Details (kept in DOM for E2E test compatibility) */}
        <div className={showTechDetails ? 'mt-4 space-y-5' : 'sr-only'}>
          <div>
            <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-700">
              {t('cheatSheetHeading')}
            </h3>
            <div className="mt-2 flex flex-wrap gap-2" data-testid="placeholder-cheat-sheet">
              {PLACEHOLDER_CHEAT_SHEET.map((tag) => (
                <button
                  key={tag}
                  type="button"
                  onClick={() => handleCopyTag(tag)}
                  className="inline-flex items-center gap-1 rounded-md border border-slate-200 bg-slate-50 px-2.5 py-1 font-mono text-xs text-slate-700 hover:border-blue-300 hover:bg-blue-50 hover:text-blue-700"
                >
                  {copiedTag === tag ? (
                    <Check className="h-3 w-3 text-emerald-600" />
                  ) : (
                    <Copy className="h-3 w-3 text-slate-400" />
                  )}
                  {tag}
                </button>
              ))}
            </div>
          </div>

          {pdfDiag && (
            <div>
              <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-700">
                {t('pdfTierHeading')}
              </h3>
              <div className="mt-2 grid grid-cols-1 gap-3 sm:grid-cols-4" data-testid="pdf-tiers-grid">
                {pdfDiag.tiers.map((tier) => (
                  <div
                    key={tier.id}
                    className="rounded-md border border-slate-200 bg-slate-50 p-3"
                    data-testid={`pdf-tier-${tier.tier}`}
                  >
                    <div className="flex items-center justify-between">
                      <span className="font-mono text-xs font-semibold text-slate-800">{tier.id}</span>
                      <span className="inline-flex items-center gap-1 rounded-md border border-slate-200 bg-white px-2 py-0.5 text-xs font-medium text-slate-700">
                        <span
                          className={`h-1.5 w-1.5 rounded-full ${
                            tier.available ? 'bg-emerald-600' : 'bg-slate-400'
                          }`}
                        />
                        {tier.available ? t('tierAvailable') : t('tierNotInstalled')}
                      </span>
                    </div>
                    <div className="mt-1 text-xs font-medium text-slate-900">{tier.name}</div>
                    {tier.id === 'portable_libreoffice' && (
                      <div className="mt-2.5 space-y-2 border-t border-slate-200/80 pt-2">
                        {!tier.available && isLoSetupActive && loStatus && (
                          <div className="space-y-1.5">
                            <div className="h-1.5 w-full overflow-hidden rounded-full bg-slate-200">
                              <div
                                className="h-1.5 rounded-full bg-blue-600 transition-all"
                                style={{ width: `${loStatus.progress_pct}%` }}
                              />
                            </div>
                            <div className="font-mono text-[11px] tabular-nums text-blue-700">
                              {loStatus.state === 'downloading'
                                ? t('portableLoStateDownloading', {
                                    done: loStatus.downloaded_mb.toFixed(1),
                                    total: loStatus.total_mb.toFixed(1),
                                  })
                                : loStatus.state === 'extracting'
                                  ? t('portableLoStateExtracting')
                                  : t('portableLoStateWizard')}
                            </div>
                          </div>
                        )}
                        {!tier.available && !isLoSetupActive && (
                          <div className="space-y-1.5">
                            <div className="flex flex-wrap items-center gap-1.5">
                              <button
                                type="button"
                                data-testid="setup-portable-lo-btn"
                                disabled={startingLoSetup}
                                onClick={() => void handleStartPortableLoSetup()}
                                className="inline-flex items-center gap-1 rounded-md bg-blue-600 px-2.5 py-1 text-[11px] font-medium text-white hover:bg-blue-700 disabled:opacity-50"
                              >
                                <Download className="h-3 w-3" />
                                <span>{t('setupPortableLoCardBtn')}</span>
                              </button>
                              {loStatus?.tools_dir && (
                                <button
                                  type="button"
                                  onClick={() => void handleOpenFile(loStatus.tools_dir, true)}
                                  className="inline-flex items-center gap-1 rounded-md border border-slate-300 bg-white px-2 py-1 text-[11px] font-medium text-slate-700 hover:bg-slate-100"
                                >
                                  <FolderOpen className="h-3 w-3" />
                                  <span>{t('openPortableToolsFolderBtn')}</span>
                                </button>
                              )}
                            </div>
                            {loStatus?.error && (
                              <p className="text-[11px] text-rose-600">{loStatus.error}</p>
                            )}
                          </div>
                        )}
                        {tier.available && loStatus?.target_dir && (
                          <button
                            type="button"
                            onClick={() => void handleOpenFile(loStatus.target_dir, true)}
                            className="inline-flex items-center gap-1 text-[11px] font-medium text-blue-600 hover:text-blue-700 hover:underline"
                          >
                            <FolderOpen className="h-3 w-3" />
                            <span>{t('openFolderBtn')}</span>
                          </button>
                        )}
                      </div>
                    )}
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>
      </section>
      </>
      )}

      {/* Outlook Email & WhatsApp Message Templates Inline Editor */}
      {(activeTab === 'all' || activeTab === 'messages') && msgTemplates && (
        <section className="rounded-lg border border-slate-200/80 bg-white p-5 shadow-sm space-y-5">
          <div className="flex flex-col md:flex-row md:items-center md:justify-between gap-3 border-b border-slate-200 pb-3">
            <div className="flex items-center gap-2">
              <Mail className="h-4 w-4 text-blue-600" />
              <div>
                <h2 className="text-sm font-semibold text-slate-900">{t('msgTplHeading')}</h2>
                <p className="text-xs text-slate-500">{t('msgTplDesc')}</p>
              </div>
            </div>
            <button
              type="button"
              onClick={handleSaveMessageTemplates}
              disabled={savingMsgTpl}
              className="inline-flex items-center gap-1.5 rounded-md bg-blue-600 px-3.5 py-1.5 text-xs font-semibold text-white shadow-sm hover:bg-blue-700 disabled:opacity-50"
            >
              <Save className="h-3.5 w-3.5" />
              <span>{savingMsgTpl ? t('msgTplSaving') : t('msgTplSaveBtn')}</span>
            </button>
          </div>

          <div className="flex flex-wrap gap-1.5">
            {MSG_TEMPLATE_TAGS.map((tag) => (
              <button
                key={tag}
                type="button"
                onClick={() => handleCopyTag(tag)}
                className="inline-flex items-center gap-1 rounded border border-slate-200 bg-slate-50 px-2 py-0.5 font-mono text-[11px] text-slate-700 hover:border-blue-300 hover:bg-blue-50 hover:text-blue-700"
              >
                {copiedTag === tag ? (
                  <Check className="h-3 w-3 text-emerald-600" />
                ) : (
                  <Copy className="h-3 w-3 text-slate-400" />
                )}
                {tag}
              </button>
            ))}
          </div>

          <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
            {/* Outlook With Document */}
            <div className="rounded-lg border border-slate-200 bg-slate-50/50 p-4 space-y-3">
              <div className="flex items-center gap-2 text-xs font-semibold text-slate-900">
                <Mail className="h-4 w-4 text-blue-600" />
                <span>{t('msgTplOutlookDocTitle')}</span>
              </div>
              <div>
                <label className="block text-[11px] font-medium text-slate-600 mb-1">
                  {t('msgTplSubjectLabel')}
                </label>
                <input
                  type="text"
                  value={msgTemplates.outlook_doc_subject}
                  onChange={(e) =>
                    setMsgTemplates({ ...msgTemplates, outlook_doc_subject: e.target.value })
                  }
                  className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs text-slate-900"
                />
              </div>
              <div>
                <label className="block text-[11px] font-medium text-slate-600 mb-1">
                  {t('msgTplBodyLabel')}
                </label>
                <textarea
                  rows={5}
                  value={msgTemplates.outlook_doc_body}
                  onChange={(e) =>
                    setMsgTemplates({ ...msgTemplates, outlook_doc_body: e.target.value })
                  }
                  className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs text-slate-900"
                />
              </div>
            </div>

            {/* Outlook Generic Message */}
            <div className="rounded-lg border border-slate-200 bg-slate-50/50 p-4 space-y-3">
              <div className="flex items-center gap-2 text-xs font-semibold text-slate-900">
                <Mail className="h-4 w-4 text-blue-600" />
                <span>{t('msgTplOutlookGeneralTitle')}</span>
              </div>
              <div>
                <label className="block text-[11px] font-medium text-slate-600 mb-1">
                  {t('msgTplSubjectLabel')}
                </label>
                <input
                  type="text"
                  value={msgTemplates.outlook_general_subject}
                  onChange={(e) =>
                    setMsgTemplates({ ...msgTemplates, outlook_general_subject: e.target.value })
                  }
                  className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs text-slate-900"
                />
              </div>
              <div>
                <label className="block text-[11px] font-medium text-slate-600 mb-1">
                  {t('msgTplBodyLabel')}
                </label>
                <textarea
                  rows={5}
                  value={msgTemplates.outlook_general_body}
                  onChange={(e) =>
                    setMsgTemplates({ ...msgTemplates, outlook_general_body: e.target.value })
                  }
                  className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs text-slate-900"
                />
              </div>
            </div>
          </div>

          <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
            {/* WhatsApp Invoice */}
            <div className="rounded-lg border border-slate-200 bg-slate-50/50 p-4 space-y-2">
              <div className="flex items-center gap-2 text-xs font-semibold text-slate-900">
                <MessageCircle className="h-4 w-4 text-emerald-600" />
                <span>{t('msgTplWaInvoiceTitle')}</span>
              </div>
              <textarea
                rows={6}
                value={msgTemplates.whatsapp_invoice_body}
                onChange={(e) =>
                  setMsgTemplates({ ...msgTemplates, whatsapp_invoice_body: e.target.value })
                }
                className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs text-slate-900"
              />
            </div>

            {/* WhatsApp Quotation */}
            <div className="rounded-lg border border-slate-200 bg-slate-50/50 p-4 space-y-2">
              <div className="flex items-center gap-2 text-xs font-semibold text-slate-900">
                <MessageCircle className="h-4 w-4 text-emerald-600" />
                <span>{t('msgTplWaQuoteTitle')}</span>
              </div>
              <textarea
                rows={6}
                value={msgTemplates.whatsapp_quote_body}
                onChange={(e) =>
                  setMsgTemplates({ ...msgTemplates, whatsapp_quote_body: e.target.value })
                }
                className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs text-slate-900"
              />
            </div>

            {/* WhatsApp Generic */}
            <div className="rounded-lg border border-slate-200 bg-slate-50/50 p-4 space-y-2">
              <div className="flex items-center gap-2 text-xs font-semibold text-slate-900">
                <MessageCircle className="h-4 w-4 text-emerald-600" />
                <span>{t('msgTplWaGeneralTitle')}</span>
              </div>
              <textarea
                rows={6}
                value={msgTemplates.whatsapp_general_body}
                onChange={(e) =>
                  setMsgTemplates({ ...msgTemplates, whatsapp_general_body: e.target.value })
                }
                className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs text-slate-900"
              />
            </div>
          </div>
        </section>
      )}

      {/* In-App PDF Preview Dialog Modal */}
      {previewArtifact && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/60 p-4"
          data-testid="pdf-preview-dialog"
        >
          <div className="flex h-[88vh] w-full max-w-5xl flex-col overflow-hidden rounded-lg border border-slate-200 bg-white shadow-xl">
            <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-200 bg-slate-50 px-5 py-3">
              <div>
                <h3 className="text-sm font-semibold text-slate-900">
                  {t('previewModalTitle')} — {previewArtifact.template_name}
                </h3>
                <p className="font-mono text-xs text-slate-500">
                  {previewArtifact.doc_number} ({previewArtifact.converter_tier_used})
                </p>
              </div>
              <div className="flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  onClick={() => handleOpenFile(previewArtifact.docx_path, false)}
                  className="inline-flex items-center gap-1.5 rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-800 hover:bg-slate-100"
                >
                  <FileSpreadsheet className="h-3.5 w-3.5 text-blue-600" />
                  <span>{t('openWordBtn')} (.docx)</span>
                </button>
                <button
                  type="button"
                  onClick={() => handleOpenFile(previewArtifact.pdf_path, false)}
                  className="inline-flex items-center gap-1.5 rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-800 hover:bg-slate-100"
                >
                  <ExternalLink className="h-3.5 w-3.5 text-slate-600" />
                  <span>{t('openPdfExternalBtn')}</span>
                </button>
                <button
                  type="button"
                  onClick={() => handleOpenFile(previewArtifact.pdf_path, true)}
                  className="inline-flex items-center gap-1.5 rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-800 hover:bg-slate-100"
                >
                  <FolderOpen className="h-3.5 w-3.5 text-slate-600" />
                  <span>{t('openFolderBtn')}</span>
                </button>
                <button
                  type="button"
                  onClick={() => setPreviewArtifact(null)}
                  className="inline-flex items-center gap-1 rounded-md bg-slate-800 px-3 py-1.5 text-xs font-medium text-white hover:bg-slate-900"
                >
                  <X className="h-3.5 w-3.5" />
                  <span>{t('closePreviewBtn')}</span>
                </button>
              </div>
            </div>
            <div className="flex-1 bg-slate-100 p-3">
              <iframe
                title={previewArtifact.doc_number}
                src={getLocalFileViewUrl(previewArtifact.pdf_path)}
                className="h-full w-full rounded border border-slate-300 bg-white"
              />
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
