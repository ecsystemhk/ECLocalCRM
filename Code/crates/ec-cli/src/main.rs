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
        status: Option<String>,
        #[arg(long)]
        search: Option<String>,
        #[arg(long)]
        only_active: bool,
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
        assigned_to: Option<String>,
        #[arg(long)]
        chargeable: bool,
        #[arg(long)]
        estimated_days: Option<String>,
        #[arg(long)]
        message: Option<String>,
    },
    /// Append a communication message to a support case
    AddMessage {
        #[arg(long)]
        case_id: i64,
        #[arg(long)]
        sender: String,
        #[arg(long, default_value = "Staff")]
        role: String,
        #[arg(long)]
        body: String,
    },
    /// Deduct man-days for a support case
    DeductMandays {
        #[arg(long)]
        case_id: i64,
        #[arg(long)]
        days: String,
        #[arg(long)]
        title: Option<String>,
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

fn normalize_cli_multiline(s: &str) -> String {
    s.replace("\\r\\n", "\n").replace("\\n", "\n")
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
                            total_amount: existing.total_amount,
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
        Commands::Case { action } => match action {
            CaseCommands::List {
                client_id,
                status,
                search,
                only_active,
            } => {
                let cases = dal
                    .list_support_cases(SupportCaseFilter {
                        client_id: *client_id,
                        project_name: None,
                        status: status.clone(),
                        only_active: if *only_active { Some(true) } else { None },
                        only_chargeable: None,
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
                assigned_to,
                chargeable,
                estimated_days,
                message,
            } => {
                let client = resolve_client(dal, *client_id, customer_no.as_deref()).await?;
                let est = estimated_days
                    .as_deref()
                    .and_then(|s| Decimal::from_str(s).ok());
                let detail = dal
                    .create_support_case(
                        CreateSupportCaseInput {
                            client_id: client.id,
                            project_name: project_name.clone(),
                            custom_case_number: None,
                            title: title.clone(),
                            category: Some(category.clone()),
                            priority: Some(priority.clone()),
                            status: Some(status.clone()),
                            reported_by: None,
                            assigned_to: assigned_to.clone(),
                            is_chargeable: *chargeable,
                            estimated_days: est,
                            time_spent_hours: None,
                            opened_date: Some(today_str()),
                            initial_message: message.clone(),
                            initial_sender_role: Some("Staff".to_string()),
                            initial_sender_name: assigned_to.clone(),
                            staged_file_ids: Vec::new(),
                        },
                        ActorSource::Cli,
                    )
                    .await?;
                println!("{}", serde_json::to_string_pretty(&detail).unwrap());
            }
            CaseCommands::AddMessage {
                case_id,
                sender,
                role,
                body,
            } => {
                let msg = dal
                    .add_case_message(
                        *case_id,
                        AddCaseMessageInput {
                            sender_role: role.clone(),
                            sender_name: sender.clone(),
                            body: body.clone(),
                            staged_file_ids: Vec::new(),
                        },
                        ActorSource::Cli,
                    )
                    .await?;
                println!("{}", serde_json::to_string_pretty(&msg).unwrap());
            }
            CaseCommands::DeductMandays {
                case_id,
                days,
                title,
                by,
                date,
                allow_overage,
            } => {
                let days_spent = Decimal::from_str(days).unwrap_or(Decimal::ZERO);
                let detail = dal
                    .deduct_case_mandays(
                        *case_id,
                        DeductCaseMandaysInput {
                            package_id: None,
                            task_date: date.clone().unwrap_or_else(today_str),
                            task_title: title.clone(),
                            task_description: None,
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
                    serde_json::to_string_pretty(&json!({ "ok": true, "deleted_case_id": id })).unwrap()
                );
            }
        },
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
