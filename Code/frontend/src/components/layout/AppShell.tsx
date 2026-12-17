import React, { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import {
  ArrowLeft,
  ChevronDown,
  Clock,
  Coins,
  FileCheck,
  FileSpreadsheet,
  FileText,
  LayoutDashboard,
  LifeBuoy,
  Plug,
  Plus,
  Receipt,
  RefreshCw,
  Search,
  Settings,
  Users,
  X,
} from 'lucide-react';
import { SystemStatusReport } from '../../services/api';
import { ActionTooltip } from '../ui/ActionTooltip';
import appIcon from '../../assets/app-icon.png';

export type NavRoute =
  | 'dashboard'
  | 'clients'
  | 'documents'
  | 'mandays'
  | 'recurring'
  | 'other-income'
  | 'support'
  | 'templates'
  | 'integrations'
  | 'settings';

export type QuickCreateAction =
  | 'quotation'
  | 'invoice'
  | 'receipt'
  | 'manday-task'
  | 'client'
  | 'recurring';

interface AppShellProps {
  activeRoute: NavRoute;
  onNavigate: (route: NavRoute) => void;
  canGoBack?: boolean;
  onGoBack?: () => void;
  onQuickCreateAction: (action: QuickCreateAction) => void;
  status: SystemStatusReport | null;
  children: React.ReactNode;
}

const NAV_ITEMS: { id: NavRoute; icon: typeof LayoutDashboard }[] = [
  { id: 'dashboard', icon: LayoutDashboard },
  { id: 'clients', icon: Users },
  { id: 'documents', icon: FileText },
  { id: 'mandays', icon: Clock },
  { id: 'recurring', icon: RefreshCw },
  { id: 'other-income', icon: Coins },
  { id: 'support', icon: LifeBuoy },
  { id: 'templates', icon: FileSpreadsheet },
  { id: 'integrations', icon: Plug },
  { id: 'settings', icon: Settings },
];

export function AppShell({
  activeRoute,
  onNavigate,
  canGoBack = false,
  onGoBack,
  onQuickCreateAction,
  children,
}: AppShellProps) {
  const { t, i18n } = useTranslation('common');
  const [cmdOpen, setCmdOpen] = useState(false);
  const [cmdQuery, setCmdQuery] = useState('');
  const [createMenuOpen, setCreateMenuOpen] = useState(false);
  const createMenuRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!createMenuOpen) return;
    function handleOutside(e: MouseEvent) {
      if (createMenuRef.current && !createMenuRef.current.contains(e.target as Node)) {
        setCreateMenuOpen(false);
      }
    }
    window.addEventListener('mousedown', handleOutside);
    return () => window.removeEventListener('mousedown', handleOutside);
  }, [createMenuOpen]);

  useEffect(() => {
    function handleKeyDown(e: KeyboardEvent) {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setCmdOpen((prev) => !prev);
      } else if (e.key === 'Escape') {
        setCmdOpen(false);
      }
    }
    function handleContextMenu(e: MouseEvent) {
      e.preventDefault();
    }
    window.addEventListener('keydown', handleKeyDown);
    window.addEventListener('contextmenu', handleContextMenu);
    return () => {
      window.removeEventListener('keydown', handleKeyDown);
      window.removeEventListener('contextmenu', handleContextMenu);
    };
  }, []);

  const filteredRoutes = NAV_ITEMS.filter((item) =>
    t(`nav.${item.id}`).toLowerCase().includes(cmdQuery.trim().toLowerCase())
  );

  return (
    <div
      className="flex min-h-screen bg-slate-50 text-slate-900"
      onContextMenu={(e) => e.preventDefault()}
    >
      {/* Dark Slate Executive Sidebar (#0F172A) */}
      <aside className="sticky top-0 flex h-screen w-60 shrink-0 flex-col border-r border-slate-800 bg-slate-900 text-slate-300">
        <div className="flex items-center gap-3 border-b border-slate-800 px-4 py-4">
          <img
            src={appIcon}
            alt="ECLocalCRM"
            className="h-8 w-8 shrink-0 rounded-md object-contain"
          />
          <div className="min-w-0">
            <div className="truncate text-sm font-semibold tracking-tight text-white" data-testid="app-title">
              {t('appTitle')}
            </div>
            <div className="truncate text-[11px] text-slate-400" data-testid="app-subtitle">
              {t('companySubtitle')}
            </div>
          </div>
        </div>

        <nav className="flex-1 space-y-1 overflow-y-auto px-2.5 py-4" aria-label="Primary">
          {NAV_ITEMS.map((item) => {
            const Icon = item.icon;
            const isActive = activeRoute === item.id;
            return (
              <button
                key={item.id}
                type="button"
                data-testid={`nav-${item.id}`}
                onClick={() => onNavigate(item.id)}
                className={`flex w-full items-center gap-2.5 rounded-md px-3 py-2 text-xs font-medium transition-colors ${
                  isActive
                    ? 'bg-blue-600 text-white shadow-sm'
                    : 'text-slate-300 hover:bg-slate-800 hover:text-white'
                }`}
              >
                <Icon className="h-4 w-4 shrink-0" />
                <span className="truncate">{t(`nav.${item.id}`)}</span>
              </button>
            );
          })}
        </nav>
      </aside>

      {/* Main Content Area */}
      <div className="flex min-w-0 flex-1 flex-col">
        <header className="flex h-14 shrink-0 items-center justify-between border-b border-slate-200 bg-white px-6">
          <div className="flex items-center gap-2">
            <span className="sr-only" data-testid="active-page-title">
              {t(`nav.${activeRoute}`)}
            </span>
            {canGoBack && onGoBack && (
              <button
                type="button"
                onClick={onGoBack}
                className="inline-flex items-center gap-1.5 rounded-md border border-slate-200 bg-white px-2.5 py-1.5 text-xs font-medium text-slate-700 shadow-sm transition-colors hover:bg-slate-50 hover:text-slate-900"
                data-testid="nav-back-btn"
              >
                <ArrowLeft className="h-3.5 w-3.5 text-slate-500" />
                {t('actions.back')}
              </button>
            )}
          </div>

          <div className="flex items-center gap-2.5">
            <ActionTooltip content={t('header.tooltipSearch')} align="right" side="bottom">
              <button
                type="button"
                data-testid="cmd-palette-trigger"
                onClick={() => setCmdOpen(true)}
                className="hidden items-center gap-2 rounded-md border border-slate-200 bg-slate-50 px-3 py-1.5 text-xs text-slate-500 hover:border-slate-300 hover:bg-white sm:inline-flex"
              >
                <Search className="h-3.5 w-3.5 text-slate-400" />
                <span>{t('header.searchPlaceholder')}</span>
                <kbd className="rounded border border-slate-200 bg-white px-1.5 py-0.5 font-mono text-[10px] text-slate-500">
                  {t('header.shortcutHint')}
                </kbd>
              </button>
            </ActionTooltip>

            <div className="relative" ref={createMenuRef}>
              <ActionTooltip content={t('header.tooltipQuickCreate')} align="right" side="bottom">
                <button
                  type="button"
                  data-testid="quick-create-btn"
                  onClick={() => setCreateMenuOpen((o) => !o)}
                  className="inline-flex items-center gap-1.5 rounded-md bg-blue-600 px-3 py-1.5 text-xs font-medium text-white shadow-sm hover:bg-blue-700"
                >
                  <Plus className="h-3.5 w-3.5" />
                  <span>{t('header.quickCreate')}</span>
                  <ChevronDown className="h-3.5 w-3.5 opacity-80" />
                </button>
              </ActionTooltip>
              {createMenuOpen && (
                <div
                  data-testid="quick-create-menu"
                  className="absolute right-0 z-50 mt-1.5 w-52 rounded-lg border border-slate-200 bg-white py-1.5 shadow-lg"
                >
                  <button
                    type="button"
                    data-testid="quick-create-item-client"
                    onClick={() => {
                      setCreateMenuOpen(false);
                      onQuickCreateAction('client');
                    }}
                    className="flex w-full items-center gap-2.5 px-3.5 py-2 text-left text-xs font-medium text-slate-700 hover:bg-blue-50 hover:text-blue-700"
                  >
                    <Users className="h-3.5 w-3.5 text-blue-600" />
                    <span>{t('header.newClient')}</span>
                  </button>
                  <div className="my-1 border-t border-slate-100" />
                  {(
                    [
                      { action: 'quotation' as const, label: t('header.newQuotation'), icon: FileText },
                      { action: 'invoice' as const, label: t('header.newInvoice'), icon: Receipt },
                      { action: 'receipt' as const, label: t('header.newReceipt'), icon: FileCheck },
                    ]
                  ).map((item) => {
                    const Icon = item.icon;
                    return (
                      <button
                        key={item.action}
                        type="button"
                        data-testid={`quick-create-item-${item.action}`}
                        onClick={() => {
                          setCreateMenuOpen(false);
                          onQuickCreateAction(item.action);
                        }}
                        className="flex w-full items-center gap-2.5 px-3.5 py-2 text-left text-xs font-medium text-slate-700 hover:bg-blue-50 hover:text-blue-700"
                      >
                        <Icon className="h-3.5 w-3.5 text-blue-600" />
                        <span>{item.label}</span>
                      </button>
                    );
                  })}
                  <div className="my-1 border-t border-slate-100" />
                  {(
                    [
                      { action: 'manday-task' as const, label: t('header.logMandayTask'), icon: Clock },
                      { action: 'recurring' as const, label: t('header.newRecurring'), icon: RefreshCw },
                    ]
                  ).map((item) => {
                    const Icon = item.icon;
                    return (
                      <button
                        key={item.action}
                        type="button"
                        data-testid={`quick-create-item-${item.action}`}
                        onClick={() => {
                          setCreateMenuOpen(false);
                          onQuickCreateAction(item.action);
                        }}
                        className="flex w-full items-center gap-2.5 px-3.5 py-2 text-left text-xs font-medium text-slate-700 hover:bg-blue-50 hover:text-blue-700"
                      >
                        <Icon className="h-3.5 w-3.5 text-slate-500" />
                        <span>{item.label}</span>
                      </button>
                    );
                  })}
                </div>
              )}
            </div>

            <div className="inline-flex rounded-md border border-slate-200 bg-slate-50 p-0.5">
              <ActionTooltip content={t('header.tooltipLangEn')} align="right" side="bottom">
                <button
                  type="button"
                  data-testid="lang-en-btn"
                  onClick={() => i18n.changeLanguage('en')}
                  className="rounded px-2.5 py-1 text-xs font-medium text-slate-700 hover:bg-white hover:text-slate-900"
                >
                  {t('header.langEn')}
                </button>
              </ActionTooltip>
              <ActionTooltip content={t('header.tooltipLangTc')} align="right" side="bottom">
                <button
                  type="button"
                  data-testid="lang-tc-btn"
                  onClick={() => i18n.changeLanguage('zh-HK')}
                  className="rounded px-2.5 py-1 text-xs font-medium text-slate-700 hover:bg-white hover:text-slate-900"
                >
                  {t('header.langTc')}
                </button>
              </ActionTooltip>
            </div>
          </div>
        </header>

        <main className="flex-1 px-3.5 py-4 sm:px-4">{children}</main>
      </div>

      {/* Ctrl+K Command Palette */}
      {cmdOpen && (
        <div
          className="fixed inset-0 z-50 flex items-start justify-center pt-20"
          role="dialog"
          aria-modal="true"
          data-testid="command-palette-modal"
        >
          <div
            className="fixed inset-0 bg-slate-900/40 backdrop-blur-[1px]"
            onClick={() => setCmdOpen(false)}
          />
          <div className="relative z-10 w-full max-w-lg rounded-lg border border-slate-200 bg-white shadow-xl">
            <div className="flex items-center gap-2 border-b border-slate-200 px-4 py-3">
              <Search className="h-4 w-4 text-slate-400" />
              <input
                type="text"
                autoFocus
                data-testid="cmd-palette-input"
                value={cmdQuery}
                onChange={(e) => setCmdQuery(e.target.value)}
                placeholder={t('commandPalette.placeholder')}
                className="w-full text-xs text-slate-900 placeholder-slate-400 focus:outline-none"
              />
              <button
                type="button"
                onClick={() => setCmdOpen(false)}
                className="rounded p-1 text-slate-400 hover:bg-slate-100 hover:text-slate-700"
              >
                <X className="h-4 w-4" />
              </button>
            </div>
            <div className="max-h-64 overflow-y-auto p-2">
              {filteredRoutes.length === 0 ? (
                <div className="px-3 py-6 text-center text-xs text-slate-500">
                  {t('commandPalette.noResults')}
                </div>
              ) : (
                filteredRoutes.map((item) => {
                  const Icon = item.icon;
                  return (
                    <button
                      key={item.id}
                      type="button"
                      onClick={() => {
                        onNavigate(item.id);
                        setCmdOpen(false);
                        setCmdQuery('');
                      }}
                      className="flex w-full items-center gap-2.5 rounded-md px-3 py-2 text-left text-xs font-medium text-slate-700 hover:bg-blue-50 hover:text-blue-700"
                    >
                      <Icon className="h-4 w-4" />
                      <span>{t(`nav.${item.id}`)}</span>
                    </button>
                  );
                })
              )}
            </div>
            <div className="border-t border-slate-200 bg-slate-50 px-4 py-2 text-[11px] text-slate-500">
              {t('commandPalette.escHint')}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
