## ECLocalCRM v1.0.8 (Open Core Community Edition)

**ECLocalCRM** is a local-first, privacy-first desktop CRM, billing, and document management application for IT consultancies, software agencies, and retainer-based service SMEs — built with **Tauri 2.x**, **React + TypeScript**, **Rust**, and **SQLite (WAL mode)**.

### What's New in v1.0.8
- **Document Total Recalculation (`update_document_metadata` & `ec-crm document update`):** Replacing line items (including negative credit offsets summing to `0.00`) or changing `discount_amount` now consistently recalculates `total_amount` using `rust_decimal` `(subtotal - discount_amount).max(0.00)`, while preserving `total_amount` on metadata-only edits.
- **Clean Export Filenames (`resolve_client_folder`):** Trailing parenthetical project notes in client folder names (e.g. `049.Northwind (PortalApp)`) are now stripped from exported `.docx`/`.pdf` filenames (`Northwind`) while preserving the target directory path and keeping non-trailing or parens-only names intact.
- **Support Case CLI Refinements (`ec-crm case`):**
  - Added atomic `resolved_date` directly to `CreateSupportCaseInput` / `INSERT INTO support_cases` (no follow-up `UPDATE` call or extra audit row on `case create --status Resolved`).
  - Added Windows-path-safe `normalize_cli_multiline` (preserving `C:\new\folder`, `\\nas01\netshare`, and `.\new\config.json\nDone`) plus verbatim `--message-file` (`case create`) and `--body-file` (`case add-message` / `update-message`) flags with BOM stripping.
  - Added a 50 MB size check before staging CLI attachments in memory.
- **Includes v1.0.7 & v1.0.6 Highlights:** Full Support Case CLI parity (`case update`, `case update-message`, `case delete-message`, direct `--attach` vault staging), split-run & bilingual-separator `Remarks` heading detection, and sanitized test fixtures.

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
