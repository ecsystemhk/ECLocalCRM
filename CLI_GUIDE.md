# ECLocalCRM Headless CLI & AI Agent Guide (`ec-crm`)

`ec-crm` (`Code/crates/ec-cli`) is the deterministic headless CLI for **ECLocalCRM**, providing complete command-line and AI-agent coverage across all core CRM modules.

Because SQLite runs with `PRAGMA journal_mode = WAL` and `busy_timeout = 5000`, `ec-crm` can safely run in parallel while the desktop GUI (`EC Local CRM.exe`) is open. Every mutation automatically records an entry in `audit_logs` with `actor_source = "CLI"`.

---

## 1. Global Flags

```powershell
ec-crm.exe [--env <development|production|test_ui|test_memory>] [--base-dir <PATH>] [--json] <SUBCOMMAND>
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `--env` | `development` | Target database environment (`production` uses `<base-dir>/data/database.sqlite` and `<base-dir>/data/vault`). |
| `--base-dir` | Current directory | Directory containing the `data/` folder (e.g. `./Code/target/release`). |
| `--json` | `false` | Formats structured errors as JSON on stdout for machine/agent parsing (successful outputs are always pretty-printed JSON). |

---

## 2. Command Reference by Module

### System Diagnostics, Dashboard, Backups & Audit Logs

```powershell
# Inspect SQLite WAL status, Backend/SQL versions (V1.0.0 / REV006), table count, and numbering previews
ec-crm --env production status

# Get executive dashboard KPIs, monthly revenue, due MA schedules, and low man-day alerts
ec-crm --env production dashboard --as-of 2026-11-24

# View latest 30 audit log entries across GUI and CLI
ec-crm --env production audit --limit 30

# List existing SQLite rolling backups or create a new backup snapshot
ec-crm --env production backup --list
ec-crm --env production backup --keep-last 7
```

---

### Client Directory, 360° Hub & Attachments

```powershell
# Search clients by keyword (matches Customer NO, Company Name, Contact)
ec-crm --env production client list --search "Acme"

# Get a single client by ID or Customer NO
ec-crm --env production client get --customer-no 022

# Add a new client with sample details
ec-crm --env production client add `
  --customer-no "099" `
  --name "Acme Technology Limited" `
  --contact "Alex Wong" `
  --email "alex@acme.example.com" `
  --phone "+1 555 0100" `
  --address "Suite 400, 100 Market Street" `
  --status "Proj: Maintenance"

# Update client details
ec-crm --env production client update --customer-no "099" --phone "+1 555 0199"

# List vault attachments for a client
ec-crm --env production client attachments --customer-no "022"

# Delete a client
ec-crm --env production client delete --customer-no "099"
```

---

### Document Studio (Quotations, Invoices, Receipts, Revisions & PDF Compilation)

```powershell
# Preview next document number
ec-crm --env production numbering preview --doc-type Invoice

# List documents (optionally filter by --doc-type, --client-id, --search)
ec-crm --env production document list --doc-type Invoice --client-id 24

# Get a document and its payment records
ec-crm --env production document get --id 105

# Create an Invoice (and compile .docx & .pdf in one step with --compile)
ec-crm --env production document create `
  --customer-no "022" `
  --doc-type Invoice `
  --description "Annual System Maintenance Service (2026-2027)" `
  --amount "28000.00" `
  --qty "1" `
  --unit "Yr" `
  --compile

# Create a multi-item Man-Day Quotation with Prepared For/By blocks, Discount Label, Payment Terms, and Appendix image
ec-crm --env production document create `
  --customer-no "022" `
  --doc-type Quotation `
  --table-mode manday `
  --reference "ERP Portal Upgrade" `
  --prepared-for "Jane Doe\nAcme Corp\nTel: +852 2000 0000\nEmail: jane@acme.example.com" `
  --discount "1200.00" `
  --discount-label "Special Discount (10% off)" `
  --terms "PAYMENT TERMS: 50% upon confirmation, 50% upon delivery.\nVALIDITY: 30 days from quotation date." `
  --items-json "./quotation_items.json" `
  --appendix-title "Appendix 1 - Architecture Overview" `
  --appendix-image "./appendix.png" `
  --compile

# Or pass a complete JSON payload file directly via --input-json
ec-crm --env production document create --input-json "./quotation_payload.json" --compile

# Update an existing document's line items, remarks, Prepared For/By blocks, or appendix and re-compile
ec-crm --env production document update `
  --id 105 `
  --table-mode manday `
  --discount "1200.00" `
  --discount-label "Special Discount (10% off)" `
  --appendix-image "./updated_appendix.png" `
  --compile

# Create a revision (e.g. Q#2026-00001a) from an existing document
ec-crm --env production document revise --id 105

# Convert a Quotation into an Invoice
ec-crm --env production document convert-to-invoice --id 105 --compile

