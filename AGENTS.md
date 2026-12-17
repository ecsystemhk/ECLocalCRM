# Project AGENTS Guideline: ECLocalCRM

## 1. Project Overview & Vision
**ECLocalCRM** is a local-first, privacy-first desktop CRM and document management application (offline by default, zero telemetry) designed for SMEs and IT service companies. It replaces manual spreadsheets and scattered Word documents with a unified native desktop app built on Tauri, React, and SQLite.

---

## 2. Strict UI / UX Design Directives (Strict Compliance Required)

You are building a polished, executive-grade enterprise desktop CRM (modeled after **Stripe Dashboard** and **Attio CRM**). Avoid both generic "AI-generated neon SaaS" clichés AND sterile, barebones monochrome wireframes.

### 2.1. App Shell Framing, Color Palette & Layered Surface Depth
- **Two-Tone Executive Shell Framing:**
  - **Left Sidebar Navigation:** Deep dark slate (`bg-slate-900` / `#0F172A`, `text-slate-300`) with vibrant royal-blue active route highlights (`bg-blue-600 text-white` or `bg-slate-800 text-white` with a `border-l-2 border-blue-500` indicator), company brand badge, and system status indicator.
  - **Main Workspace Canvas:** Warm, structured light slate (`bg-slate-50` / `#F8FAFC`) with a crisp top context header (`bg-white border-b border-slate-200`).
- **Brand Primary Accent (`Royal Blue / Indigo`):**
  - Primary CTA buttons, active tabs, focus rings, and interactive links use corporate Royal Blue (`bg-blue-600 hover:bg-blue-700 text-white`, `focus:ring-blue-500`, `text-blue-600`).
- **Crisp Layered Card Depth (No Flat Wireframe Look):**
  - Cards and panels use crisp white surfaces (`bg-white`) with `1px` borders (`border-slate-200/80`), subtle tactile elevation (`shadow-sm`), tinted table headers (`bg-slate-50/80`), smooth row hover highlights (`hover:bg-blue-50/40`), and colored top or left accent bars (`border-l-4 border-blue-600` / `emerald-500` / `amber-500` / `rose-500`) on KPI cards and alert banners.
- **No Neon Glows or Garish Gradients:** Avoid multi-color neon glows or rainbow text gradients. Solid, high-craft layered surfaces only.

### 2.2. Border Radius & Tactile Polish
- Keep corners refined and consistent: `rounded-md` (`6px`) for inputs, buttons, and status pills; `rounded-lg` (`8px`) for cards, tables, and drawers.
- Use `rounded-full` for status indicator dots, progress bar tracks, and circular/rounded-square company monogram avatars.

### 2.3. Purposeful Iconography, Inline Visual Cues & Embedded Analytics
- **Lucide Iconography:** Use clean `lucide-react` icons across sidebar navigation, KPI card headers, primary/secondary CTA buttons, document type indicators, search bars, and empty states.
- **Company Monogram Avatars:** Render auto-generated colored 2-letter monogram badges (e.g., `HK` for Hong Kong Enterprise, `PF` for Precision Finance) next to client names in tables and detail headers.
- **Inline Quota & Payment Progress Bars:** Display visual horizontal progress meters inside Man-Day package cards/tables (transitioning from `bg-emerald-500` $\rightarrow$ `bg-amber-500` $\rightarrow$ `bg-rose-500` as balance depletes) and invoice payment status rows.
- **Embedded Analytics & Mini-Charts:** Include executive visual analytics (Monthly Revenue bar chart, Recurring MA vs Project Revenue breakdown, and Man-Day consumption burn-down curves) on the Home Dashboard and Client Hub.

### 2.4. Workspace Ergonomics & Live Document Studio
- **Split Master-Detail Workspace + Slide-Over Drawers:**
  - Selecting a Client or Document opens a rich 2-pane split view (or dedicated entity header + tabbed workspace with live summary cards, quota meters, and revision tree).
  - Quick Create/Edit actions open in a smooth right-hand Slide-Over Drawer (`DrawerModal`) so the user never loses their scroll position.
- **Live A4 Paper-Sheet Preview + Interactive Revision Timeline:**
  - In the Document Studio (Quotations, Invoices, Receipts), display a realistic A4 paper-sheet visual preview (showing company header, client block, formatted item table, and currency totals) alongside the line-item editor, plus a clickable vertical **Revision Lineage Timeline** (`2026_001` $\rightarrow$ `2026_001a` $\rightarrow$ `2026_001b`) with 1-click `.docx` / `.pdf` compile & open actions.

### 2.5. Typography & Density
- Optimize for high scannability. Use clean typography hierarchy, balanced table padding, and tabular monospace numerals (`font-mono tabular-nums`) for all financial figures (`USD 40,000.00`), invoice numbers (`INV#2026-0001`), Customer NOs (`001`), man-day quotas (`3.50 days`), and dates.
- Keyboard-friendly navigation (`Ctrl+K` quick command/search palette, `Esc` to close drawers).

