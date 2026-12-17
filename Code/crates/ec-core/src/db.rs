use crate::config::{AppEnvironment, EnvironmentConfig};
use crate::error::CrmResult;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::SqlitePool;
use std::str::FromStr;
use std::time::Duration;

pub const CORE_VERSION: &str = concat!("V", env!("CARGO_PKG_VERSION"));
pub const LATEST_SQL_REVISION: &str = "REV006";

struct SqlRevisionDef {
    rev_number: i64,
    rev_code: &'static str,
    core_version: &'static str,
    description: &'static str,
}

const SQL_REVISIONS: &[SqlRevisionDef] = &[
    SqlRevisionDef {
        rev_number: 1,
        rev_code: "REV001",
        core_version: "V1.0.0",
        description: "Initial ec-core CRM schema, IT pack & custom satellite tables",
    },
    SqlRevisionDef {
        rev_number: 2,
        rev_code: "REV002",
        core_version: "V1.0.0",
        description: "Add time_spent_hours effort tracking column to support_cases",
    },
    SqlRevisionDef {
        rev_number: 3,
        rev_code: "REV003",
        core_version: "V1.0.0",
        description: "Store support case and message timestamps in local time",
    },
    SqlRevisionDef {
        rev_number: 4,
        rev_code: "REV004",
        core_version: "V1.0.0",
        description: "Add target_completion_date to documents for native quotation backlog",
    },
    SqlRevisionDef {
        rev_number: 5,
        rev_code: "REV005",
        core_version: "V1.0.0",
        description: "Add is_locked to documents for imported/locked document protection",
    },
    SqlRevisionDef {
        rev_number: 6,
        rev_code: "REV006",
        core_version: "V1.0.0",
        description: "Normalize legacy channel names, attachment types, and payment methods to stable codes",
    },
];

pub async fn connect_and_migrate(config: &EnvironmentConfig) -> CrmResult<SqlitePool> {
    config.ensure_directories()?;

    let pool = if config.environment == AppEnvironment::TestMemory {
        let opts = SqliteConnectOptions::from_str("sqlite::memory:")?
            .foreign_keys(true)
            .busy_timeout(Duration::from_millis(5000));
        SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(opts)
            .await?
    } else {
        let opts = SqliteConnectOptions::from_str(&config.database_url)?
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .foreign_keys(true)
            .busy_timeout(Duration::from_millis(5000));
        SqlitePoolOptions::new()
            .max_connections(8)
            .connect_with(opts)
            .await?
    };

    run_migrations(&pool).await?;
    Ok(pool)
}

