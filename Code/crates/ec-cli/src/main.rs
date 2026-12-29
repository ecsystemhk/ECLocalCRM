use chrono::{NaiveDate, Utc};
use clap::{Parser, Subcommand};
use ec_core::api::build_api_router;
use ec_core::config::{AppEnvironment, EnvironmentConfig};
use ec_core::db::connect_and_migrate;
use ec_core::error::{CrmError, CrmResult};
use ec_core::models::*;
use ec_core::numbering::NumberingPatternEngine;
use ec_core::repositories::*;
use rust_decimal::Decimal;
use serde_json::json;
use std::path::PathBuf;
use std::str::FromStr;
use std::time::Duration;

#[derive(Parser)]
#[command(name = "ec-crm", version, about = "ECLocalCRM Headless CLI & Local API Server")]
struct Cli {
    /// Target environment: development, test_ui, test_memory, production
    #[arg(long, default_value = "development", global = true)]
    env: String,

    /// Base directory for data folder resolution
    #[arg(long, global = true)]
    base_dir: Option<PathBuf>,

    /// Output deterministic machine-readable JSON
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Inspect database status, WAL mode, versions (VX.Y.Z / REVXXX), tables, and numbering previews
    Status,

    /// Inspect executive dashboard KPIs, revenue, due MA schedules, and low man-day alerts
    Dashboard {
        #[arg(long)]
        as_of: Option<String>,
    },

    /// View chronological activity audit logs across GUI and CLI
    Audit {
        #[arg(long, default_value_t = 30)]
        limit: i64,
    },

    /// Manage clients and client attachments
    Client {
        #[command(subcommand)]
        action: ClientCommands,
    },

    /// Manage Quotations, Invoices, Receipts, revisions, payments, and Docx/PDF compilation
    Document {
        #[command(subcommand)]
        action: DocumentCommands,
    },

    /// Preview or configure document numbering patterns
    Numbering {
        #[command(subcommand)]
        action: NumberingCommands,
    },

    /// Inspect Word (.dotx/.docx) templates and compile sample Docx/PDF documents
    Template {
        #[command(subcommand)]
        action: TemplateCommands,
    },

    /// Manage Recurring Maintenance (MA) schedules and generate due invoices
    Ma {
        #[command(subcommand)]
        action: MaCommands,
    },

    /// Manage Man-Day packages and task completion deductions
    Manday {
        #[command(subcommand)]
        action: MandayCommands,
    },

    /// Manage Support Cases, communication threads, and case man-day deductions
    Case {
        #[command(subcommand)]
        action: CaseCommands,
    },

    /// Manage Domain, SSL Certificate & Web Hosting expiry ledger
    DomainSsl {
        #[command(subcommand)]
        action: DomainSslCommands,
    },

    /// Local Integration Hub (SSL probe, Outlook COM draft)
    Integration {
        #[command(subcommand)]
        action: IntegrationCommands,
    },

    /// Create a rolling SQLite database backup (or list existing snapshots with --list)
    Backup {
        #[arg(long, default_value_t = 7)]
        keep_last: usize,
        #[arg(long)]
        list: bool,
    },

    /// Run embedded HTTP API server (for Playwright UI E2E tests and local automation)
    Serve {
        #[arg(long, default_value_t = 3721)]
        port: u16,
    },
}

#[derive(Subcommand)]
enum ClientCommands {
    /// List or search clients
    List {
        #[arg(long)]
        search: Option<String>,
        #[arg(long)]
        status: Option<String>,
        #[arg(long)]
        include_hidden: bool,
    },
    /// Get a single client by --id or --customer-no
    Get {
        #[arg(long)]
        id: Option<i64>,
        #[arg(long)]
        customer_no: Option<String>,
    },
    /// Create a new client
    Add {
        #[arg(long)]
        customer_no: Option<String>,
        #[arg(long)]
        name: String,
        #[arg(long)]
        contact: Option<String>,
        #[arg(long)]
        email: Option<String>,
        #[arg(long)]
        phone: Option<String>,
        #[arg(long)]
        address: Option<String>,
        #[arg(long, default_value = "Active")]
        status: String,
        #[arg(long)]
        notes: Option<String>,
        #[arg(long)]
        case_pattern: Option<String>,
        #[arg(long)]
        hidden: bool,
    },
    /// Update an existing client by --id or --customer-no
    Update {
        #[arg(long)]
        id: Option<i64>,
        #[arg(long)]
        customer_no: Option<String>,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        contact: Option<String>,
        #[arg(long)]
        email: Option<String>,
        #[arg(long)]
        phone: Option<String>,
        #[arg(long)]
        address: Option<String>,
        #[arg(long)]
        status: Option<String>,
        #[arg(long)]
        notes: Option<String>,
    },
    /// Delete a client by --id or --customer-no
    Delete {
        #[arg(long)]
        id: Option<i64>,
        #[arg(long)]
        customer_no: Option<String>,
    },
    /// List vault attachments for a client
    Attachments {
        #[arg(long)]
        id: Option<i64>,
        #[arg(long)]
        customer_no: Option<String>,
    },
}

#[derive(Subcommand)]
enum DocumentCommands {
    /// List documents (Quotations, Invoices, Receipts)
    List {
        #[arg(long)]
        doc_type: Option<String>,
        #[arg(long)]
        client_id: Option<i64>,
        #[arg(long)]
        search: Option<String>,
        #[arg(long)]
        all_revisions: bool,
    },
    /// Get a document and its payment records by ID
    Get {
        #[arg(long)]
        id: i64,
    },
    /// Create a Quotation, Invoice, or Receipt (and optionally compile to .docx/.pdf)
    Create {
        #[arg(long)]
        client_id: Option<i64>,
        #[arg(long)]
        customer_no: Option<String>,
        #[arg(long, default_value = "Invoice")]
        doc_type: String,
        #[arg(long)]
        description: Option<String>,
        #[arg(long)]
        amount: Option<String>,
        #[arg(long, default_value = "1")]
        qty: String,
        #[arg(long, default_value = "Job")]
        unit: String,
        #[arg(long)]
        issue_date: Option<String>,
        #[arg(long)]
        due_date: Option<String>,
        #[arg(long)]
        reference: Option<String>,
        #[arg(long)]
        notes: Option<String>,
        #[arg(long)]
        terms: Option<String>,
        #[arg(long)]
        currency: Option<String>,
        #[arg(long)]
        discount: Option<String>,
        #[arg(long)]
        discount_label: Option<String>,
        #[arg(long)]
        prepared_for: Option<String>,
        #[arg(long)]
        prepared_by: Option<String>,
        /// Table layout mode: standard, simplified, or manday
        #[arg(long)]
        table_mode: Option<String>,
        #[arg(long)]
        appendix_title: Option<String>,
        /// Path to an image file (.png/.jpg/.webp/.gif) or data:image/... URI
        #[arg(long)]
        appendix_image: Option<String>,
        /// JSON string or file path for full CreateDocumentInput payload
        #[arg(long)]
        input_json: Option<String>,
        /// JSON array string or file path for multi-item DocumentItemInput list
        #[arg(long)]
        items_json: Option<String>,
        #[arg(long)]
        custom_doc_number: Option<String>,
        #[arg(long)]
        compile: bool,
    },
    /// Update an existing document's items, metadata, remarks, or appendix (and optionally re-compile)
    Update {
        #[arg(long)]
        id: i64,
        #[arg(long)]
        status: Option<String>,
        #[arg(long)]
        issue_date: Option<String>,
        #[arg(long)]
        due_date: Option<String>,
        #[arg(long)]
        reference: Option<String>,
        #[arg(long)]
        notes: Option<String>,
        #[arg(long)]
        terms: Option<String>,
        #[arg(long)]
        discount: Option<String>,
        #[arg(long)]
        discount_label: Option<String>,
        #[arg(long)]
        prepared_for: Option<String>,
        #[arg(long)]
        prepared_by: Option<String>,
        /// Table layout mode: standard, simplified, or manday
        #[arg(long)]
        table_mode: Option<String>,
        #[arg(long)]
        appendix_title: Option<String>,
        /// Path to an image file (.png/.jpg/.webp/.gif) or data:image/... URI
        #[arg(long)]
        appendix_image: Option<String>,
        #[arg(long)]
        clear_appendix: bool,
        /// JSON string or file path for partial UpdateDocumentMetadataInput payload
        #[arg(long)]
        input_json: Option<String>,
        /// JSON array string or file path for replacement DocumentItemInput list
        #[arg(long)]
        items_json: Option<String>,
        #[arg(long)]
        compile: bool,
    },
    /// Create a new revision (e.g. 2026_0001a) from an existing document
    Revise {
        #[arg(long)]
        id: i64,
        #[arg(long)]
        variant_tag: Option<String>,
    },
    /// Convert an accepted Quotation into an Invoice
    ConvertToInvoice {
        #[arg(long)]
        id: i64,
        #[arg(long)]
        compile: bool,
    },
    /// Record a payment against an Invoice (and optionally generate an Official Receipt)
    Pay {
        #[arg(long)]
        id: i64,
        #[arg(long)]
        amount: String,
        #[arg(long)]
        bank_charge: Option<String>,
        #[arg(long)]
        net_amount: Option<String>,
        #[arg(long)]
        date: Option<String>,
        #[arg(long, default_value = "bank_transfer")]
        method: String,
        #[arg(long)]
        reference: Option<String>,
        #[arg(long)]
        notes: Option<String>,
        #[arg(long)]
        no_receipt: bool,
    },
    /// Update an existing payment record by payment ID
    UpdatePayment {
        #[arg(long)]
        payment_id: i64,
        #[arg(long)]
        amount: String,
        #[arg(long)]
        bank_charge: Option<String>,
        #[arg(long)]
        net_amount: Option<String>,
        #[arg(long)]
        date: String,
        #[arg(long, default_value = "bank_transfer")]
        method: String,
        #[arg(long)]
        reference: Option<String>,
        #[arg(long)]
        notes: Option<String>,
    },
    /// Compile an existing document into .docx and .pdf files
    Compile {
        #[arg(long)]
        id: i64,
        #[arg(long)]
        template_id: Option<i64>,
    },
    /// Delete a document by ID
    Delete {
        #[arg(long)]
        id: i64,
    },
}

#[derive(Subcommand)]
enum NumberingCommands {
    Preview {
        #[arg(long, default_value = "Invoice")]
        doc_type: String,
        #[arg(long)]
        pattern: Option<String>,
        #[arg(long)]
        policy: Option<String>,
        #[arg(long)]
        date: Option<String>,
    },
}

#[derive(Subcommand)]
enum TemplateCommands {
    List,
    TestGenerate {
        #[arg(long, default_value = "Invoice")]
        doc_type: String,
    },
}