### 2.6. Bilingual & Clean UI (Strict Resource Key Architecture)
- Ensure the UI looks corporate and trustworthy for international and bilingual business users (English `en` & Traditional Chinese `zh-HK` compatibility).
- **Strict Resource File i18n:** All multi-language text MUST be defined in structured locale resource files (`src/locales/en/` and `src/locales/zh-HK/` grouped by domain: `common`, `dashboard`, `clients`, `documents`, `recurring`, `templates`, `settings`).
- **NO Direct Culture Checks / NO Hardcoding:** Components MUST use `t('domain.key')` resource keys. NEVER perform inline culture comparisons (e.g., `if (lang === 'zh')`) or hardcode text in JSX.
- Clean 1-click language toggle switch (`EN` / `繁體中文`) in the top header and settings.

### 2.7. Component Reusability & Consistency
- Build high-cohesion, reusable core UI components to maintain visual consistency across all modules:
  - `AppShell`: Dark slate sidebar (`#0F172A`) + top context bar (`Ctrl+K` search, quick actions, language switch) + `#F8FAFC` main workspace.
  - `DenseTable`: Enterprise table with tinted headers, sorting, search/filter toolbar, monogram avatars, row hover highlights (`hover:bg-blue-50/40`), and `tabular-nums` formatting.
  - `StatusBadge`: Semantic tinted status pills with status dot (`Draft`, `Sent`, `Accepted`, `Paid`, `Overdue`, `Void`, `Superseded`, `Active`, `Depleted`).
  - `FilterTabs`: Segmented tab bar with active blue indicator and item count badges (`Active (12)`, `Prospects (4)`, `All (16)`).
  - `KpiCard`: Elevated metric card (`shadow-sm`) with colored accent border, Lucide icon badge, mono numbers, and trend/progress bar.
  - `QuotaProgressBar` & `MiniBarChart`: Reusable visual meters for Man-Day burn-down and monthly revenue analytics.
  - `DrawerModal`: Smooth right-hand slide-over panel with backdrop blur/dimming for create/edit forms.
  - `AlertBanner`: High-visibility notification bar with left accent border and 1-click CTA for bill-ready MA alerts and low man-day warnings.
  - `CurrencyDisplay` & `DateDisplay`: Standardized locale and `tabular-nums` formatters.

---

## 3. Architectural & Technical Principles

### 3.1. Cargo Workspace, DAL & AI-Agent Friendly CLI Architecture
- **Shared Core Workspace (`Code/`):**
  - `crates/ec-core`: Shared Rust core library encapsulating DAL repository traits, SQLite persistence (`SQLx`), `rust_decimal` financial math, Numbering Engine, and Docx/PDF generation engine.
  - `crates/ec-cli`: Headless CLI & Local API Server binary (`ec-crm`) for AI Agents and PowerShell automation.
  - `src-tauri`: Tauri 2.x Desktop GUI shell consuming `ec-core`.
- **AI-Agent Friendly CLI Interface (`ec-crm` — see `CLI_GUIDE.md`):**
  - Deterministic headless CLI commands covering all core CRM domains (`status`, `dashboard`, `audit`, `client`, `document`, `numbering`, `template`, `ma`, `manday`, `case`, `domain-ssl`, `integration`, `backup`, `serve`) with JSON output, `--dry-run` simulation mode, and structured machine-readable error codes.
  - Every mutation records an `audit_logs` entry tracking `actor_source` (`GUI`, `CLI`).

### 3.2. Multi-Environment, Concurrency & Vault Isolation
- `Development`: `./data/dev_database.sqlite` & `./data/dev_vault/` (persistent local dev data).
- `Test (Backend)`: `sqlite::memory:` (in-memory SQLite, ephemeral, zero disk pollution).
- `Test (Playwright UI)`: `./data/test_database.sqlite` & `./data/test_vault/` (auto-seeded fixtures, cleaned per run).
- `Production`: `./data/database.sqlite` & `./data/vault/` (with optional custom vault path override via `storage_config.json`).
- **Concurrent GUI + CLI Access:** SQLite configured with `PRAGMA journal_mode = WAL;` and `PRAGMA busy_timeout = 5000;` so desktop GUI and background AI agent CLI commands run concurrently without `SQLITE_BUSY` locks.
- **Startup Hygiene & Rolling Backups:** Purge orphaned staging files in `./data/vault/staging/` older than 24 hours on startup, and maintain rolling daily SQLite backups (`./data/vault/backups/`, last 7 snapshots).

### 3.3. Word (.docx / .dotx) Template & PDF Generation Engine
- Base templates initialized from bundled generic starter templates (`Invoice.dotx`, `Quotation.dotx`, `Receipt.dotx`, plus bilingual starter `.docx` templates).
- Dedicated in-app **Template Management UI** (upload, set defaults, preview tags, test generate) without requiring manual folder file operations.
- Tag replacement for dynamic placeholders (`{{CompanyName}}`, `{{CompanyBR}}`, `{{CustomerNo}}`, `{{ClientName}}`, `{{DocNumber}}`, `{{IssueDate}}`, `{{ItemTable}}`, `{{GrandTotal}}`, etc.).
- PDF compilation via smart auto-detection:
  1. MS Word COM automation (Windows).
  2. System-installed LibreOffice CLI (`soffice.exe`).
  3. Local LibreOffice Portable runner with 1-click on-demand setup button in Settings.
  4. Built-in WebView2 print engine fallback.

