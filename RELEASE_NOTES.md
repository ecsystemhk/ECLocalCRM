## ECLocalCRM v1.0.3 (Open Core Community Edition)

**ECLocalCRM** is a local-first, privacy-first desktop CRM, billing, and document management application for IT consultancies, software agencies, and retainer-based service SMEs — built with **Tauri 2.x**, **React + TypeScript**, **Rust**, and **SQLite (WAL mode)**.

### What's New in v1.0.3
- **Quotation-Only Cleanup Guard:** Scoped item-table row stripping (`clean_quotation_item_table_rows`) and conditional `Remarks` page-break synchronization (`sync_remarks_page_break`) strictly to `Quotation` documents so `Invoice` and `Receipt` templates are never modified.
- **Custom `"Net Total"` / `"折後總計"` Template Safeguard:** Preserves a Quotation template's `"Net Total"` / `"折後總計"` row whenever it is the sole `{{GrandTotal}}` row in the table, while still removing redundant intermediate summary rows in legacy templates.
- **Non-Destructive Page-Break & Nested-Table XML Parsing:** Strips `<w:br w:type="page"/>` and `<w:pageBreakBefore/>` without deleting any surrounding paragraph text, tracks nested `<w:tbl>` / `<w:tr>` depth accurately, and caches XML cleanup regexes with `OnceLock`.
- **Includes v1.0.2 Quotation Layout Improvements:** Cleaned starter Quotation templates (zero legacy filler rows or `Additional Items`), dynamic `Remarks` placement (immediately below items when no Appendix image is attached, Page 2 when an Appendix diagram is attached), and cross-platform `cargo test` compatibility.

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
