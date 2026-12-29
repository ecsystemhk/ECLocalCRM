<p align="center">
  <img src=".github/banner.png" alt="ECLocalCRM — Local-First, Privacy-First Desktop CRM" width="100%" />
</p>

# ECLocalCRM

**ECLocalCRM** is a local-first, privacy-first desktop CRM, billing, and document management application tailored for **IT consultancies, software agencies, and retainer-based service SMEs** (where *MA* refers to recurring Maintenance Agreements and *Man-Days* represent prepaid service day quotas). Built with **Tauri 2.x**, **React + TypeScript**, **Rust**, and **SQLite (WAL mode)**, all databases, templates, and generated `.docx` / `.pdf` files stay strictly on your local machine with zero telemetry — offline by default, with network access used only for optional, user-initiated LibreOffice Portable downloads (SHA-256 verified) and Domain/SSL expiry probes.

> **Default Currency:** Out of the box, ECLocalCRM defaults to **`HKD`**. You can change the primary currency anytime under **Settings → Documents & Numbering**.

---

## Key Features

- **Client Directory & 360° Hub**
  - Manage customer profiles, optional Customer NOs (`001`, `029`), project scopes, visibility filters, and a **2-step staged attachments vault** (contracts, NDAs, POs, payment proofs).
- **Document Studio (Quotations, Invoices & Receipts)**
  - Live A4 preview, line-item editor, revision lineage (`2026_0001` → `2026_0001a`), 1-click Quotation-to-Invoice conversion, partial/full payment recording, and automatic Official Receipt generation.
- **Word (`.dotx` / `.docx`) Template Engine & Smart PDF Compilation**
  - Customizable templates with `{{...}}` placeholders (company profile, logo, bank & instant payment details, payment notes, line items) and multi-tier PDF generation (MS Word COM, LibreOffice CLI / Portable, or WebView2 print fallback).
- **Configurable Numbering Pattern Engine**
  - Custom formats (e.g. `Q#YYYY-XXXXX`, `INV#YYYY-XXXX`, `REC#YYYY-XXXX`) with Yearly, Monthly, or Continuous sequence reset policies.
- **Recurring Maintenance (MA) & Retainer Engine**
  - Monthly, Yearly, and multi-year schedules with bill-ready alerts, 1-click invoice generation, and hosting cost vs. gross margin tracking.
- **Man-Day Service Quotas & Support Cases**
  - Prepaid man-day packages with exact `rust_decimal` FIFO deductions, overage tracking, and Support Cases featuring threaded correspondence, drag-and-drop / `Ctrl+V` screenshots, inline message editing, and effort (`time_spent_hours`) logging.
- **Domain, SSL & Web Hosting Expiry Ledger (`it-pack`)**
  - Track domain registrations, SSL certificates, and fixed-term web hosting expiry dates with `+1 Yr` renewal actions and live TLS/SSL probing.
- **Bilingual Interface (`EN` / `繁體中文`)**
  - Full English and Traditional Chinese (`zh-HK`) localization with instant 1-click switching.
- **Headless CLI for Automation & AI Agents (`ec-crm`)**
  - Deterministic CLI with `--json` output and `--dry-run` simulation previews on recurring MA billing and man-day deductions, running concurrently with the desktop GUI via SQLite WAL mode. See [CLI_GUIDE.md](CLI_GUIDE.md).

---

## Repository Structure

```text
├── Code/
│   ├── Cargo.toml                 # Rust workspace (ec-core, ec-cli, src-tauri)
│   ├── assets/templates/          # Generic Word (.dotx / .docx) starter templates
│   ├── crates/
│   │   ├── ec-core/               # Shared Rust core: DAL, SQLite migrations, docx/pdf engines, HTTP API
│   │   └── ec-cli/                # Headless CLI binary (ec-crm) for automation & scripting
│   ├── frontend/                  # React 18 + TypeScript + Tailwind CSS + i18next UI
│   └── src-tauri/                 # Tauri 2.x Desktop GUI shell
├── CLI_GUIDE.md                   # Headless CLI command reference
├── VERSIONING.md                  # Backend/Frontend (VX.Y.Z) & SQL revision (REVXXX) guidelines
└── LICENSE                        # Mozilla Public License 2.0 (MPL-2.0)
```

---

## Feature Flags (`ec-core`)

`ec-core` is designed as a generic, open-core foundation with optional compile-time feature packs:

- **Universal Core (`ec-core`)**: Universal SME CRM (Clients, Documents, Templates, Recurring MA, Man-Day Quotas, Support Cases, Backups, Outlook/WhatsApp bridges).
- **`it-pack` (Free Pack — Enabled by Default in Core Repository)**: IT Services Industry Pack providing the Domain, SSL Certificate & Web Hosting Expiry Ledger, configurable hosting provider options, and live TLS/SSL certificate probing. Both `ec-local-crm-desktop` and `ec-cli` enable `it-pack` by default in this repository.

---

## Building from Source (Windows)

> **Platform Scope (Windows-First Native Architecture):**
> ECLocalCRM is engineered specifically for **Windows 10 / 11 (x64)** desktop environments and leverages native Windows capabilities including **Microsoft Word & Outlook COM / MAPI automation**, **Win32 Credential Manager (`CredWriteW` / `CredReadW`)** for encrypted secret storage, **PowerShell** system bridges, and **Microsoft Edge WebView2**.

### Prerequisites
- [Rust](https://rustup.rs/) (stable MSVC toolchain)
- [Node.js](https://nodejs.org/) (v22+)
- Microsoft Edge WebView2 Runtime (pre-installed on Windows 10/11)

### 1. Build the Frontend
```powershell
cd Code/frontend
npm install
npm run build
```

### 2. Run Backend Checks / Tests
```powershell
cd Code
cargo check -p ec-core
cargo check -p ec-core --features "it-pack"
```

### 3. Build Release Binaries
```powershell
cd Code
cargo build --release -p ec-local-crm-desktop
cargo build --release -p ec-cli
```

Built binaries will be in `Code/target/release/`:
- `ec-local-crm-desktop.exe` — Desktop GUI application
- `ec-crm.exe` — Headless CLI tool

> **Pre-Built Windows Releases & SmartScreen:** Official portable `.zip` archives on GitHub Releases include a `SHA256SUMS.txt` checksum file for download verification. Because the Community Edition binaries are not Authenticode code-signed yet, Windows Defender SmartScreen may show *"Windows protected your PC"* on first launch — verify the file's SHA-256 hash against `SHA256SUMS.txt`, then click **More info → Run anyway** (or build directly from source above).

---

## Versioning

See [VERSIONING.md](VERSIONING.md) for the three-track versioning standard (**Backend Rust `VX.Y.Z`**, **Frontend React `VX.Y.Z`**, and **SQL Schema Revision `REVXXX`**).

---

## License

Licensed under the **Mozilla Public License Version 2.0 (MPL-2.0)**. See [LICENSE](LICENSE) for details.
