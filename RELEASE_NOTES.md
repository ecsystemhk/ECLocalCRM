## ECLocalCRM v1.0.4 (Open Core Community Edition)

**ECLocalCRM** is a local-first, privacy-first desktop CRM, billing, and document management application for IT consultancies, software agencies, and retainer-based service SMEs — built with **Tauri 2.x**, **React + TypeScript**, **Rust**, and **SQLite (WAL mode)**.

### What's New in v1.0.4
- **Invoice Page-Break & Remarks Cleanup:** Eliminates blank intermediate pages before `Remarks` on multi-item Invoices (collapsing stacked legacy break paragraphs at both compile time and in `Starter_Invoice_TC.docx`) and hides internal auto-generated recurring MA notes from compiled Invoices & live A4 previews (while keeping custom customer-facing Invoice notes visible).
- **Outlook Default Compose Font Preservation:** Preserves your configured Microsoft Outlook HTML stationery, personal compose font/size, and default signature when drafting emails instead of replacing the message body with unstyled plain-text HTML (`12pt` fallback).
- **Visual Progress & Loading Spinners:** Added clear spinning indicators, double-click guards, and an in-workspace compilation progress banner across Word/PDF generation, Outlook drafting, Quotation-to-Invoice conversion, revision creation, document/payment saving, and Recurring MA batch/single invoice creation.
- **OpenXML Parser Polish:** Applied nested-table safe bounds to `strip_qty_and_price_columns`, regex-validated spacer checks in `sync_remarks_page_break`, and content-based Remarks-table lookups in unit tests.
- **Includes v1.0.3 Improvements:** Quotation-only item cleanup guard, custom `"Net Total"` / `"折後總計"` total-row safeguard, non-destructive page-break stripping, and `OnceLock`-cached XML regexes.

### Core Feature Highlights
- **Client Directory & 360° Hub:** Optional Customer NOs, project scopes, visibility filters, and a 2-step staged attachments vault.
- **Document Studio & Word/PDF Engine:** Quotations, Invoices, and Official Receipts with live A4 preview, revision lineage (`2026_0001` → `2026_0001a`), Word (`.dotx` / `.docx`) template customization, and multi-tier PDF compilation (MS Word COM, LibreOffice CLI / Portable, or WebView2 fallback).
- **Recurring MA, Man-Day Quotas & Support Cases:** Automated billing alerts, `rust_decimal` FIFO man-day tracking, threaded Support Cases, and Domain/SSL expiry monitoring (`it-pack`).
- **Bilingual (`EN` / `繁體中文`) & Headless CLI (`ec-crm`):** Instant language switching and concurrent SQLite WAL CLI automation (`--json`, `--dry-run`).

### Included in Portable Archive
- `EC Local CRM.exe` — Windows 10/11 (x64) Desktop Application
- `ec-crm.exe` — Headless CLI for automation & AI agents
- `data/vault/templates/` — Starter English & Bilingual (`TC/EN`) Word (`.dotx` / `.docx`) templates
- `README.md`, `CLI_GUIDE.md`, and `LICENSE` (MPL-2.0)

### Requirements & Verification
- Windows 10 / 11 (x64) with Microsoft Edge WebView2 Runtime (pre-installed on Windows 10/11)
- *(Optional)* Microsoft Word or LibreOffice for native `.docx` → `.pdf` compilation (falls back to built-in WebView2 print if neither is installed)
- **Checksums & SmartScreen:** Verify downloaded binaries against `SHA256SUMS.txt` attached to this release. Community Edition executables are not Authenticode code-signed yet, so if Windows SmartScreen prompts *"Windows protected your PC"*, verify the SHA-256 checksum and choose **More info → Run anyway**.
