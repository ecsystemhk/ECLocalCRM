## ECLocalCRM v1.0.9 (Open Core Community Edition)

**ECLocalCRM** is a local-first, privacy-first desktop CRM, billing, and document management application for IT consultancies, software agencies, and retainer-based service SMEs — built with **Tauri 2.x**, **React + TypeScript**, **Rust**, and **SQLite (WAL mode)**.

### What's New in v1.0.9
- **Export-Folder Cross-Client Isolation (`resolve_client_folder`):** Restricted the stripped-name folder fallback (for clients without a `customer_no`) so it runs only when the client's own name has no trailing parenthetical note and exactly one directory matches that base name — preventing clients like `ABC Technology (China)` from landing in `ABC Technology (HK)`.
- **Transactional Partial-Payment Preservation (`update_document_metadata`):** Wrapped item/payment/document updates in a SQLite transaction, restricted auto-payment cleanup strictly to `'Auto-recorded on status Paid'` / `'Recorded on status Paid'` rows (preserving real partial payments when editing non-`Paid` invoices), re-summed `paid_amount` from `payments`, and auto-promoted active partly-paid invoices to `Paid` once revised totals are fully covered.
- **Single Source of Truth & Role Validation (`ec-cli` & `ec-core`):**
  - Removed duplicate `total_amount` recalculation from `ec-cli document update` so `SqliteDal::update_document_metadata` owns it (preserving manual total overrides when items/discount are unchanged).
  - Validated Support Case `sender_role` (`Client`, `Staff`, `InternalNote`) across `create_support_case`, `add_case_message`, `update_case_message`, and `ec-cli case`.
  - Documented `--message-file` / `--body-file` as the deterministic route for multiline Windows-path text and clarified `--dry-run` scope in `README.md`.
- **Includes v1.0.8 & v1.0.7 Highlights:** Document total recalculation on item/discount edits, clean export filenames, atomic `resolved_date` on `case create`, full Support Case CLI parity, and 50 MB CLI attachment check.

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
