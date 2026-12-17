## ECLocalCRM v1.0.0 (Open Core Community Edition)

**ECLocalCRM** is a local-first, privacy-first desktop CRM, billing, and document management application for IT consultancies, software agencies, and retainer-based service SMEs — built with **Tauri 2.x**, **React + TypeScript**, **Rust**, and **SQLite (WAL mode)**.

All databases, templates, attachments, and generated `.docx` / `.pdf` files stay strictly on your local machine with zero telemetry; offline by default, with network access used only for optional, user-initiated LibreOffice Portable downloads (SHA-256 verified) and Domain/SSL expiry lookups. (`HKD` is the default currency and can be changed anytime in **Settings → Documents & Numbering**.)

### Highlights
- **Client Directory & 360° Hub:** Customer profiles, optional Customer NOs, project scopes, visibility filters, and a 2-step staged attachments vault (contracts, NDAs, POs, payment proofs).
- **Document Studio (Quotations, Invoices & Receipts):** Live A4 preview, revision lineage (`2026_0001` → `2026_0001a`), 1-click Quotation-to-Invoice conversion, partial/full payment recording, and Official Receipt generation.
- **Word (`.dotx` / `.docx`) Template Engine & Smart PDF Compilation:** Customizable `{{...}}` placeholders and multi-tier PDF compilation (MS Word COM, LibreOffice CLI / Portable, or WebView2 print fallback).
- **Configurable Numbering Pattern Engine:** Custom formats (e.g. `Q#YYYY-XXXXX`, `INV#YYYY-XXXX`, `REC#YYYY-XXXX`) with Yearly, Monthly, or Continuous sequence resets.
- **Recurring Maintenance (MA) & Retainer Engine:** Monthly, Yearly, and multi-year schedules with bill-ready alerts, 1-click invoice generation, and accurate Recurring MA vs. Project/Man-Day revenue breakdown (including recurring-schedule invoices and monthly retainer fee items).
- **Man-Day Service Quotas & Support Cases:** Prepaid man-day packages with `rust_decimal` FIFO deductions, overage tracking, and Support Cases with threaded correspondence, screenshots, and effort logging.
- **Domain, SSL & Web Hosting Expiry Ledger (`it-pack`):** Track domain, SSL, and hosting expirations with `+1 Yr` renewal actions and live TLS/SSL probing.
- **Bilingual UI (`EN` / `繁體中文`) & Headless CLI (`ec-crm`):** Instant language switching and deterministic CLI automation (`--json`, `--dry-run`) running concurrently with the GUI via SQLite WAL mode.

### Included in Portable Archive
- `EC Local CRM.exe` — Windows 10/11 (x64) Desktop Application
- `ec-crm.exe` — Headless CLI for automation & AI agents
- `data/vault/templates/` — Starter English & Bilingual (`TC/EN`) Word (`.dotx` / `.docx`) templates
- `README.md`, `CLI_GUIDE.md`, and `LICENSE` (MPL-2.0)

### Requirements & Verification
- Windows 10 / 11 (x64) with Microsoft Edge WebView2 Runtime (pre-installed on Windows 10/11)
- *(Optional)* Microsoft Word or LibreOffice for native `.docx` → `.pdf` compilation (falls back to built-in WebView2 print if neither is installed)
- **Checksums & SmartScreen:** Verify downloaded binaries against `SHA256SUMS.txt` attached to this release. Community Edition executables are not Authenticode code-signed yet, so if Windows SmartScreen prompts *"Windows protected your PC"*, verify the SHA-256 checksum and choose **More info → Run anyway**.
