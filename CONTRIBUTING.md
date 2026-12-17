# Contributing to ECLocalCRM

Thank you for your interest in contributing to **ECLocalCRM**! This guide covers the workflow and engineering standards for the Open Core repository.

## Development Setup

### Prerequisites
- **Rust** (stable toolchain) + MSVC Build Tools on Windows
- **Node.js** (22+) & `npm`

### Running Checks Locally

```powershell
# Backend unit tests (in-memory SQLite) & workspace check
cd Code
cargo test -p ec-core
cargo check --workspace

# Frontend type-check, build & i18n parity check
cd Code/frontend
npm ci
npm run build
node tests/i18n-parity.mjs
```

## Pull Request Workflow

1. **Fork** `ecsystemhk/ECLocalCRM` and create a feature branch from `master` (e.g., `feat/my-feature` or `fix/issue-123`).
2. Keep changes focused and small.
3. Follow the project guidelines in [AGENTS.md](AGENTS.md) and [VERSIONING.md](VERSIONING.md):
   - **Generic Core Only:** Never hardcode company names, client IDs, or organization-specific rules inside `ec-core`, `ec-cli`, `src-tauri`, or `frontend/src`.
   - **Bilingual i18n Parity:** Never hardcode UI strings in JSX. Add resource keys to **both** `Code/frontend/src/locales/en/` and `Code/frontend/src/locales/zh-HK/`.
   - **Financial & Quota Precision:** Use `rust_decimal` for all currency and man-day calculations (no `f64` math).
   - **Database Migrations:** If you add a column or table in `Code/crates/ec-core/src/db.rs`, add a corresponding `REVXXX` entry in `SQL_REVISIONS` and an idempotent `ALTER TABLE` / `CREATE TABLE IF NOT EXISTS` migration.
   - **Tests:** Add or update unit tests in `Code/crates/ec-core/src/lib.rs` for backend changes.
4. Open a Pull Request against `master` and ensure all CI checks pass.

## License

By contributing to `ECLocalCRM`, you agree that your contributions will be licensed under the **Mozilla Public License 2.0 (MPL-2.0)**. See [LICENSE](LICENSE) for details.
