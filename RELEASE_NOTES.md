## ECLocalCRM v1.0.7 (Open Core Community Edition)

**ECLocalCRM** is a local-first, privacy-first desktop CRM, billing, and document management application for IT consultancies, software agencies, and retainer-based service SMEs — built with **Tauri 2.x**, **React + TypeScript**, **Rust**, and **SQLite (WAL mode)**.

### What's New in v1.0.7
- **Full Support Case Headless CLI Parity (`ec-crm case`):**
  - Extended `case create` with `--reported-by`, `--time-spent-hours`, `--opened-date`, `--resolved-date`, `--custom-case-number`, `--sender-role`, `--sender-name`, multiline `\n` normalization, and repeatable `--attach` (`<path>` or `<custom_name>=<path>`).
  - Added `case update` (partial patch with `--clear-project-name`, `--chargeable <true|false>`, `--resolved-date`, and `--clear-resolved-date`).
  - Added direct 2-step vault attachment staging (`--attach`) on `case create`, `case add-message`, and `case update-message` — no need to start `ec-crm serve`.
  - Added `case update-message` and `case delete-message`, plus `get_case_message` on `SupportCaseRepository` and `--customer-no` / `--project-name` / `--only-chargeable` filters on `case list`.
- **Includes v1.0.6 & v1.0.5 Highlights:** Split-run & bilingual-separator `Remarks` heading detection, sanitized test fixtures, custom-template `Remarks` static-text safeguard, structural inter-table paragraph keep-list, and structured MA invoice generation (`recurring_schedule_id`).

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
