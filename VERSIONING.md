# ECLocalCRM Versioning & SQL Schema Revision Guideline

This document defines the versioning and database schema revision standard for **ECLocalCRM**, starting from **`V1.0.0`** (initial schema ledger **`REV001`–`REV006`**, current baseline **`REV006`**).

---

## 1. Three-Track Versioning Model

| Track | Format | Baseline | Source of Truth | Exposed As |
| :--- | :--- | :--- | :--- | :--- |
| **Backend Core (Rust)** | `VX.Y.Z` | `V1.0.0` | `Code/Cargo.toml` (`[workspace.package] version`) & `Code/src-tauri/tauri.conf.json` | `CORE_VERSION` (`db.rs`) -> `SystemStatusReport.backend_version` |
| **Frontend UI (React)** | `VX.Y.Z` | `V1.0.0` | `Code/frontend/package.json` (`version`) | `__APP_FRONTEND_VERSION__` (`vite.config.ts`) -> `FRONTEND_VERSION` (`src/version.ts`) |
| **SQL Schema Revision** | `REVXXX` | `REV006` (`REV001`–`REV006`) | `SQL_REVISIONS` & `LATEST_SQL_REVISION` (`Code/crates/ec-core/src/db.rs`) | `schema_revisions` SQLite table -> `SystemStatusReport.sql_revision` & `sql_revisions` |

---

## 2. Semantic Versioning Rules (`VX.Y.Z`)

Both Backend (`ec-core` / Tauri) and Frontend (`ec-local-crm-frontend`) follow **Semantic Versioning**:

- **MAJOR (`X`)**: Breaking architecture/API changes, major UI overhauls, or non-backward-compatible storage changes.
- **MINOR (`Y`)**: Backward-compatible new features, modules, connectors, or new SQL `REVXXX` additions.
- **PATCH (`Z`)**: Bug fixes, UI polish, translation updates, or performance improvements without breaking changes.

> **Note:** Keep `Code/Cargo.toml` (`[workspace.package] version`) and `Code/src-tauri/tauri.conf.json` (`version`) synchronized on every backend or desktop release.

---

## 3. SQL Schema Revision Ledger (`REVXXX`)

All SQLite schema evolution in `ec-core` is tracked in the `schema_revisions` table created by `run_migrations` in `Code/crates/ec-core/src/db.rs`:

```sql
CREATE TABLE IF NOT EXISTS schema_revisions (
    rev_code TEXT PRIMARY KEY,
    rev_number INTEGER NOT NULL UNIQUE,
    description TEXT NOT NULL,
    core_version TEXT NOT NULL,
    applied_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
);
```

### Current Baseline (`V1.0.0` Schema Revisions `REV001`–`REV006`)
- **`REV001`** (`rev_number = 1`, `core_version = "V1.0.0"`): Initial `ec-core` CRM schema, IT pack & satellite tables.
- **`REV002`** (`rev_number = 2`, `core_version = "V1.0.0"`): Add `time_spent_hours` effort tracking column to `support_cases`.
- **`REV003`** (`rev_number = 3`, `core_version = "V1.0.0"`): Store support case and message timestamps in local time.
- **`REV004`** (`rev_number = 4`, `core_version = "V1.0.0"`): Add `target_completion_date` to `documents` for native quotation backlog.
- **`REV005`** (`rev_number = 5`, `core_version = "V1.0.0"`): Add `is_locked` to `documents` for imported/locked document protection.
- **`REV006`** (`rev_number = 6`, `core_version = "V1.0.0"`): Normalize legacy channel names, attachment types, and payment methods to stable codes.

### How to Add a New SQL Revision (`REV007`, `REV008`, ...)
1. **Increment the revision code** sequentially (`REV007`, `REV008`, ..., zero-padded to 3 digits).
2. **Update `LATEST_SQL_REVISION`** in `Code/crates/ec-core/src/db.rs` to the new `REVXXX` code.
3. **Append an entry to `SQL_REVISIONS`** in `Code/crates/ec-core/src/db.rs` with:
   - `rev_number`: next integer (`7`, `8`, ...)
   - `rev_code`: `"REV007"`
   - `core_version`: target `ec-core` version (e.g., `"V1.1.0"`)
   - `description`: concise summary of the schema change
4. **Keep migrations idempotent**:
   - Use `CREATE TABLE IF NOT EXISTS ...` or check `PRAGMA table_info(...)` / existing `schema_revisions` before running `ALTER TABLE` statements so existing local databases upgrade safely without data loss.
   - Ensure `ec-core` builds and passes migrations under both default features and `--features "it-pack"`.

---

## 4. Inspecting Versions in the Application

In the desktop app, open **Settings** and enable **Show Advanced / System Diagnostics** (`showAdvancedToggle`). The diagnostics panel displays:
- **SQLite WAL Status** (`Operational` / `Connecting...`)
- **Active Environment** (`production` / `development`)
- **Backend Core (Rust)** (`V1.0.0`)
- **Frontend UI (React)** (`V1.0.0`)
- **SQL Schema Revision** (`REV006`)
- **SQL Schema Revision Ledger**: chronological list of applied `REVXXX` entries, their corresponding `core_version`, description, and `applied_at` timestamp.

---

## 5. Release Bump Checklist

1. Update version in `Code/Cargo.toml` (`[workspace.package] version`) and `Code/src-tauri/tauri.conf.json` (`version`).
2. Update version in `Code/frontend/package.json` (`version`).
3. If database schema changed, add the next `REVXXX` entry and update `LATEST_SQL_REVISION` in `Code/crates/ec-core/src/db.rs`.
4. Verify builds:
   - Frontend: `npm run build` in `Code/frontend`
   - Backend core: `cargo check -p ec-core` in `Code`
   - Desktop binary: `cargo build --release -p ec-local-crm-desktop` in `Code`
