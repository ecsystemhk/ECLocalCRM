## ECLocalCRM v1.0.5 (Open Core Community Edition)

**ECLocalCRM** is a local-first, privacy-first desktop CRM, billing, and document management application for IT consultancies, software agencies, and retainer-based service SMEs — built with **Tauri 2.x**, **React + TypeScript**, **Rust**, and **SQLite (WAL mode)**.

### What's New in v1.0.5
- **Custom-Template `Remarks` Static-Text Safeguard:** Empty Invoice `Remarks` tables are now removed only when their static text (after stripping XML & `{{...}}` placeholders) is empty or a standard heading label (`Remarks`, `備註`, `Notes`, `Terms & Conditions`), preserving custom templates that embed bank details or static terms inside the same table.
- **Structural Inter-Table Paragraph Keep-List:** Page-break cleanup now preserves paragraphs containing `<w:drawing`, `<w:sectPr`, `<w:fldChar`, `<w:fldSimple`, `<w:bookmarkStart`, `<w:sdt`, `<w:pict`, and `<w:object`, preventing accidental deletion of section breaks, fields, bookmarks, content controls, or VML shapes.
- **Structured MA Invoice Generation & Receipt Filter:** Newly generated recurring MA invoices now rely on the structured `recurring_schedule_id` column instead of writing boilerplate English text into customer-facing `notes` / `terms_conditions`. Legacy internal-payment strings (`Auto-recorded on status Paid` / `Recorded on status Paid`) are now filtered on both `Invoice` and `Receipt` outputs & live A4 previews.
- **Includes v1.0.4 Highlights:** Invoice blank-page fix, Classic Outlook default compose font/stationery preservation, and bilingual loading spinners + compilation progress banner.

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
