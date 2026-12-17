## ECLocalCRM v1.0.1 (Open Core Community Edition)

**ECLocalCRM** is a local-first, privacy-first desktop CRM, billing, and document management application for IT consultancies, software agencies, and retainer-based service SMEs — built with **Tauri 2.x**, **React + TypeScript**, **Rust**, and **SQLite (WAL mode)**.

### What's New in v1.0.1
- **PowerShell Hardening (Word-to-PDF, Outlook Draft & SSL Probe):** All file paths, email fields, and host lists are now passed strictly via process environment variables rather than interpolated into PowerShell scripts, preventing breakage or injection from curly apostrophes (`’`) or special characters in client names and paths.
- **Rust & Frontend Dependency Security Upgrades (`cargo audit` & `npm audit` — 0 Vulnerabilities):**
  - Upgraded `sqlx` (`0.9.1`), `libsqlite3-sys` (`0.40.0`), `zip` (`9.9.0`), and `serde_json` (`1.0.157`).
  - Upgraded `vite` (`8.4.4`), `i18next` (`27.2.13`), `react-i18next` (`18.0.3`), and minor/patch frontend packages.
- **CI & Supply-Chain Hardening:** Pinned all GitHub Actions to commit SHAs on Node 24-native action releases, enabled grouped monthly Dependabot updates, and attached `SHA256SUMS.txt` checksums alongside the portable Windows archive.

### Included in Portable Archive
- `EC Local CRM.exe` — Windows 10/11 (x64) Desktop Application
- `ec-crm.exe` — Headless CLI for automation & AI agents
- `data/vault/templates/` — Starter English & Bilingual (`TC/EN`) Word (`.dotx` / `.docx`) templates
- `README.md`, `CLI_GUIDE.md`, and `LICENSE` (MPL-2.0)

### Requirements & Verification
- Windows 10 / 11 (x64) with Microsoft Edge WebView2 Runtime (pre-installed on Windows 10/11)
- *(Optional)* Microsoft Word or LibreOffice for native `.docx` → `.pdf` compilation (falls back to built-in WebView2 print if neither is installed)
- **Checksums & SmartScreen:** Verify downloaded binaries against `SHA256SUMS.txt` attached to this release. Community Edition executables are not Authenticode code-signed yet, so if Windows SmartScreen prompts *"Windows protected your PC"*, verify the SHA-256 checksum and choose **More info → Run anyway**.
