import React, { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Building2, DatabaseBackup, ExternalLink, FolderOpen, Github, HardDrive, Heart, History, ImagePlus, ShieldCheck, Trash2 } from 'lucide-react';
import {
  AuditLog,
  BackupSnapshot,
  createBackup,
  fetchAuditLogs,
  fetchBackups,
  fetchCompanyProfile,
  fetchPreferences,
  fetchVaultConfig,
  getCompanyLogoUrl,
  openExternalUrl,
  openLocalFile,
  pickSystemFolder,
  saveExportPreferences,
  saveVaultConfig,
  SystemStatusReport,
  updateCompanyProfile,
  uploadCompanyLogo,
  VaultConfigResponse,
} from '../services/api';
import { ActionTooltip, FilterTabs, PaymentTermSelect } from '../components/ui';
import { FRONTEND_VERSION } from '../version';

interface SettingsDiagnosticsViewProps {
  status: SystemStatusReport | null;
  quotePattern: string;
  setQuotePattern: (v: string) => void;
  invoicePattern: string;
  setInvoicePattern: (v: string) => void;
  receiptPattern: string;
  setReceiptPattern: (v: string) => void;
  resetPolicy: string;
  setResetPolicy: (v: string) => void;
  quotePreview: string;
  invoicePreview: string;
  receiptPreview: string;
  savedNotice: boolean;
  onSavePatterns: (e: React.FormEvent) => void;
  onToast?: (msg: string) => void;
}