#[derive(Subcommand)]
enum MaCommands {
    /// List Recurring MA schedules (optionally filtered by client or search keyword)
    List {
        #[arg(long)]
        search: Option<String>,
        #[arg(long)]
        client_id: Option<i64>,
        #[arg(long)]
        all: bool,
    },
    /// List Recurring MA schedules due on or before --as-of date
    Due {
        #[arg(long)]
        as_of: Option<String>,
    },
    /// Create a Recurring MA schedule for a client
    Create {
        #[arg(long)]
        client_id: Option<i64>,
        #[arg(long)]
        customer_no: Option<String>,
        #[arg(long)]
        title: String,
        #[arg(long)]
        amount: String,
        #[arg(long)]
        next_billing_date: String,
        #[arg(long, default_value = "Yearly")]
        frequency: String,
        #[arg(long, default_value_t = 1)]
        billing_day: i64,
        #[arg(long)]
        project_name: Option<String>,
        #[arg(long)]
        with_hosting: bool,
        #[arg(long)]
        hosting_provider: Option<String>,
        #[arg(long, default_value = "0.00")]
        hosting_cost: String,
        #[arg(long)]
        domain_url: Option<String>,
        #[arg(long)]
        ssl_expiry: Option<String>,
        #[arg(long)]
        domain_expiry: Option<String>,
    },
    /// Generate the latest Invoice for a Recurring MA schedule (supports --dry-run and --compile)
    GenerateInvoice {
        #[arg(long)]
        id: i64,
        #[arg(long)]
        issue_date: Option<String>,
        #[arg(long)]
        compile: bool,
        #[arg(long)]
        dry_run: bool,
    },
    /// Batch-generate Invoices for all due Recurring MA schedules as of a date
    BatchGenerateDue {
        #[arg(long)]
        as_of: Option<String>,
        #[arg(long)]
        dry_run: bool,
    },
    /// Delete a Recurring MA schedule by ID
    Delete {
        #[arg(long)]
        id: i64,
    },
}

#[derive(Subcommand)]
enum MandayCommands {
    AddPackage {
        #[arg(long)]
        client_id: Option<i64>,
        #[arg(long)]
        customer_no: Option<String>,
        #[arg(long)]
        name: String,
        #[arg(long)]
        days: String,
        #[arg(long, default_value = "4500.00")]
        rate: String,
        #[arg(long)]
        project_name: Option<String>,
        #[arg(long)]
        date: Option<String>,
        #[arg(long)]
        expiry: Option<String>,
    },
    Balance {
        #[arg(long)]
        client_id: Option<i64>,
        #[arg(long)]
        customer_no: Option<String>,
    },
    Log {
        #[arg(long)]
        client_id: Option<i64>,
        #[arg(long)]
        customer_no: Option<String>,
        #[arg(long)]
        days: String,
        #[arg(long)]
        title: String,
        #[arg(long)]
        project_name: Option<String>,
        #[arg(long)]
        by: Option<String>,
        #[arg(long)]
        reference: Option<String>,
        #[arg(long)]
        date: Option<String>,
        #[arg(long)]
        allow_overage: bool,
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Subcommand)]
enum CaseCommands {
    /// List support cases
    List {
        #[arg(long)]
        client_id: Option<i64>,
        #[arg(long)]
        customer_no: Option<String>,
        #[arg(long)]
        project_name: Option<String>,
        #[arg(long)]
        status: Option<String>,
        #[arg(long)]
        search: Option<String>,
        #[arg(long)]
        only_active: bool,
        #[arg(long)]
        only_chargeable: bool,
    },
    /// Get support case detail, messages, attachments, and man-day logs
    Get {
        #[arg(long)]
        id: i64,
    },
    /// Create a new support case
    Create {
        #[arg(long)]
        client_id: Option<i64>,
        #[arg(long)]
        customer_no: Option<String>,
        #[arg(long)]
        title: String,
        #[arg(long)]
        project_name: Option<String>,
        #[arg(long, default_value = "General")]
        category: String,
        #[arg(long, default_value = "Medium")]
        priority: String,
        #[arg(long, default_value = "Open")]
        status: String,
        #[arg(long)]
        reported_by: Option<String>,
        #[arg(long)]
        assigned_to: Option<String>,
        #[arg(long)]
        chargeable: bool,
        #[arg(long)]
        estimated_days: Option<String>,
        #[arg(long)]
        time_spent_hours: Option<String>,
        #[arg(long)]
        opened_date: Option<String>,
        #[arg(long)]
        resolved_date: Option<String>,
        #[arg(long)]
        custom_case_number: Option<String>,
        #[arg(long)]
        sender_role: Option<String>,
        #[arg(long)]
        sender_name: Option<String>,
        #[arg(long, conflicts_with = "message_file")]
        message: Option<String>,
        /// Read initial message verbatim from a UTF-8 text file (preserves Windows paths & multiline text)
        #[arg(long, conflicts_with = "message")]
        message_file: Option<PathBuf>,
        /// Attach file(s) to the initial message (repeatable; supports <custom_name>=<path> or <path>)
        #[arg(long = "attach")]
        attach: Vec<String>,
    },
    /// Update an existing support case (partial patch merged with current fields)
    Update {
        #[arg(long)]
        id: i64,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        project_name: Option<String>,
        #[arg(long)]
        clear_project_name: bool,
        #[arg(long)]
        category: Option<String>,
        #[arg(long)]
        priority: Option<String>,
        #[arg(long)]
        status: Option<String>,
        #[arg(long)]
        reported_by: Option<String>,
        #[arg(long)]
        assigned_to: Option<String>,
        #[arg(long, value_name = "true|false")]
        chargeable: Option<bool>,
        #[arg(long)]
        estimated_days: Option<String>,
        #[arg(long)]
        time_spent_hours: Option<String>,
        #[arg(long)]
        opened_date: Option<String>,
        #[arg(long)]
        resolved_date: Option<String>,
        #[arg(long)]
        clear_resolved_date: bool,
    },
    /// Append a communication message to a support case
    AddMessage {
        #[arg(long, visible_alias = "id")]
        case_id: i64,
        #[arg(long)]
        sender: String,
        #[arg(long, default_value = "Staff")]
        role: String,
        #[arg(long, conflicts_with = "body_file")]
        body: Option<String>,
        /// Read message body verbatim from a UTF-8 text file (preserves Windows paths & multiline text)
        #[arg(long, conflicts_with = "body")]
        body_file: Option<PathBuf>,
        /// Attach file(s) to this message (repeatable; supports <custom_name>=<path> or <path>)
        #[arg(long = "attach")]
        attach: Vec<String>,
    },
    /// Update an existing support case message (partial patch merged with current fields)
    UpdateMessage {
        #[arg(long, visible_alias = "id")]
        message_id: i64,
        #[arg(long)]
        sender: Option<String>,
        #[arg(long)]
        role: Option<String>,
        #[arg(long, conflicts_with = "body_file")]
        body: Option<String>,
        /// Read updated message body verbatim from a UTF-8 text file (preserves Windows paths & multiline text)
        #[arg(long, conflicts_with = "body")]
        body_file: Option<PathBuf>,
        /// Attach additional file(s) to this message (repeatable; supports <custom_name>=<path> or <path>)
        #[arg(long = "attach")]
        attach: Vec<String>,
        /// Remove existing attachment ID(s) from this message (repeatable)
        #[arg(long = "delete-attachment-id")]
        delete_attachment_ids: Vec<i64>,
    },
    /// Delete a support case message and its attachments
    DeleteMessage {
        #[arg(long, visible_alias = "id")]
        message_id: i64,
    },
    /// Deduct man-days for a support case
    DeductMandays {
        #[arg(long, visible_alias = "id")]
        case_id: i64,
        #[arg(long)]
        package_id: Option<i64>,
        #[arg(long)]
        days: String,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        description: Option<String>,
        #[arg(long)]
        by: Option<String>,
        #[arg(long)]
        date: Option<String>,
        #[arg(long)]
        allow_overage: bool,
    },
    /// Delete a support case by ID
    Delete {
        #[arg(long)]
        id: i64,
    },
}

#[derive(Subcommand)]
enum DomainSslCommands {
    /// List Domain, SSL & Web Hosting expiry entries
    List {
        #[arg(long)]
        client_id: Option<i64>,
        #[arg(long)]
        customer_no: Option<String>,
    },
    /// Add a Domain, SSL, or WebHosting expiry entry
    Add {
        #[arg(long)]
        client_id: Option<i64>,
        #[arg(long)]
        customer_no: Option<String>,
        #[arg(long, default_value = "Domain")]
        item_type: String,
        #[arg(long)]
        domain_name: String,
        #[arg(long)]
        expiry_date: String,
        #[arg(long, default_value = "")]
        provider: String,
        #[arg(long)]
        project_name: Option<String>,
        #[arg(long)]
        reference_link: Option<String>,
        #[arg(long)]
        notes: Option<String>,
    },
    /// Renew an entry by +N years (default 1 year)
    Renew {
        #[arg(long)]
        id: i64,
        #[arg(long, default_value_t = 1)]
        years: u32,
    },
    /// Delete a Domain/SSL/Hosting entry by ID
    Delete {
        #[arg(long)]
        id: i64,
    },
}

#[derive(Subcommand)]
enum IntegrationCommands {
    /// List configured integrations
    List,
    /// List defined Domain & SSL Certificate expiry items from database (offline/instant)
    ListSsl,
    /// Run live TLS/SSL & Domain expiration check across Recurring MA endpoints
    ProbeSsl,
    /// Open a draft email in Microsoft Outlook Desktop (COM/MAPI)
    OutlookDraft {
        #[arg(long)]
        document_id: Option<i64>,
        #[arg(long)]
        client_id: Option<i64>,
        #[arg(long)]
        to: Option<String>,
        #[arg(long)]
        subject: Option<String>,
        #[arg(long)]
        body: Option<String>,
    },
}

#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct CliDocumentItemJson {
    item_code: Option<String>,
    description: String,
    quantity: Option<Decimal>,
    unit: Option<String>,
    unit_price: Option<Decimal>,
    discount_rate: Option<Decimal>,
}

impl From<CliDocumentItemJson> for DocumentItemInput {
    fn from(v: CliDocumentItemJson) -> Self {
        Self {
            item_code: v.item_code,
            description: v.description,
            quantity: v.quantity.unwrap_or(Decimal::ONE),
            unit: v.unit.unwrap_or_else(|| "Job".to_string()),
            unit_price: v.unit_price.unwrap_or(Decimal::ZERO),
            discount_rate: v.discount_rate.unwrap_or(Decimal::ZERO),
        }
    }
}

#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct CliCreateDocumentJson {
    client_id: Option<i64>,
    customer_no: Option<String>,
    doc_type: Option<String>,
    custom_doc_number: Option<String>,
    reference: Option<String>,
    issue_date: Option<String>,
    due_date: Option<String>,
    currency: Option<String>,
    discount_amount: Option<Decimal>,
    discount_label: Option<String>,
    terms_conditions: Option<String>,
    notes: Option<String>,
    prepared_for: Option<String>,
    prepared_by: Option<String>,
    items: Vec<CliDocumentItemJson>,
    appendix_title: Option<String>,
    appendix_image_data: Option<String>,
    appendix_image_path: Option<String>,
    hide_qty_price: Option<bool>,
    manday_table_mode: Option<bool>,
    table_mode: Option<String>,
    target_completion_date: Option<String>,
    is_locked: Option<bool>,
}

#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct CliUpdateDocumentJson {
    issue_date: Option<String>,
    status: Option<String>,
    due_date: Option<String>,
    reference: Option<String>,
    discount_amount: Option<Decimal>,
    discount_label: Option<String>,
    terms_conditions: Option<String>,
    notes: Option<String>,
    prepared_for: Option<String>,
    prepared_by: Option<String>,
    items: Option<Vec<CliDocumentItemJson>>,
    appendix_title: Option<String>,
    appendix_image_data: Option<String>,
    appendix_image_path: Option<String>,
    clear_appendix: Option<bool>,
    hide_qty_price: Option<bool>,
    manday_table_mode: Option<bool>,
    table_mode: Option<String>,
    target_completion_date: Option<String>,
    is_locked: Option<bool>,
}

fn read_cli_text_file(path: &std::path::Path) -> CrmResult<String> {
    let raw = std::fs::read_to_string(path).map_err(|e| {
        CrmError::Validation(format!("Failed to read text file '{}': {}", path.display(), e))
    })?;
    let stripped = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
    Ok(stripped.replace("\r\n", "\n"))
}

