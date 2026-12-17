import React, { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { AppShell, NavRoute, QuickCreateAction } from './components/layout/AppShell';
import {
  ToastAction,
  ToastContainer,
  ToastMessage,
} from './components/ui';
import {
  CompiledDocumentArtifact,
  DocumentTemplate,
  fetchPdfConverters,
  fetchPreferences,
  fetchSystemStatus,
  fetchTemplates,
  PdfConverterDiagnostics,
  previewNumberingPattern,
  saveNumberingPatterns,
  SystemStatusReport,
  testGenerateSampleDocument,
} from './services/api';
import { ClientsView } from './views/ClientsView';
import { DashboardView } from './views/DashboardView';
import { DocumentsView } from './views/DocumentsView';
import { MandaysView } from './views/MandaysView';
import { RecurringView } from './views/RecurringView';
import { OtherIncomeView } from './views/OtherIncomeView';
import { SettingsDiagnosticsView } from './views/SettingsDiagnosticsView';
import { SupportCasesView } from './views/SupportCasesView';
import { TemplatesEngineView } from './views/TemplatesEngineView';
import { IntegrationsView } from './views/IntegrationsView';

export function App() {
  const { t } = useTranslation('common');
  const [activeRoute, setActiveRoute] = useState<NavRoute>('dashboard');
  const [routeHistory, setRouteHistory] = useState<NavRoute[]>([]);

  function navigateTo(nextRoute: NavRoute) {
    if (nextRoute === activeRoute) return;
    setRouteHistory((prev) => [...prev, activeRoute]);
    setActiveRoute(nextRoute);
  }

  const [inspectDocNumber, setInspectDocNumber] = useState<string | null>(null);
  const [inspectSupportCaseId, setInspectSupportCaseId] = useState<number | null>(null);
  const [createDocForClientId, setCreateDocForClientId] = useState<number | null>(null);
  const [createRecurringForClientId, setCreateRecurringForClientId] = useState<number | null>(null);
  const [createRecurringProjectName, setCreateRecurringProjectName] = useState<string | null>(null);
  const [createSupportCaseForClientId, setCreateSupportCaseForClientId] = useState<number | null>(null);
  const [createSupportCaseProjectName, setCreateSupportCaseProjectName] = useState<string | null>(null);

  function inspectDocument(docNo: string) {
    setCreateDocForClientId(null);
    setInspectDocNumber(docNo);
    navigateTo('documents');
  }

  function inspectSupportCase(caseId: number) {
    setCreateSupportCaseForClientId(null);
    setInspectSupportCaseId(caseId);
    navigateTo('support');
  }

  function openNewDocumentForClient(clientId: number) {
    setInspectDocNumber(null);
    setCreateDocForClientId(clientId);
    navigateTo('documents');
  }

  function openNewRecurringForClient(clientId: number, projectName?: string) {
    setCreateRecurringForClientId(clientId);
    setCreateRecurringProjectName(projectName || null);
    navigateTo('recurring');
  }

  function openNewSupportCaseForClient(clientId: number, projectName?: string) {
    setInspectSupportCaseId(null);
    setCreateSupportCaseForClientId(clientId);
    setCreateSupportCaseProjectName(projectName || null);
    navigateTo('support');
  }

  function handleGoBack() {
    setInspectDocNumber(null);
    setCreateDocForClientId(null);
    setCreateDocType(null);
    setRouteHistory((prev) => {
      if (prev.length === 0) return prev;
      const copy = [...prev];
      const last = copy.pop()!;
      setActiveRoute(last);
      return copy;
    });
  }
  const [status, setStatus] = useState<SystemStatusReport | null>(null);
  const [quotePattern, setQuotePattern] = useState('Q#YYYY-XXXXX');
  const [invoicePattern, setInvoicePattern] = useState('INV#YYYY-XXXX');
  const [receiptPattern, setReceiptPattern] = useState('REC#YYYY-XXXX');
  const [resetPolicy, setResetPolicy] = useState('Yearly');

  const [quotePreview, setQuotePreview] = useState('');
  const [invoicePreview, setInvoicePreview] = useState('');
  const [receiptPreview, setReceiptPreview] = useState('');
  const [savedNotice, setSavedNotice] = useState(false);

  const [templates, setTemplates] = useState<DocumentTemplate[]>([]);
  const [pdfDiag, setPdfDiag] = useState<PdfConverterDiagnostics | null>(null);
  const [compiledArtifact, setCompiledArtifact] = useState<CompiledDocumentArtifact | null>(null);

  const [createDocType, setCreateDocType] = useState<'Quotation' | 'Invoice' | 'Receipt' | null>(null);
  const [openNewClientTrigger, setOpenNewClientTrigger] = useState(0);
  const [openIncomeRecordsTrigger, setOpenIncomeRecordsTrigger] = useState(0);
  const [exitIncomeRecordsTrigger, setExitIncomeRecordsTrigger] = useState(0);
  const [openLogTaskTrigger, setOpenLogTaskTrigger] = useState(0);
  const [openNewRecurringTrigger, setOpenNewRecurringTrigger] = useState(0);
  const [toasts, setToasts] = useState<ToastMessage[]>([]);
  const [refreshKey, setRefreshKey] = useState(0);

  useEffect(() => {
    async function loadInitial() {
      try {
        const [sys, prefs, tpls, pdiag] = await Promise.all([
          fetchSystemStatus(),
          fetchPreferences(),
          fetchTemplates(),
          fetchPdfConverters(),
        ]);
        setStatus(sys);
        setQuotePattern(prefs.quote_pattern);
        setInvoicePattern(prefs.invoice_pattern);
        setReceiptPattern(prefs.receipt_pattern);
        setResetPolicy(prefs.sequence_reset_policy);
        setQuotePreview(sys.quote_preview);
        setInvoicePreview(sys.invoice_preview);
        setReceiptPreview(sys.receipt_preview);
        setTemplates(tpls);
        setPdfDiag(pdiag);
      } catch (err) {
        console.error('Failed to load initial CRM status:', err);
      } finally {
        const splash = document.getElementById('splash-screen');
        if (splash) {
          splash.style.opacity = '0';
          splash.style.transform = 'scale(0.98)';
          splash.style.pointerEvents = 'none';
          setTimeout(() => {
            splash.remove();
          }, 350);
        }
      }
    }
    loadInitial();
  }, []);

  useEffect(() => {
    let active = true;
    async function updatePreviews() {
      try {
        const [qp, ip, rp] = await Promise.all([
          previewNumberingPattern('Quotation', quotePattern, resetPolicy),
          previewNumberingPattern('Invoice', invoicePattern, resetPolicy),
          previewNumberingPattern('Receipt', receiptPattern, resetPolicy),
        ]);
        if (active) {
          setQuotePreview(qp.preview);
          setInvoicePreview(ip.preview);
          setReceiptPreview(rp.preview);
        }
      } catch {
        // Keep previous preview on transient edit
      }
    }
    updatePreviews();
    return () => {
      active = false;
    };
  }, [quotePattern, invoicePattern, receiptPattern, resetPolicy]);

  function pushToast(text: string, action?: ToastAction) {
    const id = `${Date.now()}-${Math.random()}`;
    setToasts((prev) => [...prev, { id, text, action }]);
    setTimeout(() => {
      setToasts((prev) => prev.filter((item) => item.id !== id));
    }, action ? 7000 : 4000);
  }

  async function handleSavePatterns(e: React.FormEvent) {
    e.preventDefault();
    try {
      await saveNumberingPatterns({
        quote_pattern: quotePattern,
        invoice_pattern: invoicePattern,
        receipt_pattern: receiptPattern,
        sequence_reset_policy: resetPolicy,
      });
      const sys = await fetchSystemStatus();
      setStatus(sys);
      setSavedNotice(true);
      pushToast(t('quickCreateDrawer.createdToast'));
    } catch (err) {
      pushToast(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleTestGenerate(docType: 'Invoice' | 'Quotation' | 'Receipt') {
    try {
      const result = await testGenerateSampleDocument(docType);
      setCompiledArtifact(result);
      const sys = await fetchSystemStatus();
      setStatus(sys);
      pushToast(`${docType}: ${result.doc_number}`);
    } catch (err) {
      pushToast(err instanceof Error ? err.message : String(err));
    }
  }

  function handleQuickCreateAction(action: QuickCreateAction) {
    if (action === 'quotation' || action === 'invoice' || action === 'receipt') {
      setInspectDocNumber(null);
      setCreateDocForClientId(null);
      setCreateDocType(
        action === 'quotation' ? 'Quotation' : action === 'invoice' ? 'Invoice' : 'Receipt',
      );
      navigateTo('documents');
      return;
    }
    if (action === 'manday-task') {
      setOpenLogTaskTrigger((n) => n + 1);
      navigateTo('mandays');
      return;
    }
    if (action === 'client') {
      setOpenNewClientTrigger((n) => n + 1);
      navigateTo('clients');
      return;
    }
    if (action === 'recurring') {
      setOpenNewRecurringTrigger((n) => n + 1);
      navigateTo('recurring');
    }
  }

  function renderActiveView() {
    if (activeRoute === 'dashboard') {
      return (
        <DashboardView
          key={`dashboard-${refreshKey}`}
          onNavigateRecurring={() => navigateTo('recurring')}
          onNavigateDocuments={() => navigateTo('documents')}
          onNavigateSupport={() => navigateTo('support')}
          onInspectSupportCase={inspectSupportCase}
          onRowInspect={inspectDocument}
          onToast={pushToast}
        />
      );
    }
    if (activeRoute === 'clients') {
      return (
        <ClientsView
          key={`clients-${refreshKey}`}
          onToast={pushToast}
          onInspectDocument={inspectDocument}
          onInspectSupportCase={inspectSupportCase}
          onNewDocumentForClient={openNewDocumentForClient}
          onNewRecurringForClient={openNewRecurringForClient}
          onNewSupportCaseForClient={openNewSupportCaseForClient}
          openCreateTrigger={openNewClientTrigger}
          onConsumeOpenCreate={() => setOpenNewClientTrigger(0)}
          openIncomeRecordsTrigger={openIncomeRecordsTrigger}
          onConsumeOpenIncomeRecords={() => setOpenIncomeRecordsTrigger(0)}
          exitIncomeRecordsTrigger={exitIncomeRecordsTrigger}
          onConsumeExitIncomeRecords={() => setExitIncomeRecordsTrigger(0)}
        />
      );
    }
    if (activeRoute === 'documents') {
      return (
        <DocumentsView
          key={`documents-${refreshKey}`}
          onToast={pushToast}
          initialDocNumber={inspectDocNumber}
          initialCreateClientId={createDocForClientId}
          onConsumeCreateClient={() => setCreateDocForClientId(null)}
          initialCreateDocType={createDocType}
          onConsumeCreateDocType={() => setCreateDocType(null)}
        />
      );
    }
    if (activeRoute === 'mandays') {
      return (
        <MandaysView
          key={`mandays-${refreshKey}`}
          onToast={pushToast}
          onInspectDocument={inspectDocument}
          openLogTaskTrigger={openLogTaskTrigger}
          onConsumeOpenLogTask={() => setOpenLogTaskTrigger(0)}
        />
      );
    }
    if (activeRoute === 'recurring') {
      return (
        <RecurringView
          key={`recurring-${refreshKey}`}
          onToast={pushToast}
          onInspectDocument={inspectDocument}
          initialCreateClientId={createRecurringForClientId}
          initialCreateProjectName={createRecurringProjectName}
          onConsumeCreateClient={() => {
            setCreateRecurringForClientId(null);
            setCreateRecurringProjectName(null);
          }}
          openNewTrigger={openNewRecurringTrigger}
          onConsumeOpenNew={() => setOpenNewRecurringTrigger(0)}
        />
      );
    }
    if (activeRoute === 'other-income') {
      return (
        <OtherIncomeView
          key={`other-income-${refreshKey}`}
          onToast={pushToast}
          onInspectDocument={inspectDocument}
          onOpenIncomeRecords={() => {
            setOpenIncomeRecordsTrigger((n) => n + 1);
            navigateTo('clients');
          }}
        />
      );
    }
    if (activeRoute === 'support') {
      return (
        <SupportCasesView
          key={`support-${refreshKey}`}
          onToast={pushToast}
          initialCaseId={inspectSupportCaseId}
          onConsumeInitialCase={() => setInspectSupportCaseId(null)}
          initialCreateClientId={createSupportCaseForClientId}
          initialCreateProjectName={createSupportCaseProjectName}
          onConsumeCreateClient={() => {
            setCreateSupportCaseForClientId(null);
            setCreateSupportCaseProjectName(null);
          }}
        />
      );
    }
    if (activeRoute === 'templates') {
      return (
        <TemplatesEngineView
          key={`templates-${refreshKey}`}
          templates={templates}
          pdfDiag={pdfDiag}
          compiledArtifact={compiledArtifact}
          onTestGenerate={handleTestGenerate}
          onRefreshTemplates={async () => {
            setTemplates(await fetchTemplates());
          }}
          onRefreshPdfDiag={async () => {
            setPdfDiag(await fetchPdfConverters());
          }}
          onToast={pushToast}
        />
      );
    }
    if (activeRoute === 'settings') {
      return (
        <SettingsDiagnosticsView
          key={`settings-${refreshKey}`}
          status={status}
          quotePattern={quotePattern}
          setQuotePattern={setQuotePattern}
          invoicePattern={invoicePattern}
          setInvoicePattern={setInvoicePattern}
          receiptPattern={receiptPattern}
          setReceiptPattern={setReceiptPattern}
          resetPolicy={resetPolicy}
          setResetPolicy={setResetPolicy}
          quotePreview={quotePreview}
          invoicePreview={invoicePreview}
          receiptPreview={receiptPreview}
          savedNotice={savedNotice}
          onSavePatterns={handleSavePatterns}
          onToast={pushToast}
        />
      );
    }
    if (activeRoute === 'integrations') {
      return <IntegrationsView key={`integrations-${refreshKey}`} />;
    }

    return null;
  }

  return (
    <AppShell
      activeRoute={activeRoute}
      onNavigate={(nextRoute) => {
        if (nextRoute === 'clients') {
          setExitIncomeRecordsTrigger((n) => n + 1);
        }
        navigateTo(nextRoute);
      }}
      canGoBack={routeHistory.length > 0}
      onGoBack={handleGoBack}
      onQuickCreateAction={handleQuickCreateAction}
      status={status}
    >
      {renderActiveView()}

      <ToastContainer
        toasts={toasts}
        onDismiss={(id) => setToasts((prev) => prev.filter((item) => item.id !== id))}
      />
    </AppShell>
  );
}

export default App;