### 3.4. Customer Management & Attachments Repository (2-Step Staging Pipeline)
- In addition to Quotes/Invoices/Receipts, each customer profile contains a dedicated **Attachments Repository** tab.
- Supports optional **Customer NO** (`customer_no`, e.g. `001`, `029`).
- Supports managing and previewing customer agreements, NDAs, Purchase Orders (POs), SLAs, supplier registration forms, and proposals.
- **2-Step Upload Pipeline (Staging $\rightarrow$ Final Commit):**
  1. *Step 1 (Staging):* Drag-and-drop or file pick uploads initially write to a temporary staging folder (`./data/vault/staging/`). If the user cancels or closes the drawer, the staged file is purged without polluting vault storage.
  2. *Step 2 (Final Commit):* When the user clicks "Save", the backend atomically moves the staged file into the client's permanent vault directory (`./data/vault/clients/{id}/attachments/`) and commits the database metadata record.
- Supports client lifecycle & visibility filtering (Active vs Inactive/Archived leads).

### 3.5. Document Numbering Pattern Engine
- Fully configurable numbering patterns in System Preferences:
  - Quotations: e.g., `Q#YYYY-XXXXX` $\rightarrow$ `Q#2026-00001`
  - Invoices: e.g., `INV#YYYY-XXXX` $\rightarrow$ `INV#2026-0001`
  - Receipts: e.g., `REC#YYYY-XXXX` $\rightarrow$ `REC#2026-0001`
- Sequence reset policies: Yearly, Monthly, or Continuous (Never).
- Real-time live pattern preview in settings.

### 3.6. Document Variants & Revision Lineage
- Support revisions and scope amendments (e.g., `2019_002`, `2019_002a`, `2019_002b`, `2019_002d-1`, `2025_0009a`).
- Track base number, variant tag, parent revision ID, and latest revision flag.
- UI displays the latest active version with an expandable historical revision tree.

### 3.7. Recurring Maintenance & Retainer Engine
- Manage recurring maintenance (MA) and cloud hosting agreements (Monthly, Yearly, 2-Year).
- Track hosting costs (Azure, WinHost) vs gross billed amount.
- Home screen **Bill-Ready Alert Banner** for one-click batch generation of due invoices.

### 3.8. Man-Day Service Quota & Task Consumption Ledger
- Manage prepaid / retainer man-day packages (e.g., 10, 20 man-days) linked to customer profiles and sales invoices.
- Log completed service tasks, support tickets, and change requests with exact man-day deductions (`0.25`, `0.5`, `1.5` days).
- **FIFO Rollover & Overage Rules:** Supports automatic FIFO deduction across active packages when a task spans a depleting package and a new package, plus controlled negative balance (overage) tracking when urgent tasks are completed prior to renewal PO arrival.
- **Exact Financial & Quota Math:** Use `rust_decimal` and integer minor units / fixed-scale decimals to prevent IEEE-754 floating-point rounding drift.
- Real-time balance calculation with running balance snapshots (`balance_after`), low-balance threshold alerts, and printable client service statements.

### 3.9. Opt-In Pluggable Local Integration Hub
- **Offline by Default, Opt-In per Connector:** External network or COM calls occur strictly when a connector is explicitly enabled and triggered by the user.
- **Zero-Config Local Bridges:**
  - Microsoft Outlook COM/MAPI 1-click email draft with compiled PDF attachment.
  - WhatsApp Quick Follow-Up message composer.
  - Domain, SSL Certificate & Web Hosting Expiry Monitor (when `it-pack` is enabled).

### 3.10. Security, Privacy & Local-First Guardrails
- **Zero Telemetry:** No external network tracking, phone-home, or remote telemetry.
- **Data Integrity:** All database files, templates, and generated PDF/Docx vaults reside strictly on the local machine.
- **Non-Destructive Migration:** Historical archives and user files must only be accessed in read-only mode during migration/import.

### 3.11. Generic Product Design & Detachable Customization Architecture (Public Repository Ready)
- **Strict Generic Core (No Customer-Specific Hardcoding):**
  - All functions, workflows, UI views, numbering patterns, project lifecycles, recurring MA schedules, and financial analytics MUST be designed as generic, database-driven or configuration-driven features suitable for distributing the application to any company or public repository.
  - NEVER hardcode specific client names, `client_id`s, `customer_no`s, project codes, or document numbers inside core Rust (`crates/ec-core`, `crates/ec-cli`, `src-tauri`) or frontend (`frontend/src`) source code.
- **Detachable Customization Mechanism for Special Cases:**
  - If a requirement genuinely needs company-specific or customer-specific special handling that cannot be modeled via standard database fields, isolate it inside a dedicated, detachable customization layer (`./data/custom_extensions.json` or `crates/ec-core/src/custom_extensions.rs`) that is loaded optionally at runtime and can be cleanly removed or excluded in a single step when publishing the core repository publicly.