fn is_windows_path_backslash(s: &str, bs_pos: usize) -> bool {
    let bytes = s.as_bytes();
    let tok_start = s[..bs_pos]
        .rfind(|c: char| c.is_whitespace())
        .map(|i| i + s[i..].chars().next().map(|ch| ch.len_utf8()).unwrap_or(1))
        .unwrap_or(0);
    let tok_end = s[bs_pos..]
        .find(|c: char| c.is_whitespace())
        .map(|rel| bs_pos + rel)
        .unwrap_or(s.len());
    let raw_tok = &s[tok_start..tok_end];
    let lead_trim = raw_tok
        .find(|c: char| !matches!(c, '(' | '[' | '<' | '"' | '\''))
        .unwrap_or(raw_tok.len());
    let tok_abs_start = tok_start + lead_trim;
    let tok = &s[tok_abs_start..tok_end];

    let tok_bytes = tok.as_bytes();
    let is_drive_path = tok_bytes.len() >= 3
        && tok_bytes[0].is_ascii_alphabetic()
        && tok_bytes[1] == b':'
        && tok_bytes[2] == b'\\';
    let is_unc_path = tok_bytes.len() >= 4
        && tok_bytes[0] == b'\\'
        && tok_bytes[1] == b'\\'
        && (tok_bytes[2].is_ascii_alphanumeric()
            || matches!(tok_bytes[2], b'.' | b'_' | b'-'))
        && tok[2..].contains('\\');
    let rel_pos = bs_pos.saturating_sub(tok_abs_start);
    let is_rel_dot_prefix = (tok.starts_with(r".\") && rel_pos == 1)
        || (tok.starts_with(r"..\") && rel_pos == 2);

    if is_rel_dot_prefix {
        return true;
    }

    if bs_pos > tok_abs_start {
        let prev_char = s[tok_abs_start..bs_pos].chars().last();
        let is_drive_colon = rel_pos == 2 && is_drive_path;
        if let Some(ch) = prev_char {
            if matches!(ch, '.' | ',' | ';' | '!' | '?' | ')' | ']' | '"' | '\'')
                || (ch == ':' && !is_drive_colon)
            {
                return false;
            }
        }
        // Treat `\n` right after a filename extension (e.g. `config.json\nDone`) as a line break
        // when nothing after `\n` contains another path separator.
        let segment_before = tok[..rel_pos].rsplit('\\').next().unwrap_or("");
        let rest_after = &tok[rel_pos + 1..];
        if !rest_after.contains('\\') {
            if let Some((_, ext)) = segment_before.rsplit_once('.') {
                if (2..=5).contains(&ext.len())
                    && ext.bytes().all(|b| b.is_ascii_alphabetic())
                    && segment_before.len() > ext.len() + 1
                {
                    return false;
                }
            }
        }
    }

    if is_drive_path || is_unc_path {
        return true;
    }

    if tok.starts_with(r".\") || tok.starts_with(r"..\") {
        return true;
    }

    let mut i = 0;
    while i < tok_bytes.len() {
        if tok_bytes[i] == b'\\' {
            if i + 1 < tok_bytes.len() && tok_bytes[i + 1] == b'\\' {
                i += 2;
                continue;
            }
            let abs = tok_abs_start + i;
            if abs != bs_pos {
                let next = tok_bytes.get(i + 1).copied();
                let is_esc_rn = next == Some(b'r')
                    && tok_bytes.get(i + 2) == Some(&b'\\')
                    && tok_bytes.get(i + 3) == Some(&b'n');
                if next != Some(b'n') && !is_esc_rn {
                    return true;
                }
            }
        }
        i += 1;
    }
    let _ = bytes;
    false
}

fn normalize_cli_multiline(s: &str) -> String {
    if s.contains('\n') {
        return s.replace("\r\n", "\n");
    }
    let mut out = String::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            if i + 1 < bytes.len() && bytes[i + 1] == b'\\' {
                if i + 2 < bytes.len() && bytes[i + 2] == b'n' && !is_windows_path_backslash(s, i) {
                    out.push_str(r"\n");
                    i += 3;
                    continue;
                }
                if i + 5 < bytes.len()
                    && bytes[i + 2] == b'r'
                    && bytes[i + 3] == b'\\'
                    && bytes[i + 4] == b'\\'
                    && bytes[i + 5] == b'n'
                    && !is_windows_path_backslash(s, i)
                {
                    out.push_str(r"\r\n");
                    i += 6;
                    continue;
                }
                out.push_str(r"\\");
                i += 2;
                continue;
            }
            if i + 3 < bytes.len()
                && bytes[i + 1] == b'r'
                && bytes[i + 2] == b'\\'
                && bytes[i + 3] == b'n'
                && !is_windows_path_backslash(s, i)
            {
                out.push('\n');
                i += 4;
                continue;
            }
            if i + 1 < bytes.len() && bytes[i + 1] == b'n' && !is_windows_path_backslash(s, i) {
                out.push('\n');
                i += 2;
                continue;
            }
        }
        let ch = s[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn read_json_arg_or_file<T: serde::de::DeserializeOwned>(raw: &str) -> CrmResult<T> {
    let trimmed = raw.trim();
    let payload = if std::path::Path::new(trimmed).exists() {
        std::fs::read_to_string(trimmed)?
    } else {
        trimmed.to_string()
    };
    serde_json::from_str::<T>(&payload)
        .map_err(|e| CrmError::Validation(format!("Invalid JSON input: {}", e)))
}

fn load_appendix_image_arg(raw: &str) -> CrmResult<String> {
    let trimmed = raw.trim();
    if trimmed.starts_with("data:image/") {
        return Ok(trimmed.to_string());
    }
    let path = std::path::Path::new(trimmed);
    let bytes = std::fs::read(path)?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png")
        .to_ascii_lowercase();
    let mime = match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        _ => "image/png",
    };
    let b64 = ec_core::pdf_engine::PdfConverterEngine::encode_base64(&bytes);
    Ok(format!("data:{};base64,{}", mime, b64))
}

fn parse_table_mode(mode: &str) -> CrmResult<(bool, bool)> {
    match mode.trim().to_ascii_lowercase().as_str() {
        "standard" => Ok((false, false)),
        "simplified" => Ok((true, false)),
        "manday" | "man-day" => Ok((false, true)),
        other => Err(CrmError::Validation(format!(
            "Invalid --table-mode '{}': expected standard, simplified, or manday.",
            other
        ))),
    }
}

fn parse_cli_decimal(field_name: &str, raw: &str) -> CrmResult<Decimal> {
    Decimal::from_str(raw.trim())
        .map_err(|_| CrmError::Validation(format!("Invalid {}: '{}'", field_name, raw)))
}

async fn stage_cli_attachments(dal: &SqliteDal, specs: &[String]) -> CrmResult<Vec<String>> {
    let mut tokens = Vec::with_capacity(specs.len());
    for raw in specs {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(CrmError::Validation("Attachment path cannot be empty.".into()));
        }
        let (file_name, file_path) = if std::path::Path::new(trimmed).is_file() {
            let p = PathBuf::from(trimmed);
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .ok_or_else(|| {
                    CrmError::Validation(format!("Invalid attachment path: '{}'", trimmed))
                })?;
            (name, p)
        } else if let Some((custom_name, raw_path)) = trimmed.split_once('=') {
            let cn = custom_name.trim();
            let rp = raw_path.trim().trim_matches('"');
            if cn.len() > 1 && !cn.contains(['\\', '/']) && !rp.is_empty() {
                (cn.to_string(), PathBuf::from(rp))
            } else {
                let p = PathBuf::from(trimmed.trim_matches('"'));
                let name = p
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .ok_or_else(|| {
                        CrmError::Validation(format!("Invalid attachment path: '{}'", trimmed))
                    })?;
                (name, p)
            }
        } else {
            let p = PathBuf::from(trimmed.trim_matches('"'));
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .ok_or_else(|| {
                    CrmError::Validation(format!("Invalid attachment path: '{}'", trimmed))
                })?;
            (name, p)
        };
        let meta = std::fs::metadata(&file_path).map_err(|e| {
            CrmError::Validation(format!(
                "Failed to access attachment '{}': {}",
                file_path.display(),
                e
            ))
        })?;
        const MAX_CLI_ATTACHMENT_BYTES: u64 = 50 * 1024 * 1024;
        if meta.len() > MAX_CLI_ATTACHMENT_BYTES {
            return Err(CrmError::Validation(format!(
                "Attachment '{}' exceeds the 50 MB limit ({} bytes).",
                file_path.display(),
                meta.len()
            )));
        }
        let bytes = std::fs::read(&file_path).map_err(|e| {
            CrmError::Validation(format!(
                "Failed to read attachment '{}': {}",
                file_path.display(),
                e
            ))
        })?;
        let staged = dal.stage_attachment(&file_name, &bytes).await?;
        tokens.push(staged.staging_token);
    }
    Ok(tokens)
}

async fn resolve_client(
    dal: &SqliteDal,
    id: Option<i64>,
    customer_no: Option<&str>,
) -> CrmResult<Client> {
    if let Some(cid) = id {
        dal.get_client(cid).await
    } else if let Some(cno) = customer_no {
        dal.get_client_by_customer_no(cno).await
    } else {
        Err(CrmError::Validation(
            "Either --id / --client-id or --customer-no must be provided.".to_string(),
        ))
    }
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    let app_env = AppEnvironment::from_str_name(&cli.env);
    let base_dir = cli
        .base_dir
        .clone()
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));

    let config = EnvironmentConfig::resolve(app_env, &base_dir);
    if app_env == AppEnvironment::TestUi && matches!(cli.command, Commands::Serve { .. }) {
        if let Some(ref db_path) = config.database_path {
            let _ = std::fs::remove_file(db_path);
            let _ = std::fs::remove_file(format!("{}-wal", db_path.to_string_lossy()));
            let _ = std::fs::remove_file(format!("{}-shm", db_path.to_string_lossy()));
        }
        let _ = std::fs::remove_dir_all(&config.vault_root);
    }
    let pool = match connect_and_migrate(&config).await {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{}", serde_json::to_string_pretty(&e.to_structured()).unwrap());
            std::process::exit(1);
        }
    };

    let dal = SqliteDal::new(pool, config);
    // Startup hygiene: purge uncommitted staging files older than 24h
    let _ = dal.purge_expired_staging(Duration::from_secs(24 * 3600)).await;

    if let Err(err) = execute_command(&cli, &dal).await {
        let structured = err.to_structured();
        if cli.json {
            println!("{}", serde_json::to_string_pretty(&structured).unwrap());
        } else {
            eprintln!("[{}] {}", structured.error_code, structured.message);
        }
        std::process::exit(1);
    }
}