# Record payment against an Invoice (automatically generates an Official Receipt unless --no-receipt is set)
ec-crm --env production document pay --id 106 --amount "5000.00" --bank-charge "200.00" --net-amount "4800.00" --method "wire_transfer" --reference "WIRE-2026-01"

# Update an existing payment record (e.g., to record bank/PayPal service fees, actual net received, or reference no.)
ec-crm --env production document update-payment --payment-id 42 --bank-charge "142.34" --net-amount "3357.66" --method "paypal" --reference "PP-TXN-8821"

# Compile an existing document by ID into .docx and .pdf
ec-crm --env production document compile --id 106

# List Word (.dotx/.docx) templates or test-generate a sample document
ec-crm --env production template list
ec-crm --env production template test-generate --doc-type Invoice
```

---

### Recurring Maintenance (MA) & Retainer Engine

```powershell
# Search Recurring MA schedules by client/project keyword
ec-crm --env production ma list --search "Acme"

# List all Recurring MA agreements due on or before a target date
ec-crm --env production ma due --as-of 2026-12-31

# Preview (--dry-run) generating the latest Invoice for an upcoming MA schedule
ec-crm --env production ma generate-invoice --id 12 --dry-run

# Generate the actual Invoice for an upcoming MA schedule and compile .docx/.pdf
ec-crm --env production ma generate-invoice --id 12 --compile

# Batch-generate Invoices for all due MA schedules (supports --dry-run)
ec-crm --env production ma batch-generate-due --as-of 2026-11-24 --dry-run
```

---

### Man-Day Service Quotas & Support Cases

```powershell
# Check client Man-Day balance, active packages, and consumption history
ec-crm --env production manday balance --customer-no "022"

# Add a prepaid Man-Day package
ec-crm --env production manday add-package `
  --customer-no "022" `
  --name "2026 Prepaid 10 Man-Day Package" `
  --days "10.00" `
  --rate "4500.00"

# Log a completed service task with FIFO deduction (use --dry-run to preview slices first)
ec-crm --env production manday log `
  --customer-no "022" `
  --days "1.50" `
  --title "Customer Portal SSO Enhancement" `
  --by "Alex" `
  --dry-run

# List, inspect, create, update, attach files, and manage messages on Support Cases
# (2-step vault attachments work directly via repeatable --attach without running `serve`)
ec-crm --env production case list --customer-no "022" --only-active
ec-crm --env production case get --id 1
ec-crm --env production case create `
  --customer-no "022" `
  --title "Export CSV encoding issue" `
  --category "Inquiry" `
  --priority High `
  --status Open `
  --reported-by "Alice Wong" `
  --assigned-to "Alex" `
  --time-spent-hours "0.30" `
  --opened-date "2026-12-28" `
  --message "First line\nSecond line" `
  --attach "C:\path\to\01_screenshot.png" `
  --attach "error_log.txt=C:\path\to\raw.log"
ec-crm --env production case update `
  --id 1 `
  --status Resolved `
  --resolved-date "2026-12-28" `
  --time-spent-hours "0.75" `
  --chargeable false
ec-crm --env production case add-message `
  --case-id 1 `
  --sender "Alex" `
  --role InternalNote `
  --body "Deployed hotfix and verified UTF-8 BOM." `
  --attach "C:\path\to\verification.png"
# For multi-paragraph notes containing Windows paths (e.g. C:\new\folder, \\nas01\share),
# --message-file (on case create) or --body-file (on add-message / update-message) is the
# deterministic, recommended route (reads UTF-8 verbatim, strips BOM, normalizes CRLF -> LF).
ec-crm --env production case add-message `
  --case-id 1 `
  --sender "Alex" `
  --role InternalNote `
  --body-file "C:\path\to\note.txt"
ec-crm --env production case update-message --message-id 2 --body "Updated investigation note."
ec-crm --env production case delete-message --message-id 2
ec-crm --env production case deduct-mandays --case-id 1 --days "0.50" --by "Alex"
```

---

### Domain / SSL / Web Hosting Expiry Ledger & Local Integrations

```powershell
# List all Domain, SSL & Web Hosting expiry entries (or filter by --customer-no / --client-id)
ec-crm --env production domain-ssl list --customer-no "008"

# Add a Domain, SSL, or WebHosting expiry entry
ec-crm --env production domain-ssl add `
  --customer-no "008" `
  --item-type "WebHosting" `
  --domain-name "portal.acme.example.com" `
  --provider "CloudHost" `
  --reference-link "https://cp.example.com/" `
  --expiry-date "2027-08-19"

# Renew an entry by +1 year
ec-crm --env production domain-ssl renew --id 2 --years 1

# Local Integration Hub actions
ec-crm --env production integration list
ec-crm --env production integration probe-ssl
ec-crm --env production integration outlook-draft --document-id 106
```