pub async fn run_migrations(pool: &SqlitePool) -> CrmResult<()> {
    sqlx::query("PRAGMA foreign_keys = ON;").execute(pool).await?;

    let schema_statements = [
        r#"
        CREATE TABLE IF NOT EXISTS company_profile (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            company_name_en TEXT NOT NULL DEFAULT 'My Company Limited',
            company_name_tc TEXT NOT NULL DEFAULT '',
            br_number TEXT NOT NULL DEFAULT '',
            email TEXT NOT NULL DEFAULT 'info@example.com',
            phone TEXT NOT NULL DEFAULT '',
            address_en TEXT NOT NULL DEFAULT '',
            address_tc TEXT NOT NULL DEFAULT '',
            logo_path TEXT,
            bank_name TEXT NOT NULL DEFAULT '',
            bank_account_no TEXT NOT NULL DEFAULT '',
            bank_account_name TEXT NOT NULL DEFAULT 'My Company Limited',
            fps_id TEXT NOT NULL DEFAULT '',
            payment_instructions_en TEXT NOT NULL DEFAULT '',
            payment_instructions_tc TEXT NOT NULL DEFAULT '',
            prepared_by_name TEXT NOT NULL DEFAULT '',
            prepared_by_title TEXT NOT NULL DEFAULT '',
            prepared_by_phone TEXT NOT NULL DEFAULT '',
            prepared_by_email TEXT NOT NULL DEFAULT ''
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS system_preferences (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            default_language TEXT NOT NULL DEFAULT 'en',
            default_currency TEXT NOT NULL DEFAULT 'HKD',
            default_payment_terms_days INTEGER NOT NULL DEFAULT 30,
            default_payment_term TEXT NOT NULL DEFAULT 'NET_30',
            quote_pattern TEXT NOT NULL DEFAULT 'Q#YYYY-XXXXX',
            invoice_pattern TEXT NOT NULL DEFAULT 'INV#YYYY-XXXX',
            receipt_pattern TEXT NOT NULL DEFAULT 'REC#YYYY-XXXX',
            sequence_reset_policy TEXT NOT NULL DEFAULT 'Yearly',
            pdf_converter_type TEXT NOT NULL DEFAULT 'auto',
            export_root_path TEXT,
            export_file_naming TEXT NOT NULL DEFAULT 'legacy',
            income_record_root_path TEXT,
            date_format TEXT NOT NULL DEFAULT 'YYYY-MM-DD',
            amount_decimal_mode TEXT NOT NULL DEFAULT '2dp',
            message_templates_json TEXT
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS document_templates (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            template_name TEXT NOT NULL,
            doc_type TEXT NOT NULL,
            language TEXT NOT NULL DEFAULT 'en',
            file_name TEXT NOT NULL,
            file_path TEXT NOT NULL,
            is_default INTEGER NOT NULL DEFAULT 0
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS clients (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            customer_no TEXT UNIQUE,
            customer_code TEXT,
            company_name TEXT NOT NULL,
            contact_person TEXT,
            email TEXT,
            phone TEXT,
            billing_address TEXT,
            is_visible INTEGER NOT NULL DEFAULT 1,
            status TEXT NOT NULL DEFAULT 'Active',
            notes TEXT,
            projects_json TEXT,
            case_pattern TEXT,
            payment_term TEXT,
            external_source TEXT,
            external_id TEXT
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS client_attachments (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            client_id INTEGER NOT NULL REFERENCES clients(id) ON DELETE CASCADE,
            file_name TEXT NOT NULL,
            category TEXT NOT NULL DEFAULT 'General',
            attachment_type TEXT NOT NULL DEFAULT 'other_document',
            file_path TEXT NOT NULL,
            file_size INTEGER NOT NULL DEFAULT 0,
            notes TEXT,
            created_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS documents (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            client_id INTEGER NOT NULL REFERENCES clients(id) ON DELETE CASCADE,
            doc_type TEXT NOT NULL,
            doc_number TEXT UNIQUE NOT NULL,
            base_number TEXT NOT NULL,
            variant_tag TEXT NOT NULL DEFAULT '',
            revision_parent_id INTEGER REFERENCES documents(id) ON DELETE SET NULL,
            is_latest_revision INTEGER NOT NULL DEFAULT 1,
            reference TEXT,
            parent_id INTEGER REFERENCES documents(id) ON DELETE SET NULL,
            issue_date TEXT NOT NULL,
            due_date TEXT,
            currency TEXT NOT NULL DEFAULT 'HKD',
            subtotal TEXT NOT NULL DEFAULT '0.00',
            discount_amount TEXT NOT NULL DEFAULT '0.00',
            total_amount TEXT NOT NULL DEFAULT '0.00',
            paid_amount TEXT NOT NULL DEFAULT '0.00',
            status TEXT NOT NULL DEFAULT 'Draft',
            template_id INTEGER REFERENCES document_templates(id) ON DELETE SET NULL,
            terms_conditions TEXT,
            notes TEXT,
            docx_path TEXT,
            pdf_path TEXT,
            appendix_title TEXT,
            appendix_image_data TEXT,
            hide_qty_price INTEGER NOT NULL DEFAULT 0,
            target_completion_date TEXT,
            is_locked INTEGER NOT NULL DEFAULT 0,
            manday_table_mode INTEGER NOT NULL DEFAULT 0,
            discount_label TEXT,
            prepared_for TEXT,
            prepared_by TEXT,
            recurring_schedule_id INTEGER REFERENCES recurring_schedules(id) ON DELETE SET NULL,
            settled_by_mandays INTEGER NOT NULL DEFAULT 0
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS document_items (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            document_id INTEGER NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
            sort_order INTEGER NOT NULL DEFAULT 0,
            item_code TEXT,
            description TEXT NOT NULL,
            quantity TEXT NOT NULL DEFAULT '1.00',
            unit TEXT NOT NULL DEFAULT 'pcs',
            unit_price TEXT NOT NULL DEFAULT '0.00',
            discount_rate TEXT NOT NULL DEFAULT '0.00',
            line_total TEXT NOT NULL DEFAULT '0.00'
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS payments (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            invoice_id INTEGER NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
            payment_date TEXT NOT NULL,
            amount TEXT NOT NULL DEFAULT '0.00',
            bank_charge TEXT NOT NULL DEFAULT '0.00',
            net_amount TEXT NOT NULL DEFAULT '0.00',
            payment_method TEXT NOT NULL DEFAULT 'bank_transfer',
            reference_no TEXT,
            receipt_doc_id INTEGER REFERENCES documents(id) ON DELETE SET NULL,
            notes TEXT
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS recurring_schedules (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            client_id INTEGER NOT NULL REFERENCES clients(id) ON DELETE CASCADE,
            project_name TEXT,
            title TEXT NOT NULL,
            frequency TEXT NOT NULL DEFAULT 'Yearly',
            billing_day INTEGER NOT NULL DEFAULT 1,
            advance_notice_days INTEGER NOT NULL DEFAULT 7,
            next_billing_date TEXT NOT NULL,
            next_bill_year TEXT,
            amount TEXT NOT NULL DEFAULT '0.00',
            year_amount TEXT NOT NULL DEFAULT '0.00',
            is_active INTEGER NOT NULL DEFAULT 1,
            status TEXT NOT NULL DEFAULT 'Active',
            external_source TEXT,
            external_id TEXT,
            hide_qty_price INTEGER NOT NULL DEFAULT 0,
            billing_month_offset INTEGER NOT NULL DEFAULT 0
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS recurring_schedule_items (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            schedule_id INTEGER NOT NULL REFERENCES recurring_schedules(id) ON DELETE CASCADE,
            sort_order INTEGER NOT NULL DEFAULT 0,
            item_code TEXT,
            description TEXT NOT NULL,
            quantity TEXT NOT NULL DEFAULT '1.00',
            unit TEXT NOT NULL DEFAULT 'yr',
            unit_price TEXT NOT NULL DEFAULT '0.00'
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS manday_packages (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            client_id INTEGER NOT NULL REFERENCES clients(id) ON DELETE CASCADE,
            package_name TEXT NOT NULL,
            project_name TEXT,
            invoice_id INTEGER REFERENCES documents(id) ON DELETE SET NULL,
            purchased_days TEXT NOT NULL DEFAULT '0.00',
            consumed_days TEXT NOT NULL DEFAULT '0.00',
            unit_rate TEXT NOT NULL DEFAULT '0.00',
            total_amount TEXT NOT NULL DEFAULT '0.00',
            purchase_date TEXT NOT NULL,
            expiry_date TEXT,
            status TEXT NOT NULL DEFAULT 'Active',
            notes TEXT,
            created_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS manday_logs (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            package_id INTEGER REFERENCES manday_packages(id) ON DELETE CASCADE,
            client_id INTEGER NOT NULL REFERENCES clients(id) ON DELETE CASCADE,
            project_name TEXT,
            task_date TEXT NOT NULL,
            task_title TEXT NOT NULL,
            task_description TEXT,
            performed_by TEXT,
            days_spent TEXT NOT NULL DEFAULT '0.00',
            balance_after TEXT NOT NULL DEFAULT '0.00',
            reference_no TEXT,
            external_source TEXT,
            external_id TEXT,
            created_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS document_sequences (
            doc_type TEXT NOT NULL,
            period_key TEXT NOT NULL,
            last_seq INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (doc_type, period_key)
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS other_income (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            income_date TEXT NOT NULL,
            channel TEXT NOT NULL,
            title TEXT NOT NULL,
            original_currency TEXT NOT NULL,
            gross_amount TEXT NOT NULL DEFAULT '0.00',
            platform_fee TEXT NOT NULL DEFAULT '0.00',
            net_original_amount TEXT NOT NULL DEFAULT '0.00',
            exchange_rate TEXT,
            settlement_currency TEXT NOT NULL,
            net_settled_amount TEXT NOT NULL DEFAULT '0.00',
            reference_no TEXT,
            client_id INTEGER REFERENCES clients(id) ON DELETE SET NULL,
            project_name TEXT,
            is_client_credit INTEGER NOT NULL DEFAULT 0,
            applied_invoice_id INTEGER REFERENCES documents(id) ON DELETE SET NULL,
            applied_at TEXT,
            attachment_path TEXT,
            notes TEXT,
            created_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS integration_configs (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            provider TEXT UNIQUE NOT NULL,
            is_enabled INTEGER NOT NULL DEFAULT 0,
            config_json TEXT,
            keyring_service_key TEXT,
            last_sync_at DATETIME
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS sync_staging_queue (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            provider TEXT NOT NULL,
            external_id TEXT NOT NULL,
            client_id INTEGER REFERENCES clients(id) ON DELETE CASCADE,
            item_type TEXT NOT NULL,
            payload_json TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'Pending',
            created_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
            UNIQUE(provider, external_id)
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS support_cases (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            case_number TEXT NOT NULL UNIQUE,
            client_id INTEGER NOT NULL REFERENCES clients(id) ON DELETE CASCADE,
            project_name TEXT,
            title TEXT NOT NULL,
            category TEXT NOT NULL DEFAULT 'Bug',
            priority TEXT NOT NULL DEFAULT 'Medium',
            status TEXT NOT NULL DEFAULT 'Open',
            reported_by TEXT,
            assigned_to TEXT,
            is_chargeable INTEGER NOT NULL DEFAULT 0,
            estimated_days TEXT NOT NULL DEFAULT '0.00',
            time_spent_hours TEXT NOT NULL DEFAULT '0.00',
            deducted_log_id INTEGER REFERENCES manday_logs(id) ON DELETE SET NULL,
            deducted_days TEXT NOT NULL DEFAULT '0.00',
            opened_date TEXT NOT NULL,
            resolved_date TEXT,
            created_at DATETIME NOT NULL DEFAULT (datetime('now', 'localtime')),
            updated_at DATETIME NOT NULL DEFAULT (datetime('now', 'localtime'))
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS support_case_messages (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            case_id INTEGER NOT NULL REFERENCES support_cases(id) ON DELETE CASCADE,
            sender_role TEXT NOT NULL DEFAULT 'Client',
            sender_name TEXT NOT NULL DEFAULT '',
            body TEXT NOT NULL,
            created_at DATETIME NOT NULL DEFAULT (datetime('now', 'localtime'))
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS support_case_attachments (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            case_id INTEGER NOT NULL REFERENCES support_cases(id) ON DELETE CASCADE,
            message_id INTEGER REFERENCES support_case_messages(id) ON DELETE SET NULL,
            file_name TEXT NOT NULL,
            file_path TEXT NOT NULL,
            file_size_bytes INTEGER NOT NULL DEFAULT 0,
            mime_type TEXT NOT NULL DEFAULT 'application/octet-stream',
            created_at DATETIME NOT NULL DEFAULT (datetime('now', 'localtime'))
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS audit_logs (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            actor_source TEXT NOT NULL,
            action TEXT NOT NULL,
            entity_type TEXT NOT NULL,
            entity_id INTEGER,
            payload_json TEXT,
            created_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
        );
        "#,
    ];

    for stmt in schema_statements {
        sqlx::query(stmt).execute(pool).await?;
    }

    let _ = sqlx::query("ALTER TABLE system_preferences ADD COLUMN export_root_path TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE system_preferences ADD COLUMN export_file_naming TEXT NOT NULL DEFAULT 'legacy';")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE system_preferences ADD COLUMN income_record_root_path TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE client_attachments ADD COLUMN attachment_type TEXT NOT NULL DEFAULT 'other_document';")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE recurring_schedules ADD COLUMN status TEXT NOT NULL DEFAULT 'Active';")
        .execute(pool)
        .await;
    let _ = sqlx::query("UPDATE recurring_schedules SET status = 'Void' WHERE is_active = 0 AND status = 'Active';")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE clients ADD COLUMN projects_json TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE manday_packages ADD COLUMN project_name TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE manday_logs ADD COLUMN project_name TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE documents ADD COLUMN appendix_title TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE documents ADD COLUMN appendix_image_data TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE documents ADD COLUMN hide_qty_price INTEGER NOT NULL DEFAULT 0;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE system_preferences ADD COLUMN date_format TEXT NOT NULL DEFAULT 'YYYY-MM-DD';")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE recurring_schedules ADD COLUMN hide_qty_price INTEGER NOT NULL DEFAULT 0;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE system_preferences ADD COLUMN amount_decimal_mode TEXT NOT NULL DEFAULT '2dp';")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE clients ADD COLUMN case_pattern TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE manday_logs ADD COLUMN case_id INTEGER REFERENCES support_cases(id) ON DELETE SET NULL;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE recurring_schedules ADD COLUMN project_name TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE system_preferences ADD COLUMN message_templates_json TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE support_cases ADD COLUMN time_spent_hours TEXT NOT NULL DEFAULT '0.00';")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE documents ADD COLUMN target_completion_date TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE documents ADD COLUMN is_locked INTEGER NOT NULL DEFAULT 0;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE system_preferences ADD COLUMN default_payment_term TEXT NOT NULL DEFAULT 'NET_30';")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE clients ADD COLUMN payment_term TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE document_items ADD COLUMN item_code TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE recurring_schedule_items ADD COLUMN item_code TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE recurring_schedules ADD COLUMN billing_month_offset INTEGER NOT NULL DEFAULT 0;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE other_income ADD COLUMN attachment_path TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE payments ADD COLUMN bank_charge TEXT NOT NULL DEFAULT '0.00';")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE payments ADD COLUMN net_amount TEXT NOT NULL DEFAULT '0.00';")
        .execute(pool)
        .await;
    let _ = sqlx::query("UPDATE payments SET net_amount = amount WHERE net_amount = '0.00' AND bank_charge = '0.00' AND amount != '0.00';")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE company_profile ADD COLUMN prepared_by_name TEXT NOT NULL DEFAULT '';")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE company_profile ADD COLUMN prepared_by_title TEXT NOT NULL DEFAULT '';")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE company_profile ADD COLUMN prepared_by_phone TEXT NOT NULL DEFAULT '';")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE company_profile ADD COLUMN prepared_by_email TEXT NOT NULL DEFAULT '';")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE documents ADD COLUMN manday_table_mode INTEGER NOT NULL DEFAULT 0;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE documents ADD COLUMN discount_label TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE documents ADD COLUMN prepared_for TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE documents ADD COLUMN prepared_by TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE documents ADD COLUMN recurring_schedule_id INTEGER REFERENCES recurring_schedules(id) ON DELETE SET NULL;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE documents ADD COLUMN settled_by_mandays INTEGER NOT NULL DEFAULT 0;")
        .execute(pool)
        .await;
    let _ = sqlx::query("UPDATE documents SET settled_by_mandays = 1 WHERE settled_by_mandays = 0 AND LOWER(COALESCE(notes, '')) LIKE '%settled via%man-day%';")
        .execute(pool)
        .await;

    // -------------------------------------------------------------------------
    // Satellite Table 1: IT Services Industry Pack (`it_recurring_hosting`)
    // -------------------------------------------------------------------------
    #[cfg(feature = "it-pack")]
    {
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS it_recurring_hosting (
                schedule_id INTEGER PRIMARY KEY REFERENCES recurring_schedules(id) ON DELETE CASCADE,
                with_hosting INTEGER NOT NULL DEFAULT 0,
                hosting_provider TEXT,
                hosting_cost TEXT NOT NULL DEFAULT '0.00',
                domain_url TEXT,
                ssl_expiry_date TEXT,
                domain_expiry_date TEXT
            );
            "#,
        )
        .execute(pool)
        .await?;

        // Idempotent backfill from legacy columns on `recurring_schedules` if present
        let _ = sqlx::query(
            r#"
            INSERT OR IGNORE INTO it_recurring_hosting (
                schedule_id, with_hosting, hosting_provider, hosting_cost,
                domain_url, ssl_expiry_date, domain_expiry_date
            )
            SELECT
                id,
                COALESCE(with_hosting, 0),
                hosting_provider,
                COALESCE(hosting_cost, '0.00'),
                domain_url,
                ssl_expiry_date,
                domain_expiry_date
            FROM recurring_schedules;
            "#,
        )
        .execute(pool)
        .await;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS it_client_domain_ssl (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                client_id INTEGER NOT NULL REFERENCES clients(id) ON DELETE CASCADE,
                project_name TEXT,
                item_type TEXT NOT NULL DEFAULT 'Domain',
                domain_name TEXT NOT NULL,
                provider TEXT NOT NULL DEFAULT '',
                reference_link TEXT,
                expiry_date TEXT NOT NULL,
                notes TEXT,
                created_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
            );
            "#,
        )
        .execute(pool)
        .await?;
    }

    sqlx::query("INSERT OR IGNORE INTO company_profile (id) VALUES (1);")
        .execute(pool)
        .await?;
    sqlx::query("INSERT OR IGNORE INTO system_preferences (id) VALUES (1);")
        .execute(pool)
        .await?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS schema_revisions (
            rev_code TEXT PRIMARY KEY,
            rev_number INTEGER NOT NULL UNIQUE,
            description TEXT NOT NULL,
            core_version TEXT NOT NULL,
            applied_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
        );
        "#,
    )
    .execute(pool)
    .await?;

    apply_pending_revisions(pool).await?;

    Ok(())
}

pub async fn apply_pending_revisions(pool: &SqlitePool) -> CrmResult<()> {
    let rev3_applied: Option<(String,)> =
        sqlx::query_as("SELECT rev_code FROM schema_revisions WHERE rev_code = 'REV003'")
            .fetch_optional(pool)
            .await?;
    if rev3_applied.is_none() {
        let mut tx = pool.begin().await?;
        sqlx::query(
            "UPDATE support_cases SET created_at = datetime(created_at, 'localtime'), updated_at = datetime(updated_at, 'localtime');",
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE support_case_messages SET created_at = datetime(created_at, 'localtime');",
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE support_case_attachments SET created_at = datetime(created_at, 'localtime');",
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT OR IGNORE INTO schema_revisions (rev_code, rev_number, description, core_version) VALUES ('REV003', 3, 'Store support case and message timestamps in local time', 'V1.0.0');",
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
    }

    let rev6_applied: Option<(String,)> =
        sqlx::query_as("SELECT rev_code FROM schema_revisions WHERE rev_code = 'REV006'")
            .fetch_optional(pool)
            .await?;
    if rev6_applied.is_none() {
        let mut tx = pool.begin().await?;
        let rev6_channel_map: &[(&str, &str)] = &[
            ("Payment Platform", "payment_platform"),
            ("Stripe", "payment_platform"),
            ("PayPal", "payment_platform"),
            ("App Store / In-App Purchase", "app_store"),
            ("Apple App Store (IAP)", "app_store"),
            ("Google Play (IAP)", "app_store"),
            ("Advertising Revenue", "advertising"),
            ("Google AdMob", "advertising"),
            ("Sponsorship / Donation", "sponsorship"),
            ("Donation / Grant", "sponsorship"),
            ("GitHub Sponsors / Ko-fi", "sponsorship"),
            ("Affiliate / Referral", "affiliate"),
            ("Partner / Vendor Rebate", "rebate"),
            ("Cloud / Partner Rebate", "rebate"),
            ("Instant Payment / Mobile Wallet", "instant_payment"),
            ("PayMe / FPS", "instant_payment"),
            ("Bank Interest", "bank_interest"),
            ("Grant / Subsidy", "grant"),
            ("Other", "other"),
        ];
        for (old_val, new_val) in rev6_channel_map {
            sqlx::query("UPDATE other_income SET channel = ? WHERE channel = ?;")
                .bind(new_val)
                .bind(old_val)
                .execute(&mut *tx)
                .await?;
        }

        let rev6_attachment_type_map: &[(&str, &str)] = &[
            ("Software Licensing Agreement", "software_license"),
            ("Service Level Agreement (SLA)", "sla"),
            ("SLA", "sla"),
            ("Maintenance Agreement", "maintenance_agreement"),
            ("Non-Disclosure Agreement (NDA)", "nda"),
            ("NDA", "nda"),
            ("Scanned Cheque / Remittance", "scanned_cheque"),
            ("Bank-in Record (TXT)", "bank_in_txt"),
            ("Payment Ack", "payment_ack"),
            ("Purchase Order", "purchase_order"),
            ("Signed Quotation", "signed_quotation"),
            ("Project Termination", "project_termination"),
            ("Proposal", "proposal"),
            ("Man-Day Statement", "manday_statement"),
            ("Other Document", "other_document"),
            ("Other", "other_document"),
            ("PaymentProof", "payment_proof"),
        ];
        for (old_val, new_val) in rev6_attachment_type_map {
            sqlx::query("UPDATE client_attachments SET attachment_type = ? WHERE attachment_type = ?;")
                .bind(new_val)
                .bind(old_val)
                .execute(&mut *tx)
                .await?;
        }

        let rev6_payment_method_map: &[(&str, &str)] = &[
            ("Bank Transfer", "bank_transfer"),
            ("Wire / TT Bank Transfer", "wire_transfer"),
            ("TT Bank Transfer", "wire_transfer"),
            ("FPS", "instant_payment"),
            ("Instant Payment", "instant_payment"),
            ("Cheque", "cheque"),
            ("PayPal", "paypal"),
            ("Bank Transfer / Cheque", "bank_or_cheque"),
        ];
        for (old_val, new_val) in rev6_payment_method_map {
            sqlx::query("UPDATE payments SET payment_method = ? WHERE payment_method = ?;")
                .bind(new_val)
                .bind(old_val)
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query(
            "INSERT OR IGNORE INTO schema_revisions (rev_code, rev_number, description, core_version) VALUES ('REV006', 6, 'Normalize legacy channel names, attachment types, and payment methods to stable codes', 'V1.0.0');",
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
    }

    for rev in SQL_REVISIONS {
        sqlx::query(
            r#"
            INSERT OR IGNORE INTO schema_revisions (rev_code, rev_number, description, core_version)
            VALUES (?, ?, ?, ?);
            "#,
        )
        .bind(rev.rev_code)
        .bind(rev.rev_number)
        .bind(rev.description)
        .bind(rev.core_version)
        .execute(pool)
        .await?;
    }

    Ok(())
}