async fn execute_command(cli: &Cli, dal: &SqliteDal) -> CrmResult<()> {
    let today_str = || Utc::now().date_naive().to_string();

    match &cli.command {
        Commands::Status => {
            let status = dal.system_status().await?;
            println!("{}", serde_json::to_string_pretty(&status).unwrap());
        }
        Commands::Dashboard { as_of } => {
            let dt = as_of.clone().unwrap_or_else(today_str);
            let summary = dal.get_dashboard_summary(&dt).await?;
            println!("{}", serde_json::to_string_pretty(&summary).unwrap());
        }
        Commands::Audit { limit } => {
            let logs = dal.list_logs(*limit).await?;
            println!("{}", serde_json::to_string_pretty(&logs).unwrap());
        }
        Commands::Client { action } => match action {
            ClientCommands::List {
                search,
                status,
                include_hidden,
            } => {
                let list = dal
                    .list_clients(ClientFilter {
                        search: search.clone(),
                        status: status.clone(),
                        only_visible: if *include_hidden { None } else { Some(true) },
                    })
                    .await?;
                println!("{}", serde_json::to_string_pretty(&list).unwrap());
            }
            ClientCommands::Get { id, customer_no } => {
                let client = resolve_client(dal, *id, customer_no.as_deref()).await?;
                println!("{}", serde_json::to_string_pretty(&client).unwrap());
            }
            ClientCommands::Add {
                customer_no,
                name,
                contact,
                email,
                phone,
                address,
                status,
                notes,
                case_pattern,
                hidden,
            } => {
                let client = dal
                    .create_client(
                        CreateClientInput {
                            customer_no: customer_no.clone(),
                            company_name: name.clone(),
                            contact_person: contact.clone(),
                            email: email.clone(),
                            phone: phone.clone(),
                            billing_address: address.clone(),
                            is_visible: Some(!*hidden),
                            status: Some(status.clone()),
                            notes: notes.clone(),
                            projects: None,
                            case_pattern: case_pattern.clone(),
                            payment_term: None,
                            external_source: None,
                            external_id: None,
                        },
                        ActorSource::Cli,
                    )
                    .await?;
                println!("{}", serde_json::to_string_pretty(&client).unwrap());
            }
            ClientCommands::Update {
                id,
                customer_no,
                name,
                contact,
                email,
                phone,
                address,
                status,
                notes,
            } => {
                let existing = resolve_client(dal, *id, customer_no.as_deref()).await?;
                let updated = dal
                    .update_client(
                        existing.id,
                        UpdateClientInput {
                            customer_no: customer_no.clone().or(existing.customer_no),
                            company_name: name.clone().unwrap_or(existing.company_name),
                            contact_person: contact.clone().or(existing.contact_person),
                            email: email.clone().or(existing.email),
                            phone: phone.clone().or(existing.phone),
                            billing_address: address.clone().or(existing.billing_address),
                            is_visible: existing.is_visible,
                            status: status.clone().unwrap_or(existing.status),
                            notes: notes.clone().or(existing.notes),
                            projects: Some(existing.projects),
                            case_pattern: existing.case_pattern,
                            payment_term: existing.payment_term,
                        },
                        ActorSource::Cli,
                    )
                    .await?;
                println!("{}", serde_json::to_string_pretty(&updated).unwrap());
            }
            ClientCommands::Delete { id, customer_no } => {
                let existing = resolve_client(dal, *id, customer_no.as_deref()).await?;
                dal.delete_client(existing.id, ActorSource::Cli).await?;
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({ "ok": true, "deleted_client_id": existing.id })).unwrap()
                );
            }
            ClientCommands::Attachments { id, customer_no } => {
                let existing = resolve_client(dal, *id, customer_no.as_deref()).await?;
                let attachments = dal.list_client_attachments(existing.id).await?;
                println!("{}", serde_json::to_string_pretty(&attachments).unwrap());
            }
        },
        Commands::Document { action } => match action {
            DocumentCommands::List {
                doc_type,
                client_id,
                search,
                all_revisions,
            } => {
                let mut docs = dal.list_documents(doc_type.clone(), !*all_revisions).await?;
                if let Some(cid) = client_id {
                    docs.retain(|d| d.client_id == *cid);
                }
                if let Some(q) = search.as_ref().map(|s| s.to_lowercase()) {
                    docs.retain(|d| {
                        d.doc_number.to_lowercase().contains(&q)
                            || d.reference.as_deref().unwrap_or("").to_lowercase().contains(&q)
                            || d.notes.as_deref().unwrap_or("").to_lowercase().contains(&q)
                    });
                }
                println!("{}", serde_json::to_string_pretty(&docs).unwrap());
            }
            DocumentCommands::Get { id } => {
                let doc = dal.get_document(*id).await?;
                let payments = dal.list_document_payments(*id).await.unwrap_or_default();
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "document": doc,
                        "payments": payments
                    }))
                    .unwrap()
                );
            }
            DocumentCommands::Create {
                client_id,
                customer_no,
                doc_type,
                description,
                amount,
                qty,
                unit,
                issue_date,
                due_date,
                reference,
                notes,
                terms,
                currency,
                discount,
                discount_label,
                prepared_for,
                prepared_by,
                table_mode,
                appendix_title,
                appendix_image,
                input_json,
                items_json,
                custom_doc_number,
                compile,
            } => {
                let json_cfg = match input_json {
                    Some(raw) => Some(read_json_arg_or_file::<CliCreateDocumentJson>(raw)?),
                    None => None,
                };
                let eff_client_id = client_id.or_else(|| json_cfg.as_ref().and_then(|c| c.client_id));
                let eff_customer_no = customer_no
                    .as_deref()
                    .or_else(|| json_cfg.as_ref().and_then(|c| c.customer_no.as_deref()));
                let client = resolve_client(dal, eff_client_id, eff_customer_no).await?;

                let mut items: Vec<DocumentItemInput> = if let Some(raw_items) = items_json {
                    read_json_arg_or_file::<Vec<CliDocumentItemJson>>(raw_items)?
                        .into_iter()
                        .map(DocumentItemInput::from)
                        .collect()
                } else if let Some(ref cfg) = json_cfg {
                    cfg.items
                        .iter()
                        .map(|it| DocumentItemInput {
                            item_code: it.item_code.clone(),
                            description: it.description.clone(),
                            quantity: it.quantity.unwrap_or(Decimal::ONE),
                            unit: it.unit.clone().unwrap_or_else(|| "Job".to_string()),
                            unit_price: it.unit_price.unwrap_or(Decimal::ZERO),
                            discount_rate: it.discount_rate.unwrap_or(Decimal::ZERO),
                        })
                        .collect()
                } else {
                    Vec::new()
                };

                if items.is_empty() {
                    let (Some(desc_str), Some(amt_str)) = (description.as_deref(), amount.as_deref()) else {
                        return Err(CrmError::Validation(
                            "--description and --amount (or --input-json / --items-json) are required."
                                .to_string(),
                        ));
                    };
                    let quantity = Decimal::from_str(qty).unwrap_or(Decimal::ONE);
                    let unit_price = Decimal::from_str(amt_str).unwrap_or(Decimal::ZERO);
                    items.push(DocumentItemInput {
                        item_code: None,
                        description: normalize_cli_multiline(desc_str),
                        quantity,
                        unit: unit.clone(),
                        unit_price,
                        discount_rate: Decimal::ZERO,
                    });
                }

                let discount_amount = match discount {
                    Some(raw) => Some(Decimal::from_str(raw).map_err(|_| {
                        CrmError::Validation(format!("Invalid --discount value: {}", raw))
                    })?),
                    None => json_cfg.as_ref().and_then(|c| c.discount_amount),
                };

                let (mut hide_qty_price, mut manday_table_mode) = (
                    json_cfg.as_ref().and_then(|c| c.hide_qty_price).unwrap_or(false),
                    json_cfg.as_ref().and_then(|c| c.manday_table_mode).unwrap_or(false),
                );
                if let Some(ref m) = table_mode {
                    let (h, md) = parse_table_mode(m)?;
                    hide_qty_price = h;
                    manday_table_mode = md;
                } else if let Some(ref m) = json_cfg.as_ref().and_then(|c| c.table_mode.clone()) {
                    let (h, md) = parse_table_mode(m)?;
                    hide_qty_price = h;
                    manday_table_mode = md;
                }

                let resolved_appendix_image = if let Some(raw) = appendix_image {
                    Some(load_appendix_image_arg(raw)?)
                } else if let Some(raw_path) = json_cfg
                    .as_ref()
                    .and_then(|c| c.appendix_image_path.as_deref())
                {
                    Some(load_appendix_image_arg(raw_path)?)
                } else if let Some(raw_data) = json_cfg
                    .as_ref()
                    .and_then(|c| c.appendix_image_data.as_deref())
                {
                    Some(load_appendix_image_arg(raw_data)?)
                } else {
                    None
                };

                let eff_doc_type = json_cfg
                    .as_ref()
                    .and_then(|c| c.doc_type.clone())
                    .filter(|_| doc_type == "Invoice")
                    .unwrap_or_else(|| doc_type.clone());

                let doc = dal
                    .create_document(
                        CreateDocumentInput {
                            client_id: client.id,
                            doc_type: eff_doc_type,
                            custom_doc_number: custom_doc_number
                                .clone()
                                .or_else(|| json_cfg.as_ref().and_then(|c| c.custom_doc_number.clone())),
                            reference: reference
                                .clone()
                                .or_else(|| json_cfg.as_ref().and_then(|c| c.reference.clone())),
                            issue_date: issue_date
                                .clone()
                                .or_else(|| json_cfg.as_ref().and_then(|c| c.issue_date.clone()))
                                .unwrap_or_else(today_str),
                            due_date: due_date
                                .clone()
                                .or_else(|| json_cfg.as_ref().and_then(|c| c.due_date.clone())),
                            currency: currency
                                .clone()
                                .or_else(|| json_cfg.as_ref().and_then(|c| c.currency.clone())),
                            discount_amount,
                            discount_label: discount_label
                                .clone()
                                .or_else(|| json_cfg.as_ref().and_then(|c| c.discount_label.clone())),
                            terms_conditions: terms
                                .as_deref()
                                .map(normalize_cli_multiline)
                                .or_else(|| json_cfg.as_ref().and_then(|c| c.terms_conditions.clone())),
                            notes: notes
                                .as_deref()
                                .map(normalize_cli_multiline)
                                .or_else(|| json_cfg.as_ref().and_then(|c| c.notes.clone())),
                            prepared_for: prepared_for
                                .as_deref()
                                .map(normalize_cli_multiline)
                                .or_else(|| json_cfg.as_ref().and_then(|c| c.prepared_for.clone())),
                            prepared_by: prepared_by
                                .as_deref()
                                .map(normalize_cli_multiline)
                                .or_else(|| json_cfg.as_ref().and_then(|c| c.prepared_by.clone())),
                            items,
                            appendix_title: appendix_title
                                .clone()
                                .or_else(|| json_cfg.as_ref().and_then(|c| c.appendix_title.clone())),
                            appendix_image_data: resolved_appendix_image,
                            hide_qty_price,
                            manday_table_mode,
                            target_completion_date: json_cfg
                                .as_ref()
                                .and_then(|c| c.target_completion_date.clone()),
                            is_locked: json_cfg.as_ref().and_then(|c| c.is_locked).unwrap_or(false),
                            recurring_schedule_id: None,
                            settled_by_mandays: false,
                        },
                        ActorSource::Cli,
                    )
                    .await?;
                if *compile {
                    let compiled = dal.compile_document_files(doc.id, None, ActorSource::Cli).await?;
                    let refreshed = dal.get_document(doc.id).await?;
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&json!({
                            "document": refreshed,
                            "compiled": compiled
                        }))
                        .unwrap()
                    );
                } else {
                    println!("{}", serde_json::to_string_pretty(&doc).unwrap());
                }
            }
            DocumentCommands::Update {
                id,
                status,
                issue_date,
                due_date,
                reference,
                notes,
                terms,
                discount,
                discount_label,
                prepared_for,
                prepared_by,
                table_mode,
                appendix_title,
                appendix_image,
                clear_appendix,
                input_json,
                items_json,
                compile,
            } => {
                let existing = dal.get_document(*id).await?;
                let json_cfg = match input_json {
                    Some(raw) => Some(read_json_arg_or_file::<CliUpdateDocumentJson>(raw)?),
                    None => None,
                };
                let items: Option<Vec<DocumentItemInput>> = if let Some(raw_items) = items_json {
                    Some(
                        read_json_arg_or_file::<Vec<CliDocumentItemJson>>(raw_items)?
                            .into_iter()
                            .map(DocumentItemInput::from)
                            .collect(),
                    )
                } else {
                    json_cfg.as_ref().and_then(|c| {
                        c.items.as_ref().map(|vec| {
                            vec.iter()
                                .map(|it| DocumentItemInput {
                                    item_code: it.item_code.clone(),
                                    description: it.description.clone(),
                                    quantity: it.quantity.unwrap_or(Decimal::ONE),
                                    unit: it.unit.clone().unwrap_or_else(|| "Job".to_string()),
                                    unit_price: it.unit_price.unwrap_or(Decimal::ZERO),
                                    discount_rate: it.discount_rate.unwrap_or(Decimal::ZERO),
                                })
                                .collect()
                        })
                    })
                };

                let eff_discount = match discount {
                    Some(raw) => Some(Decimal::from_str(raw).map_err(|_| {
                        CrmError::Validation(format!("Invalid --discount value: {}", raw))
                    })?),
                    None => json_cfg
                        .as_ref()
                        .and_then(|c| c.discount_amount)
                        .or(Some(existing.discount_amount)),
                };

                let (mut hide_qty_price, mut manday_table_mode) = (
                    json_cfg
                        .as_ref()
                        .and_then(|c| c.hide_qty_price)
                        .unwrap_or(existing.hide_qty_price),
                    json_cfg
                        .as_ref()
                        .and_then(|c| c.manday_table_mode)
                        .unwrap_or(existing.manday_table_mode),
                );
                if let Some(ref m) = table_mode {
                    let (h, md) = parse_table_mode(m)?;
                    hide_qty_price = h;
                    manday_table_mode = md;
                } else if let Some(ref m) = json_cfg.as_ref().and_then(|c| c.table_mode.clone()) {
                    let (h, md) = parse_table_mode(m)?;
                    hide_qty_price = h;
                    manday_table_mode = md;
                }

                let resolved_appendix_image = if *clear_appendix
                    || json_cfg.as_ref().and_then(|c| c.clear_appendix).unwrap_or(false)
                {
                    None
                } else if let Some(raw) = appendix_image {
                    Some(load_appendix_image_arg(raw)?)
                } else if let Some(raw_path) = json_cfg
                    .as_ref()
                    .and_then(|c| c.appendix_image_path.as_deref())
                {
                    Some(load_appendix_image_arg(raw_path)?)
                } else if let Some(raw_data) = json_cfg
                    .as_ref()
                    .and_then(|c| c.appendix_image_data.as_deref())
                {
                    Some(load_appendix_image_arg(raw_data)?)
                } else {
                    existing.appendix_image_data.clone()
                };

                let eff_clear_appendix = *clear_appendix
                    || json_cfg.as_ref().and_then(|c| c.clear_appendix).unwrap_or(false);

                let eff_discount_val = eff_discount
                    .unwrap_or(existing.discount_amount)
                    .round_dp(2);
                let eff_total_amount = if let Some(ref new_items) = items {
                    if !new_items.is_empty() {
                        let calc_sub: Decimal = new_items
                            .iter()
                            .map(|it| {
                                let factor =
                                    Decimal::ONE - (it.discount_rate / Decimal::from(100));
                                (it.quantity * it.unit_price * factor).round_dp(2)
                            })
                            .sum();
                        (calc_sub.round_dp(2) - eff_discount_val)
                            .max(Decimal::ZERO)
                            .round_dp(2)
                    } else {
                        existing.total_amount
                    }
                } else if discount.is_some()
                    || json_cfg
                        .as_ref()
                        .and_then(|c| c.discount_amount)
                        .is_some()
                {
                    (existing.subtotal - eff_discount_val)
                        .max(Decimal::ZERO)
                        .round_dp(2)
                } else {
                    existing.total_amount
                };

                let updated = dal
                    .update_document_metadata(
                        *id,
                        UpdateDocumentMetadataInput {
                            issue_date: issue_date
                                .clone()
                                .or_else(|| json_cfg.as_ref().and_then(|c| c.issue_date.clone()))
                                .unwrap_or(existing.issue_date),
                            status: status
                                .clone()
                                .or_else(|| json_cfg.as_ref().and_then(|c| c.status.clone()))
                                .unwrap_or(existing.status),
                            total_amount: eff_total_amount,
                            notes: notes
                                .as_deref()
                                .map(normalize_cli_multiline)
                                .or_else(|| json_cfg.as_ref().and_then(|c| c.notes.clone()))
                                .or(existing.notes),
                            due_date: due_date
                                .clone()
                                .or_else(|| json_cfg.as_ref().and_then(|c| c.due_date.clone()))
                                .or(existing.due_date),
                            discount_amount: eff_discount,
                            discount_label: discount_label
                                .clone()
                                .or_else(|| json_cfg.as_ref().and_then(|c| c.discount_label.clone()))
                                .or(existing.discount_label),
                            terms_conditions: terms
                                .as_deref()
                                .map(normalize_cli_multiline)
                                .or_else(|| json_cfg.as_ref().and_then(|c| c.terms_conditions.clone()))
                                .or(existing.terms_conditions),
                            prepared_for: prepared_for
                                .as_deref()
                                .map(normalize_cli_multiline)
                                .or_else(|| json_cfg.as_ref().and_then(|c| c.prepared_for.clone()))
                                .or(existing.prepared_for),
                            prepared_by: prepared_by
                                .as_deref()
                                .map(normalize_cli_multiline)
                                .or_else(|| json_cfg.as_ref().and_then(|c| c.prepared_by.clone()))
                                .or(existing.prepared_by),
                            items,
                            reference: reference
                                .clone()
                                .or_else(|| json_cfg.as_ref().and_then(|c| c.reference.clone()))
                                .or(existing.reference),
                            appendix_title: appendix_title
                                .clone()
                                .or_else(|| json_cfg.as_ref().and_then(|c| c.appendix_title.clone()))
                                .or(existing.appendix_title),
                            appendix_image_data: resolved_appendix_image,
                            clear_appendix: Some(eff_clear_appendix),
                            hide_qty_price: Some(hide_qty_price),
                            manday_table_mode: Some(manday_table_mode),
                            target_completion_date: json_cfg
                                .as_ref()
                                .and_then(|c| c.target_completion_date.clone())
                                .or(existing.target_completion_date),
                            is_locked: json_cfg
                                .as_ref()
                                .and_then(|c| c.is_locked)
                                .or(Some(existing.is_locked)),
                            recurring_schedule_id: existing.recurring_schedule_id,
                            settled_by_mandays: Some(existing.settled_by_mandays),
                        },
                        ActorSource::Cli,
                    )
                    .await?;
                if *compile {
                    let compiled = dal.compile_document_files(updated.id, None, ActorSource::Cli).await?;
                    let refreshed = dal.get_document(updated.id).await?;
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&json!({
                            "document": refreshed,
                            "compiled": compiled
                        }))
                        .unwrap()
                    );
                } else {
                    println!("{}", serde_json::to_string_pretty(&updated).unwrap());
                }
            }
            DocumentCommands::Revise { id, variant_tag } => {
                let rev = dal
                    .create_revision(*id, variant_tag.clone(), None, ActorSource::Cli)
                    .await?;
                println!("{}", serde_json::to_string_pretty(&rev).unwrap());
            }
            DocumentCommands::ConvertToInvoice { id, compile } => {
                let inv = dal.convert_quotation_to_invoice(*id, ActorSource::Cli).await?;
                if *compile {
                    let compiled = dal.compile_document_files(inv.id, None, ActorSource::Cli).await?;
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&json!({
                            "invoice": inv,
                            "compiled": compiled
                        }))
                        .unwrap()
                    );
                } else {
                    println!("{}", serde_json::to_string_pretty(&inv).unwrap());
                }
            }
            DocumentCommands::Pay {
                id,
                amount,
                bank_charge,
                net_amount,
                date,
                method,
                reference,
                notes,
                no_receipt,
            } => {
                let amt = Decimal::from_str(amount).unwrap_or(Decimal::ZERO);
                let fee = bank_charge.as_deref().and_then(|s| Decimal::from_str(s).ok());
                let net = net_amount.as_deref().and_then(|s| Decimal::from_str(s).ok());
                let res = dal
                    .record_payment(
                        *id,
                        RecordPaymentInput {
                            payment_date: date.clone().unwrap_or_else(today_str),
                            amount: amt,
                            bank_charge: fee,
                            net_amount: net,
                            payment_method: method.clone(),
                            reference_no: reference.clone(),
                            generate_receipt: !*no_receipt,
                            notes: notes.clone(),
                        },
                        ActorSource::Cli,
                    )
                    .await?;
                println!("{}", serde_json::to_string_pretty(&res).unwrap());
            }
            DocumentCommands::UpdatePayment {
                payment_id,
                amount,
                bank_charge,
                net_amount,
                date,
                method,
                reference,
                notes,
            } => {
                let amt = Decimal::from_str(amount).unwrap_or(Decimal::ZERO);
                let fee = bank_charge.as_deref().and_then(|s| Decimal::from_str(s).ok());
                let net = net_amount.as_deref().and_then(|s| Decimal::from_str(s).ok());
                let res = dal
                    .update_payment(
                        *payment_id,
                        UpdatePaymentInput {
                            payment_date: date.clone(),
                            amount: amt,
                            bank_charge: fee,
                            net_amount: net,
                            payment_method: method.clone(),
                            reference_no: reference.clone(),
                            notes: notes.clone(),
                        },
                        ActorSource::Cli,
                    )
                    .await?;
                println!("{}", serde_json::to_string_pretty(&res).unwrap());
            }
            DocumentCommands::Compile { id, template_id } => {
                let compiled = dal.compile_document_files(*id, *template_id, ActorSource::Cli).await?;
                println!("{}", serde_json::to_string_pretty(&compiled).unwrap());
            }
            DocumentCommands::Delete { id } => {
                let deleted = dal.delete_document(*id, ActorSource::Cli).await?;
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({ "ok": true, "deleted": deleted })).unwrap()
                );
            }
        },
        Commands::Numbering { action } => match action {
            NumberingCommands::Preview {
                doc_type,
                pattern,
                policy,
                date,
            } => {
                let prefs = dal.get_preferences().await?;
                let pat = pattern.clone().unwrap_or_else(|| match doc_type.as_str() {
                    "Quotation" | "quote" => prefs.quote_pattern.clone(),
                    "Receipt" | "receipt" => prefs.receipt_pattern.clone(),
                    _ => prefs.invoice_pattern.clone(),
                });
                let pol = policy.clone().unwrap_or(prefs.sequence_reset_policy);
                let dt = date
                    .as_deref()
                    .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
                    .unwrap_or_else(|| Utc::now().date_naive());

                let next = NumberingPatternEngine::preview_next(&dal.pool, doc_type, &pat, &pol, dt).await?;
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "ok": true,
                        "doc_type": doc_type,
                        "pattern": pat,
                        "reset_policy": pol,
                        "date": dt.to_string(),
                        "preview": next
                    }))
                    .unwrap()
                );
            }
        },
        Commands::Template { action } => match action {
            TemplateCommands::List => {
                let list = dal.list_templates().await?;
                println!("{}", serde_json::to_string_pretty(&list).unwrap());
            }
            TemplateCommands::TestGenerate { doc_type } => {
                let compiled = dal
                    .test_generate_sample_document(doc_type, ActorSource::Cli)
                    .await?;
                println!("{}", serde_json::to_string_pretty(&compiled).unwrap());
            }
        },
        Commands::Ma { action } => match action {
            MaCommands::List {
                search,
                client_id,
                all,
            } => {
                let mut list = dal.list_schedules(!*all).await?;
                if let Some(cid) = client_id {
                    list.retain(|s| s.client_id == *cid);
                }
                if let Some(q) = search.as_ref().map(|s| s.to_lowercase()) {
                    let clients = dal
                        .list_clients(ClientFilter {
                            search: None,
                            status: None,
                            only_visible: None,
                        })
                        .await
                        .unwrap_or_default();
                    list.retain(|s| {
                        let client_match = clients
                            .iter()
                            .find(|c| c.id == s.client_id)
                            .map(|c| {
                                c.company_name.to_lowercase().contains(&q)
                                    || c.customer_no.as_deref().unwrap_or("").to_lowercase().contains(&q)
                            })
                            .unwrap_or(false);
                        client_match
                            || s.title.to_lowercase().contains(&q)
                            || s.project_name.as_deref().unwrap_or("").to_lowercase().contains(&q)
                    });
                }
                println!("{}", serde_json::to_string_pretty(&list).unwrap());
            }
            MaCommands::Due { as_of } => {
                let dt = as_of.clone().unwrap_or_else(today_str);
                let due = dal.list_due_schedules(&dt).await?;
                println!("{}", serde_json::to_string_pretty(&due).unwrap());
            }
            MaCommands::Create {
                client_id,
                customer_no,
                title,
                amount,
                next_billing_date,
                frequency,
                billing_day,
                project_name,
                with_hosting,
                hosting_provider,
                hosting_cost,
                domain_url,
                ssl_expiry,
                domain_expiry,
            } => {
                let client = resolve_client(dal, *client_id, customer_no.as_deref()).await?;
                let amt = Decimal::from_str(amount).unwrap_or(Decimal::ZERO);
                let h_cost = Decimal::from_str(hosting_cost).unwrap_or(Decimal::ZERO);
                let sched = dal
                    .create_schedule(
                        CreateRecurringScheduleInput {
                            client_id: client.id,
                            title: title.clone(),
                            frequency: frequency.clone(),
                            billing_day: *billing_day,
                            advance_notice_days: Some(30),
                            next_billing_date: next_billing_date.clone(),
                            next_bill_year: None,
                            with_hosting: *with_hosting,
                            hosting_provider: hosting_provider.clone(),
                            hosting_cost: h_cost,
                            amount: amt,
                            year_amount: amt,
                            domain_url: domain_url.clone(),
                            ssl_expiry_date: ssl_expiry.clone(),
                            domain_expiry_date: domain_expiry.clone(),
                            external_source: None,
                            external_id: None,
                            status: Some("Active".to_string()),
                            items: None,
                            hide_qty_price: false,
                            project_name: project_name.clone(),
                            billing_month_offset: 0,
                        },
                        ActorSource::Cli,
                    )
                    .await?;
                println!("{}", serde_json::to_string_pretty(&sched).unwrap());
            }
            MaCommands::GenerateInvoice {
                id,
                issue_date,
                compile,
                dry_run,
            } => {
                if *dry_run {
                    let all_scheds = dal.list_schedules(false).await?;
                    let sched = all_scheds
                        .into_iter()
                        .find(|s| s.id == *id)
                        .ok_or_else(|| CrmError::Validation(format!("Schedule {} not found", id)))?;
                    let items = dal.get_schedule_items(*id).await.unwrap_or_default();
                    let prefs = dal.get_preferences().await?;
                    let dt = issue_date
                        .as_deref()
                        .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
                        .unwrap_or_else(|| Utc::now().date_naive());
                    let next_inv_no = NumberingPatternEngine::preview_next(
                        &dal.pool,
                        "Invoice",
                        &prefs.invoice_pattern,
                        &prefs.sequence_reset_policy,
                        dt,
                    )
                    .await?;
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&json!({
                            "dry_run": true,
                            "preview_invoice_number": next_inv_no,
                            "issue_date": dt.to_string(),
                            "schedule": sched,
                            "items": items
                        }))
                        .unwrap()
                    );
                } else {
                    let res = dal
                        .generate_schedule_invoice(*id, issue_date.as_deref(), ActorSource::Cli)
                        .await?;
                    if *compile {
                        let compiled = dal
                            .compile_document_files(res.invoice.id, None, ActorSource::Cli)
                            .await?;
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&json!({
                                "result": res,
                                "compiled": compiled
                            }))
                            .unwrap()
                        );
                    } else {
                        println!("{}", serde_json::to_string_pretty(&res).unwrap());
                    }
                }
            }
            MaCommands::BatchGenerateDue { as_of, dry_run } => {
                let dt = as_of.clone().unwrap_or_else(today_str);
                if *dry_run {
                    let due = dal.list_due_schedules(&dt).await?;
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&json!({
                            "dry_run": true,
                            "as_of_date": dt,
                            "due_count": due.len(),
                            "due_schedules": due
                        }))
                        .unwrap()
                    );
                } else {
                    let res = dal.batch_generate_due_invoices(&dt, ActorSource::Cli).await?;
                    println!("{}", serde_json::to_string_pretty(&res).unwrap());
                }
            }
            MaCommands::Delete { id } => {
                dal.delete_schedule(*id, ActorSource::Cli).await?;
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({ "ok": true, "deleted_schedule_id": id })).unwrap()
                );
            }
        },
        Commands::Manday { action } => match action {
            MandayCommands::AddPackage {
                client_id,
                customer_no,
                name,
                days,
                rate,
                project_name,
                date,
                expiry,
            } => {
                let client = resolve_client(dal, *client_id, customer_no.as_deref()).await?;
                let purchased_days = Decimal::from_str(days).unwrap_or(Decimal::ZERO);
                let unit_rate = Decimal::from_str(rate).unwrap_or(Decimal::ZERO);
                let purchase_date = date.clone().unwrap_or_else(today_str);
                let pkg = dal
                    .create_package(
                        CreateMandayPackageInput {
                            client_id: client.id,
                            package_name: name.clone(),
                            project_name: project_name.clone(),
                            invoice_id: None,
                            purchased_days,
                            unit_rate,
                            purchase_date,
                            expiry_date: expiry.clone(),
                            notes: None,
                        },
                        ActorSource::Cli,
                    )
                    .await?;
                println!("{}", serde_json::to_string_pretty(&pkg).unwrap());
            }
            MandayCommands::Balance {
                client_id,
                customer_no,
            } => {
                let client = resolve_client(dal, *client_id, customer_no.as_deref()).await?;
                let summary = dal.get_client_summary(client.id).await?;
                println!("{}", serde_json::to_string_pretty(&summary).unwrap());
            }
            MandayCommands::Log {
                client_id,
                customer_no,
                days,
                title,
                project_name,
                by,
                reference,
                date,
                allow_overage,
                dry_run,
            } => {
                let client = resolve_client(dal, *client_id, customer_no.as_deref()).await?;
                let days_spent = Decimal::from_str(days).unwrap_or(Decimal::ZERO);
                let result = dal
                    .deduct_task(
                        DeductMandayInput {
                            client_id: client.id,
                            package_id: None,
                            project_name: project_name.clone(),
                            task_date: date.clone().unwrap_or_else(today_str),
                            task_title: title.clone(),
                            task_description: None,
                            performed_by: by.clone(),
                            days_spent,
                            reference_no: reference.clone(),
                            allow_overage: *allow_overage,
                            dry_run: *dry_run,
                            external_source: None,
                            external_id: None,
                            hide_qty_price: false,
                        },
                        ActorSource::Cli,
                    )
                    .await?;
                println!("{}", serde_json::to_string_pretty(&result).unwrap());
            }
        },
        Commands::Case { action } => {
            let local_today_str = || chrono::Local::now().format("%Y-%m-%d").to_string();
            match action {
                CaseCommands::List {
                    client_id,
                    customer_no,
                    project_name,
                    status,
                    search,
                    only_active,
                    only_chargeable,
                } => {
                    let cid = if client_id.is_some() || customer_no.is_some() {
                        Some(resolve_client(dal, *client_id, customer_no.as_deref()).await?.id)
                    } else {
                        None
                    };
                    let cases = dal
                        .list_support_cases(SupportCaseFilter {
                            client_id: cid,
                            project_name: project_name.clone(),
                            status: status.clone(),
                            only_active: if *only_active { Some(true) } else { None },
                            only_chargeable: if *only_chargeable { Some(true) } else { None },
                            search: search.clone(),
                        })
                        .await?;
                    println!("{}", serde_json::to_string_pretty(&cases).unwrap());
                }
                CaseCommands::Get { id } => {
                    let detail = dal.get_support_case_detail(*id).await?;
                    println!("{}", serde_json::to_string_pretty(&detail).unwrap());
                }
                CaseCommands::Create {
                    client_id,
                    customer_no,
                    title,
                    project_name,
                    category,
                    priority,
                    status,
                    reported_by,
                    assigned_to,
                    chargeable,
                    estimated_days,
                    time_spent_hours,
                    opened_date,
                    resolved_date,
                    custom_case_number,
                    sender_role,
                    sender_name,
                    message,
                    message_file,
                    attach,
                } => {
                    let client = resolve_client(dal, *client_id, customer_no.as_deref()).await?;
                    let est = estimated_days
                        .as_deref()
                        .map(|s| parse_cli_decimal("estimated_days", s))
                        .transpose()?;
                    let spent = time_spent_hours
                        .as_deref()
                        .map(|s| parse_cli_decimal("time_spent_hours", s))
                        .transpose()?;
                    let staged_file_ids = stage_cli_attachments(dal, attach).await?;

                    let clean_reported = reported_by
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string);
                    let clean_assigned = assigned_to
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string);
                    let eff_sender_role = sender_role
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .unwrap_or_else(|| {
                            if clean_reported.is_some() {
                                "Client".to_string()
                            } else {
                                "Staff".to_string()
                            }
                        });
                    let eff_sender_name = sender_name
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .or_else(|| {
                            if eff_sender_role.eq_ignore_ascii_case("Client") {
                                clean_reported
                                    .clone()
                                    .or_else(|| client.contact_person.clone())
                            } else {
                                clean_assigned
                                    .clone()
                                    .or_else(|| Some("Staff".to_string()))
                            }
                        });
                    let eff_opened = opened_date
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .unwrap_or_else(&local_today_str);
                    let eff_message = if let Some(path) = message_file {
                        Some(read_cli_text_file(path)?)
                    } else {
                        message.as_deref().map(normalize_cli_multiline)
                    };
                    let clean_resolved = resolved_date
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string);

                    let detail = dal
                        .create_support_case(
                            CreateSupportCaseInput {
                                client_id: client.id,
                                project_name: project_name.clone(),
                                custom_case_number: custom_case_number.clone(),
                                title: title.clone(),
                                category: Some(category.clone()),
                                priority: Some(priority.clone()),
                                status: Some(status.clone()),
                                reported_by: clean_reported,
                                assigned_to: clean_assigned,
                                is_chargeable: *chargeable,
                                estimated_days: est,
                                time_spent_hours: spent,
                                opened_date: Some(eff_opened),
                                resolved_date: clean_resolved,
                                initial_message: eff_message,
                                initial_sender_role: Some(eff_sender_role),
                                initial_sender_name: eff_sender_name,
                                staged_file_ids,
                            },
                            ActorSource::Cli,
                        )
                        .await?;
                    println!("{}", serde_json::to_string_pretty(&detail).unwrap());
                }
                CaseCommands::Update {
                    id,
                    title,
                    project_name,
                    clear_project_name,
                    category,
                    priority,
                    status,
                    reported_by,
                    assigned_to,
                    chargeable,
                    estimated_days,
                    time_spent_hours,
                    opened_date,
                    resolved_date,
                    clear_resolved_date,
                } => {
                    let existing = dal.get_support_case_detail(*id).await?;
                    let ci = &existing.case_info;

                    let eff_project = if *clear_project_name {
                        None
                    } else if let Some(p) = project_name {
                        let t = p.trim();
                        if t.is_empty() {
                            None
                        } else {
                            Some(t.to_string())
                        }
                    } else {
                        ci.project_name.clone()
                    };
                    let eff_title = title
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .unwrap_or_else(|| ci.title.clone());
                    let eff_category = category
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .unwrap_or_else(|| ci.category.clone());
                    let eff_priority = priority
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .unwrap_or_else(|| ci.priority.clone());
                    let eff_status = status
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .unwrap_or_else(|| ci.status.clone());
                    let eff_reported_by = if let Some(v) = reported_by {
                        let t = v.trim();
                        if t.is_empty() {
                            None
                        } else {
                            Some(t.to_string())
                        }
                    } else {
                        ci.reported_by.clone()
                    };
                    let eff_assigned_to = if let Some(v) = assigned_to {
                        let t = v.trim();
                        if t.is_empty() {
                            None
                        } else {
                            Some(t.to_string())
                        }
                    } else {
                        ci.assigned_to.clone()
                    };
                    let eff_chargeable = chargeable.unwrap_or(ci.is_chargeable);
                    let eff_est = match estimated_days.as_deref() {
                        Some(s) => parse_cli_decimal("estimated_days", s)?,
                        None => ci.estimated_days,
                    };
                    let eff_spent = match time_spent_hours.as_deref() {
                        Some(s) => parse_cli_decimal("time_spent_hours", s)?,
                        None => ci.time_spent_hours,
                    };
                    let eff_opened = opened_date
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .unwrap_or_else(|| ci.opened_date.clone());
                    let eff_resolved = if *clear_resolved_date {
                        None
                    } else if let Some(rd) = resolved_date.as_deref().map(str::trim) {
                        if rd.is_empty() {
                            None
                        } else {
                            Some(rd.to_string())
                        }
                    } else if matches!(eff_status.as_str(), "Resolved" | "Closed") {
                        Some(
                            ci.resolved_date
                                .clone()
                                .unwrap_or_else(&local_today_str),
                        )
                    } else {
                        None
                    };

                    let updated = dal
                        .update_support_case(
                            *id,
                            UpdateSupportCaseInput {
                                project_name: eff_project,
                                title: eff_title,
                                category: eff_category,
                                priority: eff_priority,
                                status: eff_status,
                                reported_by: eff_reported_by,
                                assigned_to: eff_assigned_to,
                                is_chargeable: eff_chargeable,
                                estimated_days: eff_est,
                                time_spent_hours: Some(eff_spent),
                                opened_date: eff_opened,
                                resolved_date: eff_resolved,
                            },
                            ActorSource::Cli,
                        )
                        .await?;
                    println!("{}", serde_json::to_string_pretty(&updated).unwrap());
                }
                CaseCommands::AddMessage {
                    case_id,
                    sender,
                    role,
                    body,
                    body_file,
                    attach,
                } => {
                    let staged_file_ids = stage_cli_attachments(dal, attach).await?;
                    let normalized_body = if let Some(path) = body_file {
                        read_cli_text_file(path)?
                    } else {
                        body.as_deref()
                            .map(normalize_cli_multiline)
                            .unwrap_or_default()
                    };
                    let msg = dal
                        .add_case_message(
                            *case_id,
                            AddCaseMessageInput {
                                sender_role: role.clone(),
                                sender_name: sender.clone(),
                                body: normalized_body,
                                staged_file_ids,
                            },
                            ActorSource::Cli,
                        )
                        .await?;
                    println!("{}", serde_json::to_string_pretty(&msg).unwrap());
                }
                CaseCommands::UpdateMessage {
                    message_id,
                    sender,
                    role,
                    body,
                    body_file,
                    attach,
                    delete_attachment_ids,
                } => {
                    let existing = dal.get_case_message(*message_id).await?;
                    let staged_file_ids = stage_cli_attachments(dal, attach).await?;
                    let eff_role = role.clone().unwrap_or(existing.sender_role);
                    let eff_sender = sender.clone().unwrap_or(existing.sender_name);
                    let eff_body = if let Some(path) = body_file {
                        read_cli_text_file(path)?
                    } else {
                        body.as_deref()
                            .map(normalize_cli_multiline)
                            .unwrap_or(existing.body)
                    };
                    let msg = dal
                        .update_case_message(
                            *message_id,
                            UpdateCaseMessageInput {
                                sender_role: eff_role,
                                sender_name: eff_sender,
                                body: eff_body,
                                staged_file_ids,
                                delete_attachment_ids: delete_attachment_ids.clone(),
                            },
                            ActorSource::Cli,
                        )
                        .await?;
                    println!("{}", serde_json::to_string_pretty(&msg).unwrap());
                }
                CaseCommands::DeleteMessage { message_id } => {
                    dal.delete_case_message(*message_id, ActorSource::Cli).await?;
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&json!({
                            "ok": true,
                            "deleted_message_id": message_id
                        }))
                        .unwrap()
                    );
                }
                CaseCommands::DeductMandays {
                    case_id,
                    package_id,
                    days,
                    title,
                    description,
                    by,
                    date,
                    allow_overage,
                } => {
                    let days_spent = parse_cli_decimal("days", days)?;
                    let detail = dal
                        .deduct_case_mandays(
                            *case_id,
                            DeductCaseMandaysInput {
                                package_id: *package_id,
                                task_date: date.clone().unwrap_or_else(&local_today_str),
                                task_title: title.clone(),
                                task_description: description.clone(),
                                performed_by: by.clone(),
                                days_spent,
                                allow_overage: *allow_overage,
                            },
                            ActorSource::Cli,
                        )
                        .await?;
                    println!("{}", serde_json::to_string_pretty(&detail).unwrap());
                }
                CaseCommands::Delete { id } => {
                    dal.delete_support_case(*id, ActorSource::Cli).await?;
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&json!({ "ok": true, "deleted_case_id": id }))
                            .unwrap()
                    );
                }
            }
        }
        Commands::DomainSsl { action } => match action {
            DomainSslCommands::List {
                client_id,
                customer_no,
            } => {
                let cid = if client_id.is_some() || customer_no.is_some() {
                    Some(resolve_client(dal, *client_id, customer_no.as_deref()).await?.id)
                } else {
                    None
                };
                let entries = dal.list_client_domain_ssl(cid).await?;
                println!("{}", serde_json::to_string_pretty(&entries).unwrap());
            }
            DomainSslCommands::Add {
                client_id,
                customer_no,
                item_type,
                domain_name,
                expiry_date,
                provider,
                project_name,
                reference_link,
                notes,
            } => {
                let client = resolve_client(dal, *client_id, customer_no.as_deref()).await?;
                let created = dal
                    .create_client_domain_ssl(
                        UpsertClientDomainSslInput {
                            client_id: client.id,
                            project_name: project_name.clone(),
                            item_type: item_type.clone(),
                            domain_name: domain_name.clone(),
                            provider: provider.clone(),
                            reference_link: reference_link.clone(),
                            expiry_date: expiry_date.clone(),
                            notes: notes.clone(),
                        },
                        ActorSource::Cli,
                    )
                    .await?;
                println!("{}", serde_json::to_string_pretty(&created).unwrap());
            }
            DomainSslCommands::Renew { id, years } => {
                let renewed = dal.renew_client_domain_ssl(*id, *years, ActorSource::Cli).await?;
                println!("{}", serde_json::to_string_pretty(&renewed).unwrap());
            }
            DomainSslCommands::Delete { id } => {
                dal.delete_client_domain_ssl(*id, ActorSource::Cli).await?;
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({ "ok": true, "deleted_entry_id": id })).unwrap()
                );
            }
        },
        Commands::Integration { action } => match action {
            IntegrationCommands::List => {
                let list = dal.list_integrations().await?;
                println!("{}", serde_json::to_string_pretty(&list).unwrap());
            }
            IntegrationCommands::ListSsl => {
                let list = dal.list_domain_ssl_status().await?;
                println!("{}", serde_json::to_string_pretty(&list).unwrap());
            }
            IntegrationCommands::ProbeSsl => {
                let report = dal.probe_domain_ssl(ActorSource::Cli).await?;
                println!("{}", serde_json::to_string_pretty(&report).unwrap());
            }
            IntegrationCommands::OutlookDraft {
                document_id,
                client_id,
                to,
                subject,
                body,
            } => {
                let res = dal
                    .draft_outlook_email(
                        OutlookDraftInput {
                            document_id: *document_id,
                            client_id: *client_id,
                            project_name: None,
                            recipient_email: to.clone(),
                            subject: subject.clone(),
                            body: body.clone(),
                        },
                        ActorSource::Cli,
                    )
                    .await?;
                println!("{}", serde_json::to_string_pretty(&res).unwrap());
            }
        },
        Commands::Backup { keep_last, list } => {
            if *list {
                let snapshots = dal.list_backups().await?;
                println!("{}", serde_json::to_string_pretty(&snapshots).unwrap());
            } else {
                let path = dal.create_rolling_backup(*keep_last).await?;
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "ok": true,
                        "backup_path": path.to_string_lossy()
                    }))
                    .unwrap()
                );
            }
        }
        Commands::Serve { port } => {
            let addr = format!("127.0.0.1:{}", port);
            println!("ECLocalCRM Core API Server listening on http://{}", addr);
            let router = build_api_router(dal.clone());
            let listener = tokio::net::TcpListener::bind(&addr).await?;
            axum::serve(listener, router).await?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[tokio::test]
    async fn test_cli_support_case_full_lifecycle_and_attachments() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_dir = std::env::temp_dir().join(format!(
            "ec_cli_case_test_{}_{}",
            std::process::id(),
            nonce
        ));
        std::fs::create_dir_all(&temp_dir).unwrap();

        let att1 = temp_dir.join("01_screen.png");
        let att2 = temp_dir.join("raw_log.txt");
        std::fs::write(&att1, b"fake-png-bytes").unwrap();
        std::fs::write(&att2, b"sample diagnostic log").unwrap();
        let att1_str = att1.to_string_lossy().to_string();
        let att2_renamed = format!("renamed_log.txt={}", att2.to_string_lossy());

        let config = EnvironmentConfig::resolve(AppEnvironment::TestMemory, &temp_dir);
        let pool = connect_and_migrate(&config).await.expect("connect_and_migrate");
        let dal = SqliteDal::new(pool, config);

        // Seed client via CLI
        let cli_add_client = Cli::try_parse_from([
            "ec-crm",
            "client",
            "add",
            "--customer-no",
            "022",
            "--name",
            "Example Logistics Ltd",
            "--contact",
            "Alice Wong",
        ])
        .unwrap();
        execute_command(&cli_add_client, &dal).await.unwrap();

        // 1. case create with reported-by, time-spent-hours, opened-date, multiline message & 2 attachments (one renamed)
        let cli_create_1 = Cli::try_parse_from([
            "ec-crm",
            "case",
            "create",
            "--customer-no",
            "022",
            "--title",
            "Combined report export button missing",
            "--category",
            "Inquiry",
            "--priority",
            "High",
            "--reported-by",
            "Alice Wong",
            "--assigned-to",
            "Alex",
            "--time-spent-hours",
            "0.30",
            "--opened-date",
            "2026-12-28",
            "--message",
            "Line 1\\nLine 2",
            "--attach",
            &att1_str,
            "--attach",
            &att2_renamed,
        ])
        .unwrap();
        execute_command(&cli_create_1, &dal).await.unwrap();

        let case1 = dal.get_support_case_detail(1).await.unwrap();
        assert_eq!(case1.case_info.reported_by.as_deref(), Some("Alice Wong"));
        assert_eq!(case1.case_info.assigned_to.as_deref(), Some("Alex"));
        assert_eq!(case1.case_info.time_spent_hours, Decimal::from_str("0.30").unwrap());
        assert_eq!(case1.case_info.opened_date, "2026-12-28");
        assert_eq!(case1.case_info.status, "Open");
        assert_eq!(case1.case_info.resolved_date, None);
        assert_eq!(case1.messages.len(), 1);
        assert_eq!(case1.messages[0].sender_role, "Client");
        assert_eq!(case1.messages[0].sender_name, "Alice Wong");
        assert_eq!(case1.messages[0].body, "Line 1\nLine 2");
        assert_eq!(case1.attachments.len(), 2);
        let att_names: Vec<&str> = case1.attachments.iter().map(|a| a.file_name.as_str()).collect();
        assert_eq!(att_names, vec!["01_screen.png", "renamed_log.txt"]);
        for att in &case1.attachments {
            assert!(
                std::path::Path::new(&att.file_path).is_file(),
                "Committed attachment file must exist on disk: {}",
                att.file_path
            );
        }

        // 2. case create without --message, with --attach and --status Resolved --resolved-date
        let cli_create_2 = Cli::try_parse_from([
            "ec-crm",
            "case",
            "create",
            "--customer-no",
            "022",
            "--title",
            "Direct resolved attachment case",
            "--status",
            "Resolved",
            "--resolved-date",
            "2026-12-27",
            "--attach",
            &att1_str,
        ])
        .unwrap();
        execute_command(&cli_create_2, &dal).await.unwrap();

        let case2 = dal.get_support_case_detail(2).await.unwrap();
        assert_eq!(case2.case_info.status, "Resolved");
        assert_eq!(case2.case_info.resolved_date.as_deref(), Some("2026-12-27"));
        assert_eq!(case2.messages.len(), 1);
        assert_eq!(case2.messages[0].body, "Attached files");
        assert_eq!(case2.attachments.len(), 1);

        // 3. case add-message with --attach
        let cli_add_msg = Cli::try_parse_from([
            "ec-crm",
            "case",
            "add-message",
            "--case-id",
            "1",
            "--sender",
            "Alex",
            "--role",
            "InternalNote",
            "--body",
            "Root cause found",
            "--attach",
            &att1_str,
        ])
        .unwrap();
        execute_command(&cli_add_msg, &dal).await.unwrap();

        let case1 = dal.get_support_case_detail(1).await.unwrap();
        assert_eq!(case1.messages.len(), 2);
        let msg2_id = case1.messages[1].id;
        assert_eq!(case1.messages[1].sender_role, "InternalNote");
        assert_eq!(case1.messages[1].attachments.len(), 1);
        assert_eq!(case1.attachments.len(), 3);

        // 4. case update-message preserves sender/role/attachments when only --body is given
        let msg2_id_str = msg2_id.to_string();
        let cli_upd_msg = Cli::try_parse_from([
            "ec-crm",
            "case",
            "update-message",
            "--message-id",
            &msg2_id_str,
            "--body",
            "Updated root cause",
        ])
        .unwrap();
        execute_command(&cli_upd_msg, &dal).await.unwrap();

        let msg2 = dal.get_case_message(msg2_id).await.unwrap();
        assert_eq!(msg2.body, "Updated root cause");
        assert_eq!(msg2.sender_role, "InternalNote");
        assert_eq!(msg2.sender_name, "Alex");
        assert_eq!(msg2.attachments.len(), 1);

        // 5. case update -> Resolved with explicit resolved_date, chargeable, time_spent_hours, estimated_days
        let cli_upd_resolve = Cli::try_parse_from([
            "ec-crm",
            "case",
            "update",
            "--id",
            "1",
            "--status",
            "Resolved",
            "--resolved-date",
            "2026-12-28",
            "--chargeable",
            "true",
            "--time-spent-hours",
            "0.75",
            "--estimated-days",
            "0.25",
        ])
        .unwrap();
        execute_command(&cli_upd_resolve, &dal).await.unwrap();

        let case1 = dal.get_support_case_detail(1).await.unwrap();
        assert_eq!(case1.case_info.status, "Resolved");
        assert_eq!(case1.case_info.resolved_date.as_deref(), Some("2026-12-28"));
        assert!(case1.case_info.is_chargeable);
        assert_eq!(case1.case_info.time_spent_hours, Decimal::from_str("0.75").unwrap());
        assert_eq!(case1.case_info.estimated_days, Decimal::from_str("0.25").unwrap());

        // 6. case update -> reopen clears resolved_date and toggles chargeable false
        let cli_upd_reopen = Cli::try_parse_from([
            "ec-crm",
            "case",
            "update",
            "--id",
            "1",
            "--status",
            "InProgress",
            "--chargeable",
            "false",
        ])
        .unwrap();
        execute_command(&cli_upd_reopen, &dal).await.unwrap();

        let case1 = dal.get_support_case_detail(1).await.unwrap();
        assert_eq!(case1.case_info.status, "InProgress");
        assert_eq!(case1.case_info.resolved_date, None);
        assert!(!case1.case_info.is_chargeable);

        // 7. case delete-message
        let cli_del_msg = Cli::try_parse_from([
            "ec-crm",
            "case",
            "delete-message",
            "--message-id",
            &msg2_id_str,
        ])
        .unwrap();
        execute_command(&cli_del_msg, &dal).await.unwrap();

        let case1 = dal.get_support_case_detail(1).await.unwrap();
        assert_eq!(case1.messages.len(), 1);
        assert_eq!(case1.messages[0].body, "Line 1\nLine 2");

        // 8. Verify CLI audit logs (case 2 created with --status Resolved --resolved-date must be atomic)
        let logs = dal.list_logs(50).await.unwrap();
        for expected_action in [
            "CREATE_SUPPORT_CASE",
            "ADD_SUPPORT_CASE_MESSAGE",
            "UPDATE_SUPPORT_CASE_MESSAGE",
            "UPDATE_SUPPORT_CASE",
            "DELETE_SUPPORT_CASE_MESSAGE",
        ] {
            assert!(
                logs.iter()
                    .any(|l| l.action == expected_action && l.actor_source == "CLI"),
                "Expected CLI audit log action '{}' in {:?}",
                expected_action,
                logs.iter()
                    .map(|l| (&l.action, &l.actor_source))
                    .collect::<Vec<_>>()
            );
        }
        assert!(
            !logs.iter().any(|l| l.action == "UPDATE_SUPPORT_CASE" && l.entity_id == Some(2)),
            "Atomic case create with --status Resolved --resolved-date must NOT emit a follow-up UPDATE_SUPPORT_CASE"
        );

        // 9. Windows-path-safe normalize_cli_multiline & --message-file / --body-file
        assert_eq!(
            normalize_cli_multiline(r"Checked C:\new\folder and \\nas01\netshare.\nService restarted"),
            "Checked C:\\new\\folder and \\\\nas01\\netshare.\nService restarted"
        );
        assert_eq!(
            normalize_cli_multiline(r"Check .\new\config.json\nDone"),
            "Check .\\new\\config.json\nDone"
        );
        assert_eq!(
            normalize_cli_multiline(r"Line 1\r\nLine 2"),
            "Line 1\nLine 2"
        );
        let msg_file = temp_dir.join("case_msg.txt");
        let body_file = temp_dir.join("case_reply.txt");
        std::fs::write(&msg_file, "\u{feff}Path: C:\\new\\nginx\\conf\r\nSecond line").unwrap();
        std::fs::write(&body_file, "UNC: \\\\nas01\\newshare\nLine B").unwrap();
        let cli_create_file = Cli::try_parse_from([
            "ec-crm",
            "case",
            "create",
            "--customer-no",
            "022",
            "--title",
            "File-based message test",
            "--message-file",
            &msg_file.to_string_lossy(),
        ])
        .unwrap();
        execute_command(&cli_create_file, &dal).await.unwrap();
        let case3 = dal.get_support_case_detail(3).await.unwrap();
        assert_eq!(case3.messages[0].body, "Path: C:\\new\\nginx\\conf\nSecond line");

        let cli_add_body_file = Cli::try_parse_from([
            "ec-crm",
            "case",
            "add-message",
            "--case-id",
            "3",
            "--sender",
            "Alex",
            "--body-file",
            &body_file.to_string_lossy(),
        ])
        .unwrap();
        execute_command(&cli_add_body_file, &dal).await.unwrap();
        let case3 = dal.get_support_case_detail(3).await.unwrap();
        assert_eq!(case3.messages[1].body, "UNC: \\\\nas01\\newshare\nLine B");

        // 10. document update recalculates total_amount on --items-json and --discount
        let cli_doc_create_1 = Cli::try_parse_from([
            "ec-crm",
            "document",
            "create",
            "--customer-no",
            "022",
            "--doc-type",
            "Invoice",
            "--description",
            "Original Retainer",
            "--qty",
            "1",
            "--unit",
            "lot",
            "--amount",
            "3000",
        ])
        .unwrap();
        execute_command(&cli_doc_create_1, &dal).await.unwrap();
        let items_json_path = temp_dir.join("zero_items.json");
        std::fs::write(
            &items_json_path,
            r#"[
              {"description":"Item A","quantity":"1","unit":"lot","unit_price":"2500.00","discount_rate":"0"},
              {"description":"Item B","quantity":"1","unit":"lot","unit_price":"500.00","discount_rate":"0"},
              {"description":"Credit Offset","quantity":"1","unit":"lot","unit_price":"-3000.00","discount_rate":"0"}
            ]"#,
        )
        .unwrap();
        let cli_doc_update_zero = Cli::try_parse_from([
            "ec-crm",
            "document",
            "update",
            "--id",
            "1",
            "--items-json",
            &items_json_path.to_string_lossy(),
        ])
        .unwrap();
        execute_command(&cli_doc_update_zero, &dal).await.unwrap();
        let doc1 = dal.get_document(1).await.unwrap();
        assert_eq!(doc1.subtotal, Decimal::from_str("0.00").unwrap());
        assert_eq!(doc1.total_amount, Decimal::from_str("0.00").unwrap());

        let cli_doc_create_2 = Cli::try_parse_from([
            "ec-crm",
            "document",
            "create",
            "--customer-no",
            "022",
            "--doc-type",
            "Invoice",
            "--description",
            "Discount Test",
            "--qty",
            "1",
            "--unit",
            "lot",
            "--amount",
            "3000",
        ])
        .unwrap();
        execute_command(&cli_doc_create_2, &dal).await.unwrap();
        let cli_doc_update_disc = Cli::try_parse_from([
            "ec-crm",
            "document",
            "update",
            "--id",
            "2",
            "--discount",
            "500",
        ])
        .unwrap();
        execute_command(&cli_doc_update_disc, &dal).await.unwrap();
        let doc2 = dal.get_document(2).await.unwrap();
        assert_eq!(doc2.subtotal, Decimal::from_str("3000.00").unwrap());
        assert_eq!(doc2.discount_amount, Decimal::from_str("500.00").unwrap());
        assert_eq!(doc2.total_amount, Decimal::from_str("2500.00").unwrap());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