export function SettingsDiagnosticsView({
  status,
  quotePattern,
  setQuotePattern,
  invoicePattern,
  setInvoicePattern,
  receiptPattern,
  setReceiptPattern,
  resetPolicy,
  setResetPolicy,
  quotePreview,
  invoicePreview,
  receiptPreview,
  savedNotice,
  onSavePatterns,
  onToast,
}: SettingsDiagnosticsViewProps) {
  const { t } = useTranslation('settings');

  // Company Profile state
  const [companyNameEn, setCompanyNameEn] = useState('');
  const [companyNameTc, setCompanyNameTc] = useState('');
  const [brNumber, setBrNumber] = useState('');
  const [email, setEmail] = useState('');
  const [phone, setPhone] = useState('');
  const [addressEn, setAddressEn] = useState('');
  const [addressTc, setAddressTc] = useState('');
  const [bankName, setBankName] = useState('');
  const [bankAccountNo, setBankAccountNo] = useState('');
  const [fpsId, setFpsId] = useState('');
  const [paymentInstrEn, setPaymentInstrEn] = useState('');
  const [preparedByName, setPreparedByName] = useState('');
  const [preparedByTitle, setPreparedByTitle] = useState('');
  const [preparedByPhone, setPreparedByPhone] = useState('');
  const [preparedByEmail, setPreparedByEmail] = useState('');
  const [savingCompany, setSavingCompany] = useState(false);

  // Backups & Audit Logs
  const [backups, setBackups] = useState<BackupSnapshot[]>([]);
  const [creatingBackup, setCreatingBackup] = useState(false);
  const [auditLogs, setAuditLogs] = useState<AuditLog[]>([]);

  // Document Export Path & Naming
  const [exportRootPath, setExportRootPath] = useState('');
  const [incomeRecordRootPath, setIncomeRecordRootPath] = useState('');
  const [exportFileNaming, setExportFileNaming] = useState('legacy');
  const [savingExport, setSavingExport] = useState(false);
  const [dateFormat, setDateFormat] = useState('YYYY-MM-DD');
  const [amountDecimalMode, setAmountDecimalMode] = useState('2dp');
  const [defaultCurrency, setDefaultCurrency] = useState('HKD');
  const [defaultPaymentTerm, setDefaultPaymentTerm] = useState('NET_30');
  const [activeTab, setActiveTab] = useState<'company' | 'documents' | 'storage' | 'advanced'>('company');
  const [showAdvanced, setShowAdvanced] = useState(true);
  const [logoPath, setLogoPath] = useState<string | null>(null);
  const [logoBust, setLogoBust] = useState<number>(Date.now());
  const [uploadingLogo, setUploadingLogo] = useState(false);

  // Local Vault Root Path
  const [vaultConfig, setVaultConfig] = useState<VaultConfigResponse | null>(null);
  const [vaultRootInput, setVaultRootInput] = useState('');
  const [copyExistingVault, setCopyExistingVault] = useState(true);
  const [savingVault, setSavingVault] = useState(false);
  const [vaultRestartNotice, setVaultRestartNotice] = useState(false);

  async function refreshBackupsAndLogs() {
    const [bks, logs] = await Promise.all([fetchBackups(), fetchAuditLogs(30)]);
    setBackups(bks);
    setAuditLogs(logs);
  }

  useEffect(() => {
    void (async () => {
      try {
        const [prof, prefs, vault] = await Promise.all([
          fetchCompanyProfile(),
          fetchPreferences(),
          fetchVaultConfig(),
        ]);
        setVaultConfig(vault);
        setVaultRootInput(vault.vault_root_override ?? '');
        setVaultRestartNotice(vault.restart_required);
        setCompanyNameEn(prof.company_name_en);
        setCompanyNameTc(prof.company_name_tc);
        setBrNumber(prof.br_number);
        setEmail(prof.email);
        setPhone(prof.phone);
        setAddressEn(prof.address_en);
        setAddressTc(prof.address_tc);
        setBankName(prof.bank_name);
        setBankAccountNo(prof.bank_account_no);
        setFpsId(prof.fps_id);
        setPaymentInstrEn(prof.payment_instructions_en);
        setPreparedByName(prof.prepared_by_name || '');
        setPreparedByTitle(prof.prepared_by_title || '');
        setPreparedByPhone(prof.prepared_by_phone || '');
        setPreparedByEmail(prof.prepared_by_email || '');
        setLogoPath(prof.logo_path ?? null);
        setExportRootPath(prefs.export_root_path ?? '');
        setIncomeRecordRootPath(prefs.income_record_root_path ?? '');
        setExportFileNaming(prefs.export_file_naming || 'legacy');
        setDateFormat(prefs.date_format || 'YYYY-MM-DD');
        setAmountDecimalMode(prefs.amount_decimal_mode || '2dp');
        setDefaultCurrency(prefs.default_currency || 'HKD');
        setDefaultPaymentTerm(prefs.default_payment_term || 'NET_30');
      } catch {
        // Ignore initial load failure
      }
      try {
        await refreshBackupsAndLogs();
      } catch {
        // Ignore initial load failure
      }
    })();
  }, []);

  async function handleLogoFileChange(e: React.ChangeEvent<HTMLInputElement>) {
    const file = e.target.files?.[0];
    if (!file) return;
    setUploadingLogo(true);
    try {
      const dataUrl = await new Promise<string>((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => resolve(String(reader.result || ''));
        reader.onerror = () => reject(new Error('Failed to read image'));
        reader.readAsDataURL(file);
      });
      const updated = await uploadCompanyLogo(file.name, dataUrl);
      setLogoPath(updated.logo_path ?? null);
      setLogoBust(Date.now());
      onToast?.(t('companySavedToast'));
    } catch (err) {
      onToast?.(err instanceof Error ? err.message : String(err));
    } finally {
      setUploadingLogo(false);
      e.target.value = '';
    }
  }

  async function handleClearLogo() {
    try {
      const updated = await updateCompanyProfile({
        company_name_en: companyNameEn.trim(),
        clear_logo: true,
      });
      setLogoPath(updated.logo_path ?? null);
      setLogoBust(Date.now());
      onToast?.(t('companySavedToast'));
    } catch (err) {
      onToast?.(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleSaveCompany(e: React.FormEvent) {
    e.preventDefault();
    setSavingCompany(true);
    try {
      await updateCompanyProfile({
        company_name_en: companyNameEn.trim(),
        company_name_tc: companyNameTc.trim() || null,
        br_number: brNumber.trim() || null,
        email: email.trim() || null,
        phone: phone.trim() || null,
        address_en: addressEn.trim() || null,
        address_tc: addressTc.trim() || null,
        bank_name: bankName.trim() || null,
        bank_account_no: bankAccountNo.trim() || null,
        fps_id: fpsId.trim() || null,
        payment_instructions_en: paymentInstrEn.trim() || null,
        prepared_by_name: preparedByName.trim() || null,
        prepared_by_title: preparedByTitle.trim() || null,
        prepared_by_phone: preparedByPhone.trim() || null,
        prepared_by_email: preparedByEmail.trim() || null,
      });
      onToast?.(t('companySavedToast'));
      await refreshBackupsAndLogs();
    } finally {
      setSavingCompany(false);
    }
  }

  async function handleCreateBackup() {
    setCreatingBackup(true);
    try {
      await createBackup();
      onToast?.(t('backupCreatedToast'));
      await refreshBackupsAndLogs();
    } finally {
      setCreatingBackup(false);
    }
  }

  async function handleSaveExport(e: React.FormEvent) {
    e.preventDefault();
    setSavingExport(true);
    try {
      const updated = await saveExportPreferences({
        export_root_path: exportRootPath.trim() || null,
        export_file_naming: exportFileNaming,
        income_record_root_path: incomeRecordRootPath.trim() || null,
        date_format: dateFormat,
        amount_decimal_mode: amountDecimalMode,
        default_currency: defaultCurrency.trim().toUpperCase() || 'HKD',
        default_payment_term: defaultPaymentTerm,
      });
      setExportRootPath(updated.export_root_path ?? '');
      setIncomeRecordRootPath(updated.income_record_root_path ?? '');
      setExportFileNaming(updated.export_file_naming || 'legacy');
      setDateFormat(updated.date_format || 'YYYY-MM-DD');
      setAmountDecimalMode(updated.amount_decimal_mode || '2dp');
      setDefaultCurrency(updated.default_currency || 'HKD');
      setDefaultPaymentTerm(updated.default_payment_term || 'NET_30');
      onToast?.(t('exportSavedToast'));
      await refreshBackupsAndLogs();
    } finally {
      setSavingExport(false);
    }
  }

  async function handleBrowseExportFolder() {
    try {
      const picked = await pickSystemFolder();
      if (picked) {
        setExportRootPath(picked);
      }
    } catch {
      // Ignore user cancel
    }
  }

  async function handleBrowseIncomeFolder() {
    try {
      const picked = await pickSystemFolder();
      if (picked) {
        setIncomeRecordRootPath(picked);
      }
    } catch {
      // Ignore user cancel
    }
  }

  async function handleBrowseVaultFolder() {
    try {
      const picked = await pickSystemFolder();
      if (picked) {
        setVaultRootInput(picked);
      }
    } catch {
      // Ignore user cancel
    }
  }

  async function handleSaveVault(e: React.FormEvent) {
    e.preventDefault();
    setSavingVault(true);
    try {
      const updated = await saveVaultConfig(
        vaultRootInput.trim() || null,
        copyExistingVault
      );
      setVaultConfig(updated);
      setVaultRootInput(updated.vault_root_override ?? '');
      setVaultRestartNotice(updated.restart_required);
      if (updated.copied_files > 0) {
        onToast?.(t('vaultCopiedSummary', { count: updated.copied_files }));
      } else {
        onToast?.(t('vaultRestartNotice'));
      }
    } catch (err) {
      onToast?.(err instanceof Error ? err.message : String(err));
    } finally {
      setSavingVault(false);
    }
  }

  async function handleResetVaultDefault() {
    setSavingVault(true);
    try {
      const updated = await saveVaultConfig(null, false);
      setVaultConfig(updated);
      setVaultRootInput('');
      setVaultRestartNotice(updated.restart_required);
      onToast?.(t('vaultRestartNotice'));
    } catch (err) {
      onToast?.(err instanceof Error ? err.message : String(err));
    } finally {
      setSavingVault(false);
    }
  }

  function formatBytes(bytes: number): string {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
  }

  return (
    <div className="mx-auto max-w-6xl space-y-5" data-testid="settings-view">
      {/* Page Header & Tab Bar */}
      <div className="flex flex-wrap items-center justify-between gap-4 border-b border-slate-200 pb-4">
        <div>
          <h2 className="text-lg font-semibold text-slate-900">{t('settingsPageTitle')}</h2>
          <p className="text-xs text-slate-500">{t('settingsPageSubtitle')}</p>
        </div>
        <FilterTabs
          activeTab={activeTab}
          onChange={(id) => setActiveTab(id as 'company' | 'documents' | 'storage' | 'advanced')}
          tabs={[
            { id: 'company', label: t('tabCompany') },
            { id: 'documents', label: t('tabDocuments') },
            { id: 'storage', label: t('tabStorage') },
            { id: 'advanced', label: t('tabAdvanced') },
          ]}
        />
      </div>

      {/* Document Export & Archive Folder */}
      {activeTab === 'documents' && (
      <section className="rounded-lg border border-slate-200/80 bg-white p-5 shadow-sm">
        <div className="flex items-center gap-2 border-b border-slate-200 pb-3">
          <FolderOpen className="h-4 w-4 text-blue-600" />
          <div>
            <h2 className="text-sm font-semibold text-slate-900">{t('exportTitle')}</h2>
            <p className="text-xs text-slate-500">{t('exportDesc')}</p>
          </div>
        </div>

        <form onSubmit={handleSaveExport} className="mt-4 space-y-4">
          <div>
            <label className="block text-xs font-medium text-slate-700">{t('exportRootPathLabel')}</label>
            <div className="mt-1 flex flex-col gap-2 sm:flex-row">
              <input
                type="text"
                data-testid="export-root-path-input"
                value={exportRootPath}
                onChange={(e) => setExportRootPath(e.target.value)}
                placeholder={t('exportRootPlaceholder')}
                className="flex-1 rounded-md border border-slate-300 bg-white px-3 py-1.5 font-mono text-xs text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500"
              />
              <div className="flex items-center gap-2">
                <ActionTooltip content={t('tooltipBrowseFolder')} align="right">
                  <button
                    type="button"
                    data-testid="browse-export-folder-btn"
                    onClick={handleBrowseExportFolder}
                    className="rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50"
                  >
                    {t('browseFolderBtn')}
                  </button>
                </ActionTooltip>
                {exportRootPath.trim() && (
                  <ActionTooltip content={t('tooltipOpenExportFolder')} align="right">
                    <button
                      type="button"
                      onClick={() => void openLocalFile(exportRootPath.trim(), false)}
                      className="rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50"
                    >
                      {t('openExportFolderBtn')}
                    </button>
                  </ActionTooltip>
                )}
              </div>
            </div>
            <p className="mt-1 text-[11px] text-slate-500">{t('exportFolderRuleHint')}</p>
          </div>

          <div>
            <label className="block text-xs font-medium text-slate-700">{t('incomeRootPathLabel')}</label>
            <div className="mt-1 flex flex-col gap-2 sm:flex-row">
              <input
                type="text"
                data-testid="income-root-path-input"
                value={incomeRecordRootPath}
                onChange={(e) => setIncomeRecordRootPath(e.target.value)}
                placeholder={t('incomeRootPlaceholder')}
                className="flex-1 rounded-md border border-slate-300 bg-white px-3 py-1.5 font-mono text-xs text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500"
              />
              <div className="flex items-center gap-2">
                <ActionTooltip content={t('tooltipBrowseIncomeFolder')} align="right">
                  <button
                    type="button"
                    data-testid="browse-income-folder-btn"
                    onClick={handleBrowseIncomeFolder}
                    className="rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50"
                  >
                    {t('browseFolderBtn')}
                  </button>
                </ActionTooltip>
                {incomeRecordRootPath.trim() && (
                  <ActionTooltip content={t('tooltipOpenIncomeFolder')} align="right">
                    <button
                      type="button"
                      onClick={() => void openLocalFile(incomeRecordRootPath.trim(), false)}
                      className="rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50"
                    >
                      {t('openExportFolderBtn')}
                    </button>
                  </ActionTooltip>
                )}
              </div>
            </div>
            <p className="mt-1 text-[11px] text-slate-500">{t('incomeFolderRuleHint')}</p>
          </div>

          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('exportNamingLabel')}</label>
              <select
                data-testid="export-naming-select"
                value={exportFileNaming}
                onChange={(e) => setExportFileNaming(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500"
              >
                <option value="legacy">{t('namingLegacy')}</option>
                <option value="clean">{t('namingClean')}</option>
              </select>
            </div>
            <div className="flex flex-col justify-end">
              <div className="rounded-md border border-slate-200 bg-slate-50 px-3 py-1.5 text-xs text-slate-600">
                <span className="font-medium text-slate-700">{t('exportPreviewLabel')}: </span>
                <span className="font-mono text-slate-900">
                  {exportFileNaming === 'clean'
                    ? '001.Acme_Corp\\Invoice_INV_2026-0001.pdf'
                    : '001.Acme_Corp\\Invoice_#001-Acme_Corp_INV_2026-0001.pdf'}
                </span>
              </div>
            </div>
          </div>

          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-4">
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('dateFormatLabel')}</label>
              <select
                data-testid="doc-date-format-select"
                value={dateFormat}
                onChange={(e) => setDateFormat(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 bg-white px-3 py-1.5 font-mono text-xs text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500"
              >
                <option value="YYYY-MM-DD">YYYY-MM-DD (2026-11-20)</option>
                <option value="DD-MM-YYYY">DD-MM-YYYY (20-11-2026)</option>
                <option value="DD/MM/YYYY">DD/MM/YYYY (20/11/2026)</option>
                <option value="MM/DD/YYYY">MM/DD/YYYY (11/20/2026)</option>
                <option value="DD MMM YYYY">DD MMM YYYY (20 Nov 2026)</option>
              </select>
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('amountDecimalModeLabel')}</label>
              <select
                data-testid="doc-amount-decimal-select"
                value={amountDecimalMode}
                onChange={(e) => setAmountDecimalMode(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500"
              >
                <option value="2dp">{t('amountDecimal2dp')}</option>
                <option value="trim_zero">{t('amountDecimalTrimZero')}</option>
              </select>
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('primaryCurrencyLabel')}</label>
              <input
                type="text"
                maxLength={8}
                data-testid="primary-currency-input"
                value={defaultCurrency}
                onChange={(e) => setDefaultCurrency(e.target.value.toUpperCase())}
                placeholder="HKD"
                className="mt-1 w-full rounded-md border border-slate-300 bg-white px-3 py-1.5 font-mono text-xs uppercase text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('defaultPaymentTermLabel')}</label>
              <div className="mt-1">
                <PaymentTermSelect
                  value={defaultPaymentTerm}
                  onChange={setDefaultPaymentTerm}
                  testId="default-payment-term-select"
                />
              </div>
            </div>
          </div>

          <div>
            <ActionTooltip content={t('tooltipSaveExport')} align="left" side="top">
              <button
                type="submit"
                disabled={savingExport}
                data-testid="save-export-btn"
                className="rounded-md bg-blue-600 px-4 py-1.5 text-xs font-medium text-white shadow-sm hover:bg-blue-700 disabled:opacity-50"
              >
                {t('saveExportBtn')}
              </button>
            </ActionTooltip>
          </div>
        </form>
      </section>
      )}

      {/* Local Vault Root Folder (data\vault) */}
      {activeTab === 'storage' && (
      <section className="rounded-lg border border-slate-200/80 bg-white p-5 shadow-sm">
        <div className="flex items-center gap-2">
          <HardDrive className="h-4 w-4 text-blue-600" />
          <h3 className="text-sm font-semibold text-slate-900">{t('vaultTitle')}</h3>
        </div>
        <p className="mt-1 text-xs text-slate-500">{t('vaultDesc')}</p>

        {vaultConfig && (
          <div className="mt-3 rounded-md border border-slate-200 bg-slate-50 px-3 py-2 text-xs text-slate-700">
            <span className="font-medium text-slate-600">{t('vaultActivePathLabel')}: </span>
            <span className="font-mono text-slate-900 break-all">{vaultConfig.vault_root}</span>
          </div>
        )}

        {vaultRestartNotice && (
          <div className="mt-3 rounded-md border border-amber-300 bg-amber-50 px-3 py-2 text-xs font-medium text-amber-800">
            {t('vaultRestartNotice')}
          </div>
        )}

        <form onSubmit={handleSaveVault} className="mt-4 space-y-4">
          <div>
            <label className="block text-xs font-medium text-slate-700">
              {t('vaultRootPathLabel')}
            </label>
            <div className="mt-1 flex gap-2">
              <input
                type="text"
                value={vaultRootInput}
                onChange={(e) => setVaultRootInput(e.target.value)}
                data-testid="vault-root-path-input"
                placeholder={t('vaultRootPlaceholder', {
                  defaultPath: vaultConfig?.default_vault_root ?? './data/vault',
                })}
                className="w-full rounded-md border border-slate-300 bg-white px-3 py-1.5 font-mono text-xs text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500"
              />
              <ActionTooltip content={t('tooltipBrowseVaultFolder')} align="right" side="top">
                <button
                  type="button"
                  onClick={handleBrowseVaultFolder}
                  data-testid="browse-vault-folder-btn"
                  className="inline-flex shrink-0 items-center gap-1.5 rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50"
                >
                  <FolderOpen className="h-3.5 w-3.5 text-slate-500" />
                  {t('browseFolderBtn')}
                </button>
              </ActionTooltip>
              {vaultConfig?.vault_root && (
                <ActionTooltip content={t('tooltipOpenVaultFolder')} align="right" side="top">
                  <button
                    type="button"
                    onClick={() => openLocalFile(vaultConfig.vault_root)}
                    data-testid="open-vault-folder-btn"
                    className="inline-flex shrink-0 items-center gap-1.5 rounded-md border border-slate-300 bg-slate-50 px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-100"
                  >
                    {t('openExportFolderBtn')}
                  </button>
                </ActionTooltip>
              )}
            </div>
          </div>

          <label className="flex items-center gap-2 text-xs text-slate-700">
            <input
              type="checkbox"
              checked={copyExistingVault}
              onChange={(e) => setCopyExistingVault(e.target.checked)}
              className="h-3.5 w-3.5 rounded border-slate-300 text-blue-600 focus:ring-blue-500"
            />
            <span>{t('vaultCopyExistingLabel')}</span>
          </label>

          <div className="flex items-center gap-2">
            <button
              type="submit"
              disabled={savingVault}
              data-testid="save-vault-btn"
              className="rounded-md bg-blue-600 px-4 py-1.5 text-xs font-medium text-white shadow-sm hover:bg-blue-700 disabled:opacity-50"
            >
              {t('vaultSaveBtn')}
            </button>
            {vaultConfig?.vault_root_override && (
              <button
                type="button"
                disabled={savingVault}
                onClick={handleResetVaultDefault}
                data-testid="reset-vault-btn"
                className="rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 disabled:opacity-50"
              >
                {t('vaultResetDefaultBtn')}
              </button>
            )}
          </div>
        </form>
      </section>
      )}

      {/* Numbering Pattern Engine */}
      {activeTab === 'documents' && (
      <section className="rounded-lg border border-slate-200/80 bg-white p-5 shadow-sm">
        <h3 className="text-sm font-semibold text-slate-900">{t('numberingTitle')}</h3>
        <form onSubmit={onSavePatterns} className="mt-4 space-y-4">
          <div className="grid grid-cols-1 gap-4 sm:grid-cols-4">
            <div>
              <label className="block text-xs font-medium text-slate-700">
                {t('quotePatternLabel')}
                <span className="ml-0.5 text-rose-600">*</span>
              </label>
              <input
                type="text"
                required
                data-testid="quote-pattern-input"
                value={quotePattern}
                onChange={(e) => setQuotePattern(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 bg-white px-3 py-1.5 font-mono text-xs text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500"
              />
              <div className="mt-1 text-xs text-slate-500">
                {t('livePreviewLabel')}:{' '}
                <span className="font-mono font-semibold tabular-nums text-slate-900" data-testid="quote-preview-badge">
                  {quotePreview}
                </span>
              </div>
            </div>

            <div>
              <label className="block text-xs font-medium text-slate-700">
                {t('invoicePatternLabel')}
                <span className="ml-0.5 text-rose-600">*</span>
              </label>
              <input
                type="text"
                required
                data-testid="invoice-pattern-input"
                value={invoicePattern}
                onChange={(e) => setInvoicePattern(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 bg-white px-3 py-1.5 font-mono text-xs text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500"
              />
              <div className="mt-1 text-xs text-slate-500">
                {t('livePreviewLabel')}:{' '}
                <span className="font-mono font-semibold tabular-nums text-slate-900" data-testid="invoice-preview-badge">
                  {invoicePreview}
                </span>
              </div>
            </div>

            <div>
              <label className="block text-xs font-medium text-slate-700">
                {t('receiptPatternLabel')}
                <span className="ml-0.5 text-rose-600">*</span>
              </label>
              <input
                type="text"
                required
                data-testid="receipt-pattern-input"
                value={receiptPattern}
                onChange={(e) => setReceiptPattern(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 bg-white px-3 py-1.5 font-mono text-xs text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500"
              />
              <div className="mt-1 text-xs text-slate-500">
                {t('livePreviewLabel')}:{' '}
                <span className="font-mono font-semibold tabular-nums text-slate-900" data-testid="receipt-preview-badge">
                  {receiptPreview}
                </span>
              </div>
            </div>

            <div>
              <label className="block text-xs font-medium text-slate-700">
                {t('resetPolicyLabel')}
                <span className="ml-0.5 text-rose-600">*</span>
              </label>
              <select
                data-testid="reset-policy-select"
                value={resetPolicy}
                onChange={(e) => setResetPolicy(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs text-slate-900 focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500"
              >
                <option value="Yearly">{t('policyYearly')}</option>
                <option value="Monthly">{t('policyMonthly')}</option>
                <option value="Never">{t('policyNever')}</option>
              </select>
            </div>
          </div>

          <div className="flex items-center gap-3">
            <ActionTooltip content={t('tooltipSavePatterns')} align="left" side="top">
              <button
                type="submit"
                data-testid="save-patterns-btn"
                className="rounded-md bg-blue-600 px-4 py-1.5 text-xs font-medium text-white shadow-sm hover:bg-blue-700"
              >
                {t('savePatternsBtn')}
              </button>
            </ActionTooltip>
            {savedNotice && (
              <span className="text-xs font-medium text-emerald-700" data-testid="saved-banner">
                {t('savedBanner')}
              </span>
            )}
          </div>
        </form>
      </section>
      )}

      {/* Company Profile & Banking / FPS Details */}
      {activeTab === 'company' && (
      <section className="rounded-lg border border-slate-200/80 bg-white p-5 shadow-sm">
        <div className="flex items-center gap-2 border-b border-slate-200 pb-3">
          <Building2 className="h-4 w-4 text-blue-600" />
          <h3 className="text-sm font-semibold text-slate-900">{t('companyTitle')}</h3>
        </div>
        <form onSubmit={handleSaveCompany} className="mt-4 space-y-4">
          <div className="rounded-lg border border-slate-200 bg-slate-50/70 p-3">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="flex items-center gap-3">
                <div className="flex h-12 w-24 items-center justify-center overflow-hidden rounded-md border border-slate-200 bg-white p-1">
                  {logoPath ? (
                    <img
                      src={getCompanyLogoUrl(logoBust)}
                      alt="Company Logo"
                      className="max-h-10 max-w-full object-contain"
                    />
                  ) : (
                    <span className="text-[10px] text-slate-400">Default</span>
                  )}
                </div>
                <div>
                  <div className="text-xs font-medium text-slate-800">{t('companyLogoLabel')}</div>
                  <div className="mt-0.5 text-[11px] text-slate-500">
                    {logoPath ? t('companyLogoHint') : t('companyLogoDefaultNote')}
                  </div>
                </div>
              </div>
              <div className="flex items-center gap-2">
                <label className="inline-flex cursor-pointer items-center gap-1.5 rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50">
                  <ImagePlus className="h-3.5 w-3.5 text-blue-600" />
                  <span>{t('companyLogoUploadBtn')}</span>
                  <input
                    type="file"
                    accept="image/png,image/jpeg"
                    disabled={uploadingLogo}
                    onChange={handleLogoFileChange}
                    className="hidden"
                  />
                </label>
                {logoPath && (
                  <button
                    type="button"
                    onClick={handleClearLogo}
                    className="inline-flex items-center gap-1 rounded-md border border-rose-200 bg-rose-50 px-2.5 py-1.5 text-xs font-medium text-rose-700 hover:bg-rose-100"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                    <span>{t('companyLogoClearBtn')}</span>
                  </button>
                )}
              </div>
            </div>
          </div>
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
            <div>
              <label className="block text-xs font-medium text-slate-700">
                {t('companyNameEn')}
                <span className="ml-0.5 text-rose-600">*</span>
              </label>
              <input
                type="text"
                required
                data-testid="company-name-en-input"
                value={companyNameEn}
                onChange={(e) => setCompanyNameEn(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 text-xs text-slate-900 focus:border-blue-500 focus:outline-none"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('companyNameTc')}</label>
              <input
                type="text"
                data-testid="company-name-tc-input"
                value={companyNameTc}
                onChange={(e) => setCompanyNameTc(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 text-xs text-slate-900 focus:border-blue-500 focus:outline-none"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('brNumber')}</label>
              <input
                type="text"
                data-testid="company-br-input"
                value={brNumber}
                onChange={(e) => setBrNumber(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 font-mono text-xs text-slate-900 focus:border-blue-500 focus:outline-none"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('companyEmail')}</label>
              <input
                type="email"
                data-testid="company-email-input"
                value={email}
                onChange={(e) => setEmail(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 text-xs text-slate-900 focus:border-blue-500 focus:outline-none"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('companyPhone')}</label>
              <input
                type="text"
                data-testid="company-phone-input"
                value={phone}
                onChange={(e) => setPhone(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 font-mono text-xs text-slate-900 focus:border-blue-500 focus:outline-none"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('fpsId')}</label>
              <input
                type="text"
                data-testid="company-fps-input"
                value={fpsId}
                onChange={(e) => setFpsId(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 font-mono text-xs text-slate-900 focus:border-blue-500 focus:outline-none"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('bankName')}</label>
              <input
                type="text"
                data-testid="company-bank-input"
                value={bankName}
                onChange={(e) => setBankName(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 text-xs text-slate-900 focus:border-blue-500 focus:outline-none"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('bankAccountNo')}</label>
              <input
                type="text"
                data-testid="company-account-input"
                value={bankAccountNo}
                onChange={(e) => setBankAccountNo(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 font-mono text-xs text-slate-900 focus:border-blue-500 focus:outline-none"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('paymentInstrEn')}</label>
              <input
                type="text"
                data-testid="company-instr-input"
                value={paymentInstrEn}
                onChange={(e) => setPaymentInstrEn(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 text-xs text-slate-900 focus:border-blue-500 focus:outline-none"
              />
            </div>
          </div>
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('addressEn')}</label>
              <input
                type="text"
                value={addressEn}
                onChange={(e) => setAddressEn(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 text-xs text-slate-900 focus:border-blue-500 focus:outline-none"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700">{t('addressTc')}</label>
              <input
                type="text"
                value={addressTc}
                onChange={(e) => setAddressTc(e.target.value)}
                className="mt-1 w-full rounded-md border border-slate-300 px-3 py-1.5 text-xs text-slate-900 focus:border-blue-500 focus:outline-none"
              />
            </div>
          </div>
          <div className="rounded-md border border-slate-200 bg-slate-50/70 p-3">
            <div className="mb-2 text-xs font-semibold text-slate-800">{t('signatorySectionTitle')}</div>
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
              <div>
                <label className="block text-xs font-medium text-slate-700">{t('signatoryName')}</label>
                <input
                  type="text"
                  data-testid="company-signatory-name-input"
                  value={preparedByName}
                  onChange={(e) => setPreparedByName(e.target.value)}
                  className="mt-1 w-full rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs text-slate-900 focus:border-blue-500 focus:outline-none"
                />
              </div>
              <div>
                <label className="block text-xs font-medium text-slate-700">{t('signatoryTitle')}</label>
                <input
                  type="text"
                  data-testid="company-signatory-title-input"
                  value={preparedByTitle}
                  onChange={(e) => setPreparedByTitle(e.target.value)}
                  className="mt-1 w-full rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs text-slate-900 focus:border-blue-500 focus:outline-none"
                />
              </div>
              <div>
                <label className="block text-xs font-medium text-slate-700">{t('signatoryPhone')}</label>
                <input
                  type="text"
                  data-testid="company-signatory-phone-input"
                  value={preparedByPhone}
                  onChange={(e) => setPreparedByPhone(e.target.value)}
                  className="mt-1 w-full rounded-md border border-slate-300 bg-white px-3 py-1.5 font-mono text-xs text-slate-900 focus:border-blue-500 focus:outline-none"
                />
              </div>
              <div>
                <label className="block text-xs font-medium text-slate-700">{t('signatoryEmail')}</label>
                <input
                  type="email"
                  data-testid="company-signatory-email-input"
                  value={preparedByEmail}
                  onChange={(e) => setPreparedByEmail(e.target.value)}
                  className="mt-1 w-full rounded-md border border-slate-300 bg-white px-3 py-1.5 font-mono text-xs text-slate-900 focus:border-blue-500 focus:outline-none"
                />
              </div>
            </div>
          </div>
          <ActionTooltip content={t('tooltipSaveCompany')} align="left" side="top">
            <button
              type="submit"
              disabled={savingCompany}
              data-testid="save-company-btn"
              className="rounded-md bg-blue-600 px-4 py-1.5 text-xs font-medium text-white shadow-sm hover:bg-blue-700 disabled:opacity-50"
            >
              {t('saveCompanyBtn')}
            </button>
          </ActionTooltip>
        </form>
      </section>
      )}

      {/* Rolling Backups */}
      {activeTab === 'storage' && (
      <section className="rounded-lg border border-slate-200/80 bg-white p-5 shadow-sm">
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-200 pb-3">
          <div className="flex items-center gap-2">
            <DatabaseBackup className="h-4 w-4 text-blue-600" />
            <div>
              <h3 className="text-sm font-semibold text-slate-900">{t('backupsTitle')}</h3>
              <p className="text-xs text-slate-500">{t('backupsDesc')}</p>
            </div>
          </div>
          <ActionTooltip content={t('tooltipCreateBackup')} align="right" side="bottom">
            <button
              type="button"
              disabled={creatingBackup}
              data-testid="create-backup-btn"
              onClick={handleCreateBackup}
              className="rounded-md bg-blue-600 px-3.5 py-1.5 text-xs font-medium text-white shadow-sm hover:bg-blue-700 disabled:opacity-50"
            >
              {t('createBackupBtn')}
            </button>
          </ActionTooltip>
        </div>

        <div className="mt-3 overflow-x-auto rounded-md border border-slate-200">
          <table className="w-full border-collapse text-left text-xs" data-testid="backups-table">
            <thead>
              <tr className="border-b border-slate-200 bg-slate-50/80 text-slate-600">
                <th className="px-3 py-2 font-medium">{t('colBackupFile')}</th>
                <th className="px-3 py-2 font-medium">{t('colBackupSizeFormatted')}</th>
                <th className="px-3 py-2 font-medium">{t('colBackupDate')}</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-200 bg-white">
              {backups.map((b) => (
                <tr key={b.filename} className="hover:bg-blue-50/40">
                  <td className="px-3 py-2 font-mono font-medium text-slate-900">{b.filename}</td>
                  <td className="px-3 py-2 font-mono tabular-nums text-slate-700">{formatBytes(b.size_bytes)}</td>
                  <td className="px-3 py-2 font-mono tabular-nums text-slate-600">{b.created_at}</td>
                </tr>
              ))}
              {backups.length === 0 && (
                <tr>
                  <td colSpan={3} className="px-3 py-4 text-center text-slate-400">
                    —
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
      </section>
      )}

      {/* About & Open Core Repository Governance */}
      {activeTab === 'advanced' && (
      <>
      <section className="rounded-lg border border-slate-200/80 bg-white p-5 shadow-sm" data-testid="about-governance-section">
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-200 pb-3">
          <div className="flex items-center gap-2">
            <ShieldCheck className="h-5 w-5 text-blue-600" />
            <div>
              <h3 className="text-sm font-semibold text-slate-900">{t('aboutTitle')}</h3>
              <p className="text-xs text-slate-500">{t('editionDesc')}</p>
            </div>
          </div>
          <span className="rounded-full bg-blue-50 px-2.5 py-0.5 text-xs font-semibold text-blue-700">
            {t('editionName')}
          </span>
        </div>

        <div className="mt-4 grid grid-cols-1 gap-4 sm:grid-cols-3">
          <div className="rounded-md border border-slate-200 bg-slate-50/70 p-3.5">
            <div className="text-xs font-medium text-slate-500">{t('licenseLabel')}</div>
            <div className="mt-1 flex items-center justify-between">
              <span className="font-mono text-xs font-semibold text-slate-900">{t('licenseValue')}</span>
              <button
                type="button"
                onClick={() => void openExternalUrl('https://www.mozilla.org/en-US/MPL/2.0/')}
                className="inline-flex items-center gap-1 text-xs text-blue-600 hover:text-blue-700"
              >
                <span>MPL-2.0</span>
                <ExternalLink className="h-3 w-3" />
              </button>
            </div>
            <div className="mt-2 text-[11px] text-slate-500">{t('developerAttribution')}</div>
          </div>

          <div className="rounded-md border border-slate-200 bg-slate-50/70 p-3.5">
            <div className="text-xs font-medium text-slate-500">{t('repositoryLabel')}</div>
            <div className="mt-1 flex items-center justify-between">
              <span className="font-mono text-xs font-medium text-slate-700">ecsystemhk/ECLocalCRM</span>
              <button
                type="button"
                onClick={() => void openExternalUrl('https://github.com/ecsystemhk/ECLocalCRM')}
                className="inline-flex items-center gap-1 text-xs font-medium text-slate-900 hover:text-blue-600"
              >
                <Github className="h-3.5 w-3.5" />
                <span>GitHub</span>
                <ExternalLink className="h-3 w-3" />
              </button>
            </div>
            <div className="mt-2 text-[11px] text-slate-500">Official Open Core Source Repository</div>
          </div>

          <div className="rounded-md border border-slate-200 bg-slate-50/70 p-3.5">
            <div className="text-xs font-medium text-slate-500">{t('sponsorLabel')}</div>
            <div className="mt-1 flex items-center justify-between">
              <span className="text-xs font-medium text-slate-700">Support Development</span>
              <button
                type="button"
                onClick={() => void openExternalUrl('https://paypal.me/ECITSYSTEM')}
                className="inline-flex items-center gap-1 text-xs font-semibold text-rose-600 hover:text-rose-700"
              >
                <Heart className="h-3.5 w-3.5 fill-rose-500 text-rose-500" />
                <span>Sponsor</span>
                <ExternalLink className="h-3 w-3" />
              </button>
            </div>
            <div className="mt-2 text-[11px] text-slate-500">Powered by EC IT-System Limited</div>
          </div>
        </div>

        {/* Enterprise Upgrade CTA */}
        <div className="mt-4 flex flex-wrap items-center justify-between gap-3 rounded-md border border-blue-200 bg-blue-50/60 p-3">
          <div className="text-xs text-blue-900">
            <span className="font-semibold">ECLocalCRM Enterprise: </span>
            {t('enterpriseCta')}
          </div>
          <button
            type="button"
            onClick={() => void openExternalUrl('https://www.ecitsystem.com/projects/eclocalcrm-enterprise')}
            className="inline-flex items-center gap-1.5 rounded-md bg-blue-600 px-3 py-1.5 text-xs font-medium text-white shadow-sm hover:bg-blue-700"
          >
            <span>{t('enterpriseCtaLink')}</span>
            <ExternalLink className="h-3 w-3" />
          </button>
        </div>
      </section>

      {/* Advanced / Developer Diagnostics Toggle */}
      <div className="flex items-center justify-end">
        <label className="inline-flex cursor-pointer items-center gap-2 rounded-md border border-slate-200 bg-white px-3 py-1.5 text-xs font-medium text-slate-600 shadow-sm hover:bg-slate-50">
          <input
            type="checkbox"
            checked={showAdvanced}
            onChange={(e) => setShowAdvanced(e.target.checked)}
            data-testid="toggle-advanced-diagnostics-checkbox"
            className="h-3.5 w-3.5 rounded border-slate-300 text-blue-600 focus:ring-blue-500"
          />
          <span>{t('showAdvancedToggle')}</span>
        </label>
      </div>

      {/* Technical & Diagnostics Sections (Hidden from normal users by default) */}
      <div className={showAdvanced ? 'space-y-6' : 'sr-only'}>
        {/* System Diagnostics */}
        <section className="rounded-lg border border-slate-200/80 bg-white p-5 shadow-sm">
          <div className="border-b border-slate-200 pb-4">
            <h2 className="text-base font-semibold text-slate-900" data-testid="diagnostics-heading">
              {t('diagnosticsTitle')}
            </h2>
            <p className="mt-0.5 text-xs text-slate-600">{t('diagnosticsDesc')}</p>
          </div>

          {status && (
            <div className="mt-4 space-y-4">
              <div className="grid grid-cols-1 gap-4 sm:grid-cols-5">
                <div className="rounded-md border border-slate-200 bg-slate-50 p-3">
                  <div className="text-xs text-slate-500">{t('systemStatusLabel')}</div>
                  <div
                    className="mt-1 inline-flex items-center gap-1.5 font-mono text-sm font-semibold text-emerald-700"
                    data-testid="dal-health-badge"
                  >
                    <span className="h-2 w-2 rounded-full bg-emerald-500" />
                    {status.ok ? t('statusOperational') : t('statusConnecting')}
                  </div>
                </div>
                <div className="rounded-md border border-slate-200 bg-slate-50 p-3">
                  <div className="text-xs text-slate-500">{t('environmentLabel')}</div>
                  <div className="mt-1 font-mono text-sm font-semibold uppercase tabular-nums text-slate-900" data-testid="env-value">
                    {status.environment}
                  </div>
                </div>
                <div className="rounded-md border border-slate-200 bg-slate-50 p-3">
                  <div className="text-xs text-slate-500">{t('backendVersionLabel')}</div>
                  <div className="mt-1 font-mono text-sm font-semibold tabular-nums text-blue-700" data-testid="backend-version-value">
                    {status.backend_version}
                  </div>
                </div>
                <div className="rounded-md border border-slate-200 bg-slate-50 p-3">
                  <div className="text-xs text-slate-500">{t('frontendVersionLabel')}</div>
                  <div className="mt-1 font-mono text-sm font-semibold tabular-nums text-blue-700" data-testid="frontend-version-value">
                    {FRONTEND_VERSION}
                  </div>
                </div>
                <div className="rounded-md border border-slate-200 bg-slate-50 p-3">
                  <div className="text-xs text-slate-500">{t('sqlRevisionLabel')}</div>
                  <div className="mt-1 font-mono text-sm font-semibold tabular-nums text-indigo-700" data-testid="sql-revision-value">
                    {status.sql_revision}
                  </div>
                </div>
              </div>

              <div className="grid grid-cols-1 gap-4 sm:grid-cols-3">
                <div className="rounded-md border border-slate-200 bg-slate-50 p-3">
                  <div className="text-xs text-slate-500">{t('journalModeLabel')}</div>
                  <div
                    className="mt-1 font-mono text-sm font-semibold uppercase tabular-nums text-slate-900"
                    data-testid="journal-mode-value"
                  >
                    {status.journal_mode}
                  </div>
                </div>
                <div className="rounded-md border border-slate-200 bg-slate-50 p-3">
                  <div className="text-xs text-slate-500">{t('foreignKeysLabel')}</div>
                  <div className="mt-1 font-mono text-sm font-semibold tabular-nums text-slate-900" data-testid="fk-value">
                    {status.foreign_keys_enabled ? t('enabledText') : t('disabledText')}
                  </div>
                </div>
                <div className="rounded-md border border-slate-200 bg-slate-50 p-3">
                  <div className="text-xs text-slate-500">{t('schemaTablesLabel')}</div>
                  <div
                    className="mt-1 font-mono text-sm font-semibold tabular-nums text-slate-900"
                    data-testid="table-count-value"
                  >
                    {status.table_count}
                  </div>
                </div>
              </div>

              {status.sql_revisions && status.sql_revisions.length > 0 && (
                <div className="rounded-md border border-slate-200 bg-slate-50/70 p-3">
                  <div className="mb-2 text-xs font-semibold text-slate-700">
                    {t('sqlRevisionsHistoryTitle')}
                  </div>
                  <div className="space-y-1.5">
                    {status.sql_revisions.map((rev) => (
                      <div
                        key={rev.rev_code}
                        className="flex flex-wrap items-center justify-between gap-2 rounded border border-slate-200 bg-white px-3 py-1.5 text-xs"
                      >
                        <div className="flex items-center gap-2">
                          <span className="rounded bg-indigo-50 px-1.5 py-0.5 font-mono text-[11px] font-semibold text-indigo-700">
                            {rev.rev_code}
                          </span>
                          <span className="rounded bg-blue-50 px-1.5 py-0.5 font-mono text-[11px] font-medium text-blue-700">
                            {rev.core_version}
                          </span>
                          <span className="text-slate-700">{rev.description}</span>
                        </div>
                        <span className="font-mono text-[11px] text-slate-400">
                          {rev.applied_at}
                        </span>
                      </div>
                    ))}
                  </div>
                </div>
              )}
            </div>
          )}
        </section>

        {/* Activity Audit Log Viewer */}
        <section className="rounded-lg border border-slate-200/80 bg-white p-5 shadow-sm">
          <div className="flex items-center gap-2 border-b border-slate-200 pb-3">
            <History className="h-4 w-4 text-blue-600" />
            <div>
              <h3 className="text-sm font-semibold text-slate-900">{t('auditTitle')}</h3>
              <p className="text-xs text-slate-500">{t('auditDesc')}</p>
            </div>
          </div>
          <div className="mt-3 max-h-80 overflow-auto rounded-md border border-slate-200">
            <table className="w-full border-collapse text-left text-xs" data-testid="audit-logs-table">
              <thead className="sticky top-0">
                <tr className="border-b border-slate-200 bg-slate-50 text-slate-600">
                  <th className="px-3 py-2 font-medium">{t('colAuditTime')}</th>
                  <th className="px-3 py-2 font-medium">{t('colAuditActor')}</th>
                  <th className="px-3 py-2 font-medium">{t('colAuditAction')}</th>
                  <th className="px-3 py-2 font-medium">{t('colAuditEntity')}</th>
                  <th className="px-3 py-2 font-medium">{t('colAuditPayload')}</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-200 bg-white">
                {auditLogs.map((log) => (
                  <tr key={log.id} className="hover:bg-blue-50/40">
                    <td className="px-3 py-2 font-mono tabular-nums text-slate-500">{log.created_at}</td>
                    <td className="px-3 py-2">
                      <span className="rounded-md bg-slate-100 px-2 py-0.5 font-mono text-xs font-medium text-slate-800">
                        {log.actor_source}
                      </span>
                    </td>
                    <td className="px-3 py-2 font-mono font-semibold text-blue-700">{log.action}</td>
                    <td className="px-3 py-2 font-mono text-slate-700">{log.entity_type}</td>
                    <td className="max-w-xs truncate px-3 py-2 font-mono text-slate-500">
                      {log.payload_json ?? '—'}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>

        {status && (
          <section className="rounded-lg border border-slate-200/80 bg-white p-5 shadow-sm">
            <h3 className="text-sm font-semibold text-slate-900">{t('schemaInventoryTitle')}</h3>
            <div className="mt-3 grid grid-cols-2 gap-2 sm:grid-cols-4" data-testid="schema-tables-grid">
              {status.tables.map((tbl) => (
                <div
                  key={tbl}
                  className="rounded-md border border-slate-200 bg-slate-50 px-2.5 py-1.5 font-mono text-xs text-slate-800"
                >
                  {tbl}
                </div>
              ))}
            </div>
          </section>
        )}
      </div>
      </>
      )}
    </div>
  );
}
