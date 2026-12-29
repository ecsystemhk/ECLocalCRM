use crate::config::EnvironmentConfig;
use crate::docx_engine::DocxTemplateEngine;
use crate::error::{CrmError, CrmResult};
use crate::models::*;
use crate::numbering::NumberingPatternEngine;
use crate::pdf_engine::PdfConverterEngine;
use async_trait::async_trait;
use chrono::{Datelike, NaiveDate, Utc};
use rust_decimal::Decimal;
use sqlx::{Row, SqlitePool};
use std::path::PathBuf;
use std::str::FromStr;
use std::time::{Duration, SystemTime};

fn parse_dec(s: &str) -> Decimal {
    Decimal::from_str(s).unwrap_or(Decimal::ZERO).round_dp(2)
}

fn fmt_dec(d: Decimal) -> String {
    format!("{:.2}", d.round_dp(2))
}

#[async_trait]
pub trait SettingsRepository: Send + Sync {
    async fn get_company_profile(&self) -> CrmResult<CompanyProfile>;
    async fn get_preferences(&self) -> CrmResult<SystemPreferences>;
    async fn update_numbering_patterns(
        &self,
        quote_pattern: &str,
        invoice_pattern: &str,
        receipt_pattern: &str,
        reset_policy: &str,
        actor: ActorSource,
    ) -> CrmResult<SystemPreferences>;
    async fn update_export_preferences(
        &self,
        export_root_path: Option<String>,
        export_file_naming: &str,
        income_record_root_path: Option<String>,
        date_format: Option<String>,
        amount_decimal_mode: Option<String>,
        default_currency: Option<String>,
        default_payment_term: Option<String>,
        actor: ActorSource,
    ) -> CrmResult<SystemPreferences>;
}

#[async_trait]
pub trait ClientRepository: Send + Sync {
    async fn create_client(&self, input: CreateClientInput, actor: ActorSource) -> CrmResult<Client>;
    async fn update_client(&self, id: i64, input: UpdateClientInput, actor: ActorSource) -> CrmResult<Client>;
    async fn get_client(&self, id: i64) -> CrmResult<Client>;
    async fn get_client_by_customer_no(&self, customer_no: &str) -> CrmResult<Client>;
    async fn list_clients(&self, filter: ClientFilter) -> CrmResult<Vec<Client>>;
}

#[async_trait]
pub trait VaultRepository: Send + Sync {
    async fn stage_attachment(&self, file_name: &str, content: &[u8]) -> CrmResult<StagedAttachment>;
    async fn commit_attachment(
        &self,
        client_id: i64,
        staging_token: &str,
        category: &str,
        attachment_type: Option<String>,
        notes: Option<String>,
        actor: ActorSource,
    ) -> CrmResult<ClientAttachment>;
    async fn cancel_staged_attachment(&self, staging_token: &str) -> CrmResult<()>;
    async fn list_client_attachments(&self, client_id: i64) -> CrmResult<Vec<ClientAttachment>>;
    async fn list_attachments_by_category(&self, category: &str) -> CrmResult<Vec<ClientAttachmentWithClient>>;
    async fn delete_attachment(
        &self,
        id: i64,
        delete_physical_file: bool,
        actor: ActorSource,
    ) -> CrmResult<()>;
    async fn delete_client(&self, id: i64, actor: ActorSource) -> CrmResult<()>;
    async fn purge_expired_staging(&self, max_age: Duration) -> CrmResult<usize>;
    async fn create_rolling_backup(&self, keep_last: usize) -> CrmResult<PathBuf>;
}

#[async_trait]
pub trait DocumentRepository: Send + Sync {
    async fn create_document(
        &self,
        input: CreateDocumentInput,
        actor: ActorSource,
    ) -> CrmResult<Document>;
    async fn create_revision(
        &self,
        parent_doc_id: i64,
        custom_variant_tag: Option<String>,
        updated_items: Option<Vec<DocumentItemInput>>,
        actor: ActorSource,
    ) -> CrmResult<Document>;
    async fn convert_quotation_to_invoice(
        &self,
        quotation_id: i64,
        actor: ActorSource,
    ) -> CrmResult<Document>;
    async fn record_payment(
        &self,
        invoice_id: i64,
        input: RecordPaymentInput,
        actor: ActorSource,
    ) -> CrmResult<RecordPaymentResult>;
    async fn update_payment(
        &self,
        payment_id: i64,
        input: UpdatePaymentInput,
        actor: ActorSource,
    ) -> CrmResult<Payment>;
    async fn list_document_payments(&self, invoice_id: i64) -> CrmResult<Vec<Payment>>;
    async fn get_document(&self, id: i64) -> CrmResult<Document>;
    async fn list_documents(&self, doc_type: Option<String>, latest_only: bool) -> CrmResult<Vec<Document>>;
    async fn get_revision_lineage(&self, base_number: &str) -> CrmResult<Vec<Document>>;
    async fn update_document_metadata(
        &self,
        id: i64,
        input: UpdateDocumentMetadataInput,
        actor: ActorSource,
    ) -> CrmResult<Document>;
    async fn delete_document(&self, id: i64, actor: ActorSource) -> CrmResult<Option<Document>>;
}

#[async_trait]
pub trait MandayRepository: Send + Sync {
    async fn create_package(
        &self,
        input: CreateMandayPackageInput,
        actor: ActorSource,
    ) -> CrmResult<MandayPackage>;
    async fn update_package(
        &self,
        id: i64,
        input: UpdateMandayPackageInput,
        actor: ActorSource,
    ) -> CrmResult<MandayPackage>;
    async fn delete_package(&self, id: i64, actor: ActorSource) -> CrmResult<()>;
    async fn get_client_summary(&self, client_id: i64) -> CrmResult<ClientMandaySummary>;
    async fn deduct_task(
        &self,
        input: DeductMandayInput,
        actor: ActorSource,
    ) -> CrmResult<DeductMandayResult>;
    async fn update_log(
        &self,
        id: i64,
        input: UpdateMandayLogInput,
        actor: ActorSource,
    ) -> CrmResult<MandayLog>;
    async fn delete_log(&self, id: i64, actor: ActorSource) -> CrmResult<()>;
}

#[async_trait]
pub trait RecurringRepository: Send + Sync {
    async fn create_schedule(
        &self,
        input: CreateRecurringScheduleInput,
        actor: ActorSource,
    ) -> CrmResult<RecurringSchedule>;
    async fn list_schedules(&self, only_active: bool) -> CrmResult<Vec<RecurringSchedule>>;
    async fn list_due_schedules(&self, as_of_date: &str) -> CrmResult<Vec<RecurringSchedule>>;
    async fn generate_schedule_invoice(
        &self,
        schedule_id: i64,
        issue_date: Option<&str>,
        actor: ActorSource,
    ) -> CrmResult<GenerateScheduleInvoiceResult>;
    async fn batch_generate_due_invoices(
        &self,
        as_of_date: &str,
        actor: ActorSource,
    ) -> CrmResult<BatchGenerateInvoicesResult>;
    async fn get_schedule_items(&self, schedule_id: i64) -> CrmResult<Vec<RecurringScheduleItem>>;
    async fn toggle_schedule_active(
        &self,
        id: i64,
        is_active: bool,
        actor: ActorSource,
    ) -> CrmResult<RecurringSchedule>;
    async fn update_schedule(
        &self,
        id: i64,
        input: UpdateRecurringScheduleInput,
        actor: ActorSource,
    ) -> CrmResult<RecurringSchedule>;
    async fn delete_schedule(&self, id: i64, actor: ActorSource) -> CrmResult<()>;
    async fn get_dashboard_summary(&self, as_of_date: &str) -> CrmResult<DashboardSummary>;
}

#[async_trait]
pub trait OtherIncomeRepository: Send + Sync {
    async fn list_other_income(
        &self,
        client_id: Option<i64>,
        unapplied_credits_only: bool,
    ) -> CrmResult<Vec<OtherIncomeEntry>>;
    async fn create_other_income(
        &self,
        input: CreateOtherIncomeInput,
        actor: ActorSource,
    ) -> CrmResult<OtherIncomeEntry>;
    async fn update_other_income(
        &self,
        id: i64,
        input: UpdateOtherIncomeInput,
        actor: ActorSource,
    ) -> CrmResult<OtherIncomeEntry>;
    async fn delete_other_income(&self, id: i64, actor: ActorSource) -> CrmResult<()>;
    async fn apply_other_income_credits_to_invoice(
        &self,
        invoice_id: i64,
        credit_ids: Vec<i64>,
        actor: ActorSource,
    ) -> CrmResult<Document>;
}

#[async_trait]
pub trait SupportCaseRepository: Send + Sync {
    async fn create_support_case(
        &self,
        input: CreateSupportCaseInput,
        actor: ActorSource,
    ) -> CrmResult<SupportCaseDetail>;
    async fn update_support_case(
        &self,
        id: i64,
        input: UpdateSupportCaseInput,
        actor: ActorSource,
    ) -> CrmResult<SupportCaseDetail>;
    async fn list_support_cases(&self, filter: SupportCaseFilter) -> CrmResult<Vec<SupportCase>>;
    async fn get_support_case_detail(&self, id: i64) -> CrmResult<SupportCaseDetail>;
    async fn add_case_message(
        &self,
        case_id: i64,
        input: AddCaseMessageInput,
        actor: ActorSource,
    ) -> CrmResult<SupportCaseMessage>;
    async fn get_case_message(&self, message_id: i64) -> CrmResult<SupportCaseMessage>;
    async fn update_case_message(
        &self,
        message_id: i64,
        input: UpdateCaseMessageInput,
        actor: ActorSource,
    ) -> CrmResult<SupportCaseMessage>;
    async fn delete_case_message(&self, message_id: i64, actor: ActorSource) -> CrmResult<()>;
    async fn delete_support_case(&self, id: i64, actor: ActorSource) -> CrmResult<()>;
    async fn deduct_case_mandays(
        &self,
        case_id: i64,
        input: DeductCaseMandaysInput,
        actor: ActorSource,
    ) -> CrmResult<SupportCaseDetail>;
    async fn get_case_attachment(&self, att_id: i64) -> CrmResult<SupportCaseAttachment>;
}

#[async_trait]
pub trait IntegrationRepository: Send + Sync {
    async fn list_integrations(&self) -> CrmResult<Vec<IntegrationConfig>>;
    async fn update_integration(
        &self,
        provider: &str,
        input: UpdateIntegrationConfigInput,
        actor: ActorSource,
    ) -> CrmResult<IntegrationConfig>;
    async fn trigger_provider_sync(
        &self,
        provider: &str,
        actor: ActorSource,
    ) -> CrmResult<Vec<SyncStagingItem>>;
    async fn list_sync_staging(&self, status_filter: Option<&str>) -> CrmResult<Vec<SyncStagingItem>>;
    async fn approve_sync_staging(
        &self,
        id: i64,
        input: ApproveSyncStagingInput,
        actor: ActorSource,
    ) -> CrmResult<SyncStagingItem>;
    async fn ignore_sync_staging(&self, id: i64, actor: ActorSource) -> CrmResult<SyncStagingItem>;
    #[cfg(feature = "it-pack")]
    async fn probe_domain_ssl(&self, actor: ActorSource) -> CrmResult<Vec<DomainSslCheckItem>>;
    #[cfg(feature = "it-pack")]
    async fn list_domain_ssl_status(&self) -> CrmResult<Vec<DomainSslCheckItem>>;
    async fn draft_outlook_email(
        &self,
        input: OutlookDraftInput,
        actor: ActorSource,
    ) -> CrmResult<serde_json::Value>;
}

#[async_trait]
pub trait AuditRepository: Send + Sync {
    async fn record_log(
        &self,
        actor: ActorSource,
        action: &str,
        entity_type: &str,
        entity_id: Option<i64>,
        payload_json: Option<String>,
    ) -> CrmResult<AuditLog>;
    async fn list_logs(&self, limit: i64) -> CrmResult<Vec<AuditLog>>;
}

#[async_trait]
pub trait TemplateRepository: Send + Sync {
    async fn ensure_default_templates(&self) -> CrmResult<Vec<DocumentTemplate>>;
    async fn list_templates(&self) -> CrmResult<Vec<DocumentTemplate>>;
    async fn compile_document_files(
        &self,
        document_id: i64,
        template_id: Option<i64>,
        actor: ActorSource,
    ) -> CrmResult<CompiledDocumentArtifact>;
    async fn test_generate_sample_document(
        &self,
        doc_type: &str,
        actor: ActorSource,
    ) -> CrmResult<CompiledDocumentArtifact>;
    async fn upload_template(
        &self,
        input: UploadTemplateInput,
        actor: ActorSource,
    ) -> CrmResult<DocumentTemplate>;
    async fn set_default_template(
        &self,
        template_id: i64,
        actor: ActorSource,
    ) -> CrmResult<DocumentTemplate>;
}

#[derive(Clone)]
pub struct SqliteDal {
    pub pool: SqlitePool,
    pub config: EnvironmentConfig,
}

impl SqliteDal {
    pub fn new(pool: SqlitePool, config: EnvironmentConfig) -> Self {
        Self { pool, config }
    }

    pub async fn system_status(&self) -> CrmResult<SystemStatusReport> {
        let (journal_mode,): (String,) = sqlx::query_as("PRAGMA journal_mode;")
            .fetch_one(&self.pool)
            .await?;
        let (fk_enabled,): (i64,) = sqlx::query_as("PRAGMA foreign_keys;")
            .fetch_one(&self.pool)
            .await?;

        let table_rows = sqlx::query(
            "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
        )
        .fetch_all(&self.pool)
        .await?;

        let tables: Vec<String> = table_rows.iter().map(|r| r.get::<String, _>("name")).collect();

        let (client_count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM clients")
            .fetch_one(&self.pool)
            .await?;
        let (document_count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM documents")
            .fetch_one(&self.pool)
            .await?;
        let (manday_package_count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM manday_packages")
            .fetch_one(&self.pool)
            .await?;

        let prefs = self.get_preferences().await?;
        let today = Utc::now().date_naive();
        let quote_preview = NumberingPatternEngine::preview_next(
            &self.pool,
            "Quotation",
            &prefs.quote_pattern,
            &prefs.sequence_reset_policy,
            today,
        )
        .await?;
        let invoice_preview = NumberingPatternEngine::preview_next(
            &self.pool,
            "Invoice",
            &prefs.invoice_pattern,
            &prefs.sequence_reset_policy,
            today,
        )
        .await?;
        let receipt_preview = NumberingPatternEngine::preview_next(
            &self.pool,
            "Receipt",
            &prefs.receipt_pattern,
            &prefs.sequence_reset_policy,
            today,
        )
        .await?;

        let rev_rows = sqlx::query(
            "SELECT rev_code, rev_number, description, core_version, CAST(applied_at AS TEXT) AS applied_at FROM schema_revisions ORDER BY rev_number DESC",
        )
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();

        let sql_revisions: Vec<SchemaRevisionInfo> = rev_rows
            .iter()
            .map(|r| SchemaRevisionInfo {
                rev_code: r.get::<String, _>("rev_code"),
                rev_number: r.get::<i64, _>("rev_number"),
                description: r.get::<String, _>("description"),
                core_version: r.get::<String, _>("core_version"),
                applied_at: r.get::<String, _>("applied_at"),
            })
            .collect();

        let sql_revision = sql_revisions
            .first()
            .map(|r| r.rev_code.clone())
            .unwrap_or_else(|| crate::db::LATEST_SQL_REVISION.to_string());

        Ok(SystemStatusReport {
            ok: true,
            environment: self.config.environment.as_str().to_string(),
            backend_version: crate::db::CORE_VERSION.to_string(),
            sql_revision,
            sql_revisions,
            database_url: self.config.database_url.clone(),
            vault_root: self.config.vault_root.to_string_lossy().to_string(),
            journal_mode: journal_mode.to_lowercase(),
            foreign_keys_enabled: fk_enabled == 1,
            table_count: tables.len(),
            tables,
            client_count,
            document_count,
            manday_package_count,
            quote_preview,
            invoice_preview,
            receipt_preview,
        })
    }
}

#[async_trait]
impl AuditRepository for SqliteDal {
    async fn record_log(
        &self,
        actor: ActorSource,
        action: &str,
        entity_type: &str,
        entity_id: Option<i64>,
        payload_json: Option<String>,
    ) -> CrmResult<AuditLog> {
        let res = sqlx::query(
            r#"
            INSERT INTO audit_logs (actor_source, action, entity_type, entity_id, payload_json)
            VALUES (?, ?, ?, ?, ?)
            "#,
        )
        .bind(actor.as_str())
        .bind(action)
        .bind(entity_type)
        .bind(entity_id)
        .bind(&payload_json)
        .execute(&self.pool)
        .await?;

        let id = res.last_insert_rowid();
        let row = sqlx::query("SELECT * FROM audit_logs WHERE id = ?")
            .bind(id)
            .fetch_one(&self.pool)
            .await?;

        Ok(AuditLog {
            id: row.get("id"),
            actor_source: row.get("actor_source"),
            action: row.get("action"),
            entity_type: row.get("entity_type"),
            entity_id: row.get("entity_id"),
            payload_json: row.get("payload_json"),
            created_at: row.get("created_at"),
        })
    }

    async fn list_logs(&self, limit: i64) -> CrmResult<Vec<AuditLog>> {
        let rows = sqlx::query("SELECT * FROM audit_logs ORDER BY id DESC LIMIT ?")
            .bind(limit)
            .fetch_all(&self.pool)
            .await?;

        Ok(rows
            .into_iter()
            .map(|row| AuditLog {
                id: row.get("id"),
                actor_source: row.get("actor_source"),
                action: row.get("action"),
                entity_type: row.get("entity_type"),
                entity_id: row.get("entity_id"),
                payload_json: row.get("payload_json"),
                created_at: row.get("created_at"),
            })
            .collect())
    }
}

#[async_trait]
impl SettingsRepository for SqliteDal {
    async fn get_company_profile(&self) -> CrmResult<CompanyProfile> {
        let row = sqlx::query("SELECT * FROM company_profile WHERE id = 1")
            .fetch_one(&self.pool)
            .await?;
        Ok(CompanyProfile {
            id: row.get("id"),
            company_name_en: row.get("company_name_en"),
            company_name_tc: row.get("company_name_tc"),
            br_number: row.get("br_number"),
            email: row.get("email"),
            phone: row.get("phone"),
            address_en: row.get("address_en"),
            address_tc: row.get("address_tc"),
            logo_path: row.get("logo_path"),
            bank_name: row.get("bank_name"),
            bank_account_no: row.get("bank_account_no"),
            bank_account_name: row.get("bank_account_name"),
            fps_id: row.get("fps_id"),
            payment_instructions_en: row.get("payment_instructions_en"),
            payment_instructions_tc: row.get("payment_instructions_tc"),
            prepared_by_name: row.try_get("prepared_by_name").unwrap_or_default(),
            prepared_by_title: row.try_get("prepared_by_title").unwrap_or_default(),
            prepared_by_phone: row.try_get("prepared_by_phone").unwrap_or_default(),
            prepared_by_email: row.try_get("prepared_by_email").unwrap_or_default(),
        })
    }

    async fn get_preferences(&self) -> CrmResult<SystemPreferences> {
        let row = sqlx::query("SELECT * FROM system_preferences WHERE id = 1")
            .fetch_one(&self.pool)
            .await?;
        Ok(SystemPreferences {
            id: row.get("id"),
            default_language: row.get("default_language"),
            default_currency: row.get("default_currency"),
            default_payment_terms_days: row.get("default_payment_terms_days"),
            default_payment_term: row
                .try_get::<String, _>("default_payment_term")
                .ok()
                .and_then(|s| normalize_payment_term(Some(&s)))
                .unwrap_or_else(|| {
                    resolve_effective_payment_term(None, "", row.get("default_payment_terms_days"))
                }),
            quote_pattern: row.get("quote_pattern"),
            invoice_pattern: row.get("invoice_pattern"),
            receipt_pattern: row.get("receipt_pattern"),
            sequence_reset_policy: row.get("sequence_reset_policy"),
            pdf_converter_type: row.get("pdf_converter_type"),
            export_root_path: row.try_get("export_root_path").ok().flatten(),
            export_file_naming: row
                .try_get::<String, _>("export_file_naming")
                .unwrap_or_else(|_| "legacy".to_string()),
            income_record_root_path: row.try_get("income_record_root_path").ok().flatten(),
            date_format: row
                .try_get::<String, _>("date_format")
                .unwrap_or_else(|_| "YYYY-MM-DD".to_string()),
            amount_decimal_mode: row
                .try_get::<String, _>("amount_decimal_mode")
                .unwrap_or_else(|_| "2dp".to_string()),
        })
    }

    async fn update_numbering_patterns(
        &self,
        quote_pattern: &str,
        invoice_pattern: &str,
        receipt_pattern: &str,
        reset_policy: &str,
        actor: ActorSource,
    ) -> CrmResult<SystemPreferences> {
        let today = Utc::now().date_naive();
        NumberingPatternEngine::format_pattern(quote_pattern, today, 1)?;
        NumberingPatternEngine::format_pattern(invoice_pattern, today, 1)?;
        NumberingPatternEngine::format_pattern(receipt_pattern, today, 1)?;

        sqlx::query(
            r#"
            UPDATE system_preferences
            SET quote_pattern = ?, invoice_pattern = ?, receipt_pattern = ?, sequence_reset_policy = ?
            WHERE id = 1
            "#,
        )
        .bind(quote_pattern)
        .bind(invoice_pattern)
        .bind(receipt_pattern)
        .bind(reset_policy)
        .execute(&self.pool)
        .await?;

        self.record_log(
            actor,
            "UPDATE_NUMBERING_PATTERNS",
            "system_preferences",
            Some(1),
            Some(
                serde_json::json!({
                    "quote_pattern": quote_pattern,
                    "invoice_pattern": invoice_pattern,
                    "receipt_pattern": receipt_pattern,
                    "sequence_reset_policy": reset_policy
                })
                .to_string(),
            ),
        )
        .await?;

        self.get_preferences().await
    }

    async fn update_export_preferences(
        &self,
        export_root_path: Option<String>,
        export_file_naming: &str,
        income_record_root_path: Option<String>,
        date_format: Option<String>,
        amount_decimal_mode: Option<String>,
        default_currency: Option<String>,
        default_payment_term: Option<String>,
        actor: ActorSource,
    ) -> CrmResult<SystemPreferences> {
        let existing_prefs = self.get_preferences().await?;
        let normalized_root = export_root_path
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let normalized_income = income_record_root_path
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let naming = if export_file_naming.eq_ignore_ascii_case("clean") {
            "clean"
        } else {
            "legacy"
        };
        let next_date_fmt = date_format
            .as_deref()
            .map(str::trim)
            .filter(|s| {
                matches!(
                    *s,
                    "YYYY-MM-DD" | "DD-MM-YYYY" | "DD/MM/YYYY" | "MM/DD/YYYY" | "DD MMM YYYY"
                )
            })
            .unwrap_or("YYYY-MM-DD");
        let next_dec_mode = amount_decimal_mode
            .as_deref()
            .map(str::trim)
            .filter(|s| matches!(*s, "2dp" | "trim_zero"))
            .unwrap_or("2dp");
        let next_currency = default_currency
            .as_deref()
            .map(|s| s.trim().to_uppercase())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| existing_prefs.default_currency.clone());
        let next_payment_term = default_payment_term
            .as_deref()
            .and_then(|s| normalize_payment_term(Some(s)))
            .unwrap_or_else(|| existing_prefs.default_payment_term.clone());
        let next_payment_days = payment_term_to_approx_days(&next_payment_term);

        sqlx::query(
            r#"
            UPDATE system_preferences
            SET export_root_path = ?, export_file_naming = ?, income_record_root_path = ?, date_format = ?, amount_decimal_mode = ?, default_currency = ?, default_payment_term = ?, default_payment_terms_days = ?
            WHERE id = 1
            "#,
        )
        .bind(&normalized_root)
        .bind(naming)
        .bind(&normalized_income)
        .bind(next_date_fmt)
        .bind(next_dec_mode)
        .bind(&next_currency)
        .bind(&next_payment_term)
        .bind(next_payment_days)
        .execute(&self.pool)
        .await?;

        self.record_log(
            actor,
            "UPDATE_EXPORT_PREFERENCES",
            "system_preferences",
            Some(1),
            Some(
                serde_json::json!({
                    "export_root_path": normalized_root,
                    "export_file_naming": naming,
                    "income_record_root_path": normalized_income
                })
                .to_string(),
            ),
        )
        .await?;

        self.get_preferences().await
    }
}

#[async_trait]
impl ClientRepository for SqliteDal {
    async fn create_client(&self, input: CreateClientInput, actor: ActorSource) -> CrmResult<Client> {
        if input.company_name.trim().is_empty() {
            return Err(CrmError::Validation("company_name cannot be empty".into()));
        }

        let cust_no = input
            .customer_no
            .as_ref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        if let Some(ref cno) = cust_no {
            let existing: Option<(i64,)> =
                sqlx::query_as("SELECT id FROM clients WHERE customer_no = ?")
                    .bind(cno)
                    .fetch_optional(&self.pool)
                    .await?;
            if existing.is_some() {
                return Err(CrmError::DuplicateCustomerNo(cno.clone()));
            }
        }

        let is_visible = if input.is_visible.unwrap_or(true) { 1 } else { 0 };
        let status = input.status.clone().unwrap_or_else(|| "Active".to_string());

        let projects_json = input
            .projects
            .as_ref()
            .and_then(|p| serde_json::to_string(p).ok());

        let case_pattern = input
            .case_pattern
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        let payment_term = normalize_payment_term(input.payment_term.as_deref());

        let res = sqlx::query(
            r#"
            INSERT INTO clients (
                customer_no, customer_code, company_name, contact_person,
                email, phone, billing_address, is_visible, status, notes,
                projects_json, case_pattern, payment_term, external_source, external_id
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(&cust_no)
        .bind(&cust_no)
        .bind(input.company_name.trim())
        .bind(&input.contact_person)
        .bind(&input.email)
        .bind(&input.phone)
        .bind(&input.billing_address)
        .bind(is_visible)
        .bind(&status)
        .bind(&input.notes)
        .bind(&projects_json)
        .bind(&case_pattern)
        .bind(&payment_term)
        .bind(&input.external_source)
        .bind(&input.external_id)
        .execute(&self.pool)
        .await?;

        let id = res.last_insert_rowid();
        let client = self.get_client(id).await?;
        self.record_log(
            actor,
            "CREATE_CLIENT",
            "clients",
            Some(id),
            Some(serde_json::to_string(&client).unwrap_or_default()),
        )
        .await?;
        Ok(client)
    }

    async fn update_client(&self, id: i64, input: UpdateClientInput, actor: ActorSource) -> CrmResult<Client> {
        let _existing = self.get_client(id).await?;
        if input.company_name.trim().is_empty() {
            return Err(CrmError::Validation("company_name cannot be empty".into()));
        }

        let cust_no = input
            .customer_no
            .as_ref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        if let Some(ref cno) = cust_no {
            let clash: Option<(i64,)> =
                sqlx::query_as("SELECT id FROM clients WHERE customer_no = ? AND id != ?")
                    .bind(cno)
                    .bind(id)
                    .fetch_optional(&self.pool)
                    .await?;
            if clash.is_some() {
                return Err(CrmError::DuplicateCustomerNo(cno.clone()));
            }
        }

        let projects_json = match &input.projects {
            Some(projs) => serde_json::to_string(projs).ok(),
            None => serde_json::to_string(&_existing.projects).ok(),
        };
        let case_pattern = match &input.case_pattern {
            Some(cp) => {
                let t = cp.trim();
                if t.is_empty() { None } else { Some(t.to_string()) }
            }
            None => _existing.case_pattern.clone(),
        };
        let payment_term = match &input.payment_term {
            Some(pt) => normalize_payment_term(Some(pt)),
            None => _existing.payment_term.clone(),
        };

        sqlx::query(
            r#"
            UPDATE clients
            SET customer_no = ?, customer_code = ?, company_name = ?, contact_person = ?,
                email = ?, phone = ?, billing_address = ?, is_visible = ?, status = ?, notes = ?,
                projects_json = ?, case_pattern = ?, payment_term = ?
            WHERE id = ?
            "#,
        )
        .bind(&cust_no)
        .bind(&cust_no)
        .bind(input.company_name.trim())
        .bind(&input.contact_person)
        .bind(&input.email)
        .bind(&input.phone)
        .bind(&input.billing_address)
        .bind(if input.is_visible { 1 } else { 0 })
        .bind(&input.status)
        .bind(&input.notes)
        .bind(&projects_json)
        .bind(&case_pattern)
        .bind(&payment_term)
        .bind(id)
        .execute(&self.pool)
        .await?;

        let updated = self.get_client(id).await?;
        self.record_log(
            actor,
            "UPDATE_CLIENT",
            "clients",
            Some(id),
            Some(serde_json::to_string(&updated).unwrap_or_default()),
        )
        .await?;
        Ok(updated)
    }

    async fn get_client(&self, id: i64) -> CrmResult<Client> {
        let row = sqlx::query("SELECT * FROM clients WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| CrmError::ClientNotFound(format!("id={}", id)))?;

        Ok(Self::map_client_row(&row))
    }

    async fn get_client_by_customer_no(&self, customer_no: &str) -> CrmResult<Client> {
        let row = sqlx::query("SELECT * FROM clients WHERE customer_no = ?")
            .bind(customer_no.trim())
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| CrmError::ClientNotFound(format!("customer_no={}", customer_no)))?;

        Ok(Self::map_client_row(&row))
    }

    async fn list_clients(&self, filter: ClientFilter) -> CrmResult<Vec<Client>> {
        let rows = sqlx::query("SELECT * FROM clients ORDER BY COALESCE(customer_no, 'ZZZZ'), id ASC")
            .fetch_all(&self.pool)
            .await?;

        let mut clients: Vec<Client> = rows.iter().map(Self::map_client_row).collect();

        if let Some(only_vis) = filter.only_visible {
            clients.retain(|c| c.is_visible == only_vis);
        }
        if let Some(ref st) = filter.status {
            if !st.trim().is_empty() && !st.eq_ignore_ascii_case("all") {
                clients.retain(|c| c.status.eq_ignore_ascii_case(st.trim()));
            }
        }
        if let Some(ref q) = filter.search {
            let needle = q.trim().to_lowercase();
            if !needle.is_empty() {
                clients.retain(|c| {
                    c.company_name.to_lowercase().contains(&needle)
                        || c.customer_no
                            .as_deref()
                            .unwrap_or("")
                            .to_lowercase()
                            .contains(&needle)
                        || c.contact_person
                            .as_deref()
                            .unwrap_or("")
                            .to_lowercase()
                            .contains(&needle)
                });
            }
        }
        Ok(clients)
    }
}

impl SqliteDal {
    fn map_client_row(row: &sqlx::sqlite::SqliteRow) -> Client {
        let projects: Vec<ClientProjectEntry> = row
            .try_get::<Option<String>, _>("projects_json")
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        Client {
            id: row.get("id"),
            customer_no: row.get("customer_no"),
            customer_code: row.get("customer_code"),
            company_name: row.get("company_name"),
            contact_person: row.get("contact_person"),
            email: row.get("email"),
            phone: row.get("phone"),
            billing_address: row.get("billing_address"),
            is_visible: row.get::<i64, _>("is_visible") != 0,
            status: row.get("status"),
            notes: row.get("notes"),
            projects,
            case_pattern: row.try_get("case_pattern").ok().flatten(),
            payment_term: row.try_get("payment_term").ok().flatten(),
            external_source: row.get("external_source"),
            external_id: row.get("external_id"),
        }
    }
}

#[async_trait]
impl VaultRepository for SqliteDal {
    async fn stage_attachment(&self, file_name: &str, content: &[u8]) -> CrmResult<StagedAttachment> {
        let safe_name = PathBuf::from(file_name)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .ok_or_else(|| CrmError::Validation("Invalid attachment file name".into()))?;

        let token = format!("{}__{}", uuid::Uuid::new_v4(), safe_name);
        let staging_dir = self.config.staging_dir();
        std::fs::create_dir_all(&staging_dir)?;

        let staged_path = staging_dir.join(&token);
        std::fs::write(&staged_path, content)?;

        Ok(StagedAttachment {
            staging_token: token,
            file_name: safe_name,
            staging_path: staged_path.to_string_lossy().to_string(),
            file_size: content.len() as u64,
        })
    }

    async fn commit_attachment(
        &self,
        client_id: i64,
        staging_token: &str,
        category: &str,
        attachment_type: Option<String>,
        notes: Option<String>,
        actor: ActorSource,
    ) -> CrmResult<ClientAttachment> {
        let client = self.get_client(client_id).await?;
        let staged_path = self.config.staging_dir().join(staging_token);
        if !staged_path.exists() {
            return Err(CrmError::StagingFileNotFound(staging_token.to_string()));
        }

        let original_name = staging_token
            .split_once("__")
            .map(|(_, name)| name.to_string())
            .unwrap_or_else(|| staging_token.to_string());

        let prefs = self.get_preferences().await?;
        let target_dir = if category.eq_ignore_ascii_case("PaymentProof") {
            if let Some(income_root) = prefs
                .income_record_root_path
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                std::path::PathBuf::from(income_root)
            } else if let Some(export_root) = prefs
                .export_root_path
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                resolve_client_folder(export_root, &client).0
            } else {
                self.config
                    .clients_dir()
                    .join(client_id.to_string())
                    .join("attachments")
            }
        } else if let Some(export_root) = prefs
            .export_root_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            resolve_client_folder(export_root, &client).0
        } else {
            self.config
                .clients_dir()
                .join(client_id.to_string())
                .join("attachments")
        };

        std::fs::create_dir_all(&target_dir)?;

        let meta = std::fs::metadata(&staged_path)?;
        let file_size = meta.len() as i64;

        let mut final_name = original_name.clone();
        let mut final_path = target_dir.join(&final_name);
        let mut reuse_existing_on_disk = false;

        if final_path.exists() {
            let same_content = std::fs::metadata(&final_path)
                .map(|m| m.is_file() && m.len() == meta.len())
                .unwrap_or(false)
                && match (std::fs::read(&staged_path), std::fs::read(&final_path)) {
                    (Ok(a), Ok(b)) => a == b,
                    _ => false,
                };
            if same_content {
                reuse_existing_on_disk = true;
            } else {
                let stem = std::path::Path::new(&original_name)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or(&original_name);
                let ext = std::path::Path::new(&original_name)
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("");
                let mut suffix = 2u32;
                loop {
                    let candidate_name = if ext.is_empty() {
                        format!("{} ({})", stem, suffix)
                    } else {
                        format!("{} ({}).{}", stem, suffix, ext)
                    };
                    let candidate_path = target_dir.join(&candidate_name);
                    if !candidate_path.exists() {
                        final_name = candidate_name;
                        final_path = candidate_path;
                        break;
                    }
                    let cand_same = std::fs::metadata(&candidate_path)
                        .map(|m| m.is_file() && m.len() == meta.len())
                        .unwrap_or(false)
                        && match (std::fs::read(&staged_path), std::fs::read(&candidate_path)) {
                            (Ok(a), Ok(b)) => a == b,
                            _ => false,
                        };
                    if cand_same {
                        final_name = candidate_name;
                        final_path = candidate_path;
                        reuse_existing_on_disk = true;
                        break;
                    }
                    suffix += 1;
                }
            }
        }

        if reuse_existing_on_disk {
            let _ = std::fs::remove_file(&staged_path);
        } else if std::fs::rename(&staged_path, &final_path).is_err() {
            std::fs::copy(&staged_path, &final_path)?;
            std::fs::remove_file(&staged_path)?;
        }

        let att_type = crate::models::normalize_attachment_type(attachment_type.as_deref());

        let final_path_str = final_path.to_string_lossy().to_string();
        let existing_id: Option<i64> = if reuse_existing_on_disk {
            sqlx::query_scalar(
                "SELECT id FROM client_attachments WHERE client_id = ? AND LOWER(file_path) = LOWER(?) LIMIT 1",
            )
            .bind(client_id)
            .bind(&final_path_str)
            .fetch_optional(&self.pool)
            .await?
        } else {
            None
        };

        let id = if let Some(eid) = existing_id {
            sqlx::query(
                r#"
                UPDATE client_attachments
                SET category = ?, attachment_type = ?, file_size = ?, notes = COALESCE(?, notes)
                WHERE id = ?
                "#,
            )
            .bind(category)
            .bind(&att_type)
            .bind(file_size)
            .bind(&notes)
            .bind(eid)
            .execute(&self.pool)
            .await?;
            eid
        } else {
            let res = sqlx::query(
                r#"
                INSERT INTO client_attachments (client_id, file_name, category, attachment_type, file_path, file_size, notes)
                VALUES (?, ?, ?, ?, ?, ?, ?)
                "#,
            )
            .bind(client_id)
            .bind(&final_name)
            .bind(category)
            .bind(&att_type)
            .bind(&final_path_str)
            .bind(file_size)
            .bind(&notes)
            .execute(&self.pool)
            .await?;
            res.last_insert_rowid()
        };
        let row = sqlx::query("SELECT * FROM client_attachments WHERE id = ?")
            .bind(id)
            .fetch_one(&self.pool)
            .await?;

        let attachment = ClientAttachment {
            id: row.get("id"),
            client_id: row.get("client_id"),
            file_name: row.get("file_name"),
            category: row.get("category"),
            attachment_type: row
                .try_get::<String, _>("attachment_type")
                .unwrap_or_else(|_| "other_document".to_string()),
            file_path: row.get("file_path"),
            file_size: row.get("file_size"),
            notes: row.get("notes"),
            created_at: row.get("created_at"),
        };

        self.record_log(
            actor,
            "COMMIT_ATTACHMENT",
            "client_attachments",
            Some(id),
            Some(serde_json::to_string(&attachment).unwrap_or_default()),
        )
        .await?;

        Ok(attachment)
    }

    async fn cancel_staged_attachment(&self, staging_token: &str) -> CrmResult<()> {
        let staged_path = self.config.staging_dir().join(staging_token);
        if staged_path.exists() {
            std::fs::remove_file(staged_path)?;
        }
        Ok(())
    }

    async fn list_client_attachments(&self, client_id: i64) -> CrmResult<Vec<ClientAttachment>> {
        let rows = sqlx::query(
            "SELECT * FROM client_attachments WHERE client_id = ? ORDER BY id DESC",
        )
        .bind(client_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|row| ClientAttachment {
                id: row.get("id"),
                client_id: row.get("client_id"),
                file_name: row.get("file_name"),
                category: row.get("category"),
                attachment_type: row
                    .try_get::<String, _>("attachment_type")
                    .unwrap_or_else(|_| "other_document".to_string()),
                file_path: row.get("file_path"),
                file_size: row.get("file_size"),
                notes: row.get("notes"),
                created_at: row.get("created_at"),
            })
            .collect())
    }

    async fn list_attachments_by_category(
        &self,
        category: &str,
    ) -> CrmResult<Vec<ClientAttachmentWithClient>> {
        let rows = sqlx::query(
            r#"
            SELECT a.*, c.customer_no, c.company_name
            FROM client_attachments a
            INNER JOIN clients c ON c.id = a.client_id
            WHERE a.category = ?
            ORDER BY a.file_name DESC, a.id DESC
            "#,
        )
        .bind(category)
        .fetch_all(&self.pool)
        .await?;

        let mut results: Vec<ClientAttachmentWithClient> = rows
            .into_iter()
            .map(|row| ClientAttachmentWithClient {
                id: row.get("id"),
                client_id: row.get("client_id"),
                customer_no: row.try_get("customer_no").ok().flatten(),
                company_name: row.get("company_name"),
                file_name: row.get("file_name"),
                category: row.get("category"),
                attachment_type: row
                    .try_get::<String, _>("attachment_type")
                    .unwrap_or_else(|_| "other_document".to_string()),
                file_path: row.get("file_path"),
                file_size: row.get("file_size"),
                notes: row.get("notes"),
                created_at: row.get("created_at"),
                source_kind: "Client".to_string(),
            })
            .collect();

        if category.eq_ignore_ascii_case("PaymentProof") {
            let oi_rows = sqlx::query(
                r#"
                SELECT oi.id, oi.income_date, oi.channel, oi.title, oi.reference_no,
                       oi.client_id, oi.project_name, oi.attachment_path, oi.created_at,
                       c.customer_no, c.company_name
                FROM other_income oi
                LEFT JOIN clients c ON c.id = oi.client_id
                WHERE oi.attachment_path IS NOT NULL AND TRIM(oi.attachment_path) <> ''
                ORDER BY oi.income_date DESC, oi.id DESC
                "#,
            )
            .fetch_all(&self.pool)
            .await?;

            for row in oi_rows {
                let file_path: String = row.get("attachment_path");
                let file_name = std::path::Path::new(&file_path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(&file_path)
                    .to_string();
                let file_size = std::fs::metadata(&file_path)
                    .map(|m| m.len() as i64)
                    .unwrap_or(0);
                let title: String = row.get("title");
                let project_name: Option<String> = row.try_get("project_name").ok().flatten();
                let reference_no: Option<String> = row.try_get("reference_no").ok().flatten();
                let mut note_parts = vec![title];
                if let Some(proj) = project_name.filter(|s| !s.trim().is_empty()) {
                    note_parts.push(format!("[Project: {}]", proj));
                }
                if let Some(r) = reference_no.filter(|s| !s.trim().is_empty()) {
                    note_parts.push(format!("Ref: {}", r));
                }
                let oi_id: i64 = row.get("id");
                results.push(ClientAttachmentWithClient {
                    id: -oi_id,
                    client_id: row.try_get::<Option<i64>, _>("client_id").ok().flatten().unwrap_or(0),
                    customer_no: row.try_get("customer_no").ok().flatten(),
                    company_name: row
                        .try_get::<Option<String>, _>("company_name")
                        .ok()
                        .flatten()
                        .unwrap_or_default(),
                    file_name,
                    category: "PaymentProof".to_string(),
                    attachment_type: row.get("channel"),
                    file_path,
                    file_size,
                    notes: Some(note_parts.join(" · ")),
                    created_at: row.get("income_date"),
                    source_kind: "OtherIncome".to_string(),
                });
            }
        }

        Ok(results)
    }

    async fn delete_attachment(
        &self,
        id: i64,
        delete_physical_file: bool,
        actor: ActorSource,
    ) -> CrmResult<()> {
        if id < 0 {
            let oi_id = -id;
            let row = sqlx::query("SELECT attachment_path FROM other_income WHERE id = ?")
                .bind(oi_id)
                .fetch_optional(&self.pool)
                .await?;
            if let Some(r) = row {
                let file_path: Option<String> = r.try_get("attachment_path").ok().flatten();
                if delete_physical_file {
                    if let Some(ref fp) = file_path {
                        let p = std::path::PathBuf::from(fp);
                        if p.exists() && p.is_file() {
                            let _ = std::fs::remove_file(p);
                        }
                    }
                }
                sqlx::query("UPDATE other_income SET attachment_path = NULL WHERE id = ?")
                    .bind(oi_id)
                    .execute(&self.pool)
                    .await?;
                self.record_log(
                    actor,
                    "DELETE_OTHER_INCOME_ATTACHMENT",
                    "other_income",
                    Some(oi_id),
                    Some(
                        serde_json::json!({
                            "file_path": file_path,
                            "deleted_physical_file": delete_physical_file,
                        })
                        .to_string(),
                    ),
                )
                .await?;
            }
            return Ok(());
        }

        let row = sqlx::query("SELECT file_name, file_path FROM client_attachments WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;

        if let Some(r) = row {
            let file_name: String = r.get("file_name");
            let file_path: String = r.get("file_path");
            if delete_physical_file {
                let p = std::path::PathBuf::from(&file_path);
                if p.exists() && p.is_file() {
                    let _ = std::fs::remove_file(p);
                }
            }
            sqlx::query("DELETE FROM client_attachments WHERE id = ?")
                .bind(id)
                .execute(&self.pool)
                .await?;
            self.record_log(
                actor,
                "DELETE_ATTACHMENT",
                "client_attachments",
                Some(id),
                Some(
                    serde_json::json!({
                        "file_name": file_name,
                        "file_path": file_path,
                        "deleted_physical_file": delete_physical_file,
                    })
                    .to_string(),
                ),
            )
            .await?;
        }
        Ok(())
    }

    async fn delete_client(&self, id: i64, actor: ActorSource) -> CrmResult<()> {
        let client = self.get_client(id).await?;
        sqlx::query("DELETE FROM client_attachments WHERE client_id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        sqlx::query("DELETE FROM manday_logs WHERE package_id IN (SELECT id FROM manday_packages WHERE client_id = ?)")
            .bind(id)
            .execute(&self.pool)
            .await?;
        sqlx::query("DELETE FROM manday_packages WHERE client_id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        sqlx::query("DELETE FROM recurring_schedule_items WHERE schedule_id IN (SELECT id FROM recurring_schedules WHERE client_id = ?)")
            .bind(id)
            .execute(&self.pool)
            .await?;
        sqlx::query("DELETE FROM recurring_schedules WHERE client_id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        sqlx::query("DELETE FROM payments WHERE invoice_id IN (SELECT id FROM documents WHERE client_id = ?)")
            .bind(id)
            .execute(&self.pool)
            .await?;
        sqlx::query("DELETE FROM document_items WHERE document_id IN (SELECT id FROM documents WHERE client_id = ?)")
            .bind(id)
            .execute(&self.pool)
            .await?;
        sqlx::query("DELETE FROM documents WHERE client_id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        sqlx::query("DELETE FROM clients WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;

        self.record_log(
            actor,
            "DELETE_CLIENT",
            "clients",
            Some(id),
            Some(
                serde_json::json!({
                    "customer_no": client.customer_no,
                    "company_name": client.company_name,
                })
                .to_string(),
            ),
        )
        .await?;
        Ok(())
    }

    async fn purge_expired_staging(&self, max_age: Duration) -> CrmResult<usize> {
        let staging_dir = self.config.staging_dir();
        if !staging_dir.exists() {
            return Ok(0);
        }
        let now = SystemTime::now();
        let mut purged = 0usize;
        for entry in std::fs::read_dir(staging_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_file() {
                if let Ok(meta) = entry.metadata() {
                    if let Ok(modified) = meta.modified() {
                        if let Ok(age) = now.duration_since(modified) {
                            if age >= max_age {
                                std::fs::remove_file(path)?;
                                purged += 1;
                            }
                        }
                    }
                }
            }
        }
        Ok(purged)
    }

    async fn create_rolling_backup(&self, keep_last: usize) -> CrmResult<PathBuf> {
        let backups_dir = self.config.backups_dir();
        std::fs::create_dir_all(&backups_dir)?;

        let timestamp = Utc::now().format("%Y%m%d_%H%M%S_%f");
        let backup_file = backups_dir.join(format!("auto_{}.sqlite", timestamp));

        if let Some(ref db_path) = self.config.database_path {
            if db_path.exists() {
                std::fs::copy(db_path, &backup_file)?;
            } else {
                std::fs::write(&backup_file, b"SQLITE_BACKUP_PLACEHOLDER")?;
            }
        } else {
            std::fs::write(&backup_file, b"SQLITE_MEMORY_SNAPSHOT")?;
        }

        let mut files: Vec<PathBuf> = std::fs::read_dir(&backups_dir)?
            .filter_map(|e| e.ok().map(|x| x.path()))
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("sqlite"))
            .collect();

        files.sort();
        if files.len() > keep_last {
            let to_remove = files.len() - keep_last;
            for old_file in files.into_iter().take(to_remove) {
                let _ = std::fs::remove_file(old_file);
            }
        }

        Ok(backup_file)
    }
}

#[async_trait]
impl DocumentRepository for SqliteDal {
    async fn create_document(
        &self,
        input: CreateDocumentInput,
        actor: ActorSource,
    ) -> CrmResult<Document> {
        let client = self.get_client(input.client_id).await?;
        let prefs = self.get_preferences().await?;

        let issue_date = NaiveDate::parse_from_str(&input.issue_date, "%Y-%m-%d")
            .unwrap_or_else(|_| Utc::now().date_naive());
        let resolved_due_date = match input
            .due_date
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(d) => Some(d.to_string()),
            None if input.doc_type == "Invoice" => {
                let effective_term = resolve_effective_payment_term(
                    client.payment_term.as_deref(),
                    &prefs.default_payment_term,
                    prefs.default_payment_terms_days,
                );
                Some(
                    compute_due_date_for_term(issue_date, &effective_term)
                        .format("%Y-%m-%d")
                        .to_string(),
                )
            }
            None => None,
        };

        let doc_number = if let Some(ref custom) = input.custom_doc_number {
            custom.trim().to_string()
        } else {
            let pattern = match input.doc_type.as_str() {
                "Quotation" => &prefs.quote_pattern,
                "Invoice" => &prefs.invoice_pattern,
                "Receipt" => &prefs.receipt_pattern,
                _ => &prefs.invoice_pattern,
            };
            NumberingPatternEngine::allocate_next(
                &self.pool,
                &input.doc_type,
                pattern,
                &prefs.sequence_reset_policy,
                issue_date,
            )
            .await?
        };

        let (base_number, variant_tag) = NumberingPatternEngine::split_base_and_variant(&doc_number);

        let hundred = Decimal::from(100);
        let mut subtotal = Decimal::ZERO;
        let mut computed_items = Vec::with_capacity(input.items.len());

        for (idx, item) in input.items.iter().enumerate() {
            let gross = item.quantity * item.unit_price;
            let discount_multiplier = (hundred - item.discount_rate) / hundred;
            let line_total = (gross * discount_multiplier).round_dp(2);
            subtotal += line_total;
            computed_items.push((idx as i64, item.clone(), line_total));
        }

        subtotal = subtotal.round_dp(2);
        let discount_amount = input.discount_amount.unwrap_or(Decimal::ZERO).round_dp(2);
        let total_amount = (subtotal - discount_amount).max(Decimal::ZERO).round_dp(2);
        let currency = input.currency.unwrap_or(prefs.default_currency);

        let target_completion_date = input
            .target_completion_date
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        let discount_label = input
            .discount_label
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        let prepared_for = input
            .prepared_for
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        let prepared_by = input
            .prepared_by
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());

        let res = sqlx::query(
            r#"
            INSERT INTO documents (
                client_id, doc_type, doc_number, base_number, variant_tag,
                revision_parent_id, is_latest_revision, reference, parent_id,
                issue_date, due_date, currency, subtotal, discount_amount,
                total_amount, paid_amount, status, terms_conditions, notes,
                appendix_title, appendix_image_data, hide_qty_price, target_completion_date, is_locked,
                manday_table_mode, discount_label, prepared_for, prepared_by,
                recurring_schedule_id, settled_by_mandays
            ) VALUES (?, ?, ?, ?, ?, NULL, 1, ?, NULL, ?, ?, ?, ?, ?, ?, '0.00', 'Draft', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(input.client_id)
        .bind(&input.doc_type)
        .bind(&doc_number)
        .bind(&base_number)
        .bind(&variant_tag)
        .bind(&input.reference)
        .bind(&input.issue_date)
        .bind(&resolved_due_date)
        .bind(&currency)
        .bind(fmt_dec(subtotal))
        .bind(fmt_dec(discount_amount))
        .bind(fmt_dec(total_amount))
        .bind(&input.terms_conditions)
        .bind(&input.notes)
        .bind(&input.appendix_title)
        .bind(&input.appendix_image_data)
        .bind(if input.hide_qty_price { 1_i64 } else { 0_i64 })
        .bind(&target_completion_date)
        .bind(if input.is_locked { 1_i64 } else { 0_i64 })
        .bind(if input.manday_table_mode { 1_i64 } else { 0_i64 })
        .bind(&discount_label)
        .bind(&prepared_for)
        .bind(&prepared_by)
        .bind(input.recurring_schedule_id)
        .bind(if input.settled_by_mandays { 1_i64 } else { 0_i64 })
        .execute(&self.pool)
        .await?;

        let doc_id = res.last_insert_rowid();

        for (sort_order, item, line_total) in computed_items {
            let item_code = item
                .item_code
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string());
            sqlx::query(
                r#"
                INSERT INTO document_items (
                    document_id, sort_order, item_code, description, quantity, unit, unit_price, discount_rate, line_total
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
                "#,
            )
            .bind(doc_id)
            .bind(sort_order)
            .bind(&item_code)
            .bind(&item.description)
            .bind(fmt_dec(item.quantity))
            .bind(&item.unit)
            .bind(fmt_dec(item.unit_price))
            .bind(fmt_dec(item.discount_rate))
            .bind(fmt_dec(line_total))
            .execute(&self.pool)
            .await?;
        }

        let doc = self.get_document(doc_id).await?;
        self.record_log(
            actor,
            "CREATE_DOCUMENT",
            "documents",
            Some(doc_id),
            Some(serde_json::json!({ "doc_number": doc.doc_number, "total": fmt_dec(doc.total_amount) }).to_string()),
        )
        .await?;

        Ok(doc)
    }

    async fn create_revision(
        &self,
        parent_doc_id: i64,
        custom_variant_tag: Option<String>,
        updated_items: Option<Vec<DocumentItemInput>>,
        actor: ActorSource,
    ) -> CrmResult<Document> {
        let parent = self.get_document(parent_doc_id).await?;
        let next_tag = custom_variant_tag
            .unwrap_or_else(|| NumberingPatternEngine::next_variant_tag(&parent.variant_tag));
        let new_doc_number = format!("{}{}", parent.base_number, next_tag);

        sqlx::query(
            "UPDATE documents SET is_latest_revision = 0, status = 'Superseded' WHERE base_number = ? AND doc_type = ?",
        )
        .bind(&parent.base_number)
        .bind(&parent.doc_type)
        .execute(&self.pool)
        .await?;

        let items_to_use: Vec<DocumentItemInput> = updated_items.unwrap_or_else(|| {
            parent
                .items
                .iter()
                .map(|i| DocumentItemInput {
                    item_code: i.item_code.clone(),
                    description: i.description.clone(),
                    quantity: i.quantity,
                    unit: i.unit.clone(),
                    unit_price: i.unit_price,
                    discount_rate: i.discount_rate,
                })
                .collect()
        });

        let hundred = Decimal::from(100);
        let mut subtotal = Decimal::ZERO;
        let mut computed_items = Vec::new();
        for (idx, item) in items_to_use.iter().enumerate() {
            let gross = item.quantity * item.unit_price;
            let line_total = (gross * ((hundred - item.discount_rate) / hundred)).round_dp(2);
            subtotal += line_total;
            computed_items.push((idx as i64, item.clone(), line_total));
        }

        let total_amount = (subtotal - parent.discount_amount).max(Decimal::ZERO).round_dp(2);

        let res = sqlx::query(
            r#"
            INSERT INTO documents (
                client_id, doc_type, doc_number, base_number, variant_tag,
                revision_parent_id, is_latest_revision, reference, parent_id,
                issue_date, due_date, currency, subtotal, discount_amount,
                total_amount, paid_amount, status, terms_conditions, notes,
                appendix_title, appendix_image_data, hide_qty_price, target_completion_date,
                manday_table_mode, discount_label, prepared_for, prepared_by,
                recurring_schedule_id, settled_by_mandays
            ) VALUES (?, ?, ?, ?, ?, ?, 1, ?, ?, ?, ?, ?, ?, ?, ?, '0.00', 'Draft', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(parent.client_id)
        .bind(&parent.doc_type)
        .bind(&new_doc_number)
        .bind(&parent.base_number)
        .bind(&next_tag)
        .bind(parent.id)
        .bind(&parent.reference)
        .bind(parent.parent_id)
        .bind(&parent.issue_date)
        .bind(&parent.due_date)
        .bind(&parent.currency)
        .bind(fmt_dec(subtotal))
        .bind(fmt_dec(parent.discount_amount))
        .bind(fmt_dec(total_amount))
        .bind(&parent.terms_conditions)
        .bind(&parent.notes)
        .bind(&parent.appendix_title)
        .bind(&parent.appendix_image_data)
        .bind(if parent.hide_qty_price { 1_i64 } else { 0_i64 })
        .bind(&parent.target_completion_date)
        .bind(if parent.manday_table_mode { 1_i64 } else { 0_i64 })
        .bind(&parent.discount_label)
        .bind(&parent.prepared_for)
        .bind(&parent.prepared_by)
        .bind(parent.recurring_schedule_id)
        .bind(if parent.settled_by_mandays { 1_i64 } else { 0_i64 })
        .execute(&self.pool)
        .await?;

        let new_id = res.last_insert_rowid();

        for (sort_order, item, line_total) in computed_items {
            let item_code = item
                .item_code
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string());
            sqlx::query(
                r#"
                INSERT INTO document_items (
                    document_id, sort_order, item_code, description, quantity, unit, unit_price, discount_rate, line_total
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
                "#,
            )
            .bind(new_id)
            .bind(sort_order)
            .bind(&item_code)
            .bind(&item.description)
            .bind(fmt_dec(item.quantity))
            .bind(&item.unit)
            .bind(fmt_dec(item.unit_price))
            .bind(fmt_dec(item.discount_rate))
            .bind(fmt_dec(line_total))
            .execute(&self.pool)
            .await?;
        }

        let new_doc = self.get_document(new_id).await?;
        self.record_log(
            actor,
            "CREATE_DOCUMENT_REVISION",
            "documents",
            Some(new_id),
            Some(serde_json::json!({ "from": parent.doc_number, "to": new_doc.doc_number }).to_string()),
        )
        .await?;
        Ok(new_doc)
    }

    async fn convert_quotation_to_invoice(
        &self,
        quotation_id: i64,
        actor: ActorSource,
    ) -> CrmResult<Document> {
        let quote = self.get_document(quotation_id).await?;
        if !quote.doc_type.eq_ignore_ascii_case("Quotation") {
            return Err(CrmError::Validation(format!(
                "Document {} is {} (expected Quotation)",
                quote.doc_number, quote.doc_type
            )));
        }

        let client = self.get_client(quote.client_id).await?;
        let prefs = self.get_preferences().await?;
        let today = Utc::now().date_naive();
        let effective_term = resolve_effective_payment_term(
            client.payment_term.as_deref(),
            &prefs.default_payment_term,
            prefs.default_payment_terms_days,
        );
        let due_date = compute_due_date_for_term(today, &effective_term)
            .format("%Y-%m-%d")
            .to_string();

        let inv_number = NumberingPatternEngine::allocate_next(
            &self.pool,
            "Invoice",
            &prefs.invoice_pattern,
            &prefs.sequence_reset_policy,
            today,
        )
        .await?;

        let (base_number, variant_tag) = NumberingPatternEngine::split_base_and_variant(&inv_number);

        let res = sqlx::query(
            r#"
            INSERT INTO documents (
                client_id, doc_type, doc_number, base_number, variant_tag,
                revision_parent_id, is_latest_revision, reference, parent_id,
                issue_date, due_date, currency, subtotal, discount_amount,
                total_amount, paid_amount, status, terms_conditions, notes
            ) VALUES (?, 'Invoice', ?, ?, ?, NULL, 1, ?, ?, ?, ?, ?, ?, ?, ?, '0.00', 'Draft', ?, ?)
            "#,
        )
        .bind(quote.client_id)
        .bind(&inv_number)
        .bind(&base_number)
        .bind(&variant_tag)
        .bind(quote.reference.as_deref().unwrap_or(&quote.doc_number))
        .bind(quote.id)
        .bind(today.format("%Y-%m-%d").to_string())
        .bind(due_date)
        .bind(&quote.currency)
        .bind(fmt_dec(quote.subtotal))
        .bind(fmt_dec(quote.discount_amount))
        .bind(fmt_dec(quote.total_amount))
        .bind(&quote.terms_conditions)
        .bind(&quote.notes)
        .execute(&self.pool)
        .await?;

        let inv_id = res.last_insert_rowid();
        for item in &quote.items {
            sqlx::query(
                r#"
                INSERT INTO document_items (
                    document_id, sort_order, item_code, description, quantity, unit, unit_price, discount_rate, line_total
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
                "#,
            )
            .bind(inv_id)
            .bind(item.sort_order)
            .bind(&item.item_code)
            .bind(&item.description)
            .bind(fmt_dec(item.quantity))
            .bind(&item.unit)
            .bind(fmt_dec(item.unit_price))
            .bind(fmt_dec(item.discount_rate))
            .bind(fmt_dec(item.line_total))
            .execute(&self.pool)
            .await?;
        }

        // Mark source quotation as Accepted
        sqlx::query("UPDATE documents SET status = 'Accepted' WHERE id = ?")
            .bind(quote.id)
            .execute(&self.pool)
            .await?;

        let invoice = self.get_document(inv_id).await?;
        self.record_log(
            actor,
            "CONVERT_QUOTATION_TO_INVOICE",
            "documents",
            Some(inv_id),
            Some(serde_json::json!({ "quotation_id": quote.id, "quote_no": quote.doc_number, "invoice_no": invoice.doc_number }).to_string()),
        )
        .await?;
        Ok(invoice)
    }

    async fn record_payment(
        &self,
        invoice_id: i64,
        input: RecordPaymentInput,
        actor: ActorSource,
    ) -> CrmResult<RecordPaymentResult> {
        if input.amount <= Decimal::ZERO {
            return Err(CrmError::Validation("Payment amount must be greater than zero".into()));
        }

        let invoice = self.get_document(invoice_id).await?;
        if !invoice.doc_type.eq_ignore_ascii_case("Invoice") {
            return Err(CrmError::Validation(format!(
                "Payments can only be recorded against Invoices (got {})",
                invoice.doc_type
            )));
        }

        let new_paid = (invoice.paid_amount + input.amount).round_dp(2);
        let new_status = if new_paid >= invoice.total_amount {
            "Paid"
        } else {
            "Sent"
        };

        let normalized_method = crate::models::normalize_payment_method(&input.payment_method);

        let mut receipt_doc: Option<Document> = None;
        let mut receipt_id: Option<i64> = None;

        if input.generate_receipt {
            let prefs = self.get_preferences().await?;
            let pay_date = NaiveDate::parse_from_str(&input.payment_date, "%Y-%m-%d")
                .unwrap_or_else(|_| Utc::now().date_naive());
            let rec_number = NumberingPatternEngine::allocate_next(
                &self.pool,
                "Receipt",
                &prefs.receipt_pattern,
                &prefs.sequence_reset_policy,
                pay_date,
            )
            .await?;
            let (base_number, variant_tag) = NumberingPatternEngine::split_base_and_variant(&rec_number);

            let rec_res = sqlx::query(
                r#"
                INSERT INTO documents (
                    client_id, doc_type, doc_number, base_number, variant_tag,
                    revision_parent_id, is_latest_revision, reference, parent_id,
                    issue_date, due_date, currency, subtotal, discount_amount,
                    total_amount, paid_amount, status, terms_conditions, notes
                ) VALUES (?, 'Receipt', ?, ?, ?, NULL, 1, ?, ?, ?, NULL, ?, ?, '0.00', ?, ?, 'Paid', NULL, ?)
                "#,
            )
            .bind(invoice.client_id)
            .bind(&rec_number)
            .bind(&base_number)
            .bind(&variant_tag)
            .bind(input.reference_no.as_deref().unwrap_or(&invoice.doc_number))
            .bind(invoice.id)
            .bind(&input.payment_date)
            .bind(&invoice.currency)
            .bind(fmt_dec(input.amount))
            .bind(fmt_dec(input.amount))
            .bind(fmt_dec(input.amount))
            .bind(&input.notes)
            .execute(&self.pool)
            .await?;

            let rid = rec_res.last_insert_rowid();
            let pay_method_label = crate::models::format_payment_method_label(&normalized_method);
            sqlx::query(
                r#"
                INSERT INTO document_items (
                    document_id, sort_order, description, quantity, unit, unit_price, discount_rate, line_total
                ) VALUES (?, 0, ?, '1.00', 'payment', ?, '0.00', ?)
                "#,
            )
            .bind(rid)
            .bind(format!("{} — Settlement for {}", pay_method_label, invoice.doc_number))
            .bind(fmt_dec(input.amount))
            .bind(fmt_dec(input.amount))
            .execute(&self.pool)
            .await?;

            receipt_id = Some(rid);
            receipt_doc = Some(self.get_document(rid).await?);
        }

        let (resolved_bank_charge, resolved_net_amount) = match (input.bank_charge, input.net_amount) {
            (Some(fee), Some(net)) => (fee.max(Decimal::ZERO).round_dp(2), net.max(Decimal::ZERO).round_dp(2)),
            (Some(fee), None) => {
                let f = fee.max(Decimal::ZERO).round_dp(2);
                (f, (input.amount - f).max(Decimal::ZERO).round_dp(2))
            }
            (None, Some(net)) => {
                let n = net.max(Decimal::ZERO).round_dp(2);
                ((input.amount - n).max(Decimal::ZERO).round_dp(2), n)
            }
            (None, None) => (Decimal::ZERO, input.amount.round_dp(2)),
        };

        let pay_res = sqlx::query(
            r#"
            INSERT INTO payments (
                invoice_id, payment_date, amount, bank_charge, net_amount, payment_method, reference_no, receipt_doc_id, notes
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(invoice.id)
        .bind(&input.payment_date)
        .bind(fmt_dec(input.amount))
        .bind(fmt_dec(resolved_bank_charge))
        .bind(fmt_dec(resolved_net_amount))
        .bind(&normalized_method)
        .bind(&input.reference_no)
        .bind(receipt_id)
        .bind(&input.notes)
        .execute(&self.pool)
        .await?;

        let payment_id = pay_res.last_insert_rowid();

        sqlx::query("UPDATE documents SET paid_amount = ?, status = ? WHERE id = ?")
            .bind(fmt_dec(new_paid))
            .bind(new_status)
            .bind(invoice.id)
            .execute(&self.pool)
            .await?;

        let updated_invoice = self.get_document(invoice.id).await?;
        let payment_row = sqlx::query("SELECT * FROM payments WHERE id = ?")
            .bind(payment_id)
            .fetch_one(&self.pool)
            .await?;

        let payment = Self::map_payment_row(&payment_row);

        self.record_log(
            actor,
            "RECORD_PAYMENT",
            "payments",
            Some(payment_id),
            Some(serde_json::json!({
                "invoice_no": updated_invoice.doc_number,
                "amount": fmt_dec(input.amount),
                "bank_charge": fmt_dec(resolved_bank_charge),
                "net_amount": fmt_dec(resolved_net_amount),
                "new_status": new_status,
                "receipt_doc_id": receipt_id
            }).to_string()),
        )
        .await?;

        Ok(RecordPaymentResult {
            invoice: updated_invoice,
            payment,
            receipt: receipt_doc,
        })
    }

    async fn update_payment(
        &self,
        payment_id: i64,
        input: UpdatePaymentInput,
        actor: ActorSource,
    ) -> CrmResult<Payment> {
        if input.amount <= Decimal::ZERO {
            return Err(CrmError::Validation("Payment amount must be greater than zero".into()));
        }

        let existing_row = sqlx::query("SELECT * FROM payments WHERE id = ?")
            .bind(payment_id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| CrmError::Validation(format!("Payment #{} not found", payment_id)))?;
        let invoice_id: i64 = existing_row.get("invoice_id");

        let (resolved_bank_charge, resolved_net_amount) = match (input.bank_charge, input.net_amount) {
            (Some(fee), Some(net)) => (fee.max(Decimal::ZERO).round_dp(2), net.max(Decimal::ZERO).round_dp(2)),
            (Some(fee), None) => {
                let f = fee.max(Decimal::ZERO).round_dp(2);
                (f, (input.amount - f).max(Decimal::ZERO).round_dp(2))
            }
            (None, Some(net)) => {
                let n = net.max(Decimal::ZERO).round_dp(2);
                ((input.amount - n).max(Decimal::ZERO).round_dp(2), n)
            }
            (None, None) => (Decimal::ZERO, input.amount.round_dp(2)),
        };

        let ref_no = input
            .reference_no
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        let notes = input
            .notes
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());

        let normalized_method = crate::models::normalize_payment_method(&input.payment_method);

        sqlx::query(
            r#"
            UPDATE payments
            SET payment_date = ?,
                amount = ?,
                bank_charge = ?,
                net_amount = ?,
                payment_method = ?,
                reference_no = ?,
                notes = ?
            WHERE id = ?
            "#,
        )
        .bind(input.payment_date.trim())
        .bind(fmt_dec(input.amount))
        .bind(fmt_dec(resolved_bank_charge))
        .bind(fmt_dec(resolved_net_amount))
        .bind(&normalized_method)
        .bind(&ref_no)
        .bind(&notes)
        .bind(payment_id)
        .execute(&self.pool)
        .await?;

        let all_pmts = self.list_document_payments(invoice_id).await?;
        let total_settled: Decimal = all_pmts.iter().map(|p| p.amount).sum();
        let inv = self.get_document(invoice_id).await?;
        let new_status = if total_settled >= inv.total_amount && inv.total_amount > Decimal::ZERO {
            "Paid"
        } else if inv.status == "Paid" {
            "Sent"
        } else {
            inv.status.as_str()
        };
        sqlx::query("UPDATE documents SET paid_amount = ?, status = ? WHERE id = ?")
            .bind(fmt_dec(total_settled))
            .bind(new_status)
            .bind(invoice_id)
            .execute(&self.pool)
            .await?;

        let updated_row = sqlx::query("SELECT * FROM payments WHERE id = ?")
            .bind(payment_id)
            .fetch_one(&self.pool)
            .await?;
        let updated = Self::map_payment_row(&updated_row);

        self.record_log(
            actor,
            "UPDATE_PAYMENT",
            "payments",
            Some(payment_id),
            Some(
                serde_json::json!({
                    "invoice_id": invoice_id,
                    "amount": fmt_dec(updated.amount),
                    "bank_charge": fmt_dec(updated.bank_charge),
                    "net_amount": fmt_dec(updated.net_amount),
                    "payment_method": updated.payment_method,
                    "reference_no": updated.reference_no,
                })
                .to_string(),
            ),
        )
        .await?;

        Ok(updated)
    }

    async fn list_document_payments(&self, invoice_id: i64) -> CrmResult<Vec<Payment>> {
        let rows = sqlx::query("SELECT * FROM payments WHERE invoice_id = ? ORDER BY id DESC")
            .bind(invoice_id)
            .fetch_all(&self.pool)
            .await?;

        Ok(rows
            .into_iter()
            .map(|r| Self::map_payment_row(&r))
            .collect())
    }

    async fn get_document(&self, id: i64) -> CrmResult<Document> {
        let row = sqlx::query("SELECT * FROM documents WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| CrmError::DocumentNotFound(format!("id={}", id)))?;

        self.hydrate_document(row).await
    }

    async fn list_documents(&self, doc_type: Option<String>, latest_only: bool) -> CrmResult<Vec<Document>> {
        let rows = sqlx::query("SELECT * FROM documents ORDER BY issue_date DESC, id DESC")
            .fetch_all(&self.pool)
            .await?;

        let mut docs = Vec::new();
        for row in rows {
            let doc = self.hydrate_document(row).await?;
            if latest_only && !doc.is_latest_revision {
                continue;
            }
            if let Some(ref dt) = doc_type {
                if !dt.trim().is_empty() && !doc.doc_type.eq_ignore_ascii_case(dt.trim()) {
                    continue;
                }
            }
            docs.push(doc);
        }
        Ok(docs)
    }

    async fn get_revision_lineage(&self, base_number: &str) -> CrmResult<Vec<Document>> {
        let rows = sqlx::query("SELECT * FROM documents WHERE base_number = ? ORDER BY id ASC")
            .bind(base_number)
            .fetch_all(&self.pool)
            .await?;

        let mut docs = Vec::new();
        for row in rows {
            docs.push(self.hydrate_document(row).await?);
        }
        Ok(docs)
    }

    async fn delete_document(&self, id: i64, actor: ActorSource) -> CrmResult<Option<Document>> {
        let doc = self.get_document(id).await?;

        if let Some(ref docx_p) = doc.docx_path {
            let _ = std::fs::remove_file(docx_p);
        }
        if let Some(ref pdf_p) = doc.pdf_path {
            let _ = std::fs::remove_file(pdf_p);
        }

        let _ = sqlx::query(
            "UPDATE other_income SET applied_invoice_id = NULL, applied_at = NULL WHERE applied_invoice_id = ?",
        )
        .bind(id)
        .execute(&self.pool)
        .await;

        sqlx::query("DELETE FROM documents WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;

        let remaining: Vec<(i64, String, String, String)> = sqlx::query_as(
            "SELECT id, status, paid_amount, total_amount FROM documents WHERE base_number = ? AND doc_type = ? ORDER BY id DESC",
        )
        .bind(&doc.base_number)
        .bind(&doc.doc_type)
        .fetch_all(&self.pool)
        .await?;

        let mut restored_doc = None;
        if let Some((latest_id, latest_status, paid_str, total_str)) = remaining.first() {
            sqlx::query("UPDATE documents SET is_latest_revision = 0 WHERE base_number = ? AND doc_type = ?")
                .bind(&doc.base_number)
                .bind(&doc.doc_type)
                .execute(&self.pool)
                .await?;

            let new_status = if latest_status == "Superseded" {
                let paid = parse_dec(paid_str);
                let total = parse_dec(total_str);
                if total > Decimal::ZERO && paid >= total {
                    "Paid"
                } else {
                    "Draft"
                }
            } else {
                latest_status.as_str()
            };

            sqlx::query("UPDATE documents SET is_latest_revision = 1, status = ? WHERE id = ?")
                .bind(new_status)
                .bind(latest_id)
                .execute(&self.pool)
                .await?;

            restored_doc = Some(self.get_document(*latest_id).await?);
        } else {
            let trailing_digits: String = doc
                .base_number
                .chars()
                .rev()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .chars()
                .rev()
                .collect();
            if let Ok(deleted_seq) = trailing_digits.parse::<i64>() {
                let seq_rows: Vec<(String, i64)> = sqlx::query_as(
                    "SELECT period_key, last_seq FROM document_sequences WHERE doc_type = ? AND last_seq = ?",
                )
                .bind(&doc.doc_type)
                .bind(deleted_seq)
                .fetch_all(&self.pool)
                .await?;

                for (period_key, _) in seq_rows {
                    let docs_in_type: Vec<(String, String)> = sqlx::query_as(
                        "SELECT base_number, issue_date FROM documents WHERE doc_type = ?",
                    )
                    .bind(&doc.doc_type)
                    .fetch_all(&self.pool)
                    .await?;

                    let max_remaining = docs_in_type
                        .into_iter()
                        .filter(|(bn, idate)| {
                            if period_key == "ALL" {
                                true
                            } else if period_key.len() == 4 {
                                idate.starts_with(&period_key) || bn.contains(&period_key)
                            } else {
                                idate.starts_with(&period_key)
                            }
                        })
                        .filter_map(|(bn, _)| {
                            let d: String = bn
                                .chars()
                                .rev()
                                .take_while(|c| c.is_ascii_digit())
                                .collect::<String>()
                                .chars()
                                .rev()
                                .collect();
                            d.parse::<i64>().ok()
                        })
                        .max()
                        .unwrap_or(0);

                    sqlx::query(
                        "UPDATE document_sequences SET last_seq = ? WHERE doc_type = ? AND period_key = ?",
                    )
                    .bind(max_remaining)
                    .bind(&doc.doc_type)
                    .bind(&period_key)
                    .execute(&self.pool)
                    .await?;
                }
            }
        }

        self.record_log(
            actor,
            "DELETE_DOCUMENT",
            "documents",
            Some(id),
            Some(
                serde_json::json!({
                    "deleted_doc_number": doc.doc_number,
                    "doc_type": doc.doc_type,
                    "restored_doc_number": restored_doc.as_ref().map(|d| d.doc_number.clone()),
                })
                .to_string(),
            ),
        )
        .await?;

        Ok(restored_doc)
    }

    async fn update_document_metadata(
        &self,
        id: i64,
        input: UpdateDocumentMetadataInput,
        actor: ActorSource,
    ) -> CrmResult<Document> {
        let existing = self.get_document(id).await?;
        let next_discount = input.discount_amount.unwrap_or(existing.discount_amount).round_dp(2);

        let mut tx = self.pool.begin().await?;

        let (new_subtotal, has_effective_items, items_changed) = if let Some(ref new_items) = input.items {
            sqlx::query("DELETE FROM document_items WHERE document_id = ?")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            let mut calc_sub = Decimal::ZERO;
            for (idx, item) in new_items.iter().enumerate() {
                let factor = Decimal::ONE - (item.discount_rate / Decimal::from(100));
                let line_total = (item.quantity * item.unit_price * factor).round_dp(2);
                calc_sub += line_total;
                let item_code = item
                    .item_code
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_string());
                sqlx::query(
                    r#"
                    INSERT INTO document_items (
                        document_id, sort_order, item_code, description, quantity, unit, unit_price, discount_rate, line_total
                    ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
                    "#,
                )
                .bind(id)
                .bind((idx + 1) as i64)
                .bind(&item_code)
                .bind(item.description.trim())
                .bind(fmt_dec(item.quantity))
                .bind(item.unit.trim())
                .bind(fmt_dec(item.unit_price))
                .bind(fmt_dec(item.discount_rate))
                .bind(fmt_dec(line_total))
                .execute(&mut *tx)
                .await?;
            }
            let calc_sub = calc_sub.round_dp(2);
            let changed = new_items.len() != existing.items.len()
                || calc_sub != existing.subtotal.round_dp(2)
                || new_items.iter().zip(existing.items.iter()).any(|(n, e)| {
                    n.description.trim() != e.description.trim()
                        || n.quantity.round_dp(4) != e.quantity.round_dp(4)
                        || n.unit.trim() != e.unit.trim()
                        || n.unit_price.round_dp(2) != e.unit_price.round_dp(2)
                        || n.discount_rate.round_dp(2) != e.discount_rate.round_dp(2)
                        || n.item_code
                            .as_deref()
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            != e.item_code
                                .as_deref()
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                });
            if new_items.is_empty() {
                ((input.total_amount + next_discount).round_dp(2), false, changed)
            } else {
                (calc_sub, true, changed)
            }
        } else if existing.items.is_empty() {
            if next_discount != existing.discount_amount.round_dp(2)
                && input.total_amount.round_dp(2) == existing.total_amount.round_dp(2)
            {
                (existing.subtotal.round_dp(2), false, false)
            } else {
                ((input.total_amount + next_discount).round_dp(2), false, false)
            }
        } else {
            (existing.subtotal.round_dp(2), true, false)
        };

        let discount_changed = next_discount != existing.discount_amount.round_dp(2);
        let new_total_amount = if (has_effective_items && (items_changed || discount_changed))
            || (!has_effective_items
                && discount_changed
                && input.total_amount.round_dp(2) == existing.total_amount.round_dp(2))
        {
            (new_subtotal - next_discount).max(Decimal::ZERO).round_dp(2)
        } else {
            input.total_amount.round_dp(2)
        };

        let next_due_date = match &input.due_date {
            Some(d) => {
                let t = d.trim();
                if t.is_empty() {
                    None
                } else {
                    Some(t.to_string())
                }
            }
            None => existing.due_date.clone(),
        };

        let requested_status = input.status.trim();
        let new_paid_amount = if existing.doc_type == "Invoice" {
            if requested_status == "Paid" {
                let non_auto_rows = sqlx::query(
                    "SELECT CAST(amount AS TEXT) AS amount FROM payments WHERE invoice_id = ? AND COALESCE(notes, '') NOT IN ('Auto-recorded on status Paid', 'Recorded on status Paid')",
                )
                .bind(id)
                .fetch_all(&mut *tx)
                .await?;
                let non_auto_paid: Decimal = non_auto_rows
                    .iter()
                    .map(|r| parse_dec(&r.get::<String, _>("amount")).round_dp(2))
                    .sum::<Decimal>()
                    .round_dp(2);
                let shortfall = (new_total_amount.max(Decimal::ZERO) - non_auto_paid)
                    .max(Decimal::ZERO)
                    .round_dp(2);
                let existing_auto: Option<(i64,)> = sqlx::query_as(
                    "SELECT id FROM payments WHERE invoice_id = ? AND notes IN ('Auto-recorded on status Paid', 'Recorded on status Paid') ORDER BY id DESC LIMIT 1",
                )
                .bind(id)
                .fetch_optional(&mut *tx)
                .await?;
                if shortfall > Decimal::ZERO {
                    if let Some((auto_id,)) = existing_auto {
                        sqlx::query(
                            "UPDATE payments SET amount = ?, net_amount = ? WHERE id = ?",
                        )
                        .bind(fmt_dec(shortfall))
                        .bind(fmt_dec(shortfall))
                        .bind(auto_id)
                        .execute(&mut *tx)
                        .await?;
                    } else {
                        sqlx::query(
                            "INSERT INTO payments (invoice_id, payment_date, amount, bank_charge, net_amount, payment_method, reference_no, notes) VALUES (?, ?, ?, '0.00', ?, 'Bank Transfer / Cheque', ?, 'Auto-recorded on status Paid')",
                        )
                        .bind(id)
                        .bind(input.issue_date.trim())
                        .bind(fmt_dec(shortfall))
                        .bind(fmt_dec(shortfall))
                        .bind(&existing.doc_number)
                        .execute(&mut *tx)
                        .await?;
                    }
                } else if existing_auto.is_some() {
                    sqlx::query(
                        "DELETE FROM payments WHERE invoice_id = ? AND notes IN ('Auto-recorded on status Paid', 'Recorded on status Paid')",
                    )
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
                }
            } else if requested_status != "Void" {
                sqlx::query(
                    "DELETE FROM payments WHERE invoice_id = ? AND notes IN ('Auto-recorded on status Paid', 'Recorded on status Paid')",
                )
                .bind(id)
                .execute(&mut *tx)
                .await?;
            }
            let pay_rows =
                sqlx::query("SELECT CAST(amount AS TEXT) AS amount FROM payments WHERE invoice_id = ?")
                    .bind(id)
                    .fetch_all(&mut *tx)
                    .await?;
            pay_rows
                .iter()
                .map(|r| parse_dec(&r.get::<String, _>("amount")).round_dp(2))
                .sum::<Decimal>()
                .round_dp(2)
        } else {
            existing.paid_amount
        };

        let effective_status = if existing.doc_type == "Invoice"
            && (items_changed || discount_changed)
            && matches!(requested_status, "Draft" | "Sent" | "Overdue")
            && !matches!(existing.status.as_str(), "Paid" | "Void" | "Superseded")
            && new_paid_amount > Decimal::ZERO
            && new_paid_amount >= new_total_amount
        {
            "Paid"
        } else {
            requested_status
        };

        let next_ref = match &input.reference {
            Some(r) => {
                let t = r.trim();
                if t.is_empty() {
                    None
                } else {
                    Some(t.to_string())
                }
            }
            None => existing.reference.clone(),
        };

        let (next_app_title, next_app_img) = if input.clear_appendix.unwrap_or(false) {
            (None, None)
        } else {
            let t = match input.appendix_title {
                Some(ref s) => {
                    let trimmed = s.trim();
                    if trimmed.is_empty() { None } else { Some(trimmed.to_string()) }
                }
                None => existing.appendix_title.clone(),
            };
            let img = match input.appendix_image_data {
                Some(ref s) if !s.trim().is_empty() => Some(s.clone()),
                _ => existing.appendix_image_data.clone(),
            };
            (t, img)
        };

        let next_hide_qty_price = input.hide_qty_price.unwrap_or(existing.hide_qty_price);
        let next_manday_table_mode = input.manday_table_mode.unwrap_or(existing.manday_table_mode);
        let next_is_locked = input.is_locked.unwrap_or(existing.is_locked);
        let next_target_completion = match &input.target_completion_date {
            Some(d) => {
                let t = d.trim();
                if t.is_empty() {
                    None
                } else {
                    Some(t.to_string())
                }
            }
            None => existing.target_completion_date.clone(),
        };
        let next_terms_conditions = match &input.terms_conditions {
            Some(s) => {
                let t = s.trim();
                if t.is_empty() { None } else { Some(t.to_string()) }
            }
            None => existing.terms_conditions.clone(),
        };
        let next_discount_label = match &input.discount_label {
            Some(s) => {
                let t = s.trim();
                if t.is_empty() { None } else { Some(t.to_string()) }
            }
            None => existing.discount_label.clone(),
        };
        let next_prepared_for = match &input.prepared_for {
            Some(s) => {
                let t = s.trim();
                if t.is_empty() { None } else { Some(t.to_string()) }
            }
            None => existing.prepared_for.clone(),
        };
        let next_prepared_by = match &input.prepared_by {
            Some(s) => {
                let t = s.trim();
                if t.is_empty() { None } else { Some(t.to_string()) }
            }
            None => existing.prepared_by.clone(),
        };
        let next_recurring_schedule_id = input.recurring_schedule_id.or(existing.recurring_schedule_id);
        let next_settled_by_mandays = input.settled_by_mandays.unwrap_or(existing.settled_by_mandays);

        sqlx::query(
            r#"
            UPDATE documents
            SET issue_date = ?,
                due_date = ?,
                status = ?,
                subtotal = ?,
                discount_amount = ?,
                total_amount = ?,
                paid_amount = ?,
                terms_conditions = ?,
                notes = ?,
                reference = ?,
                appendix_title = ?,
                appendix_image_data = ?,
                hide_qty_price = ?,
                target_completion_date = ?,
                is_locked = ?,
                manday_table_mode = ?,
                discount_label = ?,
                prepared_for = ?,
                prepared_by = ?,
                recurring_schedule_id = ?,
                settled_by_mandays = ?
            WHERE id = ?
            "#,
        )
        .bind(input.issue_date.trim())
        .bind(&next_due_date)
        .bind(effective_status)
        .bind(fmt_dec(new_subtotal))
        .bind(fmt_dec(next_discount))
        .bind(fmt_dec(new_total_amount))
        .bind(fmt_dec(new_paid_amount))
        .bind(&next_terms_conditions)
        .bind(&input.notes)
        .bind(&next_ref)
        .bind(&next_app_title)
        .bind(&next_app_img)
        .bind(if next_hide_qty_price { 1_i64 } else { 0_i64 })
        .bind(&next_target_completion)
        .bind(if next_is_locked { 1_i64 } else { 0_i64 })
        .bind(if next_manday_table_mode { 1_i64 } else { 0_i64 })
        .bind(&next_discount_label)
        .bind(&next_prepared_for)
        .bind(&next_prepared_by)
        .bind(next_recurring_schedule_id)
        .bind(if next_settled_by_mandays { 1_i64 } else { 0_i64 })
        .bind(id)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;

        let updated = self.get_document(id).await?;
        self.record_log(
            actor,
            "UPDATE_DOCUMENT_METADATA",
            "documents",
            Some(id),
            Some(
                serde_json::json!({
                    "doc_number": updated.doc_number,
                    "issue_date": updated.issue_date,
                    "status": updated.status,
                    "total_amount": fmt_dec(updated.total_amount),
                })
                .to_string(),
            ),
        )
        .await?;
        Ok(updated)
    }
}

impl SqliteDal {
    fn map_payment_row(r: &sqlx::sqlite::SqliteRow) -> Payment {
        let amount = parse_dec(r.get("amount"));
        let bank_charge = r
            .try_get::<String, _>("bank_charge")
            .ok()
            .map(|s| parse_dec(&s))
            .unwrap_or(Decimal::ZERO);
        let raw_net = r
            .try_get::<String, _>("net_amount")
            .ok()
            .map(|s| parse_dec(&s))
            .unwrap_or(Decimal::ZERO);
        let net_amount = if raw_net == Decimal::ZERO && bank_charge == Decimal::ZERO && amount > Decimal::ZERO {
            amount
        } else if raw_net == Decimal::ZERO && bank_charge > Decimal::ZERO {
            (amount - bank_charge).max(Decimal::ZERO).round_dp(2)
        } else {
            raw_net
        };
        Payment {
            id: r.get("id"),
            invoice_id: r.get("invoice_id"),
            payment_date: r.get("payment_date"),
            amount,
            bank_charge,
            net_amount,
            payment_method: r.get("payment_method"),
            reference_no: r.get("reference_no"),
            receipt_doc_id: r.get("receipt_doc_id"),
            notes: r.get("notes"),
        }
    }

    async fn hydrate_document(&self, row: sqlx::sqlite::SqliteRow) -> CrmResult<Document> {
        let id: i64 = row.get("id");
        let item_rows = sqlx::query("SELECT * FROM document_items WHERE document_id = ? ORDER BY sort_order ASC")
            .bind(id)
            .fetch_all(&self.pool)
            .await?;

        let items = item_rows
            .into_iter()
            .map(|ir| DocumentItem {
                id: ir.get("id"),
                document_id: ir.get("document_id"),
                sort_order: ir.get("sort_order"),
                item_code: ir.try_get("item_code").ok().flatten(),
                description: ir.get("description"),
                quantity: parse_dec(ir.get("quantity")),
                unit: ir.get("unit"),
                unit_price: parse_dec(ir.get("unit_price")),
                discount_rate: parse_dec(ir.get("discount_rate")),
                line_total: parse_dec(ir.get("line_total")),
            })
            .collect();

        Ok(Document {
            id,
            client_id: row.get("client_id"),
            doc_type: row.get("doc_type"),
            doc_number: row.get("doc_number"),
            base_number: row.get("base_number"),
            variant_tag: row.get("variant_tag"),
            revision_parent_id: row.get("revision_parent_id"),
            is_latest_revision: row.get::<i64, _>("is_latest_revision") != 0,
            reference: row.get("reference"),
            parent_id: row.get("parent_id"),
            issue_date: row.get("issue_date"),
            due_date: row.get("due_date"),
            currency: row.get("currency"),
            subtotal: parse_dec(row.get("subtotal")),
            discount_amount: parse_dec(row.get("discount_amount")),
            total_amount: parse_dec(row.get("total_amount")),
            paid_amount: parse_dec(row.get("paid_amount")),
            status: row.get("status"),
            terms_conditions: row.get("terms_conditions"),
            notes: row.get("notes"),
            docx_path: row.get("docx_path"),
            pdf_path: row.get("pdf_path"),
            items,
            appendix_title: row.try_get("appendix_title").ok().flatten(),
            appendix_image_data: row.try_get("appendix_image_data").ok().flatten(),
            hide_qty_price: row.try_get::<i64, _>("hide_qty_price").unwrap_or(0) != 0,
            target_completion_date: row.try_get("target_completion_date").ok().flatten(),
            is_locked: row.try_get::<i64, _>("is_locked").unwrap_or(0) != 0,
            manday_table_mode: row.try_get::<i64, _>("manday_table_mode").unwrap_or(0) != 0,
            discount_label: row.try_get("discount_label").ok().flatten(),
            prepared_for: row.try_get("prepared_for").ok().flatten(),
            prepared_by: row.try_get("prepared_by").ok().flatten(),
            recurring_schedule_id: row.try_get("recurring_schedule_id").ok().flatten(),
            settled_by_mandays: row.try_get::<i64, _>("settled_by_mandays").unwrap_or(0) != 0,
        })
    }
}

#[async_trait]
impl MandayRepository for SqliteDal {
    async fn create_package(
        &self,
        input: CreateMandayPackageInput,
        actor: ActorSource,
    ) -> CrmResult<MandayPackage> {
        let _client = self.get_client(input.client_id).await?;
        if input.purchased_days <= Decimal::ZERO {
            return Err(CrmError::Validation("purchased_days must be positive".into()));
        }

        let total_amount = (input.purchased_days * input.unit_rate).round_dp(2);
        let proj_name = input
            .project_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from);
        let res = sqlx::query(
            r#"
            INSERT INTO manday_packages (
                client_id, package_name, project_name, invoice_id, purchased_days, consumed_days,
                unit_rate, total_amount, purchase_date, expiry_date, status, notes
            ) VALUES (?, ?, ?, ?, ?, '0.00', ?, ?, ?, ?, 'Active', ?)
            "#,
        )
        .bind(input.client_id)
        .bind(&input.package_name)
        .bind(&proj_name)
        .bind(input.invoice_id)
        .bind(fmt_dec(input.purchased_days))
        .bind(fmt_dec(input.unit_rate))
        .bind(fmt_dec(total_amount))
        .bind(&input.purchase_date)
        .bind(&input.expiry_date)
        .bind(&input.notes)
        .execute(&self.pool)
        .await?;

        let id = res.last_insert_rowid();
        let row = sqlx::query("SELECT * FROM manday_packages WHERE id = ?")
            .bind(id)
            .fetch_one(&self.pool)
            .await?;

        let pkg = Self::map_package_row(&row);
        self.record_log(
            actor,
            "CREATE_MANDAY_PACKAGE",
            "manday_packages",
            Some(id),
            Some(serde_json::to_string(&pkg).unwrap_or_default()),
        )
        .await?;

        Ok(pkg)
    }

    async fn get_client_summary(&self, client_id: i64) -> CrmResult<ClientMandaySummary> {
        let _client = self.get_client(client_id).await?;
        let pkg_rows = sqlx::query(
            "SELECT * FROM manday_packages WHERE client_id = ? ORDER BY purchase_date ASC, id ASC",
        )
        .bind(client_id)
        .fetch_all(&self.pool)
        .await?;

        let packages: Vec<MandayPackage> = pkg_rows.iter().map(Self::map_package_row).collect();

        let log_rows = sqlx::query(
            "SELECT * FROM manday_logs WHERE client_id = ? ORDER BY id ASC",
        )
        .bind(client_id)
        .fetch_all(&self.pool)
        .await?;

        let logs: Vec<MandayLog> = log_rows.iter().map(Self::map_log_row).collect();

        let total_purchased: Decimal = packages.iter().map(|p| p.purchased_days).sum();
        let total_consumed: Decimal = logs.iter().map(|l| l.days_spent).sum();
        let remaining_balance = (total_purchased - total_consumed).round_dp(2);
        let low_threshold = Decimal::from(2);

        Ok(ClientMandaySummary {
            client_id,
            total_purchased,
            total_consumed,
            remaining_balance,
            is_low_balance: remaining_balance <= low_threshold,
            packages,
            logs,
        })
    }

    async fn deduct_task(
        &self,
        input: DeductMandayInput,
        actor: ActorSource,
    ) -> CrmResult<DeductMandayResult> {
        if input.days_spent <= Decimal::ZERO {
            return Err(CrmError::Validation("days_spent must be greater than zero".into()));
        }

        // Idempotency check if external_source + external_id provided
        if let (Some(ref src), Some(ref ext_id)) = (&input.external_source, &input.external_id) {
            let existing: Option<(i64,)> = sqlx::query_as(
                "SELECT id FROM manday_logs WHERE external_source = ? AND external_id = ?",
            )
            .bind(src)
            .bind(ext_id)
            .fetch_optional(&self.pool)
            .await?;
            if existing.is_some() {
                return Err(CrmError::Validation(format!(
                    "External task {}:{} has already been deducted",
                    src, ext_id
                )));
            }
        }

        let summary = self.get_client_summary(input.client_id).await?;
        let balance_before = summary.remaining_balance;
        let balance_after = (balance_before - input.days_spent).round_dp(2);

        let filter_proj = input
            .project_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from);

        let candidate_packages: Vec<&MandayPackage> = if let Some(target_pkg_id) = input.package_id {
            let pkg = summary
                .packages
                .iter()
                .find(|p| p.id == target_pkg_id)
                .ok_or_else(|| {
                    CrmError::Validation(format!(
                        "Man-day package #{} does not belong to client #{}",
                        target_pkg_id, input.client_id
                    ))
                })?;
            if !input.allow_overage && input.days_spent > pkg.remaining_days {
                return Err(CrmError::InsufficientMandayBalance {
                    requested: fmt_dec(input.days_spent),
                    available: fmt_dec(pkg.remaining_days),
                });
            }
            if pkg.remaining_days > Decimal::ZERO {
                vec![pkg]
            } else {
                vec![]
            }
        } else if let Some(ref proj) = filter_proj {
            let matching: Vec<&MandayPackage> = summary
                .packages
                .iter()
                .filter(|p| {
                    p.status == "Active"
                        && p.remaining_days > Decimal::ZERO
                        && p.project_name
                            .as_deref()
                            .map(|pn| pn.eq_ignore_ascii_case(proj))
                            .unwrap_or(false)
                })
                .collect();
            let proj_available: Decimal = matching.iter().map(|p| p.remaining_days).sum();
            if !input.allow_overage && input.days_spent > proj_available {
                return Err(CrmError::InsufficientMandayBalance {
                    requested: fmt_dec(input.days_spent),
                    available: fmt_dec(proj_available),
                });
            }
            matching
        } else {
            if balance_after < Decimal::ZERO && !input.allow_overage {
                return Err(CrmError::InsufficientMandayBalance {
                    requested: fmt_dec(input.days_spent),
                    available: fmt_dec(balance_before),
                });
            }
            summary
                .packages
                .iter()
                .filter(|p| p.status == "Active" && p.remaining_days > Decimal::ZERO)
                .collect()
        };

        // FIFO Rollover calculation across selected active packages
        let mut remaining_to_deduct = input.days_spent;
        let mut slices = Vec::new();

        for pkg in &candidate_packages {
            if remaining_to_deduct <= Decimal::ZERO {
                break;
            }
            let deduct_here = remaining_to_deduct.min(pkg.remaining_days).round_dp(2);
            let pkg_rem_after = (pkg.remaining_days - deduct_here).round_dp(2);
            slices.push(PackageDeductionSlice {
                package_id: Some(pkg.id),
                package_name: pkg.package_name.clone(),
                deducted_days: deduct_here,
                package_remaining_after: pkg_rem_after,
            });
            remaining_to_deduct = (remaining_to_deduct - deduct_here).round_dp(2);
        }

        // If any overage remains beyond active packages
        if remaining_to_deduct > Decimal::ZERO {
            let fallback_pkg_id = input
                .package_id
                .or_else(|| candidate_packages.last().map(|p| p.id))
                .or_else(|| summary.packages.last().map(|p| p.id));
            slices.push(PackageDeductionSlice {
                package_id: fallback_pkg_id,
                package_name: "Overage (Unallocated / Pending Renewal PO)".to_string(),
                deducted_days: remaining_to_deduct,
                package_remaining_after: -remaining_to_deduct,
            });
        }

        if input.dry_run {
            return Ok(DeductMandayResult {
                dry_run: true,
                client_id: input.client_id,
                days_spent: input.days_spent,
                balance_before,
                balance_after,
                slices,
                logs_created: vec![],
            });
        }

        let mut tx = self.pool.begin().await?;
        for slice in &slices {
            if let Some(pkg_id) = slice.package_id {
                let row = sqlx::query("SELECT purchased_days, consumed_days FROM manday_packages WHERE id = ?")
                    .bind(pkg_id)
                    .fetch_one(&mut *tx)
                    .await?;
                let purchased = parse_dec(row.get("purchased_days"));
                let consumed = parse_dec(row.get("consumed_days"));
                let new_consumed = (consumed + slice.deducted_days).round_dp(2);
                let new_status = if new_consumed >= purchased {
                    "Depleted"
                } else {
                    "Active"
                };

                sqlx::query(
                    "UPDATE manday_packages SET consumed_days = ?, status = ? WHERE id = ?",
                )
                .bind(fmt_dec(new_consumed))
                .bind(new_status)
                .bind(pkg_id)
                .execute(&mut *tx)
                .await?;
            }
        }

        let primary_pkg_id = slices.first().and_then(|s| s.package_id);
        let log_project_name = filter_proj.clone().or_else(|| {
            primary_pkg_id.and_then(|pid| {
                summary
                    .packages
                    .iter()
                    .find(|p| p.id == pid)
                    .and_then(|p| p.project_name.clone())
            })
        });
        let res = sqlx::query(
            r#"
            INSERT INTO manday_logs (
                package_id, client_id, project_name, task_date, task_title, task_description,
                performed_by, days_spent, balance_after, reference_no,
                external_source, external_id
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(primary_pkg_id)
        .bind(input.client_id)
        .bind(&log_project_name)
        .bind(&input.task_date)
        .bind(&input.task_title)
        .bind(&input.task_description)
        .bind(&input.performed_by)
        .bind(fmt_dec(input.days_spent))
        .bind(fmt_dec(balance_after))
        .bind(&input.reference_no)
        .bind(&input.external_source)
        .bind(&input.external_id)
        .execute(&mut *tx)
        .await?;

        let log_id = res.last_insert_rowid();
        let log_row = sqlx::query("SELECT * FROM manday_logs WHERE id = ?")
            .bind(log_id)
            .fetch_one(&mut *tx)
            .await?;
        let created_log = Self::map_log_row(&log_row);

        tx.commit().await?;

        self.record_log(
            actor,
            "DEDUCT_MANDAY_TASK",
            "manday_logs",
            Some(log_id),
            Some(
                serde_json::json!({
                    "client_id": input.client_id,
                    "days_spent": fmt_dec(input.days_spent),
                    "balance_after": fmt_dec(balance_after),
                    "slices": slices
                })
                .to_string(),
            ),
        )
        .await?;

        Ok(DeductMandayResult {
            dry_run: false,
            client_id: input.client_id,
            days_spent: input.days_spent,
            balance_before,
            balance_after,
            slices,
            logs_created: vec![created_log],
        })
    }

    async fn update_package(
        &self,
        id: i64,
        input: UpdateMandayPackageInput,
        actor: ActorSource,
    ) -> CrmResult<MandayPackage> {
        let pkg_name = input.package_name.trim();
        if pkg_name.is_empty() {
            return Err(CrmError::Validation("package_name cannot be empty".into()));
        }
        if input.purchased_days <= Decimal::ZERO {
            return Err(CrmError::Validation("purchased_days must be positive".into()));
        }

        let existing = sqlx::query("SELECT * FROM manday_packages WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| CrmError::Validation(format!("Manday package #{} not found", id)))?;

        let old_purchased = parse_dec(existing.get("purchased_days"));
        let current_consumed = parse_dec(existing.get("consumed_days"));
        let new_consumed = input.consumed_days.unwrap_or(current_consumed).max(Decimal::ZERO).round_dp(2);
        let new_purchased = input.purchased_days.round_dp(2);
        let total_amount = (new_purchased * input.unit_rate).round_dp(2);
        let new_status = input.status.unwrap_or_else(|| {
            if new_consumed >= new_purchased {
                "Depleted".to_string()
            } else {
                "Active".to_string()
            }
        });
        let new_invoice_id: Option<i64> = if input.unlink_invoice.unwrap_or(false) {
            None
        } else if input.invoice_id.is_some() {
            input.invoice_id
        } else {
            existing.get("invoice_id")
        };

        let new_project_name: Option<String> = match input.project_name {
            Some(ref p) => {
                let t = p.trim();
                if t.is_empty() {
                    None
                } else {
                    Some(t.to_string())
                }
            }
            None => existing.try_get("project_name").ok().flatten(),
        };

        let mut tx = self.pool.begin().await?;
        sqlx::query(
            r#"
            UPDATE manday_packages
            SET package_name = ?, project_name = ?, invoice_id = ?, purchased_days = ?, consumed_days = ?,
                unit_rate = ?, total_amount = ?, purchase_date = ?, status = ?, notes = ?
            WHERE id = ?
            "#,
        )
        .bind(pkg_name)
        .bind(&new_project_name)
        .bind(new_invoice_id)
        .bind(fmt_dec(new_purchased))
        .bind(fmt_dec(new_consumed))
        .bind(fmt_dec(input.unit_rate))
        .bind(fmt_dec(total_amount))
        .bind(&input.purchase_date)
        .bind(&new_status)
        .bind(&input.notes)
        .bind(id)
        .execute(&mut *tx)
        .await?;

        if new_purchased != old_purchased {
            let log_rows = sqlx::query(
                "SELECT id, days_spent FROM manday_logs WHERE package_id = ? ORDER BY task_date ASC, id ASC",
            )
            .bind(id)
            .fetch_all(&mut *tx)
            .await?;
            let mut running = new_purchased;
            for lr in log_rows {
                let lid: i64 = lr.get("id");
                let spent = parse_dec(lr.get("days_spent"));
                running = (running - spent).round_dp(2);
                sqlx::query("UPDATE manday_logs SET balance_after = ? WHERE id = ?")
                    .bind(fmt_dec(running))
                    .bind(lid)
                    .execute(&mut *tx)
                    .await?;
            }
        }

        let row = sqlx::query("SELECT * FROM manday_packages WHERE id = ?")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
        let pkg = Self::map_package_row(&row);
        tx.commit().await?;

        self.record_log(
            actor,
            "UPDATE_MANDAY_PACKAGE",
            "manday_packages",
            Some(id),
            Some(serde_json::to_string(&pkg).unwrap_or_default()),
        )
        .await?;

        Ok(pkg)
    }

    async fn delete_package(&self, id: i64, actor: ActorSource) -> CrmResult<()> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("DELETE FROM manday_logs WHERE package_id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM manday_packages WHERE id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;

        self.record_log(
            actor,
            "DELETE_MANDAY_PACKAGE",
            "manday_packages",
            Some(id),
            None,
        )
        .await?;
        Ok(())
    }

    async fn update_log(
        &self,
        id: i64,
        input: UpdateMandayLogInput,
        actor: ActorSource,
    ) -> CrmResult<MandayLog> {
        let title = input.task_title.trim();
        if title.is_empty() {
            return Err(CrmError::Validation("task_title cannot be empty".into()));
        }
        if input.days_spent <= Decimal::ZERO {
            return Err(CrmError::Validation("days_spent must be positive".into()));
        }

        let existing = sqlx::query("SELECT * FROM manday_logs WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| CrmError::Validation(format!("Manday log #{} not found", id)))?;

        let client_id: i64 = existing.get("client_id");
        let old_spent = parse_dec(existing.get("days_spent"));
        let old_pkg_id: Option<i64> = existing.get("package_id");
        let target_pkg_id: Option<i64> = input.package_id.or(old_pkg_id);
        let new_spent = input.days_spent.round_dp(2);
        let delta = (new_spent - old_spent).round_dp(2);

        if let Some(new_pid) = input.package_id {
            let valid_pkg = sqlx::query(
                "SELECT id FROM manday_packages WHERE id = ? AND client_id = ?",
            )
            .bind(new_pid)
            .bind(client_id)
            .fetch_optional(&self.pool)
            .await?;
            if valid_pkg.is_none() {
                return Err(CrmError::Validation(format!(
                    "Target man-day package #{} not found for this client",
                    new_pid
                )));
            }
        }

        let mut tx = self.pool.begin().await?;
        sqlx::query(
            r#"
            UPDATE manday_logs
            SET package_id = ?, task_date = ?, task_title = ?, performed_by = ?, days_spent = ?, reference_no = ?
            WHERE id = ?
            "#,
        )
        .bind(target_pkg_id)
        .bind(&input.task_date)
        .bind(title)
        .bind(&input.performed_by)
        .bind(fmt_dec(new_spent))
        .bind(&input.reference_no)
        .bind(id)
        .execute(&mut *tx)
        .await?;

        let pkg_adjustments: Vec<(i64, Decimal)> = if target_pkg_id == old_pkg_id {
            target_pkg_id.into_iter().map(|pid| (pid, delta)).collect()
        } else {
            let mut list = Vec::new();
            if let Some(old_pid) = old_pkg_id {
                list.push((old_pid, -old_spent));
            }
            if let Some(new_pid) = target_pkg_id {
                list.push((new_pid, new_spent));
            }
            list
        };

        for (pid, adj_delta) in pkg_adjustments {
            if let Some(pkg_row) = sqlx::query(
                "SELECT purchased_days, consumed_days FROM manday_packages WHERE id = ?",
            )
            .bind(pid)
            .fetch_optional(&mut *tx)
            .await?
            {
                let purchased = parse_dec(pkg_row.get("purchased_days"));
                let consumed = parse_dec(pkg_row.get("consumed_days"));
                let new_consumed = (consumed + adj_delta).max(Decimal::ZERO).round_dp(2);
                let new_status = if new_consumed >= purchased { "Depleted" } else { "Active" };
                sqlx::query("UPDATE manday_packages SET consumed_days = ?, status = ? WHERE id = ?")
                    .bind(fmt_dec(new_consumed))
                    .bind(new_status)
                    .bind(pid)
                    .execute(&mut *tx)
                    .await?;

                let log_rows = sqlx::query(
                    "SELECT id, days_spent FROM manday_logs WHERE package_id = ? ORDER BY task_date ASC, id ASC",
                )
                .bind(pid)
                .fetch_all(&mut *tx)
                .await?;
                let mut running = purchased;
                for lr in log_rows {
                    let lid: i64 = lr.get("id");
                    let spent = parse_dec(lr.get("days_spent"));
                    running = (running - spent).round_dp(2);
                    sqlx::query("UPDATE manday_logs SET balance_after = ? WHERE id = ?")
                        .bind(fmt_dec(running))
                        .bind(lid)
                        .execute(&mut *tx)
                        .await?;
                }
            }
        }

        let row = sqlx::query("SELECT * FROM manday_logs WHERE id = ?")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
        let updated = Self::map_log_row(&row);
        tx.commit().await?;

        self.record_log(
            actor,
            "UPDATE_MANDAY_LOG",
            "manday_logs",
            Some(id),
            Some(serde_json::to_string(&updated).unwrap_or_default()),
        )
        .await?;

        Ok(updated)
    }

    async fn delete_log(&self, id: i64, actor: ActorSource) -> CrmResult<()> {
        let existing = sqlx::query("SELECT * FROM manday_logs WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| CrmError::Validation(format!("Manday log #{} not found", id)))?;

        let old_spent = parse_dec(existing.get("days_spent"));
        let pkg_id: Option<i64> = existing.get("package_id");

        let mut tx = self.pool.begin().await?;
        sqlx::query("DELETE FROM manday_logs WHERE id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;

        if let Some(pid) = pkg_id {
            if let Some(pkg_row) = sqlx::query("SELECT purchased_days, consumed_days FROM manday_packages WHERE id = ?")
                .bind(pid)
                .fetch_optional(&mut *tx)
                .await?
            {
                let purchased = parse_dec(pkg_row.get("purchased_days"));
                let consumed = parse_dec(pkg_row.get("consumed_days"));
                let new_consumed = (consumed - old_spent).max(Decimal::ZERO).round_dp(2);
                let new_status = if new_consumed >= purchased { "Depleted" } else { "Active" };
                sqlx::query("UPDATE manday_packages SET consumed_days = ?, status = ? WHERE id = ?")
                    .bind(fmt_dec(new_consumed))
                    .bind(new_status)
                    .bind(pid)
                    .execute(&mut *tx)
                    .await?;

                let log_rows = sqlx::query(
                    "SELECT id, days_spent FROM manday_logs WHERE package_id = ? ORDER BY task_date ASC, id ASC",
                )
                .bind(pid)
                .fetch_all(&mut *tx)
                .await?;
                let mut running = purchased;
                for lr in log_rows {
                    let lid: i64 = lr.get("id");
                    let spent = parse_dec(lr.get("days_spent"));
                    running = (running - spent).round_dp(2);
                    sqlx::query("UPDATE manday_logs SET balance_after = ? WHERE id = ?")
                        .bind(fmt_dec(running))
                        .bind(lid)
                        .execute(&mut *tx)
                        .await?;
                }
            }
        }

        tx.commit().await?;

        self.record_log(
            actor,
            "DELETE_MANDAY_LOG",
            "manday_logs",
            Some(id),
            None,
        )
        .await?;
        Ok(())
    }
}

impl SqliteDal {
    fn map_package_row(row: &sqlx::sqlite::SqliteRow) -> MandayPackage {
        let purchased = parse_dec(row.get("purchased_days"));
        let consumed = parse_dec(row.get("consumed_days"));
        MandayPackage {
            id: row.get("id"),
            client_id: row.get("client_id"),
            package_name: row.get("package_name"),
            project_name: row.try_get("project_name").ok().flatten(),
            invoice_id: row.get("invoice_id"),
            purchased_days: purchased,
            consumed_days: consumed,
            remaining_days: (purchased - consumed).round_dp(2),
            unit_rate: parse_dec(row.get("unit_rate")),
            total_amount: parse_dec(row.get("total_amount")),
            purchase_date: row.get("purchase_date"),
            expiry_date: row.get("expiry_date"),
            status: row.get("status"),
            notes: row.get("notes"),
            created_at: row.get("created_at"),
        }
    }

    fn map_log_row(row: &sqlx::sqlite::SqliteRow) -> MandayLog {
        MandayLog {
            id: row.get("id"),
            package_id: row.get("package_id"),
            client_id: row.get("client_id"),
            project_name: row.try_get("project_name").ok().flatten(),
            task_date: row.get("task_date"),
            task_title: row.get("task_title"),
            task_description: row.get("task_description"),
            performed_by: row.get("performed_by"),
            days_spent: parse_dec(row.get("days_spent")),
            balance_after: parse_dec(row.get("balance_after")),
            reference_no: row.get("reference_no"),
            external_source: row.get("external_source"),
            external_id: row.get("external_id"),
            created_at: row.get("created_at"),
        }
    }
}

#[async_trait]
impl RecurringRepository for SqliteDal {
    async fn create_schedule(
        &self,
        input: CreateRecurringScheduleInput,
        actor: ActorSource,
    ) -> CrmResult<RecurringSchedule> {
        let _client = self.get_client(input.client_id).await?;
        let effective_status = input
            .status
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Active")
            .to_string();
        let is_active_int = if effective_status.eq_ignore_ascii_case("Active") { 1 } else { 0 };
        let proj_name = input
            .project_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        let res = sqlx::query(
            r#"
            INSERT INTO recurring_schedules (
                client_id, title, frequency, billing_day, advance_notice_days,
                next_billing_date, next_bill_year, amount, year_amount, is_active, status,
                external_source, external_id, hide_qty_price, project_name, billing_month_offset
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(input.client_id)
        .bind(&input.title)
        .bind(&input.frequency)
        .bind(input.billing_day)
        .bind(input.advance_notice_days.unwrap_or(7))
        .bind(&input.next_billing_date)
        .bind(&input.next_bill_year)
        .bind(fmt_dec(input.amount))
        .bind(fmt_dec(input.year_amount))
        .bind(is_active_int)
        .bind(&effective_status)
        .bind(&input.external_source)
        .bind(&input.external_id)
        .bind(if input.hide_qty_price { 1_i64 } else { 0_i64 })
        .bind(&proj_name)
        .bind(input.billing_month_offset)
        .execute(&self.pool)
        .await?;

        let id = res.last_insert_rowid();

        #[cfg(feature = "it-pack")]
        {
            sqlx::query(
                r#"
                INSERT OR REPLACE INTO it_recurring_hosting (
                    schedule_id, with_hosting, hosting_provider, hosting_cost,
                    domain_url, ssl_expiry_date, domain_expiry_date
                ) VALUES (?, ?, ?, ?, ?, ?, ?)
                "#,
            )
            .bind(id)
            .bind(if input.with_hosting { 1 } else { 0 })
            .bind(&input.hosting_provider)
            .bind(fmt_dec(input.hosting_cost))
            .bind(&input.domain_url)
            .bind(&input.ssl_expiry_date)
            .bind(&input.domain_expiry_date)
            .execute(&self.pool)
            .await?;
        }

        if let Some(items) = &input.items {
            for (idx, item) in items.iter().enumerate() {
                let clean_code = item
                    .item_code
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                sqlx::query(
                    r#"
                    INSERT INTO recurring_schedule_items (
                        schedule_id, sort_order, item_code, description, quantity, unit, unit_price
                    ) VALUES (?, ?, ?, ?, ?, ?, ?)
                    "#,
                )
                .bind(id)
                .bind(idx as i64)
                .bind(clean_code)
                .bind(&item.description)
                .bind(fmt_dec(item.quantity))
                .bind(&item.unit)
                .bind(fmt_dec(item.unit_price))
                .execute(&self.pool)
                .await?;
            }
        }
        let sched = self.fetch_schedule_by_id(id).await?;
        self.record_log(
            actor,
            "CREATE_RECURRING_SCHEDULE",
            "recurring_schedules",
            Some(id),
            Some(serde_json::to_string(&sched).unwrap_or_default()),
        )
        .await?;
        Ok(sched)
    }

    async fn list_schedules(&self, only_active: bool) -> CrmResult<Vec<RecurringSchedule>> {
        let mut list = self.fetch_all_schedules().await?;
        if only_active {
            list.retain(|s| s.is_active);
        }
        Ok(list)
    }

    async fn list_due_schedules(&self, as_of_date: &str) -> CrmResult<Vec<RecurringSchedule>> {
        let all = self.fetch_all_schedules().await?;
        Ok(all
            .into_iter()
            .filter(|s| s.is_active && s.next_billing_date.as_str() <= as_of_date)
            .collect())
    }

    async fn generate_schedule_invoice(
        &self,
        schedule_id: i64,
        issue_date: Option<&str>,
        actor: ActorSource,
    ) -> CrmResult<GenerateScheduleInvoiceResult> {
        let sched = self.fetch_schedule_by_id(schedule_id).await?;

        let effective_issue_date = issue_date
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| chrono::Local::now().format("%Y-%m-%d").to_string());

        let billing_ref_date = chrono::NaiveDate::parse_from_str(sched.next_billing_date.trim(), "%Y-%m-%d")
            .or_else(|_| chrono::NaiveDate::parse_from_str(&effective_issue_date, "%Y-%m-%d"))
            .unwrap_or_else(|_| chrono::Local::now().date_naive());

        let sched_items = self.get_schedule_items(sched.id).await?;
        let effective_month_offset = sched.billing_month_offset;
        let billing_ref_date = if effective_month_offset > 0 {
            billing_ref_date
                .checked_add_months(chrono::Months::new(effective_month_offset as u32))
                .unwrap_or(billing_ref_date)
        } else if effective_month_offset < 0 {
            billing_ref_date
                .checked_sub_months(chrono::Months::new((-effective_month_offset) as u32))
                .unwrap_or(billing_ref_date)
        } else {
            billing_ref_date
        };
        let doc_items: Vec<DocumentItemInput> = if sched_items.is_empty() {
            vec![DocumentItemInput {
                item_code: None,
                description: expand_schedule_item_placeholders(&sched.title, billing_ref_date),
                quantity: Decimal::ONE,
                unit: "lot".to_string(),
                unit_price: sched.amount,
                discount_rate: Decimal::ZERO,
            }]
        } else {
            sched_items
                .iter()
                .map(|it| DocumentItemInput {
                    item_code: it
                        .item_code
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(|c| expand_schedule_item_placeholders(c, billing_ref_date)),
                    description: expand_schedule_item_placeholders(&it.description, billing_ref_date),
                    quantity: it.quantity,
                    unit: it.unit.clone(),
                    unit_price: it.unit_price,
                    discount_rate: Decimal::ZERO,
                })
                .collect()
        };

        let client = self.get_client(sched.client_id).await?;
        let prefs = self.get_preferences().await?;
        let effective_term = resolve_effective_payment_term(
            client.payment_term.as_deref(),
            &prefs.default_payment_term,
            prefs.default_payment_terms_days,
        );
        let due_date = chrono::NaiveDate::parse_from_str(&effective_issue_date, "%Y-%m-%d")
            .map(|d| compute_due_date_for_term(d, &effective_term).format("%Y-%m-%d").to_string())
            .unwrap_or_else(|_| effective_issue_date.clone());

        let reference = sched
            .external_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .or_else(|| Some(sched.title.clone()));

        let inv = self
            .create_document(
                CreateDocumentInput {
                    client_id: sched.client_id,
                    doc_type: "Invoice".to_string(),
                    custom_doc_number: None,
                    reference,
                    issue_date: effective_issue_date.clone(),
                    due_date: Some(due_date),
                    currency: None,
                    discount_amount: Some(Decimal::ZERO),
                    terms_conditions: None,
                    notes: None,
                    items: doc_items,
                    appendix_title: None,
                    appendix_image_data: None,
                    hide_qty_price: sched.hide_qty_price,
                    target_completion_date: None,
                    is_locked: false,
                    recurring_schedule_id: Some(sched.id),
                    ..Default::default()
                },
                actor,
            )
            .await?;

        if sched.frequency.eq_ignore_ascii_case("Monthly") && !sched_items.is_empty() {
            for it in &sched_items {
                let next_desc = advance_monthly_schedule_item_description(&it.description);
                if next_desc != it.description {
                    sqlx::query("UPDATE recurring_schedule_items SET description = ? WHERE id = ?")
                        .bind(&next_desc)
                        .bind(it.id)
                        .execute(&self.pool)
                        .await?;
                }
            }
        }

        let next_date = advance_billing_date(&sched.next_billing_date, &sched.frequency, sched.billing_day)?;
        let next_year = next_date.get(0..4).map(|s| s.to_string());
        sqlx::query(
            "UPDATE recurring_schedules SET next_billing_date = ?, next_bill_year = ? WHERE id = ?",
        )
        .bind(&next_date)
        .bind(&next_year)
        .bind(sched.id)
        .execute(&self.pool)
        .await?;

        let updated_schedule = self.fetch_schedule_by_id(sched.id).await?;

        self.record_log(
            actor,
            "GENERATE_MA_INVOICE",
            "recurring_schedules",
            Some(sched.id),
            Some(format!(
                "{{\"invoice_id\":{},\"doc_number\":\"{}\",\"next_billing_date\":\"{}\"}}",
                inv.id, inv.doc_number, next_date
            )),
        )
        .await?;

        Ok(GenerateScheduleInvoiceResult {
            invoice: inv,
            updated_schedule,
        })
    }

    async fn batch_generate_due_invoices(
        &self,
        as_of_date: &str,
        actor: ActorSource,
    ) -> CrmResult<BatchGenerateInvoicesResult> {
        let due = self.list_due_schedules(as_of_date).await?;
        let mut invoices = Vec::new();
        let mut updated_schedules = Vec::new();

        for sched in due {
            let res = self
                .generate_schedule_invoice(sched.id, Some(as_of_date), actor)
                .await?;
            invoices.push(res.invoice);
            updated_schedules.push(res.updated_schedule);
        }

        self.record_log(
            actor,
            "BATCH_GENERATE_MA_INVOICES",
            "recurring_schedules",
            None,
            Some(format!("{{\"as_of\":\"{}\",\"count\":{}}}", as_of_date, invoices.len())),
        )
        .await?;

        Ok(BatchGenerateInvoicesResult {
            generated_count: invoices.len(),
            invoices,
            updated_schedules,
        })
    }

    async fn get_schedule_items(&self, schedule_id: i64) -> CrmResult<Vec<RecurringScheduleItem>> {
        let rows = sqlx::query(
            "SELECT * FROM recurring_schedule_items WHERE schedule_id = ? ORDER BY sort_order ASC, id ASC",
        )
        .bind(schedule_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .iter()
            .map(|r| {
                let raw_desc: String = r.get("description");
                RecurringScheduleItem {
                    id: r.get("id"),
                    schedule_id: r.get("schedule_id"),
                    sort_order: r.get("sort_order"),
                    item_code: r.try_get("item_code").ok().flatten(),
                    description: raw_desc,
                    quantity: parse_dec(r.get("quantity")),
                    unit: r.get("unit"),
                    unit_price: parse_dec(r.get("unit_price")),
                }
            })
            .collect())
    }

    async fn toggle_schedule_active(
        &self,
        id: i64,
        is_active: bool,
        actor: ActorSource,
    ) -> CrmResult<RecurringSchedule> {
        let status = if is_active { "Active" } else { "Void" };
        sqlx::query("UPDATE recurring_schedules SET is_active = ?, status = ? WHERE id = ?")
            .bind(if is_active { 1 } else { 0 })
            .bind(status)
            .bind(id)
            .execute(&self.pool)
            .await?;
        let sched = self.fetch_schedule_by_id(id).await?;
        self.record_log(
            actor,
            "TOGGLE_RECURRING_SCHEDULE",
            "recurring_schedules",
            Some(id),
            Some(format!("{{\"is_active\":{}}}", is_active)),
        )
        .await?;
        Ok(sched)
    }

    async fn update_schedule(
        &self,
        id: i64,
        input: UpdateRecurringScheduleInput,
        actor: ActorSource,
    ) -> CrmResult<RecurringSchedule> {
        let title = input.title.trim();
        if title.is_empty() {
            return Err(CrmError::Validation("Contract title cannot be empty".to_string()));
        }
        let effective_status = input
            .status
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| if input.is_active { "Active".to_string() } else { "Void".to_string() });
        let effective_active = effective_status.eq_ignore_ascii_case("Active");
        let proj_name = input
            .project_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        sqlx::query(
            r#"
            UPDATE recurring_schedules
            SET title = ?, frequency = ?, billing_day = COALESCE(?, billing_day), next_billing_date = ?,
                amount = ?, year_amount = ?, is_active = ?, status = ?,
                external_id = ?,
                hide_qty_price = COALESCE(?, hide_qty_price),
                project_name = ?,
                billing_month_offset = COALESCE(?, billing_month_offset)
            WHERE id = ?
            "#,
        )
        .bind(title)
        .bind(&input.frequency)
        .bind(input.billing_day)
        .bind(&input.next_billing_date)
        .bind(fmt_dec(input.amount))
        .bind(fmt_dec(input.year_amount))
        .bind(if effective_active { 1 } else { 0 })
        .bind(&effective_status)
        .bind(&input.external_id)
        .bind(input.hide_qty_price.map(|v| if v { 1_i64 } else { 0_i64 }))
        .bind(&proj_name)
        .bind(input.billing_month_offset)
        .bind(id)
        .execute(&self.pool)
        .await?;

        #[cfg(feature = "it-pack")]
        {
            sqlx::query(
                r#"
                INSERT INTO it_recurring_hosting (
                    schedule_id, with_hosting, hosting_provider, hosting_cost, domain_url
                ) VALUES (?, ?, ?, ?, ?)
                ON CONFLICT(schedule_id) DO UPDATE SET
                    with_hosting = excluded.with_hosting,
                    hosting_provider = excluded.hosting_provider,
                    hosting_cost = excluded.hosting_cost,
                    domain_url = excluded.domain_url
                "#,
            )
            .bind(id)
            .bind(if input.with_hosting { 1 } else { 0 })
            .bind(&input.hosting_provider)
            .bind(fmt_dec(input.hosting_cost))
            .bind(&input.domain_url)
            .execute(&self.pool)
            .await?;
        }

        if let Some(items) = &input.items {
            sqlx::query("DELETE FROM recurring_schedule_items WHERE schedule_id = ?")
                .bind(id)
                .execute(&self.pool)
                .await?;
            for (idx, item) in items.iter().enumerate() {
                let clean_code = item
                    .item_code
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                sqlx::query(
                    r#"
                    INSERT INTO recurring_schedule_items (
                        schedule_id, sort_order, item_code, description, quantity, unit, unit_price
                    ) VALUES (?, ?, ?, ?, ?, ?, ?)
                    "#,
                )
                .bind(id)
                .bind(idx as i64 + 1)
                .bind(clean_code)
                .bind(&item.description)
                .bind(fmt_dec(item.quantity))
                .bind(&item.unit)
                .bind(fmt_dec(item.unit_price))
                .execute(&self.pool)
                .await?;
            }
        }

        let sched = self.fetch_schedule_by_id(id).await?;
        self.record_log(
            actor,
            "UPDATE_RECURRING_SCHEDULE",
            "recurring_schedules",
            Some(id),
            Some(serde_json::to_string(&sched).unwrap_or_default()),
        )
        .await?;
        Ok(sched)
    }

    async fn delete_schedule(&self, id: i64, actor: ActorSource) -> CrmResult<()> {
        sqlx::query("DELETE FROM recurring_schedules WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        self.record_log(
            actor,
            "DELETE_RECURRING_SCHEDULE",
            "recurring_schedules",
            Some(id),
            None,
        )
        .await?;
        Ok(())
    }

    async fn get_dashboard_summary(&self, as_of_date: &str) -> CrmResult<DashboardSummary> {
        let custom_ext =
            crate::custom_extensions::load_custom_extensions(self.config.database_path.as_deref());
        let fy_month = custom_ext.fiscal_year_start_month.clamp(1, 12);
        let docs = self.list_documents(None, false).await?;
        let schedules = self.list_schedules(true).await?;
        let current_year = as_of_date.get(0..4).unwrap_or("2026");
        let parsed_as_of = chrono::NaiveDate::parse_from_str(as_of_date, "%Y-%m-%d")
            .unwrap_or_else(|_| chrono::Local::now().date_naive());
        let fy_start_year = if parsed_as_of.month() >= fy_month {
            parsed_as_of.year()
        } else {
            parsed_as_of.year() - 1
        };
        let fy_start_date = format!("{:04}-{:02}-01", fy_start_year, fy_month);

        let mut outstanding_ar = Decimal::ZERO;
        let mut ytd_invoiced = Decimal::ZERO;
        let mut fy_invoiced = Decimal::ZERO;
        let mut open_quotes_value = Decimal::ZERO;
        let mut overdue_invoices = Vec::new();

        for doc in &docs {
            if doc.doc_type == "Invoice" && doc.status != "Void" && doc.status != "Superseded" {
                let unpaid = (doc.total_amount - doc.paid_amount).max(Decimal::ZERO);
                if doc.status != "Paid" && unpaid > Decimal::ZERO {
                    outstanding_ar += unpaid;
                    let is_due_past = doc
                        .due_date
                        .as_deref()
                        .map(|d| d < as_of_date)
                        .unwrap_or(false);
                    if doc.status == "Overdue" || is_due_past {
                        overdue_invoices.push(doc.clone());
                    }
                }
                if doc.issue_date.starts_with(current_year) {
                    ytd_invoiced += doc.total_amount;
                }
                if doc.issue_date.as_str() >= fy_start_date.as_str()
                    && doc.issue_date.as_str() <= as_of_date
                {
                    fy_invoiced += doc.total_amount;
                }
            } else if doc.doc_type == "Quotation"
                && doc.is_latest_revision
                && (doc.status == "Draft" || doc.status == "Sent")
                && !doc.currency.eq_ignore_ascii_case("MANDAY")
            {
                open_quotes_value += doc.total_amount;
            }
        }

        let pay_rows = sqlx::query("SELECT payment_date, amount FROM payments")
            .fetch_all(&self.pool)
            .await?;
        let mut ytd_collected = Decimal::ZERO;
        let mut fy_collected = Decimal::ZERO;
        let mut payments_by_month: std::collections::HashMap<String, Decimal> =
            std::collections::HashMap::new();
        for pr in &pay_rows {
            let pdate: String = pr.get("payment_date");
            let pamt = parse_dec(pr.get("amount"));
            if pdate.starts_with(current_year) {
                ytd_collected += pamt;
            }
            if pdate.as_str() >= fy_start_date.as_str() && pdate.as_str() <= as_of_date {
                fy_collected += pamt;
            }
            if let Some(ym) = pdate.get(0..7) {
                *payments_by_month.entry(ym.to_string()).or_insert(Decimal::ZERO) += pamt;
            }
        }

        let prefs = self.get_preferences().await?;
        let primary_cur = prefs.default_currency.trim().to_uppercase();
        let oi_rows = sqlx::query(
            "SELECT income_date, original_currency, net_original_amount, settlement_currency, net_settled_amount FROM other_income",
        )
        .fetch_all(&self.pool)
        .await?;
        for orow in &oi_rows {
            let odate: String = orow.get("income_date");
            let settle_cur: String = orow.get("settlement_currency");
            let orig_cur: String = orow.get("original_currency");
            let Some(oamt) = Self::resolve_other_income_primary_amount(
                &primary_cur,
                &orig_cur,
                parse_dec(orow.get("net_original_amount")),
                &settle_cur,
                parse_dec(orow.get("net_settled_amount")),
            ) else {
                continue;
            };
            if odate.starts_with(current_year) {
                ytd_collected += oamt;
            }
            if odate.as_str() >= fy_start_date.as_str() && odate.as_str() <= as_of_date {
                fy_collected += oamt;
            }
            if let Some(ym) = odate.get(0..7) {
                *payments_by_month.entry(ym.to_string()).or_insert(Decimal::ZERO) += oamt;
            }
        }

        let mut mrr = Decimal::ZERO;
        let mut due_schedules = Vec::new();
        let mut upcoming_renewals = Vec::new();
        let cutoff_60 = chrono::NaiveDate::parse_from_str(as_of_date, "%Y-%m-%d")
            .map(|d| (d + chrono::Duration::days(60)).format("%Y-%m-%d").to_string())
            .unwrap_or_else(|_| as_of_date.to_string());

        for s in &schedules {
            let monthly_eq = match s.frequency.as_str() {
                "Monthly" => s.amount,
                "Yearly" => (s.amount / Decimal::from(12)).round_dp(2),
                "2-Year" | "TwoYears" => (s.amount / Decimal::from(24)).round_dp(2),
                _ => s.amount,
            };
            mrr += monthly_eq;
            if s.next_billing_date.as_str() <= as_of_date {
                due_schedules.push(s.clone());
            } else if s.next_billing_date <= cutoff_60 {
                upcoming_renewals.push(s.clone());
            }
        }

        let low_rows = sqlx::query(
            r#"
            SELECT c.id, c.customer_no, c.company_name
            FROM clients c
            WHERE EXISTS (SELECT 1 FROM manday_packages mp WHERE mp.client_id = c.id)
            ORDER BY c.id ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await?;
        let mut low_manday_clients = Vec::new();
        let threshold = Decimal::from(2);
        for lr in low_rows {
            let cid: i64 = lr.get("id");
            let summary = self.get_client_summary(cid).await?;
            if summary.remaining_balance <= threshold {
                low_manday_clients.push(LowMandayClientAlert {
                    client_id: cid,
                    customer_no: lr.get("customer_no"),
                    company_name: lr.get("company_name"),
                    remaining_balance: summary.remaining_balance,
                });
            }
        }

        // 12-month cashflow series ending at as_of_date's month
        let mut invoiced_by_month: std::collections::HashMap<String, Decimal> =
            std::collections::HashMap::new();
        for doc in &docs {
            if doc.doc_type == "Invoice" && doc.status != "Void" && doc.status != "Superseded" {
                if let Some(ym) = doc.issue_date.get(0..7) {
                    *invoiced_by_month.entry(ym.to_string()).or_insert(Decimal::ZERO) +=
                        doc.total_amount;
                }
            }
        }

        let end_date = chrono::NaiveDate::parse_from_str(as_of_date, "%Y-%m-%d")
            .unwrap_or_else(|_| chrono::Local::now().date_naive());
        let end_month_first =
            chrono::NaiveDate::from_ymd_opt(end_date.year(), end_date.month(), 1)
                .unwrap_or(end_date);
        let mut cashflow_series = Vec::with_capacity(12);
        for offset in (0..12u32).rev() {
            let mdate = end_month_first
                .checked_sub_months(chrono::Months::new(offset))
                .unwrap_or(end_month_first);
            let ym = mdate.format("%Y-%m").to_string();
            let label = mdate.format("%b").to_string();
            cashflow_series.push(CashflowPoint {
                label,
                invoiced: invoiced_by_month.get(&ym).copied().unwrap_or(Decimal::ZERO),
                received: payments_by_month.get(&ym).copied().unwrap_or(Decimal::ZERO),
            });
        }

        // Compute native unbilled backlog from Accepted latest-revision Quotations
        // that have a target_completion_date set
        // (Quotation Total minus sum of linked non-Void/non-Superseded Invoices)
        let mut unbilled_ar_items: Vec<UnbilledArItem> = Vec::new();
        let all_clients = self
            .list_clients(ClientFilter {
                search: None,
                status: None,
                only_visible: None,
            })
            .await
            .unwrap_or_default();
        let client_lookup: std::collections::HashMap<i64, Client> =
            all_clients.into_iter().map(|c| (c.id, c)).collect();

        for q in docs.iter().filter(|d| {
            d.doc_type == "Quotation"
                && d.is_latest_revision
                && d.status == "Accepted"
                && d.target_completion_date
                    .as_deref()
                    .map(str::trim)
                    .is_some_and(|s| !s.is_empty())
        }) {
            let linked_invoiced: Decimal = docs
                .iter()
                .filter(|inv| {
                    inv.doc_type == "Invoice"
                        && inv.parent_id == Some(q.id)
                        && !matches!(inv.status.as_str(), "Void" | "Superseded")
                })
                .map(|inv| inv.total_amount)
                .sum();
            let remaining = (q.total_amount - linked_invoiced).round_dp(2);
            if remaining > Decimal::ZERO {
                let cl = client_lookup.get(&q.client_id);
                let title = q
                    .reference
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_string())
                    .or_else(|| q.items.first().map(|it| it.description.clone()))
                    .unwrap_or_else(|| q.doc_number.clone());
                unbilled_ar_items.push(UnbilledArItem {
                    client_id: q.client_id,
                    customer_no: cl.and_then(|c| c.customer_no.clone()),
                    company_name: cl
                        .map(|c| c.company_name.clone())
                        .unwrap_or_else(|| format!("Client #{}", q.client_id)),
                    title,
                    reference: q.doc_number.clone(),
                    amount: remaining,
                    target_completion_date: q.target_completion_date.clone(),
                });
            }
        }

        for item in &unbilled_ar_items {
            outstanding_ar += item.amount;
        }

        let recent_documents = docs.into_iter().take(10).collect();

        Ok(DashboardSummary {
            as_of_date: as_of_date.to_string(),
            outstanding_ar: outstanding_ar.round_dp(2),
            mrr: mrr.round_dp(2),
            ytd_invoiced: ytd_invoiced.round_dp(2),
            ytd_collected: ytd_collected.round_dp(2),
            fy_start_date,
            fy_invoiced: fy_invoiced.round_dp(2),
            fy_collected: fy_collected.round_dp(2),
            open_quotes_value: open_quotes_value.round_dp(2),
            due_schedules,
            upcoming_renewals,
            low_manday_clients,
            overdue_invoices,
            unbilled_ar_items,
            recent_documents,
            cashflow_series,
        })
    }
}

fn advance_billing_date(date_str: &str, frequency: &str, billing_day: i64) -> CrmResult<String> {
    let base = chrono::NaiveDate::parse_from_str(date_str, "%Y-%m-%d").map_err(|e| {
        CrmError::Validation(format!("Invalid next_billing_date '{}': {}", date_str, e))
    })?;
    let months = match frequency {
        "Monthly" => 1,
        "Yearly" => 12,
        "2-Year" => 24,
        other => {
            return Err(CrmError::Validation(format!(
                "Unsupported recurring frequency '{}'",
                other
            )));
        }
    };
    let advanced = base
        .checked_add_months(chrono::Months::new(months))
        .ok_or_else(|| CrmError::Validation("Date overflow advancing billing date".to_string()))?;
    let target_day = billing_day.clamp(1, 28) as u32;
    let clamped = chrono::NaiveDate::from_ymd_opt(advanced.year(), advanced.month(), target_day)
        .unwrap_or(advanced);
    Ok(clamped.format("%Y-%m-%d").to_string())
}

impl SqliteDal {
    async fn fetch_schedule_by_id(&self, id: i64) -> CrmResult<RecurringSchedule> {
        #[cfg(feature = "it-pack")]
        let sql = r#"
            SELECT s.id, s.client_id, s.title, s.frequency, s.billing_day, s.advance_notice_days,
                   s.next_billing_date, s.next_bill_year, s.amount, s.year_amount, s.is_active,
                   s.status, s.external_source, s.external_id, s.hide_qty_price, s.project_name, s.billing_month_offset,
                   COALESCE(h.with_hosting, 0) AS it_with_hosting,
                   h.hosting_provider AS it_hosting_provider,
                   COALESCE(h.hosting_cost, '0.00') AS it_hosting_cost,
                   h.domain_url AS it_domain_url,
                   h.ssl_expiry_date AS it_ssl_expiry_date,
                   h.domain_expiry_date AS it_domain_expiry_date
            FROM recurring_schedules s
            LEFT JOIN it_recurring_hosting h ON h.schedule_id = s.id
            WHERE s.id = ?
        "#;
        #[cfg(not(feature = "it-pack"))]
        let sql = r#"
            SELECT s.id, s.client_id, s.title, s.frequency, s.billing_day, s.advance_notice_days,
                   s.next_billing_date, s.next_bill_year, s.amount, s.year_amount, s.is_active,
                   s.status, s.external_source, s.external_id, s.hide_qty_price, s.project_name, s.billing_month_offset
            FROM recurring_schedules s
            WHERE s.id = ?
        "#;
        let row = sqlx::query(sql)
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| CrmError::Validation(format!("Recurring schedule {} not found", id)))?;
        Ok(Self::map_schedule_row(&row))
    }

    async fn fetch_all_schedules(&self) -> CrmResult<Vec<RecurringSchedule>> {
        #[cfg(feature = "it-pack")]
        let sql = r#"
            SELECT s.id, s.client_id, s.title, s.frequency, s.billing_day, s.advance_notice_days,
                   s.next_billing_date, s.next_bill_year, s.amount, s.year_amount, s.is_active,
                   s.status, s.external_source, s.external_id, s.hide_qty_price, s.project_name, s.billing_month_offset,
                   COALESCE(h.with_hosting, 0) AS it_with_hosting,
                   h.hosting_provider AS it_hosting_provider,
                   COALESCE(h.hosting_cost, '0.00') AS it_hosting_cost,
                   h.domain_url AS it_domain_url,
                   h.ssl_expiry_date AS it_ssl_expiry_date,
                   h.domain_expiry_date AS it_domain_expiry_date
            FROM recurring_schedules s
            LEFT JOIN it_recurring_hosting h ON h.schedule_id = s.id
            ORDER BY s.next_billing_date ASC, s.id ASC
        "#;
        #[cfg(not(feature = "it-pack"))]
        let sql = r#"
            SELECT s.id, s.client_id, s.title, s.frequency, s.billing_day, s.advance_notice_days,
                   s.next_billing_date, s.next_bill_year, s.amount, s.year_amount, s.is_active,
                   s.status, s.external_source, s.external_id, s.hide_qty_price, s.project_name, s.billing_month_offset
            FROM recurring_schedules s
            ORDER BY s.next_billing_date ASC, s.id ASC
        "#;
        let rows = sqlx::query(sql).fetch_all(&self.pool).await?;
        Ok(rows.iter().map(Self::map_schedule_row).collect())
    }

    fn map_schedule_row(row: &sqlx::sqlite::SqliteRow) -> RecurringSchedule {
        let hosting_cost = row
            .try_get::<String, _>("it_hosting_cost")
            .ok()
            .map(|s| parse_dec(&s))
            .unwrap_or(Decimal::ZERO);
        let amount = parse_dec(row.get("amount"));
        let year_amount = parse_dec(row.get("year_amount"));
        let annual_rev = if year_amount > Decimal::ZERO { year_amount } else { amount };
        RecurringSchedule {
            id: row.get("id"),
            client_id: row.get("client_id"),
            title: row.get("title"),
            frequency: row.get("frequency"),
            billing_day: row.get("billing_day"),
            advance_notice_days: row.get("advance_notice_days"),
            next_billing_date: row.get("next_billing_date"),
            next_bill_year: row.get("next_bill_year"),
            with_hosting: row.try_get::<i64, _>("it_with_hosting").unwrap_or(0) != 0,
            hosting_provider: row.try_get("it_hosting_provider").ok().flatten(),
            hosting_cost,
            amount,
            year_amount,
            net_margin: (annual_rev - hosting_cost).round_dp(2),
            is_active: row.get::<i64, _>("is_active") != 0,
            status: {
                let active = row.get::<i64, _>("is_active") != 0;
                row.try_get::<String, _>("status")
                    .ok()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| if active { "Active".to_string() } else { "Void".to_string() })
            },
            domain_url: row.try_get("it_domain_url").ok().flatten(),
            ssl_expiry_date: row.try_get("it_ssl_expiry_date").ok().flatten(),
            domain_expiry_date: row.try_get("it_domain_expiry_date").ok().flatten(),
            external_source: row.get("external_source"),
            external_id: row.get("external_id"),
            hide_qty_price: row.try_get::<i64, _>("hide_qty_price").unwrap_or(0) != 0,
            project_name: row.try_get("project_name").ok().flatten(),
            billing_month_offset: row.try_get::<i64, _>("billing_month_offset").unwrap_or(0),
        }
    }
}

#[async_trait]
impl TemplateRepository for SqliteDal {
    async fn ensure_default_templates(&self) -> CrmResult<Vec<DocumentTemplate>> {
        let templates_dir = self.config.templates_dir();
        std::fs::create_dir_all(&templates_dir)?;

        let bundled: [(&str, &str, &str, &str, bool, &[u8]); 6] = [
            (
                "EC Official Invoice Template (EN)",
                "Invoice",
                "en",
                "Invoice.dotx",
                true,
                include_bytes!("../../../assets/templates/Invoice.dotx"),
            ),
            (
                "EC Official Quotation Template (EN)",
                "Quotation",
                "en",
                "Quotation.dotx",
                true,
                include_bytes!("../../../assets/templates/Quotation.dotx"),
            ),
            (
                "EC Official Receipt Template (EN)",
                "Receipt",
                "en",
                "Receipt.dotx",
                true,
                include_bytes!("../../../assets/templates/Receipt.dotx"),
            ),
            (
                "EC Starter Invoice Template (TC/EN Bilingual)",
                "Invoice",
                "zh-HK",
                "Starter_Invoice_TC.docx",
                false,
                include_bytes!("../../../assets/templates/Starter_Invoice_TC.docx"),
            ),
            (
                "EC Starter Quotation Template (TC/EN Bilingual)",
                "Quotation",
                "zh-HK",
                "Starter_Quotation_TC.docx",
                false,
                include_bytes!("../../../assets/templates/Starter_Quotation_TC.docx"),
            ),
            (
                "EC Starter Receipt Template (TC/EN Bilingual)",
                "Receipt",
                "zh-HK",
                "Starter_Receipt_TC.docx",
                false,
                include_bytes!("../../../assets/templates/Starter_Receipt_TC.docx"),
            ),
        ];

        for (name, doc_type, lang, file_name, is_default, bytes) in bundled {
            let dest_path = templates_dir.join(file_name);
            let should_write = !dest_path.exists()
                || (file_name.starts_with("Starter_")
                    && std::fs::metadata(&dest_path).map(|m| m.len()).ok()
                        != Some(bytes.len() as u64));
            if should_write {
                std::fs::write(&dest_path, bytes)?;
            }

            let existing: Option<(i64,)> =
                sqlx::query_as("SELECT id FROM document_templates WHERE file_name = ?")
                    .bind(file_name)
                    .fetch_optional(&self.pool)
                    .await?;

            if let Some((existing_id,)) = existing {
                if dest_path.exists() {
                    sqlx::query("UPDATE document_templates SET file_path = ? WHERE id = ?")
                        .bind(dest_path.to_string_lossy().to_string())
                        .bind(existing_id)
                        .execute(&self.pool)
                        .await?;
                }
            } else {
                sqlx::query(
                    r#"
                    INSERT INTO document_templates (
                        template_name, doc_type, language, file_name, file_path, is_default
                    ) VALUES (?, ?, ?, ?, ?, ?)
                    "#,
                )
                .bind(name)
                .bind(doc_type)
                .bind(lang)
                .bind(file_name)
                .bind(dest_path.to_string_lossy().to_string())
                .bind(if is_default { 1 } else { 0 })
                .execute(&self.pool)
                .await?;
            }
        }

        let rows = sqlx::query("SELECT * FROM document_templates ORDER BY id ASC")
            .fetch_all(&self.pool)
            .await?;

        let mut list = Vec::with_capacity(rows.len());
        for row in rows {
            let file_path: String = row.get("file_path");
            let placeholders = DocxTemplateEngine::inspect_placeholders(&file_path)
                .unwrap_or_default();
            list.push(DocumentTemplate {
                id: row.get("id"),
                template_name: row.get("template_name"),
                doc_type: row.get("doc_type"),
                language: row.get("language"),
                file_name: row.get("file_name"),
                file_path,
                is_default: row.get::<i64, _>("is_default") != 0,
                placeholders,
            });
        }
        Ok(list)
    }

    async fn list_templates(&self) -> CrmResult<Vec<DocumentTemplate>> {
        self.ensure_default_templates().await
    }

    async fn compile_document_files(
        &self,
        document_id: i64,
        template_id: Option<i64>,
        actor: ActorSource,
    ) -> CrmResult<CompiledDocumentArtifact> {
        let templates = self.ensure_default_templates().await?;
        let doc = self.get_document(document_id).await?;
        let client = self.get_client(doc.client_id).await?;
        let company = self.get_company_profile().await?;

        let selected_template = if let Some(tid) = template_id {
            templates
                .into_iter()
                .find(|t| t.id == tid)
                .ok_or_else(|| CrmError::Validation(format!("Template id={} not found", tid)))?
        } else {
            templates
                .into_iter()
                .find(|t| t.doc_type.eq_ignore_ascii_case(&doc.doc_type) && t.is_default)
                .ok_or_else(|| {
                    CrmError::Validation(format!(
                        "No default template configured for doc_type={}",
                        doc.doc_type
                    ))
                })?
        };

        let safe_doc_num = doc
            .doc_number
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
            .collect::<String>();

        let prefs = self.get_preferences().await?;
        let (out_dir, base_filename) = resolve_export_target(
            prefs.export_root_path.as_deref(),
            &prefs.export_file_naming,
            &client,
            &doc.doc_type,
            &safe_doc_num,
            &self.config.documents_dir(),
        );
        std::fs::create_dir_all(&out_dir)?;

        let docx_path = out_dir.join(format!("{}.docx", base_filename));
        let pdf_path = out_dir.join(format!("{}.pdf", base_filename));

        let custom_ext = crate::custom_extensions::load_custom_extensions(self.config.database_path.as_deref());
        DocxTemplateEngine::render_document_with_extensions(
            &selected_template.file_path,
            &docx_path,
            &company,
            &client,
            &doc,
            &prefs.date_format,
            &prefs.amount_decimal_mode,
            &prefs.default_currency,
            Some(&custom_ext),
        )?;

        let converter_tier_used = PdfConverterEngine::compile_to_pdf(
            &self.config.vault_root,
            &docx_path,
            &pdf_path,
            &company,
            &client,
            &doc,
        )?;

        let docx_size_bytes = std::fs::metadata(&docx_path)?.len();
        let pdf_size_bytes = std::fs::metadata(&pdf_path)?.len();

        let docx_str = docx_path.to_string_lossy().to_string();
        let pdf_str = pdf_path.to_string_lossy().to_string();

        sqlx::query("UPDATE documents SET docx_path = ?, pdf_path = ? WHERE id = ?")
            .bind(&docx_str)
            .bind(&pdf_str)
            .bind(doc.id)
            .execute(&self.pool)
            .await?;

        let artifact = CompiledDocumentArtifact {
            ok: true,
            doc_type: doc.doc_type.clone(),
            doc_number: doc.doc_number.clone(),
            template_name: selected_template.template_name.clone(),
            docx_path: docx_str,
            docx_size_bytes,
            pdf_path: pdf_str,
            pdf_size_bytes,
            converter_tier_used,
            placeholders_replaced: selected_template.placeholders,
        };

        self.record_log(
            actor,
            "COMPILE_DOCUMENT_ARTIFACT",
            "documents",
            Some(doc.id),
            Some(serde_json::to_string(&artifact).unwrap_or_default()),
        )
        .await?;

        Ok(artifact)
    }

    async fn test_generate_sample_document(
        &self,
        doc_type: &str,
        actor: ActorSource,
    ) -> CrmResult<CompiledDocumentArtifact> {
        let normalized_type = match doc_type.trim().to_lowercase().as_str() {
            "quotation" | "quote" => "Quotation",
            "receipt" => "Receipt",
            _ => "Invoice",
        };

        let templates = self.ensure_default_templates().await?;
        let selected_template = templates
            .into_iter()
            .find(|t| t.doc_type.eq_ignore_ascii_case(normalized_type) && t.is_default)
            .ok_or_else(|| {
                CrmError::Validation(format!(
                    "No default template configured for doc_type={}",
                    normalized_type
                ))
            })?;

        let company = self.get_company_profile().await?;
        let prefs = self.get_preferences().await?;
        let today = Utc::now().date_naive();
        let issue_date = today.format("%Y-%m-%d").to_string();
        let due_date = (today + chrono::Days::new(30)).format("%Y-%m-%d").to_string();
        let pattern = match normalized_type {
            "Quotation" => &prefs.quote_pattern,
            "Receipt" => &prefs.receipt_pattern,
            _ => &prefs.invoice_pattern,
        };
        let preview_doc_number = NumberingPatternEngine::format_pattern(pattern, today, 1)?;

        let sample_client = Client {
            id: 0,
            customer_no: Some("SAMPLE-001".to_string()),
            customer_code: Some("SAMPLE-001".to_string()),
            company_name: "Sample Enterprise Holdings Ltd".to_string(),
            contact_person: Some("Alex Chan".to_string()),
            email: Some("billing@sample-enterprise.example.com".to_string()),
            phone: Some("+852 2000 0100".to_string()),
            billing_address: Some("Suite 2401, 100 Example Avenue, Central".to_string()),
            is_visible: true,
            status: "Active".to_string(),
            notes: None,
            projects: vec![],
            case_pattern: None,
            payment_term: Some("Net 30".to_string()),
            external_source: None,
            external_id: None,
        };

        let sample_doc = Document {
            id: 0,
            client_id: 0,
            doc_type: normalized_type.to_string(),
            doc_number: preview_doc_number.clone(),
            base_number: preview_doc_number.clone(),
            variant_tag: String::new(),
            revision_parent_id: None,
            is_latest_revision: true,
            reference: Some("REF-2026-SLA".to_string()),
            parent_id: None,
            issue_date,
            due_date: Some(due_date),
            currency: prefs.default_currency.clone(),
            subtotal: Decimal::from(40500),
            discount_amount: Decimal::from(500),
            total_amount: Decimal::from(40000),
            paid_amount: Decimal::ZERO,
            status: "Draft".to_string(),
            terms_conditions: Some("Payment due within 30 days.".to_string()),
            notes: Some("Generated via Template Verification preview (in-memory sample).".to_string()),
            docx_path: None,
            pdf_path: None,
            items: vec![
                DocumentItem {
                    id: 1,
                    document_id: 0,
                    sort_order: 0,
                    item_code: None,
                    description: "Annual System Maintenance & Cloud SLA Support (2026)".to_string(),
                    quantity: Decimal::from(1),
                    unit: "yr".to_string(),
                    unit_price: Decimal::from(18000),
                    discount_rate: Decimal::ZERO,
                    line_total: Decimal::from(18000),
                },
                DocumentItem {
                    id: 2,
                    document_id: 0,
                    sort_order: 1,
                    item_code: None,
                    description: "Prepaid Man-Day Service Package (5 Man-Days)".to_string(),
                    quantity: Decimal::from(5),
                    unit: "days".to_string(),
                    unit_price: Decimal::from(4500),
                    discount_rate: Decimal::ZERO,
                    line_total: Decimal::from(22500),
                },
            ],
            appendix_title: None,
            appendix_image_data: None,
            hide_qty_price: false,
            target_completion_date: None,
            is_locked: false,
            manday_table_mode: false,
            discount_label: None,
            prepared_for: None,
            prepared_by: None,
            recurring_schedule_id: None,
            settled_by_mandays: false,
        };

        let staging_dir = self.config.staging_dir();
        std::fs::create_dir_all(&staging_dir)?;
        let safe_doc_num = preview_doc_number
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
            .collect::<String>();
        let base_filename = format!("Sample_{}_{}", normalized_type, safe_doc_num);
        let docx_path = staging_dir.join(format!("{}.docx", base_filename));
        let pdf_path = staging_dir.join(format!("{}.pdf", base_filename));

        let custom_ext =
            crate::custom_extensions::load_custom_extensions(self.config.database_path.as_deref());
        DocxTemplateEngine::render_document_with_extensions(
            &selected_template.file_path,
            &docx_path,
            &company,
            &sample_client,
            &sample_doc,
            &prefs.date_format,
            &prefs.amount_decimal_mode,
            &prefs.default_currency,
            Some(&custom_ext),
        )?;

        let converter_tier_used = PdfConverterEngine::compile_to_pdf(
            &self.config.vault_root,
            &docx_path,
            &pdf_path,
            &company,
            &sample_client,
            &sample_doc,
        )?;

        let docx_size_bytes = std::fs::metadata(&docx_path)?.len();
        let pdf_size_bytes = std::fs::metadata(&pdf_path)?.len();
        let artifact = CompiledDocumentArtifact {
            ok: true,
            doc_type: normalized_type.to_string(),
            doc_number: preview_doc_number,
            template_name: selected_template.template_name,
            docx_path: docx_path.to_string_lossy().to_string(),
            docx_size_bytes,
            pdf_path: pdf_path.to_string_lossy().to_string(),
            pdf_size_bytes,
            converter_tier_used,
            placeholders_replaced: selected_template.placeholders,
        };

        self.record_log(
            actor,
            "TEST_GENERATE_SAMPLE_DOCUMENT",
            "document_templates",
            Some(selected_template.id),
            Some(serde_json::to_string(&artifact).unwrap_or_default()),
        )
        .await?;

        Ok(artifact)
    }

    async fn upload_template(
        &self,
        input: UploadTemplateInput,
        actor: ActorSource,
    ) -> CrmResult<DocumentTemplate> {
        let lower_name = input.file_name.to_lowercase();
        if !lower_name.ends_with(".docx") && !lower_name.ends_with(".dotx") {
            return Err(CrmError::Validation(
                "Template file must be .docx or .dotx".to_string(),
            ));
        }

        let bytes = decode_base64(&input.content_base64)?;
        let templates_dir = self.config.templates_dir();
        std::fs::create_dir_all(&templates_dir)?;

        let safe_name = input
            .file_name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' { c } else { '_' })
            .collect::<String>();
        let dest_path = templates_dir.join(format!("{}_{}", chrono::Utc::now().timestamp_millis(), safe_name));
        std::fs::write(&dest_path, &bytes)?;

        let stored_file_name = dest_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| safe_name.clone());
        let dest_str = dest_path.to_string_lossy().to_string();
        let res = sqlx::query(
            r#"
            INSERT INTO document_templates (
                template_name, doc_type, language, file_name, file_path, is_default
            ) VALUES (?, ?, ?, ?, ?, 0)
            "#,
        )
        .bind(&input.template_name)
        .bind(&input.doc_type)
        .bind(&input.language)
        .bind(&stored_file_name)
        .bind(&dest_str)
        .execute(&self.pool)
        .await?;

        let id = res.last_insert_rowid();
        let placeholders = DocxTemplateEngine::inspect_placeholders(&dest_path).unwrap_or_default();

        self.record_log(
            actor,
            "UPLOAD_TEMPLATE",
            "document_templates",
            Some(id),
            Some(format!("{{\"template_name\":\"{}\",\"doc_type\":\"{}\"}}", input.template_name, input.doc_type)),
        )
        .await?;

        Ok(DocumentTemplate {
            id,
            template_name: input.template_name,
            doc_type: input.doc_type,
            language: input.language,
            file_name: dest_path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or(safe_name),
            file_path: dest_str,
            is_default: false,
            placeholders,
        })
    }

    async fn set_default_template(
        &self,
        template_id: i64,
        actor: ActorSource,
    ) -> CrmResult<DocumentTemplate> {
        let row = sqlx::query("SELECT * FROM document_templates WHERE id = ?")
            .bind(template_id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| CrmError::DocumentNotFound(template_id.to_string()))?;

        let doc_type: String = row.get("doc_type");
        sqlx::query("UPDATE document_templates SET is_default = 0 WHERE doc_type = ?")
            .bind(&doc_type)
            .execute(&self.pool)
            .await?;
        sqlx::query("UPDATE document_templates SET is_default = 1 WHERE id = ?")
            .bind(template_id)
            .execute(&self.pool)
            .await?;

        self.record_log(
            actor,
            "SET_DEFAULT_TEMPLATE",
            "document_templates",
            Some(template_id),
            Some(format!("{{\"doc_type\":\"{}\"}}", doc_type)),
        )
        .await?;

        let templates = self.list_templates().await?;
        templates
            .into_iter()
            .find(|t| t.id == template_id)
            .ok_or_else(|| CrmError::DocumentNotFound(template_id.to_string()))
    }
}

impl SqliteDal {
    pub async fn preview_template(&self, template_id: i64) -> CrmResult<CompiledDocumentArtifact> {
        let templates = self.ensure_default_templates().await?;
        let selected_template = templates
            .into_iter()
            .find(|t| t.id == template_id)
            .ok_or_else(|| CrmError::Validation(format!("Template id={} not found", template_id)))?;

        let is_tc = selected_template.language.to_lowercase().starts_with("zh")
            || selected_template.file_name.contains("_TC");

        let company = self.get_company_profile().await?;
        let prefs = self.get_preferences().await?;
        let sample_client = Client {
            id: 0,
            customer_no: Some("001".to_string()),
            customer_code: Some("SEHL".to_string()),
            company_name: if is_tc {
                "示範企業控股有限公司 Sample Enterprise Holdings Ltd".to_string()
            } else {
                "Sample Enterprise Holdings Ltd".to_string()
            },
            contact_person: Some(if is_tc {
                "陳大衛 David Chan".to_string()
            } else {
                "David Chan".to_string()
            }),
            email: Some("billing@sample-enterprise.example.com".to_string()),
            phone: Some("+1 (555) 010-8800".to_string()),
            billing_address: Some(if is_tc {
                "創新大道 100 號企業中心 2401 室 (Suite 2401, Enterprise Center, 100 Innovation Way)".to_string()
            } else {
                "Suite 2401, Enterprise Center, 100 Innovation Way".to_string()
            }),
            is_visible: true,
            status: "Active".to_string(),
            notes: None,
            projects: Vec::new(),
            case_pattern: None,
            payment_term: None,
            external_source: None,
            external_id: None,
        };

        let sample_doc_no = match selected_template.doc_type.as_str() {
            "Quotation" => "Q#2026-PREVIEW",
            "Receipt" => "REC#2026-PREVIEW",
            _ => "INV#2026-PREVIEW",
        };
        let issue_date = Utc::now().date_naive().format("%Y-%m-%d").to_string();
        let due_date = (Utc::now().date_naive() + chrono::Days::new(30))
            .format("%Y-%m-%d")
            .to_string();

        let sample_doc = Document {
            id: 0,
            client_id: 0,
            doc_type: selected_template.doc_type.clone(),
            doc_number: sample_doc_no.to_string(),
            base_number: sample_doc_no.to_string(),
            variant_tag: String::new(),
            revision_parent_id: None,
            is_latest_revision: true,
            reference: Some("REF-2026-SLA".to_string()),
            parent_id: None,
            issue_date,
            due_date: Some(due_date),
            currency: prefs.default_currency.clone(),
            subtotal: Decimal::from(40500),
            discount_amount: Decimal::from(500),
            total_amount: Decimal::from(40000),
            paid_amount: Decimal::ZERO,
            status: "Draft".to_string(),
            terms_conditions: Some(if is_tc {
                format!("請於簽發日起 30 天內付款。支票抬頭請寫「{}」。", company.company_name_tc)
            } else {
                format!("Payment due within 30 days. Cheques payable to {}.", company.company_name_en)
            }),
            notes: Some(if is_tc {
                "此為中英雙語範本預覽樣本 (Bilingual TC/EN Template Preview)。".to_string()
            } else {
                "Sample template preview generated by EC Local CRM.".to_string()
            }),
            docx_path: None,
            pdf_path: None,
            items: vec![
                DocumentItem {
                    id: 1,
                    document_id: 0,
                    sort_order: 0,
                    item_code: None,
                    description: if is_tc {
                        "2026 年度系統維護及雲端 SLA 支援服務 (Annual System Maintenance & Cloud SLA)".to_string()
                    } else {
                        "Annual System Maintenance & Cloud SLA Support (2026)".to_string()
                    },
                    quantity: Decimal::from(1),
                    unit: "yr".to_string(),
                    unit_price: Decimal::from(18000),
                    discount_rate: Decimal::ZERO,
                    line_total: Decimal::from(18000),
                },
                DocumentItem {
                    id: 2,
                    document_id: 0,
                    sort_order: 1,
                    item_code: None,
                    description: if is_tc {
                        "預付技術支援人日套票 (5 人日 Prepaid Man-Day Service Package)".to_string()
                    } else {
                        "Prepaid Man-Day Service Package (5 Man-Days)".to_string()
                    },
                    quantity: Decimal::from(5),
                    unit: "days".to_string(),
                    unit_price: Decimal::from(4500),
                    discount_rate: Decimal::ZERO,
                    line_total: Decimal::from(22500),
                },
            ],
            appendix_title: None,
            appendix_image_data: None,
            hide_qty_price: false,
            target_completion_date: None,
            is_locked: false,
            manday_table_mode: false,
            discount_label: None,
            prepared_for: None,
            prepared_by: None,
            recurring_schedule_id: None,
            settled_by_mandays: false,
        };

        let out_dir = self.config.vault_root.join("previews");
        std::fs::create_dir_all(&out_dir)?;

        let docx_path = out_dir.join(format!("Template_{}_Preview.docx", selected_template.id));
        let pdf_path = out_dir.join(format!("Template_{}_Preview.pdf", selected_template.id));

        let prefs = self.get_preferences().await?;
        let custom_ext = crate::custom_extensions::load_custom_extensions(self.config.database_path.as_deref());
        DocxTemplateEngine::render_document_with_extensions(
            &selected_template.file_path,
            &docx_path,
            &company,
            &sample_client,
            &sample_doc,
            &prefs.date_format,
            &prefs.amount_decimal_mode,
            &prefs.default_currency,
            Some(&custom_ext),
        )?;

        let converter_tier_used = PdfConverterEngine::compile_to_pdf(
            &self.config.vault_root,
            &docx_path,
            &pdf_path,
            &company,
            &sample_client,
            &sample_doc,
        )?;

        let docx_size_bytes = std::fs::metadata(&docx_path)?.len();
        let pdf_size_bytes = std::fs::metadata(&pdf_path)?.len();

        Ok(CompiledDocumentArtifact {
            ok: true,
            doc_type: selected_template.doc_type,
            doc_number: sample_doc_no.to_string(),
            template_name: selected_template.template_name,
            docx_path: docx_path.to_string_lossy().to_string(),
            docx_size_bytes,
            pdf_path: pdf_path.to_string_lossy().to_string(),
            pdf_size_bytes,
            converter_tier_used,
            placeholders_replaced: selected_template.placeholders,
        })
    }

    pub async fn update_company_profile(
        &self,
        input: UpdateCompanyProfileInput,
        actor: ActorSource,
    ) -> CrmResult<CompanyProfile> {
        let existing = self.get_company_profile().await?;
        let next_logo_path = if input.clear_logo.unwrap_or(false) {
            None
        } else if let Some(ref lp) = input.logo_path {
            let t = lp.trim();
            if t.is_empty() { None } else { Some(t.to_string()) }
        } else {
            existing.logo_path
        };

        sqlx::query(
            r#"
            UPDATE company_profile
            SET company_name_en = ?, company_name_tc = COALESCE(?, company_name_tc),
                br_number = COALESCE(?, br_number),
                address_en = COALESCE(?, address_en), address_tc = COALESCE(?, address_tc),
                phone = COALESCE(?, phone), email = COALESCE(?, email),
                bank_name = COALESCE(?, bank_name), bank_account_no = COALESCE(?, bank_account_no),
                bank_account_name = COALESCE(?, bank_account_name),
                fps_id = COALESCE(?, fps_id),
                payment_instructions_en = COALESCE(?, payment_instructions_en),
                payment_instructions_tc = COALESCE(?, payment_instructions_tc),
                logo_path = ?,
                prepared_by_name = COALESCE(?, prepared_by_name),
                prepared_by_title = COALESCE(?, prepared_by_title),
                prepared_by_phone = COALESCE(?, prepared_by_phone),
                prepared_by_email = COALESCE(?, prepared_by_email)
            WHERE id = 1
            "#,
        )
        .bind(&input.company_name_en)
        .bind(&input.company_name_tc)
        .bind(&input.br_number)
        .bind(&input.address_en)
        .bind(&input.address_tc)
        .bind(&input.phone)
        .bind(&input.email)
        .bind(&input.bank_name)
        .bind(&input.bank_account_no)
        .bind(&input.bank_account_name)
        .bind(&input.fps_id)
        .bind(&input.payment_instructions_en)
        .bind(&input.payment_instructions_tc)
        .bind(&next_logo_path)
        .bind(&input.prepared_by_name)
        .bind(&input.prepared_by_title)
        .bind(&input.prepared_by_phone)
        .bind(&input.prepared_by_email)
        .execute(&self.pool)
        .await?;

        self.record_log(
            actor,
            "UPDATE_COMPANY_PROFILE",
            "company_profile",
            Some(1),
            Some(format!("{{\"company_name_en\":\"{}\"}}", input.company_name_en)),
        )
        .await?;

        self.get_company_profile().await
    }

    pub async fn save_company_logo(
        &self,
        file_name: &str,
        content_base64: &str,
        actor: ActorSource,
    ) -> CrmResult<CompanyProfile> {
        let raw_b64 = content_base64
            .split_once("base64,")
            .map(|(_, b)| b)
            .unwrap_or(content_base64);
        let bytes = DocxTemplateEngine::decode_base64(raw_b64)
            .ok_or_else(|| CrmError::Validation("Invalid base64 image data".into()))?;
        if bytes.is_empty() {
            return Err(CrmError::Validation("Logo image cannot be empty".into()));
        }
        let ext = if file_name.to_ascii_lowercase().ends_with(".jpg")
            || file_name.to_ascii_lowercase().ends_with(".jpeg")
            || content_base64.starts_with("data:image/jpeg")
            || content_base64.starts_with("data:image/jpg")
        {
            "jpg"
        } else {
            "png"
        };
        std::fs::create_dir_all(&self.config.vault_root)?;
        let logo_dest = self.config.vault_root.join(format!("company_logo.{}", ext));
        std::fs::write(&logo_dest, &bytes)?;
        let logo_path_str = logo_dest.to_string_lossy().to_string();

        sqlx::query("UPDATE company_profile SET logo_path = ? WHERE id = 1")
            .bind(&logo_path_str)
            .execute(&self.pool)
            .await?;

        self.record_log(
            actor,
            "UPDATE_COMPANY_LOGO",
            "company_profile",
            Some(1),
            Some(serde_json::json!({ "logo_path": logo_path_str }).to_string()),
        )
        .await?;

        self.get_company_profile().await
    }

    pub async fn create_backup(
        &self,
        prefix: &str,
        keep_last: usize,
        actor: ActorSource,
    ) -> CrmResult<BackupSnapshot> {
        let backups_dir = self.config.backups_dir();
        std::fs::create_dir_all(&backups_dir)?;
        let abs_backups_dir = std::fs::canonicalize(&backups_dir).unwrap_or(backups_dir.clone());
        let abs_dir_clean = abs_backups_dir
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .to_string();

        let stamp = chrono::Local::now().format("%Y%m%d_%H%M%S_%3f").to_string();
        let filename = format!("{}_{}.sqlite", prefix, stamp);
        let target_path = PathBuf::from(&abs_dir_clean).join(&filename);
        if target_path.exists() {
            let _ = std::fs::remove_file(&target_path);
        }

        let target_str = target_path.to_string_lossy().to_string();
        let vacuum_path = target_str.replace('\\', "/").replace('\'', "''");
        let vacuum_sql = format!("VACUUM INTO '{}'", vacuum_path);
        sqlx::raw_sql(sqlx::AssertSqlSafe(vacuum_sql))
            .execute(&self.pool)
            .await?;
        if !target_path.exists() {
            if let Some(db_path) = &self.config.database_path {
                if db_path.exists() {
                    std::fs::copy(db_path, &target_path)?;
                }
            } else {
                // In-memory SQLite (`TestMemory`) snapshot fallback for retention testing
                std::fs::write(&target_path, b"SQLite format 3\0")?;
            }
        }

        // Prune older snapshots matching prefix beyond keep_last
        let mut matching: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&backups_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                let fname = entry.file_name().to_string_lossy().to_string();
                if fname.starts_with(&format!("{}_", prefix)) && fname.ends_with(".sqlite") {
                    let mtime = entry
                        .metadata()
                        .and_then(|m| m.modified())
                        .unwrap_or(SystemTime::UNIX_EPOCH);
                    matching.push((mtime, path));
                }
            }
        }
        matching.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
        if matching.len() > keep_last {
            for (_, old_path) in matching.into_iter().skip(keep_last) {
                let _ = std::fs::remove_file(old_path);
            }
        }

        let meta = std::fs::metadata(&target_path)?;
        self.record_log(
            actor,
            "CREATE_BACKUP",
            "backups",
            None,
            Some(format!("{{\"filename\":\"{}\",\"keep_last\":{}}}", filename, keep_last)),
        )
        .await?;

        Ok(BackupSnapshot {
            filename,
            file_path: target_str,
            size_bytes: meta.len(),
            created_at: chrono::Local::now().to_rfc3339(),
        })
    }

    pub async fn list_backups(&self) -> CrmResult<Vec<BackupSnapshot>> {
        let backups_dir = self.config.backups_dir();
        if !backups_dir.exists() {
            return Ok(Vec::new());
        }
        let mut items: Vec<(std::time::SystemTime, BackupSnapshot)> = Vec::new();
        for entry in std::fs::read_dir(&backups_dir)?.flatten() {
            let path = entry.path();
            let fname = entry.file_name().to_string_lossy().to_string();
            if !fname.ends_with(".sqlite") {
                continue;
            }
            if let Ok(meta) = entry.metadata() {
                let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                let dt: chrono::DateTime<chrono::Local> = mtime.into();
                items.push((
                    mtime,
                    BackupSnapshot {
                        filename: fname,
                        file_path: path.to_string_lossy().to_string(),
                        size_bytes: meta.len(),
                        created_at: dt.to_rfc3339(),
                    },
                ));
            }
        }
        items.sort_by(|a, b| b.0.cmp(&a.0));
        Ok(items.into_iter().map(|(_, s)| s).collect())
    }

    pub async fn is_registered_crm_file_path(
        &self,
        candidate_abs: &std::path::Path,
        raw_path: &str,
    ) -> bool {
        let Ok(cand_abs) = std::fs::canonicalize(candidate_abs) else {
            return false;
        };
        let norm = |p: &std::path::Path| -> String {
            let s = p.to_string_lossy().replace('/', "\\");
            s.strip_prefix(r"\\?\")
                .unwrap_or(&s)
                .to_ascii_lowercase()
        };
        let cand_key = norm(&cand_abs);
        let raw_key = raw_path
            .trim()
            .replace('/', "\\")
            .trim_start_matches(r"\\?\")
            .to_ascii_lowercase();

        // Fast exact / case-insensitive SQL match before falling back to per-row canonicalization.
        let fast_match: Option<i64> = sqlx::query_scalar(
            r#"
            SELECT 1 FROM (
                SELECT docx_path AS p FROM documents WHERE docx_path IS NOT NULL
                UNION ALL SELECT pdf_path AS p FROM documents WHERE pdf_path IS NOT NULL
                UNION ALL SELECT file_path AS p FROM document_templates WHERE file_path IS NOT NULL
                UNION ALL SELECT file_path AS p FROM client_attachments WHERE file_path IS NOT NULL
                UNION ALL SELECT file_path AS p FROM support_case_attachments WHERE file_path IS NOT NULL
                UNION ALL SELECT attachment_path AS p FROM other_income WHERE attachment_path IS NOT NULL
            ) reg
            WHERE LOWER(REPLACE(TRIM(reg.p), '/', '\')) IN (?, ?)
            LIMIT 1
            "#,
        )
        .bind(&cand_key)
        .bind(&raw_key)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        if fast_match.is_some() {
            return true;
        }

        let queries = [
            "SELECT docx_path AS p FROM documents WHERE docx_path IS NOT NULL",
            "SELECT pdf_path AS p FROM documents WHERE pdf_path IS NOT NULL",
            "SELECT file_path AS p FROM document_templates WHERE file_path IS NOT NULL",
            "SELECT file_path AS p FROM client_attachments WHERE file_path IS NOT NULL",
            "SELECT file_path AS p FROM support_case_attachments WHERE file_path IS NOT NULL",
            "SELECT attachment_path AS p FROM other_income WHERE attachment_path IS NOT NULL",
        ];
        for sql in queries {
            if let Ok(rows) = sqlx::query_scalar::<_, String>(sql).fetch_all(&self.pool).await {
                for raw in rows {
                    let t = raw.trim();
                    if t.is_empty() {
                        continue;
                    }
                    if let Ok(p_abs) = std::fs::canonicalize(t) {
                        if norm(&p_abs) == cand_key {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }
}

pub(crate) fn decode_base64(input: &str) -> CrmResult<Vec<u8>> {
    let cleaned: String = input.chars().filter(|c| !c.is_whitespace()).collect();
    if cleaned.len() % 4 != 0 {
        return Err(CrmError::Validation("Invalid base64 length".to_string()));
    }
    let mut out = Vec::with_capacity((cleaned.len() / 4) * 3);
    let bytes = cleaned.as_bytes();
    let val = |b: u8| -> CrmResult<u8> {
        match b {
            b'A'..=b'Z' => Ok(b - b'A'),
            b'a'..=b'z' => Ok(b - b'a' + 26),
            b'0'..=b'9' => Ok(b - b'0' + 52),
            b'+' => Ok(62),
            b'/' => Ok(63),
            _ => Err(CrmError::Validation("Invalid base64 character".to_string())),
        }
    };
    for chunk in bytes.chunks(4) {
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        out.push((a << 2) | (b >> 4));
        if chunk[2] != b'=' {
            let c = val(chunk[2])?;
            out.push((b << 4) | (c >> 2));
            if chunk[3] != b'=' {
                let d = val(chunk[3])?;
                out.push((c << 6) | d);
            }
        }
    }
    Ok(out)
}

fn sanitize_path_segment(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            _ => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches('.');
    if trimmed.is_empty() {
        "Client".to_string()
    } else {
        trimmed.to_string()
    }
}

fn strip_trailing_parenthetical_notes(raw: &str) -> String {
    let mut cur = raw.trim();
    while cur.ends_with(')') {
        let mut depth: i32 = 0;
        let mut match_open: Option<usize> = None;
        for (idx, ch) in cur.char_indices().rev() {
            if ch == ')' {
                depth += 1;
            } else if ch == '(' {
                depth -= 1;
                if depth == 0 {
                    match_open = Some(idx);
                    break;
                }
            }
        }
        if let Some(open_idx) = match_open {
            let before = cur[..open_idx].trim_end();
            if before.is_empty() {
                break;
            }
            cur = before;
        } else {
            break;
        }
    }
    cur.to_string()
}

pub(crate) fn resolve_client_folder(root_str: &str, client: &Client) -> (std::path::PathBuf, String) {
    let root = std::path::PathBuf::from(root_str);
    let sanitized_company = sanitize_path_segment(&client.company_name);
    let cust_no = client
        .customer_no
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let mut matched_dir: Option<std::path::PathBuf> = None;
    let mut folder_short_name = sanitized_company.clone();

    if let Ok(entries) = std::fs::read_dir(&root) {
        let dirs: Vec<(String, std::path::PathBuf)> = entries
            .flatten()
            .filter(|e| e.path().is_dir())
            .filter_map(|e| {
                e.file_name()
                    .into_string()
                    .ok()
                    .map(|name| (name, e.path()))
            })
            .collect();

        if let Some(no) = cust_no {
            let prefix = format!("{}.", no).to_ascii_lowercase();
            if let Some((name, path)) = dirs
                .iter()
                .find(|(name, _)| name.to_ascii_lowercase().starts_with(&prefix))
            {
                let rest = name[prefix.len()..].trim();
                if !rest.is_empty() {
                    folder_short_name = rest.to_string();
                }
                matched_dir = Some(path.clone());
            }
        } else {
            let target_base = strip_trailing_parenthetical_notes(&sanitized_company);
            if let Some((name, path)) = dirs
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(&sanitized_company))
            {
                folder_short_name = name.clone();
                matched_dir = Some(path.clone());
            } else if sanitized_company.eq_ignore_ascii_case(&target_base) {
                let base_matches: Vec<&(String, std::path::PathBuf)> = dirs
                    .iter()
                    .filter(|(name, _)| {
                        strip_trailing_parenthetical_notes(name).eq_ignore_ascii_case(&target_base)
                    })
                    .collect();
                if base_matches.len() == 1 {
                    folder_short_name = base_matches[0].0.clone();
                    matched_dir = Some(base_matches[0].1.clone());
                }
            }
        }
    }

    folder_short_name = strip_trailing_parenthetical_notes(&folder_short_name);

    let out_dir = matched_dir.unwrap_or_else(|| {
        if let Some(no) = cust_no {
            root.join(format!("{}.{}", no, sanitized_company))
        } else {
            root.join(&sanitized_company)
        }
    });
    (out_dir, folder_short_name)
}

fn resolve_export_target(
    export_root: Option<&str>,
    file_naming: &str,
    client: &Client,
    doc_type: &str,
    safe_doc_num: &str,
    default_documents_dir: &std::path::Path,
) -> (std::path::PathBuf, String) {
    // Strip leading doc_type prefix (INV_, Q_, REC_) and use '_' between year and running sequence in filenames
    // (e.g., Ref No "INV#2026-0024" -> filename suffix "2026_0024", while preserving variant "-1" in "2019_002d-1")
    let stripped = safe_doc_num
        .trim_start_matches("INV_")
        .trim_start_matches("Q_")
        .trim_start_matches("REC_")
        .trim_start_matches("INV-")
        .trim_start_matches("Q-")
        .trim_start_matches("REC-");
    let file_doc_num = if stripped.len() >= 5
        && stripped[..4].chars().all(|c| c.is_ascii_digit())
        && stripped.as_bytes()[4] == b'-'
    {
        format!("{}_{}", &stripped[..4], &stripped[5..])
    } else {
        stripped.to_string()
    };

    let clean_root = export_root.map(str::trim).filter(|s| !s.is_empty());
    let Some(root_str) = clean_root else {
        let dir = default_documents_dir.join(doc_type.to_lowercase());
        return (dir, safe_doc_num.to_string());
    };

    let (out_dir, folder_short_name) = resolve_client_folder(root_str, client);
    let cust_no = client
        .customer_no
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let base_filename = if file_naming.eq_ignore_ascii_case("clean") {
        format!("{}_{}", doc_type, file_doc_num)
    } else if let Some(no) = cust_no {
        let safe_short = sanitize_path_segment(&folder_short_name);
        format!("{}_#{}-{}_{}", doc_type, no, safe_short, file_doc_num)
    } else {
        let safe_short = sanitize_path_segment(&folder_short_name);
        format!("{}_{}_{}", doc_type, safe_short, file_doc_num)
    };

    (out_dir, base_filename)
}

fn advance_month_label(month_year: &str) -> Option<String> {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let parts: Vec<&str> = month_year.split_whitespace().collect();
    if parts.len() != 2 {
        return None;
    }
    let m_idx = MONTHS.iter().position(|m| m.eq_ignore_ascii_case(parts[0]))?;
    let yr: i32 = parts[1].parse().ok()?;
    let (next_m, next_yr) = if m_idx == 11 {
        (MONTHS[0], yr + 1)
    } else {
        (MONTHS[m_idx + 1], yr)
    };
    Some(format!("{} {}", next_m, next_yr))
}

fn expand_schedule_item_placeholders(desc: &str, billing_date: chrono::NaiveDate) -> String {
    use chrono::Datelike;
    let month_short = billing_date.format("%b").to_string();
    let month_year = billing_date.format("%b %Y").to_string();
    let year = billing_date.year();
    let next_year = year + 1;
    let contract_year = format!("{}-{}", year, next_year);

    let mut out = desc
        .replace("{{MonthYear}}", &month_year)
        .replace("{{Month}}", &month_short)
        .replace("{{Year}}", &year.to_string())
        .replace("{{NextYear}}", &next_year.to_string())
        .replace("{{ContractYear}}", &contract_year);

    // Expand {{CycleStart:YYYY-MM/total}} -> deterministic month-anchored cycle (e.g. 03/12)
    while let Some(start) = out.find("{{CycleStart:") {
        let rest = &out[start + "{{CycleStart:".len()..];
        let Some(end_rel) = rest.find("}}") else {
            break;
        };
        let inner = rest[..end_rel].trim();
        let formatted = if let Some((ym_s, total_s)) = inner.split_once('/') {
            let total_n = total_s.trim().parse::<u32>().unwrap_or(12).max(1);
            if let Some((y_s, m_s)) = ym_s.trim().split_once('-') {
                if let (Ok(sy), Ok(sm)) = (y_s.trim().parse::<i32>(), m_s.trim().parse::<i32>()) {
                    let elapsed = (billing_date.year() - sy) * 12 + (billing_date.month() as i32 - sm);
                    let cur = (elapsed.rem_euclid(total_n as i32) as u32) + 1;
                    format!("{:02}/{:02}", cur, total_n)
                } else {
                    inner.to_string()
                }
            } else {
                inner.to_string()
            }
        } else {
            inner.to_string()
        };
        let end = start + "{{CycleStart:".len() + end_rel + 2;
        out.replace_range(start..end, &formatted);
    }

    // Expand {{Cycle:cur/total}} -> e.g. 05/12
    while let Some(start) = out.find("{{Cycle:") {
        let rest = &out[start + "{{Cycle:".len()..];
        let Some(end_rel) = rest.find("}}") else {
            break;
        };
        let inner = rest[..end_rel].trim();
        let formatted = if let Some((cur_s, total_s)) = inner.split_once('/') {
            if let (Ok(cur_n), Ok(total_n)) = (cur_s.trim().parse::<u32>(), total_s.trim().parse::<u32>()) {
                format!("{:02}/{:02}", cur_n, total_n)
            } else {
                inner.to_string()
            }
        } else {
            inner.to_string()
        };
        let end = start + "{{Cycle:".len() + end_rel + 2;
        out.replace_range(start..end, &formatted);
    }

    out
}

fn advance_cycle_placeholders(desc: &str) -> String {
    let mut out = desc.to_string();
    let mut search_from = 0usize;
    while let Some(rel_start) = out[search_from..].find("{{Cycle:") {
        let start = search_from + rel_start;
        let inner_start = start + "{{Cycle:".len();
        let Some(end_rel) = out[inner_start..].find("}}") else {
            break;
        };
        let inner = out[inner_start..inner_start + end_rel].trim().to_string();
        if let Some((cur_s, total_s)) = inner.split_once('/') {
            if let (Ok(cur_n), Ok(total_n)) = (cur_s.trim().parse::<u32>(), total_s.trim().parse::<u32>()) {
                let next_n = if cur_n >= total_n { 1 } else { cur_n + 1 };
                let replacement = format!("{{{{Cycle:{:02}/{:02}}}}}", next_n, total_n);
                let end = inner_start + end_rel + 2;
                out.replace_range(start..end, &replacement);
                search_from = start + replacement.len();
                continue;
            }
        }
        search_from = inner_start + end_rel + 2;
    }
    out
}

fn advance_monthly_schedule_item_description(desc: &str) -> String {
    let desc = advance_cycle_placeholders(desc);
    let Some(start_idx) = desc.find("Monthly (") else {
        return desc;
    };
    let inner_start = start_idx + "Monthly (".len();
    let Some(rel_end) = desc[inner_start..].find(')') else {
        return desc.to_string();
    };
    let inner_end = inner_start + rel_end;
    let inner = &desc[inner_start..inner_end];

    let mut wrapped_cycle = false;
    let new_inner = if let Some((my_part, counter_part)) = inner.split_once(" - #") {
        let Some(next_my) = advance_month_label(my_part.trim()) else {
            return desc.to_string();
        };
        if let Some((cur_s, total_s)) = counter_part.trim().split_once('/') {
            if let (Ok(cur_n), Ok(total_n)) = (cur_s.parse::<u32>(), total_s.parse::<u32>()) {
                let next_n = if cur_n >= total_n {
                    wrapped_cycle = true;
                    1
                } else {
                    cur_n + 1
                };
                format!("{} - #{:02}/{}", next_my, next_n, total_n)
            } else {
                format!("{} - #{}", next_my, counter_part.trim())
            }
        } else {
            format!("{} - #{}", next_my, counter_part.trim())
        }
    } else if let Some(next_my) = advance_month_label(inner.trim()) {
        next_my
    } else {
        return desc.to_string();
    };

    let mut updated = format!("{}{}{}", &desc[..inner_start], new_inner, &desc[inner_end..]);
    if wrapped_cycle {
        if let Some(ma_start) = updated.find("MA(") {
            let yr_start = ma_start + 3;
            if let Some(rel_ma_end) = updated[yr_start..].find(')') {
                let yr_end = yr_start + rel_ma_end;
                let yr_span = &updated[yr_start..yr_end];
                if let Some((y1_s, y2_s)) = yr_span.split_once('-') {
                    if let (Ok(y1), Ok(y2)) = (y1_s.parse::<i32>(), y2_s.parse::<i32>()) {
                        updated = format!(
                            "{}{}-{}{}",
                            &updated[..yr_start],
                            y1 + 1,
                            y2 + 1,
                            &updated[yr_end..]
                        );
                    }
                }
            }
        }
    }
    updated
}

fn guess_mime_type(file_name: &str) -> String {
    let ext = PathBuf::from(file_name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "pdf" => "application/pdf",
        "txt" | "log" => "text/plain",
        "csv" => "text/csv",
        "json" => "application/json",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "zip" => "application/zip",
        _ => "application/octet-stream",
    }
    .to_string()
}

impl SqliteDal {
    fn map_support_case_row(row: &sqlx::sqlite::SqliteRow) -> SupportCase {
        SupportCase {
            id: row.get("id"),
            case_number: row.get("case_number"),
            client_id: row.get("client_id"),
            project_name: row.get("project_name"),
            title: row.get("title"),
            category: row.get("category"),
            priority: row.get("priority"),
            status: row.get("status"),
            reported_by: row.get("reported_by"),
            assigned_to: row.get("assigned_to"),
            is_chargeable: row.get::<i64, _>("is_chargeable") != 0,
            estimated_days: parse_dec(&row.get::<String, _>("estimated_days")),
            time_spent_hours: row
                .try_get::<String, _>("time_spent_hours")
                .map(|s| parse_dec(&s))
                .unwrap_or(Decimal::ZERO),
            deducted_log_id: row.get("deducted_log_id"),
            deducted_days: parse_dec(&row.get::<String, _>("deducted_days")),
            opened_date: row.get("opened_date"),
            resolved_date: row.get("resolved_date"),
            created_at: row.get("created_at"),
            updated_at: row.get("updated_at"),
            message_count: row.try_get::<i64, _>("message_count").unwrap_or(0),
            attachment_count: row.try_get::<i64, _>("attachment_count").unwrap_or(0),
        }
    }

    async fn commit_case_staged_files(
        &self,
        client_id: i64,
        case_id: i64,
        message_id: Option<i64>,
        staged_tokens: &[String],
    ) -> CrmResult<Vec<SupportCaseAttachment>> {
        let mut created = Vec::new();
        if staged_tokens.is_empty() {
            return Ok(created);
        }
        let target_dir = self
            .config
            .clients_dir()
            .join(client_id.to_string())
            .join("cases")
            .join(case_id.to_string());
        std::fs::create_dir_all(&target_dir)?;

        for token in staged_tokens {
            let trimmed = token.trim();
            if trimmed.is_empty() {
                continue;
            }
            let (token_part, custom_name_opt) = match trimmed.split_once("||") {
                Some((tok, cname)) => (
                    tok.trim(),
                    Some(cname.trim()).filter(|s| !s.is_empty()),
                ),
                None => (trimmed, None),
            };
            let staged_path = self.config.staging_dir().join(token_part);
            if !staged_path.exists() {
                return Err(CrmError::StagingFileNotFound(token_part.to_string()));
            }
            let default_name = token_part
                .split_once("__")
                .map(|(_, name)| name.to_string())
                .unwrap_or_else(|| token_part.to_string());
            let original_name = if let Some(custom) = custom_name_opt {
                let mut clean: String = custom
                    .chars()
                    .map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { '_' } else { c })
                    .collect();
                if !clean.contains('.') {
                    if let Some((_, ext)) = default_name.rsplit_once('.') {
                        clean.push('.');
                        clean.push_str(ext);
                    }
                }
                clean
            } else {
                default_name
            };
            let mut dest_path = target_dir.join(&original_name);
            if dest_path.exists() {
                let ts = chrono::Utc::now().timestamp_millis();
                dest_path = target_dir.join(format!("{}_{}", ts, original_name));
            }
            if std::fs::rename(&staged_path, &dest_path).is_err() {
                std::fs::copy(&staged_path, &dest_path)?;
                let _ = std::fs::remove_file(&staged_path);
            }
            let size_bytes = std::fs::metadata(&dest_path).map(|m| m.len() as i64).unwrap_or(0);
            let mime = guess_mime_type(&original_name);
            let path_str = dest_path.to_string_lossy().to_string();

            let res = sqlx::query(
                r#"
                INSERT INTO support_case_attachments (
                    case_id, message_id, file_name, file_path, file_size_bytes, mime_type, created_at
                ) VALUES (?, ?, ?, ?, ?, ?, datetime('now', 'localtime'))
                "#,
            )
            .bind(case_id)
            .bind(message_id)
            .bind(&original_name)
            .bind(&path_str)
            .bind(size_bytes)
            .bind(&mime)
            .execute(&self.pool)
            .await?;

            let att = self.get_case_attachment(res.last_insert_rowid()).await?;
            created.push(att);
        }
        Ok(created)
    }
}

fn normalize_support_sender_role(raw: &str, default_role: &str) -> CrmResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(default_role.to_string());
    }
    match trimmed.to_ascii_lowercase().as_str() {
        "client" => Ok("Client".to_string()),
        "staff" => Ok("Staff".to_string()),
        "internalnote" | "internal_note" | "internal-note" => Ok("InternalNote".to_string()),
        other => Err(CrmError::Validation(format!(
            "Invalid sender_role '{}': expected Client, Staff, or InternalNote",
            other
        ))),
    }
}

#[async_trait]
impl SupportCaseRepository for SqliteDal {
    async fn create_support_case(
        &self,
        input: CreateSupportCaseInput,
        actor: ActorSource,
    ) -> CrmResult<SupportCaseDetail> {
        let client = self.get_client(input.client_id).await?;
        let title = input.title.trim();
        if title.is_empty() {
            return Err(CrmError::Validation("Support case title cannot be empty".into()));
        }

        let opened_date = input
            .opened_date
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| chrono::Local::now().format("%Y-%m-%d").to_string());

        let parsed_date = chrono::NaiveDate::parse_from_str(&opened_date, "%Y-%m-%d")
            .unwrap_or_else(|_| chrono::Local::now().date_naive());

        let case_number = if let Some(custom) = input
            .custom_case_number
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            custom.to_string()
        } else {
            let prefs = self.get_preferences().await?;
            let raw_pattern = client
                .case_pattern
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("CASE#{CUST}-YYYY-XXXX");
            let cust_token = client
                .customer_no
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("{:03}", client.id));
            let resolved_pattern = raw_pattern
                .replace("{CUST}", &cust_token)
                .replace("{CUSTOMER_NO}", &cust_token);
            let doc_type_key = format!("Case:{}", client.id);
            NumberingPatternEngine::allocate_next(
                &self.pool,
                &doc_type_key,
                &resolved_pattern,
                &prefs.sequence_reset_policy,
                parsed_date,
            )
            .await?
        };

        let project_name = input
            .project_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        let category = input
            .category
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Bug")
            .to_string();
        let priority = input
            .priority
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Medium")
            .to_string();
        let status = input
            .status
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Open")
            .to_string();
        let reported_by = input
            .reported_by
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .or_else(|| client.contact_person.clone());
        let assigned_to = input
            .assigned_to
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        let est_days = input.estimated_days.unwrap_or(Decimal::ZERO).round_dp(2);
        let time_spent = input.time_spent_hours.unwrap_or(Decimal::ZERO).round_dp(2);
        let resolved_date = match input
            .resolved_date
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(d) => Some(d.to_string()),
            None if matches!(status.as_str(), "Resolved" | "Closed") => {
                Some(chrono::Local::now().format("%Y-%m-%d").to_string())
            }
            None => None,
        };

        let res = sqlx::query(
            r#"
            INSERT INTO support_cases (
                case_number, client_id, project_name, title, category, priority, status,
                reported_by, assigned_to, is_chargeable, estimated_days, time_spent_hours, opened_date, resolved_date,
                created_at, updated_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, datetime('now', 'localtime'), datetime('now', 'localtime'))
            "#,
        )
        .bind(&case_number)
        .bind(client.id)
        .bind(&project_name)
        .bind(title)
        .bind(&category)
        .bind(&priority)
        .bind(&status)
        .bind(&reported_by)
        .bind(&assigned_to)
        .bind(if input.is_chargeable { 1_i64 } else { 0_i64 })
        .bind(fmt_dec(est_days))
        .bind(fmt_dec(time_spent))
        .bind(&opened_date)
        .bind(&resolved_date)
        .execute(&self.pool)
        .await?;

        let case_id = res.last_insert_rowid();

        let initial_body = input
            .initial_message
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        if initial_body.is_some() || !input.staged_file_ids.is_empty() {
            let role = normalize_support_sender_role(
                input.initial_sender_role.as_deref().unwrap_or(""),
                "Client",
            )?;
            let sender = input
                .initial_sender_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
                .or_else(|| reported_by.clone())
                .unwrap_or_else(|| client.company_name.clone());
            let body = initial_body.unwrap_or_else(|| "Attached files".to_string());
            let msg_res = sqlx::query(
                "INSERT INTO support_case_messages (case_id, sender_role, sender_name, body, created_at) VALUES (?, ?, ?, ?, datetime('now', 'localtime'))",
            )
            .bind(case_id)
            .bind(&role)
            .bind(&sender)
            .bind(&body)
            .execute(&self.pool)
            .await?;
            let msg_id = msg_res.last_insert_rowid();
            self.commit_case_staged_files(client.id, case_id, Some(msg_id), &input.staged_file_ids)
                .await?;
        }

        let detail = self.get_support_case_detail(case_id).await?;
        self.record_log(
            actor,
            "CREATE_SUPPORT_CASE",
            "support_cases",
            Some(case_id),
            Some(serde_json::json!({ "case_number": case_number, "client_id": client.id }).to_string()),
        )
        .await?;
        Ok(detail)
    }

    async fn update_support_case(
        &self,
        id: i64,
        input: UpdateSupportCaseInput,
        actor: ActorSource,
    ) -> CrmResult<SupportCaseDetail> {
        let existing = self.get_support_case_detail(id).await?;
        let title = input.title.trim();
        if title.is_empty() {
            return Err(CrmError::Validation("Support case title cannot be empty".into()));
        }
        let project_name = input
            .project_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        let resolved_date = match input.resolved_date.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(d) => Some(d.to_string()),
            None if matches!(input.status.as_str(), "Resolved" | "Closed") => Some(
                existing
                    .case_info
                    .resolved_date
                    .unwrap_or_else(|| chrono::Local::now().format("%Y-%m-%d").to_string()),
            ),
            None if !matches!(input.status.as_str(), "Resolved" | "Closed") => None,
            None => existing.case_info.resolved_date,
        };

        let time_spent = input
            .time_spent_hours
            .unwrap_or(existing.case_info.time_spent_hours)
            .round_dp(2);

        sqlx::query(
            r#"
            UPDATE support_cases
            SET project_name = ?,
                title = ?,
                category = ?,
                priority = ?,
                status = ?,
                reported_by = ?,
                assigned_to = ?,
                is_chargeable = ?,
                estimated_days = ?,
                time_spent_hours = ?,
                opened_date = ?,
                resolved_date = ?,
                updated_at = datetime('now', 'localtime')
            WHERE id = ?
            "#,
        )
        .bind(&project_name)
        .bind(title)
        .bind(input.category.trim())
        .bind(input.priority.trim())
        .bind(input.status.trim())
        .bind(input.reported_by.as_deref().map(str::trim).filter(|s| !s.is_empty()))
        .bind(input.assigned_to.as_deref().map(str::trim).filter(|s| !s.is_empty()))
        .bind(if input.is_chargeable { 1_i64 } else { 0_i64 })
        .bind(fmt_dec(input.estimated_days.round_dp(2)))
        .bind(fmt_dec(time_spent))
        .bind(input.opened_date.trim())
        .bind(&resolved_date)
        .bind(id)
        .execute(&self.pool)
        .await?;

        self.record_log(
            actor,
            "UPDATE_SUPPORT_CASE",
            "support_cases",
            Some(id),
            Some(serde_json::json!({ "status": input.status, "is_chargeable": input.is_chargeable }).to_string()),
        )
        .await?;
        self.get_support_case_detail(id).await
    }

    async fn list_support_cases(&self, filter: SupportCaseFilter) -> CrmResult<Vec<SupportCase>> {
        let mut sql = String::from(
            r#"
            SELECT c.*,
                   (SELECT COUNT(*) FROM support_case_messages m WHERE m.case_id = c.id) AS message_count,
                   (SELECT COUNT(*) FROM support_case_attachments a WHERE a.case_id = c.id) AS attachment_count
            FROM support_cases c
            WHERE 1=1
            "#,
        );
        if filter.client_id.is_some() {
            sql.push_str(" AND c.client_id = ?");
        }
        if let Some(ref proj) = filter.project_name {
            if proj == "__GENERAL__" {
                sql.push_str(" AND (c.project_name IS NULL OR TRIM(c.project_name) = '')");
            } else if !proj.trim().is_empty() {
                sql.push_str(" AND c.project_name = ?");
            }
        }
        if let Some(ref st) = filter.status {
            if !st.trim().is_empty() && st != "all" {
                sql.push_str(" AND c.status = ?");
            }
        }
        if filter.only_active.unwrap_or(false) {
            sql.push_str(" AND c.status IN ('Open', 'InProgress', 'WaitingClient')");
        }
        if filter.only_chargeable.unwrap_or(false) {
            sql.push_str(" AND c.is_chargeable = 1");
        }
        if let Some(ref q) = filter.search {
            if !q.trim().is_empty() {
                sql.push_str(" AND (c.case_number LIKE ? OR c.title LIKE ? OR IFNULL(c.project_name,'') LIKE ?)");
            }
        }
        sql.push_str(" ORDER BY c.updated_at DESC, c.id DESC");

        let mut query = sqlx::query(sqlx::AssertSqlSafe(sql));
        if let Some(cid) = filter.client_id {
            query = query.bind(cid);
        }
        if let Some(ref proj) = filter.project_name {
            if proj != "__GENERAL__" && !proj.trim().is_empty() {
                query = query.bind(proj.trim());
            }
        }
        if let Some(ref st) = filter.status {
            if !st.trim().is_empty() && st != "all" {
                query = query.bind(st.trim());
            }
        }
        if let Some(ref q) = filter.search {
            if !q.trim().is_empty() {
                let pat = format!("%{}%", q.trim());
                query = query.bind(pat.clone()).bind(pat.clone()).bind(pat);
            }
        }

        let rows = query.fetch_all(&self.pool).await?;
        Ok(rows.iter().map(Self::map_support_case_row).collect())
    }

    async fn get_support_case_detail(&self, id: i64) -> CrmResult<SupportCaseDetail> {
        let row = sqlx::query(
            r#"
            SELECT c.*,
                   (SELECT COUNT(*) FROM support_case_messages m WHERE m.case_id = c.id) AS message_count,
                   (SELECT COUNT(*) FROM support_case_attachments a WHERE a.case_id = c.id) AS attachment_count
            FROM support_cases c
            WHERE c.id = ?
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| CrmError::Validation(format!("Support case {} not found", id)))?;
        let case_info = Self::map_support_case_row(&row);

        let att_rows = sqlx::query(
            "SELECT * FROM support_case_attachments WHERE case_id = ? ORDER BY id ASC",
        )
        .bind(id)
        .fetch_all(&self.pool)
        .await?;
        let attachments: Vec<SupportCaseAttachment> = att_rows
            .into_iter()
            .map(|r| SupportCaseAttachment {
                id: r.get("id"),
                case_id: r.get("case_id"),
                message_id: r.get("message_id"),
                file_name: r.get("file_name"),
                file_path: r.get("file_path"),
                file_size_bytes: r.get("file_size_bytes"),
                mime_type: r.get("mime_type"),
                created_at: r.get("created_at"),
            })
            .collect();

        let msg_rows = sqlx::query(
            "SELECT * FROM support_case_messages WHERE case_id = ? ORDER BY id ASC",
        )
        .bind(id)
        .fetch_all(&self.pool)
        .await?;
        let messages: Vec<SupportCaseMessage> = msg_rows
            .into_iter()
            .map(|r| {
                let msg_id: i64 = r.get("id");
                let msg_atts = attachments
                    .iter()
                    .filter(|a| a.message_id == Some(msg_id))
                    .cloned()
                    .collect();
                SupportCaseMessage {
                    id: msg_id,
                    case_id: r.get("case_id"),
                    sender_role: r.get("sender_role"),
                    sender_name: r.get("sender_name"),
                    body: r.get("body"),
                    created_at: r.get("created_at"),
                    attachments: msg_atts,
                }
            })
            .collect();

        let deducted_log = if let Some(log_id) = case_info.deducted_log_id {
            let lr = sqlx::query("SELECT * FROM manday_logs WHERE id = ?")
                .bind(log_id)
                .fetch_optional(&self.pool)
                .await?;
            lr.map(|r| Self::map_log_row(&r))
        } else {
            None
        };

        Ok(SupportCaseDetail {
            case_info,
            messages,
            attachments,
            deducted_log,
        })
    }

    async fn add_case_message(
        &self,
        case_id: i64,
        input: AddCaseMessageInput,
        actor: ActorSource,
    ) -> CrmResult<SupportCaseMessage> {
        let detail = self.get_support_case_detail(case_id).await?;
        let body = input.body.trim();
        if body.is_empty() && input.staged_file_ids.is_empty() {
            return Err(CrmError::Validation("Message body or attachment is required".into()));
        }
        let final_body = if body.is_empty() { "Attached files" } else { body };
        let role = normalize_support_sender_role(&input.sender_role, "Staff")?;
        let sender = if input.sender_name.trim().is_empty() {
            role.as_str()
        } else {
            input.sender_name.trim()
        };

        let res = sqlx::query(
            "INSERT INTO support_case_messages (case_id, sender_role, sender_name, body, created_at) VALUES (?, ?, ?, ?, datetime('now', 'localtime'))",
        )
        .bind(case_id)
        .bind(&role)
        .bind(sender)
        .bind(final_body)
        .execute(&self.pool)
        .await?;
        let msg_id = res.last_insert_rowid();

        let atts = self
            .commit_case_staged_files(
                detail.case_info.client_id,
                case_id,
                Some(msg_id),
                &input.staged_file_ids,
            )
            .await?;

        sqlx::query("UPDATE support_cases SET updated_at = datetime('now', 'localtime') WHERE id = ?")
            .bind(case_id)
            .execute(&self.pool)
            .await?;

        let msg_row = sqlx::query("SELECT * FROM support_case_messages WHERE id = ?")
            .bind(msg_id)
            .fetch_one(&self.pool)
            .await?;

        self.record_log(
            actor,
            "ADD_SUPPORT_CASE_MESSAGE",
            "support_case_messages",
            Some(msg_id),
            Some(serde_json::json!({ "case_id": case_id, "sender_role": role }).to_string()),
        )
        .await?;

        Ok(SupportCaseMessage {
            id: msg_row.get("id"),
            case_id: msg_row.get("case_id"),
            sender_role: msg_row.get("sender_role"),
            sender_name: msg_row.get("sender_name"),
            body: msg_row.get("body"),
            created_at: msg_row.get("created_at"),
            attachments: atts,
        })
    }

    async fn get_case_message(&self, message_id: i64) -> CrmResult<SupportCaseMessage> {
        let msg_row = sqlx::query("SELECT * FROM support_case_messages WHERE id = ?")
            .bind(message_id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| {
                CrmError::Validation(format!("Support case message {} not found", message_id))
            })?;

        let att_rows = sqlx::query(
            "SELECT * FROM support_case_attachments WHERE message_id = ? ORDER BY id ASC",
        )
        .bind(message_id)
        .fetch_all(&self.pool)
        .await?;
        let attachments: Vec<SupportCaseAttachment> = att_rows
            .into_iter()
            .map(|r| SupportCaseAttachment {
                id: r.get("id"),
                case_id: r.get("case_id"),
                message_id: r.get("message_id"),
                file_name: r.get("file_name"),
                file_path: r.get("file_path"),
                file_size_bytes: r.get("file_size_bytes"),
                mime_type: r.get("mime_type"),
                created_at: r.get("created_at"),
            })
            .collect();

        Ok(SupportCaseMessage {
            id: msg_row.get("id"),
            case_id: msg_row.get("case_id"),
            sender_role: msg_row.get("sender_role"),
            sender_name: msg_row.get("sender_name"),
            body: msg_row.get("body"),
            created_at: msg_row.get("created_at"),
            attachments,
        })
    }

    async fn update_case_message(
        &self,
        message_id: i64,
        input: UpdateCaseMessageInput,
        actor: ActorSource,
    ) -> CrmResult<SupportCaseMessage> {
        let existing = sqlx::query("SELECT * FROM support_case_messages WHERE id = ?")
            .bind(message_id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| CrmError::Validation(format!("Support case message {} not found", message_id)))?;
        let case_id: i64 = existing.get("case_id");
        let detail = self.get_support_case_detail(case_id).await?;

        for att_id in &input.delete_attachment_ids {
            let row_opt = sqlx::query(
                "SELECT file_path FROM support_case_attachments WHERE id = ? AND message_id = ?",
            )
            .bind(att_id)
            .bind(message_id)
            .fetch_optional(&self.pool)
            .await?;
            if let Some(r) = row_opt {
                let p: String = r.get("file_path");
                let _ = std::fs::remove_file(p);
                sqlx::query("DELETE FROM support_case_attachments WHERE id = ? AND message_id = ?")
                    .bind(att_id)
                    .bind(message_id)
                    .execute(&self.pool)
                    .await?;
            }
        }

        if !input.staged_file_ids.is_empty() {
            self.commit_case_staged_files(
                detail.case_info.client_id,
                case_id,
                Some(message_id),
                &input.staged_file_ids,
            )
            .await?;
        }

        let att_rows = sqlx::query(
            "SELECT * FROM support_case_attachments WHERE message_id = ? ORDER BY id ASC",
        )
        .bind(message_id)
        .fetch_all(&self.pool)
        .await?;
        let atts: Vec<SupportCaseAttachment> = att_rows
            .iter()
            .map(|r| SupportCaseAttachment {
                id: r.get("id"),
                case_id: r.get("case_id"),
                message_id: r.get("message_id"),
                file_name: r.get("file_name"),
                file_path: r.get("file_path"),
                file_size_bytes: r.get("file_size_bytes"),
                mime_type: r.get("mime_type"),
                created_at: r.get("created_at"),
            })
            .collect();

        let body = input.body.trim();
        if body.is_empty() && atts.is_empty() {
            return Err(CrmError::Validation(
                "Message body or attachment is required".into(),
            ));
        }
        let final_body = if body.is_empty() { "Attached files" } else { body };
        let role = normalize_support_sender_role(&input.sender_role, "Staff")?;
        let sender = if input.sender_name.trim().is_empty() {
            role.as_str()
        } else {
            input.sender_name.trim()
        };

        sqlx::query(
            "UPDATE support_case_messages SET sender_role = ?, sender_name = ?, body = ? WHERE id = ?",
        )
        .bind(&role)
        .bind(sender)
        .bind(final_body)
        .bind(message_id)
        .execute(&self.pool)
        .await?;

        sqlx::query("UPDATE support_cases SET updated_at = datetime('now', 'localtime') WHERE id = ?")
            .bind(case_id)
            .execute(&self.pool)
            .await?;

        let msg_row = sqlx::query("SELECT * FROM support_case_messages WHERE id = ?")
            .bind(message_id)
            .fetch_one(&self.pool)
            .await?;

        self.record_log(
            actor,
            "UPDATE_SUPPORT_CASE_MESSAGE",
            "support_case_messages",
            Some(message_id),
            Some(serde_json::json!({ "case_id": case_id, "sender_role": role }).to_string()),
        )
        .await?;

        Ok(SupportCaseMessage {
            id: msg_row.get("id"),
            case_id: msg_row.get("case_id"),
            sender_role: msg_row.get("sender_role"),
            sender_name: msg_row.get("sender_name"),
            body: msg_row.get("body"),
            created_at: msg_row.get("created_at"),
            attachments: atts,
        })
    }

    async fn delete_case_message(&self, message_id: i64, actor: ActorSource) -> CrmResult<()> {
        let att_rows = sqlx::query("SELECT file_path FROM support_case_attachments WHERE message_id = ?")
            .bind(message_id)
            .fetch_all(&self.pool)
            .await?;
        for r in att_rows {
            let p: String = r.get("file_path");
            let _ = std::fs::remove_file(p);
        }
        sqlx::query("DELETE FROM support_case_attachments WHERE message_id = ?")
            .bind(message_id)
            .execute(&self.pool)
            .await?;
        sqlx::query("DELETE FROM support_case_messages WHERE id = ?")
            .bind(message_id)
            .execute(&self.pool)
            .await?;
        self.record_log(actor, "DELETE_SUPPORT_CASE_MESSAGE", "support_case_messages", Some(message_id), None)
            .await?;
        Ok(())
    }

    async fn delete_support_case(&self, id: i64, actor: ActorSource) -> CrmResult<()> {
        let detail = self.get_support_case_detail(id).await?;
        for att in &detail.attachments {
            let _ = std::fs::remove_file(&att.file_path);
        }
        sqlx::query("DELETE FROM support_cases WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        self.record_log(
            actor,
            "DELETE_SUPPORT_CASE",
            "support_cases",
            Some(id),
            Some(serde_json::json!({ "case_number": detail.case_info.case_number }).to_string()),
        )
        .await?;
        Ok(())
    }

    async fn deduct_case_mandays(
        &self,
        case_id: i64,
        input: DeductCaseMandaysInput,
        actor: ActorSource,
    ) -> CrmResult<SupportCaseDetail> {
        let detail = self.get_support_case_detail(case_id).await?;
        let c = &detail.case_info;
        if c.deducted_log_id.is_some() {
            return Err(CrmError::Validation(
                "Man-days have already been deducted for this support case.".into(),
            ));
        }

        let task_title = input
            .task_title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("[{}] {}", c.case_number, c.title));

        let ded_res = self
            .deduct_task(
                DeductMandayInput {
                    client_id: c.client_id,
                    package_id: input.package_id,
                    project_name: c.project_name.clone(),
                    task_date: input.task_date.trim().to_string(),
                    task_title,
                    task_description: input.task_description.clone(),
                    performed_by: input.performed_by.clone().or_else(|| c.assigned_to.clone()),
                    days_spent: input.days_spent,
                    reference_no: Some(c.case_number.clone()),
                    allow_overage: input.allow_overage,
                    dry_run: false,
                    external_source: None,
                    external_id: None,
                    hide_qty_price: false,
                },
                actor,
            )
            .await?;

        let log_id = ded_res.logs_created.first().map(|l| l.id);
        for log in &ded_res.logs_created {
            sqlx::query("UPDATE manday_logs SET case_id = ? WHERE id = ?")
                .bind(case_id)
                .bind(log.id)
                .execute(&self.pool)
                .await?;
        }

        sqlx::query(
            r#"
            UPDATE support_cases
            SET is_chargeable = 1,
                deducted_log_id = ?,
                deducted_days = ?,
                updated_at = datetime('now', 'localtime')
            WHERE id = ?
            "#,
        )
        .bind(log_id)
        .bind(fmt_dec(input.days_spent.round_dp(2)))
        .bind(case_id)
        .execute(&self.pool)
        .await?;

        let note_body = format!(
            "Confirmed as charged service: deducted {} man-day(s) on {} (Balance after: {} days).",
            fmt_dec(input.days_spent.round_dp(2)),
            input.task_date.trim(),
            fmt_dec(ded_res.balance_after)
        );
        sqlx::query(
            "INSERT INTO support_case_messages (case_id, sender_role, sender_name, body) VALUES (?, 'InternalNote', 'System', ?)",
        )
        .bind(case_id)
        .bind(&note_body)
        .execute(&self.pool)
        .await?;

        self.get_support_case_detail(case_id).await
    }

    async fn get_case_attachment(&self, att_id: i64) -> CrmResult<SupportCaseAttachment> {
        let r = sqlx::query("SELECT * FROM support_case_attachments WHERE id = ?")
            .bind(att_id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| CrmError::Validation(format!("Support case attachment {} not found", att_id)))?;
        Ok(SupportCaseAttachment {
            id: r.get("id"),
            case_id: r.get("case_id"),
            message_id: r.get("message_id"),
            file_name: r.get("file_name"),
            file_path: r.get("file_path"),
            file_size_bytes: r.get("file_size_bytes"),
            mime_type: r.get("mime_type"),
            created_at: r.get("created_at"),
        })
    }
}

#[cfg(target_os = "windows")]
mod win_cred {
    use std::os::windows::ffi::OsStrExt;

    const CRED_TYPE_GENERIC: u32 = 1;
    const CRED_PERSIST_LOCAL_MACHINE: u32 = 2;

    #[repr(C)]
    struct CREDENTIALW {
        flags: u32,
        cred_type: u32,
        target_name: *mut u16,
        comment: *mut u16,
        last_written: u64,
        credential_blob_size: u32,
        credential_blob: *mut u8,
        persist: u32,
        attribute_count: u32,
        attributes: *mut core::ffi::c_void,
        target_alias: *mut u16,
        user_name: *mut u16,
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn CredWriteW(credential: *const CREDENTIALW, flags: u32) -> i32;
        fn CredDeleteW(target_name: *const u16, cred_type: u32, flags: u32) -> i32;
    }

    pub fn store_generic_secret(target: &str, username: &str, secret: &str) -> bool {
        let mut target_w: Vec<u16> = std::ffi::OsStr::new(target)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mut user_w: Vec<u16> = std::ffi::OsStr::new(username)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mut blob: Vec<u8> = secret.as_bytes().to_vec();
        let cred = CREDENTIALW {
            flags: 0,
            cred_type: CRED_TYPE_GENERIC,
            target_name: target_w.as_mut_ptr(),
            comment: core::ptr::null_mut(),
            last_written: 0,
            credential_blob_size: blob.len() as u32,
            credential_blob: blob.as_mut_ptr(),
            persist: CRED_PERSIST_LOCAL_MACHINE,
            attribute_count: 0,
            attributes: core::ptr::null_mut(),
            target_alias: core::ptr::null_mut(),
            user_name: user_w.as_mut_ptr(),
        };
        unsafe { CredWriteW(&cred, 0) != 0 }
    }

    pub fn delete_generic_secret(target: &str) -> bool {
        let target_w: Vec<u16> = std::ffi::OsStr::new(target)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        unsafe { CredDeleteW(target_w.as_ptr(), CRED_TYPE_GENERIC, 0) != 0 }
    }
}

impl SqliteDal {
    fn map_sync_staging_row(r: &sqlx::sqlite::SqliteRow) -> SyncStagingItem {
        SyncStagingItem {
            id: r.get("id"),
            provider: r.get("provider"),
            external_id: r.get("external_id"),
            client_id: r.get("client_id"),
            item_type: r.get("item_type"),
            payload_json: r.get("payload_json"),
            status: r.get("status"),
            created_at: r.get("created_at"),
        }
    }

    pub fn get_custom_extensions(&self) -> crate::custom_extensions::CustomExtensionsConfig {
        crate::custom_extensions::load_custom_extensions(self.config.database_path.as_deref())
    }

    pub fn update_custom_extensions(
        &self,
        cfg: crate::custom_extensions::CustomExtensionsConfig,
    ) -> CrmResult<crate::custom_extensions::CustomExtensionsConfig> {
        crate::custom_extensions::save_custom_extensions(self.config.database_path.as_deref(), &cfg)
            .map_err(CrmError::Io)?;
        Ok(cfg)
    }

    pub async fn get_message_templates(&self) -> CrmResult<MessageTemplatesConfig> {
        let raw: Option<String> = sqlx::query_scalar(
            "SELECT message_templates_json FROM system_preferences WHERE id = 1",
        )
        .fetch_optional(&self.pool)
        .await?
        .flatten();
        let cfg = raw
            .and_then(|s| serde_json::from_str::<MessageTemplatesConfig>(&s).ok())
            .unwrap_or_default();
        Ok(cfg)
    }

    pub async fn update_message_templates(
        &self,
        cfg: MessageTemplatesConfig,
    ) -> CrmResult<MessageTemplatesConfig> {
        let json = serde_json::to_string(&cfg)
            .map_err(|e| CrmError::Validation(format!("Invalid message templates JSON: {}", e)))?;
        sqlx::query("UPDATE system_preferences SET message_templates_json = ? WHERE id = 1")
            .bind(json)
            .execute(&self.pool)
            .await?;
        Ok(cfg)
    }

    #[cfg(feature = "it-pack")]
    fn map_client_domain_ssl_row(
        r: &sqlx::sqlite::SqliteRow,
        today: chrono::NaiveDate,
    ) -> ClientDomainSslEntry {
        let exp: String = r.get("expiry_date");
        let days_rem = chrono::NaiveDate::parse_from_str(exp.trim(), "%Y-%m-%d")
            .ok()
            .map(|d| (d - today).num_days());
        let status = match days_rem {
            Some(d) if d < 0 => "Expired".to_string(),
            Some(d) if d <= 30 => "ExpiringSoon".to_string(),
            _ => "Healthy".to_string(),
        };
        ClientDomainSslEntry {
            id: r.get("id"),
            client_id: r.get("client_id"),
            project_name: r.get("project_name"),
            item_type: r.get("item_type"),
            domain_name: r.get("domain_name"),
            provider: r.get("provider"),
            reference_link: r.get("reference_link"),
            expiry_date: exp,
            days_remaining: days_rem,
            status,
            notes: r.get("notes"),
            created_at: r.get("created_at"),
        }
    }

    #[cfg(feature = "it-pack")]
    pub async fn list_client_domain_ssl(
        &self,
        client_id: Option<i64>,
    ) -> CrmResult<Vec<ClientDomainSslEntry>> {
        let rows = if let Some(cid) = client_id {
            sqlx::query(
                "SELECT * FROM it_client_domain_ssl WHERE client_id = ? ORDER BY expiry_date ASC, id ASC",
            )
            .bind(cid)
            .fetch_all(&self.pool)
            .await?
        } else {
            sqlx::query("SELECT * FROM it_client_domain_ssl ORDER BY expiry_date ASC, id ASC")
                .fetch_all(&self.pool)
                .await?
        };
        let today = chrono::Local::now().date_naive();
        Ok(rows
            .iter()
            .map(|r| Self::map_client_domain_ssl_row(r, today))
            .collect())
    }

    #[cfg(feature = "it-pack")]
    pub async fn create_client_domain_ssl(
        &self,
        input: UpsertClientDomainSslInput,
        actor: ActorSource,
    ) -> CrmResult<ClientDomainSslEntry> {
        let domain_name = input.domain_name.trim();
        if domain_name.is_empty() {
            return Err(CrmError::Validation("Domain / SSL name cannot be empty".into()));
        }
        let proj = input
            .project_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from);
        let ref_link = input
            .reference_link
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from);
        let notes = input
            .notes
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from);
        let res = sqlx::query(
            r#"
            INSERT INTO it_client_domain_ssl (
                client_id, project_name, item_type, domain_name, provider, reference_link, expiry_date, notes
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(input.client_id)
        .bind(&proj)
        .bind(input.item_type.trim())
        .bind(domain_name)
        .bind(input.provider.trim())
        .bind(&ref_link)
        .bind(input.expiry_date.trim())
        .bind(&notes)
        .execute(&self.pool)
        .await?;

        let id = res.last_insert_rowid();
        let row = sqlx::query("SELECT * FROM it_client_domain_ssl WHERE id = ?")
            .bind(id)
            .fetch_one(&self.pool)
            .await?;
        let today = chrono::Local::now().date_naive();
        let entry = Self::map_client_domain_ssl_row(&row, today);
        self.record_log(
            actor,
            "CREATE_CLIENT_DOMAIN_SSL",
            "it_client_domain_ssl",
            Some(id),
            Some(serde_json::to_string(&entry).unwrap_or_default()),
        )
        .await?;
        Ok(entry)
    }

    #[cfg(feature = "it-pack")]
    pub async fn update_client_domain_ssl(
        &self,
        id: i64,
        input: UpsertClientDomainSslInput,
        actor: ActorSource,
    ) -> CrmResult<ClientDomainSslEntry> {
        let domain_name = input.domain_name.trim();
        if domain_name.is_empty() {
            return Err(CrmError::Validation("Domain / SSL name cannot be empty".into()));
        }
        let proj = input
            .project_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from);
        let ref_link = input
            .reference_link
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from);
        let notes = input
            .notes
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from);
        sqlx::query(
            r#"
            UPDATE it_client_domain_ssl
            SET client_id = ?, project_name = ?, item_type = ?, domain_name = ?,
                provider = ?, reference_link = ?, expiry_date = ?, notes = ?
            WHERE id = ?
            "#,
        )
        .bind(input.client_id)
        .bind(&proj)
        .bind(input.item_type.trim())
        .bind(domain_name)
        .bind(input.provider.trim())
        .bind(&ref_link)
        .bind(input.expiry_date.trim())
        .bind(&notes)
        .bind(id)
        .execute(&self.pool)
        .await?;

        let row = sqlx::query("SELECT * FROM it_client_domain_ssl WHERE id = ?")
            .bind(id)
            .fetch_one(&self.pool)
            .await?;
        let today = chrono::Local::now().date_naive();
        let entry = Self::map_client_domain_ssl_row(&row, today);
        self.record_log(
            actor,
            "UPDATE_CLIENT_DOMAIN_SSL",
            "it_client_domain_ssl",
            Some(id),
            Some(serde_json::to_string(&entry).unwrap_or_default()),
        )
        .await?;
        Ok(entry)
    }

    #[cfg(feature = "it-pack")]
    pub async fn delete_client_domain_ssl(
        &self,
        id: i64,
        actor: ActorSource,
    ) -> CrmResult<()> {
        sqlx::query("DELETE FROM it_client_domain_ssl WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        self.record_log(actor, "DELETE_CLIENT_DOMAIN_SSL", "it_client_domain_ssl", Some(id), None)
            .await?;
        Ok(())
    }

    #[cfg(feature = "it-pack")]
    pub async fn renew_client_domain_ssl(
        &self,
        id: i64,
        years: u32,
        actor: ActorSource,
    ) -> CrmResult<ClientDomainSslEntry> {
        let row = sqlx::query("SELECT * FROM it_client_domain_ssl WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| CrmError::Validation(format!("Domain/SSL/Hosting entry {} not found", id)))?;
        let current_exp: String = row.get("expiry_date");
        let today = chrono::Local::now().date_naive();
        let base_date = chrono::NaiveDate::parse_from_str(current_exp.trim(), "%Y-%m-%d")
            .unwrap_or(today);
        let months = years.max(1).saturating_mul(12);
        let next_date = base_date
            .checked_add_months(chrono::Months::new(months))
            .unwrap_or(base_date)
            .format("%Y-%m-%d")
            .to_string();

        sqlx::query("UPDATE it_client_domain_ssl SET expiry_date = ? WHERE id = ?")
            .bind(&next_date)
            .bind(id)
            .execute(&self.pool)
            .await?;

        let updated_row = sqlx::query("SELECT * FROM it_client_domain_ssl WHERE id = ?")
            .bind(id)
            .fetch_one(&self.pool)
            .await?;
        let entry = Self::map_client_domain_ssl_row(&updated_row, today);
        self.record_log(
            actor,
            "RENEW_CLIENT_DOMAIN_SSL",
            "it_client_domain_ssl",
            Some(id),
            Some(serde_json::json!({ "years": years.max(1), "new_expiry_date": next_date }).to_string()),
        )
        .await?;
        Ok(entry)
    }
}

#[async_trait]
impl IntegrationRepository for SqliteDal {
    async fn list_integrations(&self) -> CrmResult<Vec<IntegrationConfig>> {
        let custom_ext = self.get_custom_extensions();
        let default_providers = [
            ("outlook", 1_i64),
            ("domain_ssl", 1_i64),
            ("whatsapp", 1_i64),
        ];
        for (prov, enabled) in default_providers {
            let _ = sqlx::query(
                "INSERT OR IGNORE INTO integration_configs (provider, is_enabled) VALUES (?, ?)",
            )
            .bind(prov)
            .bind(enabled)
            .execute(&self.pool)
            .await;
        }

        let rows = sqlx::query(
            "SELECT * FROM integration_configs WHERE provider IN ('outlook', 'domain_ssl', 'whatsapp') ORDER BY id ASC",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .filter_map(|r| {
                let provider: String = r.get("provider");
                if provider == "domain_ssl" && !custom_ext.enable_it_industry_pack {
                    return None;
                }
                let key_ref: Option<String> = r.get("keyring_service_key");
                Some(IntegrationConfig {
                    id: r.get("id"),
                    provider,
                    is_enabled: r.get::<i64, _>("is_enabled") != 0,
                    config_json: r.get("config_json"),
                    has_secret: key_ref.as_deref().map(|s| !s.trim().is_empty()).unwrap_or(false),
                    last_sync_at: r.get("last_sync_at"),
                })
            })
            .collect())
    }

    async fn update_integration(
        &self,
        provider: &str,
        input: UpdateIntegrationConfigInput,
        actor: ActorSource,
    ) -> CrmResult<IntegrationConfig> {
        let _ = self.list_integrations().await?;
        let existing_row = sqlx::query("SELECT * FROM integration_configs WHERE provider = ?")
            .bind(provider)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| CrmError::Validation(format!("Unknown integration provider: {}", provider)))?;

        let existing_key: Option<String> = existing_row.get("keyring_service_key");
        let existing_cfg: Option<String> = existing_row.get("config_json");

        let next_key = if input.clear_secret.unwrap_or(false) {
            #[cfg(target_os = "windows")]
            {
                let target = format!("ECLocalCRM:{}", provider);
                let _ = win_cred::delete_generic_secret(&target);
            }
            None
        } else if let Some(ref secret) = input.api_secret {
            let trimmed = secret.trim();
            if trimmed.is_empty() {
                existing_key
            } else {
                let target = format!("ECLocalCRM:{}", provider);
                #[cfg(target_os = "windows")]
                {
                    let _ = win_cred::store_generic_secret(&target, "api_token", trimmed);
                }
                Some(target)
            }
        } else {
            existing_key
        };

        let next_cfg = match input.config_json {
            Some(c) => {
                let t = c.trim();
                if t.is_empty() { None } else { Some(t.to_string()) }
            }
            None => existing_cfg,
        };

        sqlx::query(
            r#"
            UPDATE integration_configs
            SET is_enabled = ?,
                config_json = ?,
                keyring_service_key = ?
            WHERE provider = ?
            "#,
        )
        .bind(if input.is_enabled { 1_i64 } else { 0_i64 })
        .bind(&next_cfg)
        .bind(&next_key)
        .bind(provider)
        .execute(&self.pool)
        .await?;

        self.record_log(
            actor,
            "UPDATE_INTEGRATION_CONFIG",
            "integration_configs",
            None,
            Some(serde_json::json!({ "provider": provider, "is_enabled": input.is_enabled }).to_string()),
        )
        .await?;

        let all = self.list_integrations().await?;
        all.into_iter()
            .find(|c| c.provider == provider)
            .ok_or_else(|| CrmError::Validation(format!("Provider {} not found", provider)))
    }

    async fn trigger_provider_sync(
        &self,
        provider: &str,
        actor: ActorSource,
    ) -> CrmResult<Vec<SyncStagingItem>> {
        let _ = self.list_integrations().await?;
        let clients = self
            .list_clients(ClientFilter {
                only_visible: Some(true),
                ..Default::default()
            })
            .await?;
        let default_client_id = clients.first().map(|c| c.id);
        let second_client_id = clients.get(1).map(|c| c.id).or(default_client_id);

        let samples: Vec<(String, Option<i64>, &str, serde_json::Value)> = match provider {
            "asana" => vec![
                (
                    "asana_task_901".to_string(),
                    default_client_id,
                    "MANDAY_TASK",
                    serde_json::json!({
                        "title": "Implement SSO SAML2 callback & role claim mapping",
                        "days_spent": "1.00",
                        "reference_no": "ASANA-901",
                        "performed_by": "Engineering Team"
                    }),
                ),
                (
                    "asana_task_902".to_string(),
                    second_client_id,
                    "MANDAY_TASK",
                    serde_json::json!({
                        "title": "Optimize monthly settlement report SQL query index",
                        "days_spent": "0.50",
                        "reference_no": "ASANA-902",
                        "performed_by": "Engineering Team"
                    }),
                ),
            ],
            "github" | "gitlab" => vec![
                (
                    format!("{}_pr_104", provider),
                    default_client_id,
                    "MANDAY_TASK",
                    serde_json::json!({
                        "title": "PR #104: Fix multi-page PDF table header repeat & pagination",
                        "days_spent": "0.50",
                        "reference_no": "PR#104",
                        "performed_by": "Dev Team"
                    }),
                ),
                (
                    format!("{}_issue_218", provider),
                    second_client_id,
                    "MANDAY_TASK",
                    serde_json::json!({
                        "title": "Issue #218: Add audit log CSV export filter by date range",
                        "days_spent": "0.75",
                        "reference_no": "ISSUE#218",
                        "performed_by": "Dev Team"
                    }),
                ),
            ],
            "joomla" => vec![(
                "joomla_ticket_401".to_string(),
                default_client_id,
                "SUPPORT_TICKET",
                serde_json::json!({
                    "title": "Joomla 5.2 core security patch & multilingual menu cache flush",
                    "category": "Maintenance",
                    "priority": "Medium",
                    "message": "Automated Joomla Web Services health check detected pending 5.2 security update."
                }),
            )],
            "azure_cost" => {
                let sched_row = sqlx::query(
                    "SELECT id, client_id, title FROM recurring_schedules WHERE is_active = 1 LIMIT 1",
                )
                .fetch_optional(&self.pool)
                .await?;
                let (sched_id, cid, stitle) = match sched_row {
                    Some(r) => (
                        Some(r.get::<i64, _>("id")),
                        Some(r.get::<i64, _>("client_id")),
                        r.get::<String, _>("title"),
                    ),
                    None => (None, default_client_id, "Cloud App Hosting".to_string()),
                };
                vec![(
                    format!("azure_cost_{}", chrono::Local::now().format("%Y_%m")),
                    cid,
                    "HOSTING_COST",
                    serde_json::json!({
                        "title": format!("Azure Resource Group MTD Actual Spend ({})", stitle),
                        "schedule_id": sched_id,
                        "hosting_cost": "34800.00"
                    }),
                )]
            }
            _ => Vec::new(),
        };

        for (ext_id, cid, item_type, payload) in samples {
            let _ = sqlx::query(
                r#"
                INSERT OR IGNORE INTO sync_staging_queue (
                    provider, external_id, client_id, item_type, payload_json, status
                ) VALUES (?, ?, ?, ?, ?, 'Pending')
                "#,
            )
            .bind(provider)
            .bind(&ext_id)
            .bind(cid)
            .bind(item_type)
            .bind(payload.to_string())
            .execute(&self.pool)
            .await?;
        }

        sqlx::query(
            "UPDATE integration_configs SET is_enabled = 1, last_sync_at = CURRENT_TIMESTAMP WHERE provider = ?",
        )
        .bind(provider)
        .execute(&self.pool)
        .await?;

        self.record_log(
            actor,
            "INTEGRATION_SYNC",
            "sync_staging_queue",
            None,
            Some(serde_json::json!({ "provider": provider }).to_string()),
        )
        .await?;

        self.list_sync_staging(None).await
    }

    async fn list_sync_staging(&self, status_filter: Option<&str>) -> CrmResult<Vec<SyncStagingItem>> {
        let rows = if let Some(st) = status_filter.map(str::trim).filter(|s| !s.is_empty() && *s != "all") {
            sqlx::query(
                "SELECT * FROM sync_staging_queue WHERE status = ? ORDER BY id DESC",
            )
            .bind(st)
            .fetch_all(&self.pool)
            .await?
        } else {
            sqlx::query(
                "SELECT * FROM sync_staging_queue ORDER BY CASE WHEN status = 'Pending' THEN 0 ELSE 1 END, id DESC",
            )
            .fetch_all(&self.pool)
            .await?
        };
        Ok(rows.iter().map(Self::map_sync_staging_row).collect())
    }

    async fn approve_sync_staging(
        &self,
        id: i64,
        input: ApproveSyncStagingInput,
        actor: ActorSource,
    ) -> CrmResult<SyncStagingItem> {
        let row = sqlx::query("SELECT * FROM sync_staging_queue WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| CrmError::Validation(format!("Sync staging item {} not found", id)))?;
        let item = Self::map_sync_staging_row(&row);
        if item.status != "Pending" {
            return Ok(item);
        }

        let payload: serde_json::Value = serde_json::from_str(&item.payload_json).unwrap_or_default();
        let target_client_id = input
            .client_id
            .or(item.client_id)
            .ok_or_else(|| CrmError::Validation("Client selection is required to approve this item".into()))?;

        let today = chrono::Local::now().format("%Y-%m-%d").to_string();

        match item.item_type.as_str() {
            "MANDAY_TASK" => {
                let days = input
                    .days_spent
                    .or_else(|| {
                        payload
                            .get("days_spent")
                            .and_then(|v| v.as_str())
                            .map(parse_dec)
                    })
                    .unwrap_or_else(|| Decimal::new(50, 2));
                let title = payload
                    .get("title")
                    .and_then(|v| v.as_str())
                    .unwrap_or("External Synced Task")
                    .to_string();
                let ref_no = payload
                    .get("reference_no")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                    .or_else(|| Some(item.external_id.clone()));
                let staff = payload
                    .get("performed_by")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());

                self.deduct_task(
                    DeductMandayInput {
                        client_id: target_client_id,
                        package_id: None,
                        project_name: input.project_name.clone(),
                        task_date: today,
                        task_title: title,
                        task_description: Some(format!("Synced from {} ({})", item.provider, item.external_id)),
                        performed_by: staff,
                        days_spent: days,
                        reference_no: ref_no,
                        allow_overage: true,
                        dry_run: false,
                        external_source: Some(item.provider.clone()),
                        external_id: Some(item.external_id.clone()),
                        hide_qty_price: false,
                    },
                    actor,
                )
                .await?;
            }
            "SUPPORT_TICKET" => {
                let title = payload
                    .get("title")
                    .and_then(|v| v.as_str())
                    .unwrap_or("External Support Ticket")
                    .to_string();
                let category = payload
                    .get("category")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                let priority = payload
                    .get("priority")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                let msg = payload
                    .get("message")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                self.create_support_case(
                    CreateSupportCaseInput {
                        client_id: target_client_id,
                        project_name: input.project_name.clone(),
                        custom_case_number: None,
                        title,
                        category,
                        priority,
                        status: Some("Open".to_string()),
                        reported_by: None,
                        assigned_to: None,
                        is_chargeable: false,
                        estimated_days: None,
                        time_spent_hours: None,
                        opened_date: Some(today),
                        resolved_date: None,
                        initial_message: msg,
                        initial_sender_role: Some("Client".to_string()),
                        initial_sender_name: Some(item.provider.to_uppercase()),
                        staged_file_ids: Vec::new(),
                    },
                    actor,
                )
                .await?;
            }
            "HOSTING_COST" => {
                let cost = input
                    .hosting_cost
                    .or_else(|| {
                        payload
                            .get("hosting_cost")
                            .and_then(|v| v.as_str())
                            .map(parse_dec)
                    })
                    .unwrap_or(Decimal::ZERO);
                let sched_id = input.schedule_id.or_else(|| {
                    payload.get("schedule_id").and_then(|v| v.as_i64())
                });
                #[cfg(feature = "it-pack")]
                if let Some(sid) = sched_id {
                    sqlx::query(
                        r#"
                        INSERT INTO it_recurring_hosting (schedule_id, with_hosting, hosting_cost)
                        VALUES (?, 1, ?)
                        ON CONFLICT(schedule_id) DO UPDATE SET hosting_cost = excluded.hosting_cost
                        "#,
                    )
                    .bind(sid)
                    .bind(fmt_dec(cost))
                    .execute(&self.pool)
                    .await?;
                }
                let _ = (cost, sched_id);
            }
            _ => {}
        }

        sqlx::query("UPDATE sync_staging_queue SET status = 'Approved', client_id = ? WHERE id = ?")
            .bind(target_client_id)
            .bind(id)
            .execute(&self.pool)
            .await?;

        self.record_log(
            actor,
            "APPROVE_SYNC_STAGING",
            "sync_staging_queue",
            Some(id),
            Some(serde_json::json!({ "provider": item.provider, "external_id": item.external_id }).to_string()),
        )
        .await?;

        let updated_row = sqlx::query("SELECT * FROM sync_staging_queue WHERE id = ?")
            .bind(id)
            .fetch_one(&self.pool)
            .await?;
        Ok(Self::map_sync_staging_row(&updated_row))
    }

    async fn ignore_sync_staging(&self, id: i64, actor: ActorSource) -> CrmResult<SyncStagingItem> {
        sqlx::query("UPDATE sync_staging_queue SET status = 'Ignored' WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        self.record_log(actor, "IGNORE_SYNC_STAGING", "sync_staging_queue", Some(id), None)
            .await?;
        let r = sqlx::query("SELECT * FROM sync_staging_queue WHERE id = ?")
            .bind(id)
            .fetch_one(&self.pool)
            .await?;
        Ok(Self::map_sync_staging_row(&r))
    }

    #[cfg(feature = "it-pack")]
    async fn probe_domain_ssl(&self, actor: ActorSource) -> CrmResult<Vec<DomainSslCheckItem>> {
        let rows = sqlx::query(
            r#"
            SELECT s.id, s.client_id, s.title,
                   h.domain_url, h.ssl_expiry_date, h.domain_expiry_date
            FROM recurring_schedules s
            INNER JOIN it_recurring_hosting h ON h.schedule_id = s.id
            WHERE s.is_active = 1
              AND h.domain_url IS NOT NULL
              AND TRIM(h.domain_url) != ''
            ORDER BY s.id ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await?;

        let client_entries = self.list_client_domain_ssl(None).await?;

        let mut unique_hosts: Vec<String> = Vec::new();
        for r in &rows {
            if let Some(raw) = r.get::<Option<String>, _>("domain_url") {
                if let Some(h) = extract_hostname_from_url(&raw) {
                    if !unique_hosts.contains(&h) {
                        unique_hosts.push(h);
                    }
                }
            }
        }
        for entry in &client_entries {
            if entry.item_type.eq_ignore_ascii_case("Web Hosting") {
                continue;
            }
            if let Some(h) = extract_hostname_from_url(&entry.domain_name) {
                if !unique_hosts.contains(&h) {
                    unique_hosts.push(h);
                }
            }
        }

        let live_map = tokio::task::spawn_blocking(move || probe_hosts_live(&unique_hosts))
            .await
            .unwrap_or_default();

        let today = chrono::Local::now().date_naive();
        let mut results = Vec::new();

        for r in rows {
            let sid: i64 = r.get("id");
            let cid: i64 = r.get("client_id");
            let title: String = r.get("title");
            let domain_url: String = r.get("domain_url");
            let existing_ssl: Option<String> = r.get("ssl_expiry_date");
            let existing_dom: Option<String> = r.get("domain_expiry_date");

            let live = extract_hostname_from_url(&domain_url).and_then(|h| live_map.get(&h));
            let ssl_exp = live.and_then(|(s, _)| s.clone()).or(existing_ssl);
            let dom_exp = live.and_then(|(_, d)| d.clone()).or(existing_dom);

            sqlx::query(
                "UPDATE it_recurring_hosting SET ssl_expiry_date = ?, domain_expiry_date = ? WHERE schedule_id = ?",
            )
            .bind(&ssl_exp)
            .bind(&dom_exp)
            .bind(sid)
            .execute(&self.pool)
            .await?;

            let ssl_days = ssl_exp
                .as_deref()
                .and_then(|s| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
                .map(|d| (d - today).num_days());
            let dom_days = dom_exp
                .as_deref()
                .and_then(|s| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
                .map(|d| (d - today).num_days());
            let days_rem = match (ssl_days, dom_days) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (Some(a), None) => Some(a),
                (None, Some(b)) => Some(b),
                (None, None) => None,
            };
            let status = match days_rem {
                Some(d) if d < 0 => "Expired".to_string(),
                Some(d) if d <= 30 => "ExpiringSoon".to_string(),
                Some(_) => "Healthy".to_string(),
                None => "Unconfigured".to_string(),
            };

            results.push(DomainSslCheckItem {
                schedule_id: sid,
                client_id: cid,
                title,
                domain_url,
                ssl_expiry_date: ssl_exp,
                domain_expiry_date: dom_exp,
                days_remaining: days_rem,
                status,
            });
        }

        for entry in client_entries {
            let label = match &entry.project_name {
                Some(p) if !p.trim().is_empty() => format!("[{}] {} ({})", p, entry.item_type, entry.provider),
                _ => format!("{} ({})", entry.item_type, entry.provider),
            };
            let is_hosting = entry.item_type.eq_ignore_ascii_case("Web Hosting");
            let is_ssl = !is_hosting && entry.item_type.to_ascii_lowercase().contains("ssl");
            let is_dom = !is_hosting && entry.item_type.to_ascii_lowercase().contains("domain");
            let live = if is_hosting {
                None
            } else {
                extract_hostname_from_url(&entry.domain_name).and_then(|h| live_map.get(&h))
            };
            let live_ssl = if is_ssl {
                live.and_then(|(s, _)| s.clone()).or_else(|| Some(entry.expiry_date.clone()))
            } else {
                None
            };
            let live_dom = if is_hosting || is_dom || !is_ssl {
                live.and_then(|(_, d)| d.clone()).or_else(|| Some(entry.expiry_date.clone()))
            } else {
                None
            };
            let ssl_days = live_ssl
                .as_deref()
                .and_then(|s| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
                .map(|d| (d - today).num_days());
            let dom_days = live_dom
                .as_deref()
                .and_then(|s| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
                .map(|d| (d - today).num_days());
            let days_rem = match (ssl_days, dom_days) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (Some(a), None) => Some(a),
                (None, Some(b)) => Some(b),
                (None, None) => entry.days_remaining,
            };
            let status = match days_rem {
                Some(d) if d < 0 => "Expired".to_string(),
                Some(d) if d <= 30 => "ExpiringSoon".to_string(),
                Some(_) => "Healthy".to_string(),
                None => entry.status,
            };

            results.push(DomainSslCheckItem {
                schedule_id: -entry.id,
                client_id: entry.client_id,
                title: label,
                domain_url: entry.domain_name,
                ssl_expiry_date: live_ssl,
                domain_expiry_date: live_dom,
                days_remaining: days_rem,
                status,
            });
        }

        sqlx::query(
            "UPDATE integration_configs SET last_sync_at = CURRENT_TIMESTAMP WHERE provider = 'domain_ssl'",
        )
        .execute(&self.pool)
        .await?;

        self.record_log(actor, "PROBE_DOMAIN_SSL", "recurring_schedules", None, None)
            .await?;

        Ok(results)
    }

    #[cfg(feature = "it-pack")]
    async fn list_domain_ssl_status(&self) -> CrmResult<Vec<DomainSslCheckItem>> {
        let rows = sqlx::query(
            r#"
            SELECT s.id, s.client_id, s.title,
                   h.domain_url, h.ssl_expiry_date, h.domain_expiry_date
            FROM recurring_schedules s
            INNER JOIN it_recurring_hosting h ON h.schedule_id = s.id
            WHERE s.is_active = 1
              AND h.domain_url IS NOT NULL
              AND TRIM(h.domain_url) != ''
            ORDER BY s.id ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await?;

        let client_entries = self.list_client_domain_ssl(None).await?;
        let today = chrono::Local::now().date_naive();
        let mut results = Vec::new();

        for r in rows {
            let sid: i64 = r.get("id");
            let cid: i64 = r.get("client_id");
            let title: String = r.get("title");
            let domain_url: String = r.get("domain_url");
            let ssl_exp: Option<String> = r.get("ssl_expiry_date");
            let dom_exp: Option<String> = r.get("domain_expiry_date");

            let ssl_days = ssl_exp
                .as_deref()
                .and_then(|s| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
                .map(|d| (d - today).num_days());
            let dom_days = dom_exp
                .as_deref()
                .and_then(|s| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
                .map(|d| (d - today).num_days());
            let days_rem = match (ssl_days, dom_days) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (Some(a), None) => Some(a),
                (None, Some(b)) => Some(b),
                (None, None) => None,
            };
            let status = match days_rem {
                Some(d) if d < 0 => "Expired".to_string(),
                Some(d) if d <= 30 => "ExpiringSoon".to_string(),
                Some(_) => "Healthy".to_string(),
                None => "Unconfigured".to_string(),
            };

            results.push(DomainSslCheckItem {
                schedule_id: sid,
                client_id: cid,
                title,
                domain_url,
                ssl_expiry_date: ssl_exp,
                domain_expiry_date: dom_exp,
                days_remaining: days_rem,
                status,
            });
        }

        for entry in client_entries {
            let label = match &entry.project_name {
                Some(p) if !p.trim().is_empty() => format!("[{}] {} ({})", p, entry.item_type, entry.provider),
                _ => format!("{} ({})", entry.item_type, entry.provider),
            };
            let is_hosting = entry.item_type.eq_ignore_ascii_case("Web Hosting");
            let is_ssl = !is_hosting && entry.item_type.to_ascii_lowercase().contains("ssl");
            let is_dom = !is_hosting && entry.item_type.to_ascii_lowercase().contains("domain");

            let ssl_exp = if is_ssl {
                Some(entry.expiry_date.clone())
            } else {
                None
            };
            let dom_exp = if is_hosting || is_dom || !is_ssl {
                Some(entry.expiry_date.clone())
            } else {
                None
            };
            let ssl_days = ssl_exp
                .as_deref()
                .and_then(|s| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
                .map(|d| (d - today).num_days());
            let dom_days = dom_exp
                .as_deref()
                .and_then(|s| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
                .map(|d| (d - today).num_days());
            let days_rem = match (ssl_days, dom_days) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (Some(a), None) => Some(a),
                (None, Some(b)) => Some(b),
                (None, None) => entry.days_remaining,
            };
            let status = match days_rem {
                Some(d) if d < 0 => "Expired".to_string(),
                Some(d) if d <= 30 => "ExpiringSoon".to_string(),
                Some(_) => "Healthy".to_string(),
                None => entry.status,
            };

            results.push(DomainSslCheckItem {
                schedule_id: -entry.id,
                client_id: entry.client_id,
                title: label,
                domain_url: entry.domain_name,
                ssl_expiry_date: ssl_exp,
                domain_expiry_date: dom_exp,
                days_remaining: days_rem,
                status,
            });
        }

        Ok(results)
    }

    async fn draft_outlook_email(
        &self,
        input: OutlookDraftInput,
        actor: ActorSource,
    ) -> CrmResult<serde_json::Value> {
        let company = self.get_company_profile().await?;
        let tpls = self.get_message_templates().await?;

        let (doc_opt, client_opt) = if let Some(doc_id) = input.document_id.filter(|&id| id > 0) {
            let mut doc = self.get_document(doc_id).await?;
            let client = self.get_client(doc.client_id).await?;
            if doc
                .pdf_path
                .as_deref()
                .map(|p| !std::path::Path::new(p).exists())
                .unwrap_or(true)
            {
                let compiled = self.compile_document_files(doc.id, None, actor).await?;
                doc.pdf_path = Some(compiled.pdf_path);
            }
            (Some(doc), Some(client))
        } else if let Some(cid) = input.client_id.filter(|&id| id > 0) {
            let client = self.get_client(cid).await?;
            (None, Some(client))
        } else {
            (None, None)
        };

        let proj_name = input
            .project_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("");

        let matched_project = client_opt.as_ref().and_then(|cl| {
            if proj_name.is_empty() {
                None
            } else {
                cl.projects.iter().find(|p| p.name.trim() == proj_name)
            }
        });

        let contact_name = matched_project
            .and_then(|p| p.notes.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or_else(|| {
                client_opt
                    .as_ref()
                    .and_then(|c| c.contact_person.as_deref())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
            })
            .or_else(|| client_opt.as_ref().map(|c| c.company_name.as_str()))
            .unwrap_or("Valued Client");

        let client_name = client_opt
            .as_ref()
            .map(|c| c.company_name.as_str())
            .unwrap_or("");

        let to_email = input
            .recipient_email
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .or_else(|| {
                matched_project
                    .and_then(|p| p.owner_email.as_deref())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_string())
            })
            .or_else(|| client_opt.as_ref().and_then(|c| c.email.clone()))
            .unwrap_or_default();

        let replace_vars = |raw: &str| -> String {
            let mut out = raw
                .replace("{{CompanyName}}", &company.company_name_en)
                .replace("{{CompanyNameTC}}", &company.company_name_tc)
                .replace("{{ClientName}}", client_name)
                .replace("{{ContactName}}", contact_name)
                .replace("{{ProjectName}}", proj_name);
            if let Some(ref d) = doc_opt {
                out = out
                    .replace("{{DocType}}", &d.doc_type)
                    .replace("{{DocNumber}}", &d.doc_number)
                    .replace("{{Currency}}", &d.currency)
                    .replace("{{Amount}}", &fmt_dec(d.total_amount))
                    .replace("{{Reference}}", d.reference.as_deref().unwrap_or(""));
            } else {
                out = out
                    .replace("{{DocType}}", "")
                    .replace("{{DocNumber}}", "")
                    .replace("{{Currency}}", "")
                    .replace("{{Amount}}", "")
                    .replace("{{Reference}}", "");
            }
            out.trim().to_string()
        };

        let subject = input
            .subject
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| {
                if doc_opt.is_some() {
                    replace_vars(&tpls.outlook_doc_subject)
                } else {
                    replace_vars(&tpls.outlook_general_subject)
                }
            });

        let body = input
            .body
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| {
                if doc_opt.is_some() {
                    replace_vars(&tpls.outlook_doc_body)
                } else {
                    replace_vars(&tpls.outlook_general_body)
                }
            })
            .replace("\r\n", "\n")
            .replace('\n', "\r\n");

        let pdf_path = doc_opt
            .as_ref()
            .and_then(|d| d.pdf_path.clone())
            .unwrap_or_default();

        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            const PS_OUTLOOK_DRAFT: &str = r#"
try {
    $ol = try {
        [System.Runtime.InteropServices.Marshal]::GetActiveObject('Outlook.Application')
    } catch {
        New-Object -ComObject Outlook.Application
    }
    $mail = $ol.CreateItem(0)
    $mail.To = $env:EC_CRM_MAIL_TO
    $mail.Subject = $env:EC_CRM_MAIL_SUBJECT
    $rawBody = [string]$env:EC_CRM_MAIL_BODY
    $null = $mail.GetInspector
    $origHtml = [string]$mail.HTMLBody
    if ($mail.BodyFormat -eq 2 -and -not [string]::IsNullOrWhiteSpace($origHtml) -and $origHtml -match '(?is)<body\b[^>]*>') {
        $styleClass = ''
        if ($origHtml -match '(?is)span\.(EmailStyle\d+)\s*\{[^}]*mso-style-type:\s*personal-compose') {
            $styleClass = $Matches[1]
        }
        $spanOpen = if ($styleClass) { "<span class=$styleClass>" } else { '<span>' }
        $initPattern = '(?is)(<div\b[^>]*class=[\x22\x27]?WordSection1[\x22\x27]?[^>]*>)\s*<p\b[^>]*class=[\x22\x27]?MsoNormal[\x22\x27]?[^>]*>(<span\b[^>]*>)?(?:<o:p>)?&nbsp;(?:</o:p>)?(?:</span>)?</p>'
        $initMatch = [regex]::Match($origHtml, $initPattern)
        if ($initMatch.Success -and $initMatch.Groups[2].Success) {
            $initSpan = $initMatch.Groups[2].Value
            if ($styleClass -and $initSpan -notmatch '(?i)\bclass=') {
                $spanOpen = $initSpan -replace '(?i)^<span\b', "<span class=$styleClass"
            } else {
                $spanOpen = $initSpan
            }
        }
        $norm = $rawBody -replace "`r`n", "`n" -replace "`r", "`n"
        $lines = $norm -split "`n"
        $paras = ($lines | ForEach-Object {
            if ([string]::IsNullOrEmpty($_)) {
                "<p class=MsoNormal>${spanOpen}<o:p>&nbsp;</o:p></span></p>"
            } else {
                $enc = [System.Net.WebUtility]::HtmlEncode($_)
                "<p class=MsoNormal>${spanOpen}${enc}<o:p></o:p></span></p>"
            }
        }) -join "`r`n"
        if ($initMatch.Success) {
            $prefixEnd = $initMatch.Groups[1].Index + $initMatch.Groups[1].Length
            $suffixStart = $initMatch.Index + $initMatch.Length
            $mail.HTMLBody = $origHtml.Substring(0, $prefixEnd) + $paras + $origHtml.Substring($suffixStart)
        } else {
            $wsMatch = [regex]::Match($origHtml, '(?is)<div\b[^>]*class=[\x22\x27]?WordSection1[\x22\x27]?[^>]*>')
            if ($wsMatch.Success) {
                $ins = $wsMatch.Index + $wsMatch.Length
                $mail.HTMLBody = $origHtml.Substring(0, $ins) + $paras + $origHtml.Substring($ins)
            } else {
                $bMatch = [regex]::Match($origHtml, '(?is)<body\b[^>]*>')
                $ins = $bMatch.Index + $bMatch.Length
                $mail.HTMLBody = $origHtml.Substring(0, $ins) + $paras + $origHtml.Substring($ins)
            }
        }
    } else {
        $mail.Body = $rawBody
    }
    $att = $env:EC_CRM_MAIL_ATTACHMENT
    if (-not [string]::IsNullOrWhiteSpace($att) -and (Test-Path -LiteralPath $att)) {
        [void]$mail.Attachments.Add($att)
    }
    $mail.Display()
} catch {
    if (-not [string]::IsNullOrWhiteSpace($env:EC_CRM_MAILTO_URI)) {
        Start-Process $env:EC_CRM_MAILTO_URI
    }
}
"#;
            let mailto_uri = format!(
                "mailto:{}?subject={}",
                urlencoding_simple(&to_email),
                urlencoding_simple(&subject),
            );
            let _ = std::process::Command::new("powershell")
                .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", PS_OUTLOOK_DRAFT])
                .env("EC_CRM_MAIL_TO", &to_email)
                .env("EC_CRM_MAIL_SUBJECT", &subject)
                .env("EC_CRM_MAIL_BODY", &body)
                .env("EC_CRM_MAIL_ATTACHMENT", &pdf_path)
                .env("EC_CRM_MAILTO_URI", &mailto_uri)
                .creation_flags(CREATE_NO_WINDOW)
                .spawn();
        }

        let doc_num_str = doc_opt
            .as_ref()
            .map(|d| d.doc_number.clone())
            .unwrap_or_else(|| "GENERAL".to_string());

        self.record_log(
            actor,
            "OUTLOOK_DRAFT_EMAIL",
            "documents",
            doc_opt.as_ref().map(|d| d.id),
            Some(serde_json::json!({ "doc_number": doc_num_str, "to": to_email }).to_string()),
        )
        .await?;

        Ok(serde_json::json!({
            "ok": true,
            "doc_number": doc_num_str,
            "to": to_email,
            "subject": subject,
            "pdf_path": pdf_path
        }))
    }
}

pub(crate) fn urlencoding_simple(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => {
                use std::fmt::Write;
                let _ = write!(out, "%{:02X}", b);
            }
        }
    }
    out
}

#[cfg(feature = "it-pack")]
fn extract_hostname_from_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let no_scheme = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .unwrap_or(trimmed);
    let host_port = no_scheme.split(&['/', '?', '#'][..]).next().unwrap_or("").trim();
    let host = host_port
        .split(':')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if host.is_empty()
        || !host.contains('.')
        || host.starts_with('.')
        || host.ends_with('.')
        || !host.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
    {
        None
    } else {
        Some(host)
    }
}

#[cfg(feature = "it-pack")]
fn probe_hosts_live(
    hosts: &[String],
) -> std::collections::HashMap<String, (Option<String>, Option<String>)> {
    let mut map = std::collections::HashMap::new();
    if hosts.is_empty() {
        return map;
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        let hosts_json = serde_json::to_string(hosts).unwrap_or_else(|_| "[]".to_string());
        const PS_PROBE_HOSTS: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12 -bor [Net.SecurityProtocolType]::Tls13
$hosts = $env:EC_CRM_HOSTS_JSON | ConvertFrom-Json
$results = @()
foreach ($h in $hosts) {
  $sslExp = $null
  $domExp = $null
  try {
    $tcp = New-Object System.Net.Sockets.TcpClient
    $iar = $tcp.BeginConnect($h, 443, $null, $null)
    if ($iar.AsyncWaitHandle.WaitOne(3500, $false) -and $tcp.Connected) {
      $tcp.EndConnect($iar)
      $cb = [System.Net.Security.RemoteCertificateValidationCallback]{ $true }
      $ssl = New-Object System.Net.Security.SslStream($tcp.GetStream(), $false, $cb)
      $ssl.ReadTimeout = 3500
      $ssl.AuthenticateAsClient($h)
      if ($ssl.RemoteCertificate) {
        $cert = New-Object System.Security.Cryptography.X509Certificates.X509Certificate2($ssl.RemoteCertificate)
        $sslExp = $cert.NotAfter.ToString('yyyy-MM-dd')
      }
      $ssl.Close()
    }
    $tcp.Close()
  } catch {}

  try {
    $parts = $h.Split('.')
    $regDom = if ($parts.Length -ge 2) {
      if ($parts.Length -ge 3 -and $parts[$parts.Length - 2] -in @('com','net','org','edu','gov') -and $parts[$parts.Length - 1].Length -eq 2) {
        ($parts[($parts.Length - 3)..($parts.Length - 1)]) -join '.'
      } else {
        ($parts[($parts.Length - 2)..($parts.Length - 1)]) -join '.'
      }
    } else { $h }
    $rdap = Invoke-RestMethod -Uri ("https://rdap.org/domain/" + $regDom) -TimeoutSec 4 -Headers @{ Accept = 'application/rdap+json, application/json' }
    if ($rdap -and $rdap.events) {
      $expEv = $rdap.events | Where-Object { $_.eventAction -eq 'expiration' } | Select-Object -First 1
      if ($expEv -and $expEv.eventDate) {
        $domExp = ([datetime]$expEv.eventDate).ToString('yyyy-MM-dd')
      }
    }
  } catch {}

  $results += [PSCustomObject]@{
    host = $h
    ssl_expiry = $sslExp
    domain_expiry = $domExp
  }
}
$results | ConvertTo-Json -Compress
"#;

        if let Ok(output) = std::process::Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", PS_PROBE_HOSTS])
            .env("EC_CRM_HOSTS_JSON", &hosts_json)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            if output.status.success() {
                let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(&stdout) {
                    let arr = if val.is_array() {
                        val.as_array().cloned().unwrap_or_default()
                    } else if val.is_object() {
                        vec![val]
                    } else {
                        Vec::new()
                    };
                    for item in arr {
                        if let Some(host) = item.get("host").and_then(|v| v.as_str()) {
                            let ssl = item
                                .get("ssl_expiry")
                                .and_then(|v| v.as_str())
                                .map(|s| s.to_string());
                            let dom = item
                                .get("domain_expiry")
                                .and_then(|v| v.as_str())
                                .map(|s| s.to_string());
                            map.insert(host.to_string(), (ssl, dom));
                        }
                    }
                }
            }
        }
    }
    let _ = hosts;
    map
}


#[async_trait]
impl OtherIncomeRepository for SqliteDal {
    async fn list_other_income(
        &self,
        client_id: Option<i64>,
        unapplied_credits_only: bool,
    ) -> CrmResult<Vec<OtherIncomeEntry>> {
        let mut sql = String::from(
            r#"
            SELECT oi.*, c.company_name AS client_name, d.doc_number AS applied_invoice_number
            FROM other_income oi
            LEFT JOIN clients c ON c.id = oi.client_id
            LEFT JOIN documents d ON d.id = oi.applied_invoice_id
            WHERE 1=1
            "#,
        );
        if client_id.is_some() {
            sql.push_str(" AND oi.client_id = ?");
        }
        if unapplied_credits_only {
            sql.push_str(" AND oi.is_client_credit = 1 AND oi.applied_invoice_id IS NULL");
        }
        sql.push_str(" ORDER BY oi.income_date DESC, oi.id DESC");

        let prefs = self.get_preferences().await?;
        let primary_cur = prefs.default_currency.trim().to_uppercase();
        let mut q = sqlx::query(sqlx::AssertSqlSafe(sql));
        if let Some(cid) = client_id {
            q = q.bind(cid);
        }
        let rows = q.fetch_all(&self.pool).await?;
        Ok(rows
            .iter()
            .map(|r| {
                let original_currency: String = r.get("original_currency");
                let net_original_amount = parse_dec(r.get("net_original_amount"));
                let settlement_currency: String = r.get("settlement_currency");
                let net_settled_amount = parse_dec(r.get("net_settled_amount"));
                let primary_currency_amount = Self::resolve_other_income_primary_amount(
                    &primary_cur,
                    &original_currency,
                    net_original_amount,
                    &settlement_currency,
                    net_settled_amount,
                );
                OtherIncomeEntry {
                    id: r.get("id"),
                    income_date: r.get("income_date"),
                    channel: r.get("channel"),
                    title: r.get("title"),
                    original_currency,
                    gross_amount: parse_dec(r.get("gross_amount")),
                    platform_fee: parse_dec(r.get("platform_fee")),
                    net_original_amount,
                    exchange_rate: r
                        .try_get::<Option<String>, _>("exchange_rate")
                        .ok()
                        .flatten()
                        .map(|s| parse_dec(&s)),
                    settlement_currency,
                    net_settled_amount,
                    primary_currency_amount,
                    reference_no: r.try_get("reference_no").ok().flatten(),
                client_id: r.try_get("client_id").ok().flatten(),
                client_name: r.try_get("client_name").ok().flatten(),
                project_name: r.try_get("project_name").ok().flatten(),
                is_client_credit: r.get::<i64, _>("is_client_credit") != 0,
                applied_invoice_id: r.try_get("applied_invoice_id").ok().flatten(),
                applied_invoice_number: r.try_get("applied_invoice_number").ok().flatten(),
                applied_at: r.try_get("applied_at").ok().flatten(),
                attachment_path: r.try_get("attachment_path").ok().flatten(),
                notes: r.try_get("notes").ok().flatten(),
                created_at: r.get("created_at"),
                }
            })
            .collect())
    }

    async fn create_other_income(
        &self,
        input: CreateOtherIncomeInput,
        actor: ActorSource,
    ) -> CrmResult<OtherIncomeEntry> {
        let raw_channel = input.channel.trim();
        let title = input.title.trim();
        if raw_channel.is_empty() || title.is_empty() {
            return Err(CrmError::Validation(
                "Channel and title are required".to_string(),
            ));
        }
        let channel_owned = crate::models::normalize_other_income_channel(raw_channel);
        let channel = channel_owned.as_str();
        let default_cur = self.get_preferences().await?.default_currency;
        let orig_cur = input.original_currency.trim().to_uppercase();
        let orig_cur = if orig_cur.is_empty() {
            default_cur.clone()
        } else {
            orig_cur
        };
        let settle_cur = input
            .settlement_currency
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_uppercase())
            .unwrap_or(default_cur);
        let net_orig = (input.gross_amount - input.platform_fee).max(Decimal::ZERO);
        let proj = input
            .project_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        let ref_no = input
            .reference_no
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());

        let resolved_attachment_path = if let Some(tok) = input
            .attachment_staging_token
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(
                self.commit_other_income_attachment(
                    tok,
                    input.income_date.trim(),
                    channel,
                    ref_no.as_deref(),
                )
                .await?,
            )
        } else {
            input
                .attachment_path
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
        };

        let res = sqlx::query(
            r#"
            INSERT INTO other_income (
                income_date, channel, title, original_currency,
                gross_amount, platform_fee, net_original_amount,
                exchange_rate, settlement_currency, net_settled_amount,
                reference_no, client_id, project_name, is_client_credit, attachment_path, notes
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(input.income_date.trim())
        .bind(channel)
        .bind(title)
        .bind(&orig_cur)
        .bind(fmt_dec(input.gross_amount))
        .bind(fmt_dec(input.platform_fee))
        .bind(fmt_dec(net_orig))
        .bind(input.exchange_rate.map(|d| d.round_dp(6).to_string()))
        .bind(&settle_cur)
        .bind(fmt_dec(input.net_settled_amount))
        .bind(&ref_no)
        .bind(input.client_id)
        .bind(&proj)
        .bind(if input.is_client_credit && input.client_id.is_some() { 1 } else { 0 })
        .bind(&resolved_attachment_path)
        .bind(input.notes.as_deref().map(str::trim).filter(|s| !s.is_empty()))
        .execute(&self.pool)
        .await?;

        let id = res.last_insert_rowid();
        self.record_log(
            actor,
            "CREATE_OTHER_INCOME",
            "other_income",
            Some(id),
            Some(serde_json::json!({ "channel": channel, "title": title, "net_settled_amount": fmt_dec(input.net_settled_amount) }).to_string()),
        )
        .await?;

        let list = self.list_other_income(None, false).await?;
        list.into_iter()
            .find(|e| e.id == id)
            .ok_or_else(|| CrmError::Validation("Created other_income entry not found".to_string()))
    }

    async fn update_other_income(
        &self,
        id: i64,
        input: UpdateOtherIncomeInput,
        actor: ActorSource,
    ) -> CrmResult<OtherIncomeEntry> {
        let raw_channel = input.channel.trim();
        let title = input.title.trim();
        if raw_channel.is_empty() || title.is_empty() {
            return Err(CrmError::Validation(
                "Channel and title are required".to_string(),
            ));
        }
        let channel_owned = crate::models::normalize_other_income_channel(raw_channel);
        let channel = channel_owned.as_str();
        let default_cur = self.get_preferences().await?.default_currency;
        let orig_cur = input.original_currency.trim().to_uppercase();
        let orig_cur = if orig_cur.is_empty() {
            default_cur.clone()
        } else {
            orig_cur
        };
        let settle_cur = input
            .settlement_currency
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_uppercase())
            .unwrap_or(default_cur);
        let net_orig = (input.gross_amount - input.platform_fee).max(Decimal::ZERO);
        let proj = input
            .project_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        let ref_no = input
            .reference_no
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());

        let resolved_attachment_path = if let Some(tok) = input
            .attachment_staging_token
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(
                self.commit_other_income_attachment(
                    tok,
                    input.income_date.trim(),
                    channel,
                    ref_no.as_deref(),
                )
                .await?,
            )
        } else {
            input
                .attachment_path
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
        };

        sqlx::query(
            r#"
            UPDATE other_income
            SET income_date = ?, channel = ?, title = ?, original_currency = ?,
                gross_amount = ?, platform_fee = ?, net_original_amount = ?,
                exchange_rate = ?, settlement_currency = ?, net_settled_amount = ?,
                reference_no = ?, client_id = ?, project_name = ?,
                is_client_credit = ?, attachment_path = ?, notes = ?
            WHERE id = ?
            "#,
        )
        .bind(input.income_date.trim())
        .bind(channel)
        .bind(title)
        .bind(&orig_cur)
        .bind(fmt_dec(input.gross_amount))
        .bind(fmt_dec(input.platform_fee))
        .bind(fmt_dec(net_orig))
        .bind(input.exchange_rate.map(|d| d.round_dp(6).to_string()))
        .bind(&settle_cur)
        .bind(fmt_dec(input.net_settled_amount))
        .bind(&ref_no)
        .bind(input.client_id)
        .bind(&proj)
        .bind(if input.is_client_credit && input.client_id.is_some() { 1 } else { 0 })
        .bind(&resolved_attachment_path)
        .bind(input.notes.as_deref().map(str::trim).filter(|s| !s.is_empty()))
        .bind(id)
        .execute(&self.pool)
        .await?;

        self.record_log(
            actor,
            "UPDATE_OTHER_INCOME",
            "other_income",
            Some(id),
            None,
        )
        .await?;

        let list = self.list_other_income(None, false).await?;
        list.into_iter()
            .find(|e| e.id == id)
            .ok_or_else(|| CrmError::Validation(format!("other_income {} not found", id)))
    }

    async fn delete_other_income(&self, id: i64, actor: ActorSource) -> CrmResult<()> {
        sqlx::query("DELETE FROM other_income WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        self.record_log(actor, "DELETE_OTHER_INCOME", "other_income", Some(id), None)
            .await?;
        Ok(())
    }

    async fn apply_other_income_credits_to_invoice(
        &self,
        invoice_id: i64,
        credit_ids: Vec<i64>,
        actor: ActorSource,
    ) -> CrmResult<Document> {
        if credit_ids.is_empty() {
            return self.get_document(invoice_id).await;
        }
        let doc = self.get_document(invoice_id).await?;
        if doc.doc_type != "Invoice" {
            return Err(CrmError::Validation(
                "Credits can only be applied to Invoices".to_string(),
            ));
        }
        if doc.status == "Void" || doc.status == "Superseded" {
            return Err(CrmError::Validation(
                "Cannot apply credits to a Void or Superseded invoice".to_string(),
            ));
        }

        let all_credits = self.list_other_income(Some(doc.client_id), true).await?;
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        let mut next_sort = doc
            .items
            .iter()
            .map(|it| it.sort_order)
            .max()
            .unwrap_or(0)
            + 1;
        let mut added_credit_total = Decimal::ZERO;

        for cid in &credit_ids {
            let Some(credit) = all_credits.iter().find(|c| c.id == *cid) else {
                continue;
            };
            let channel_label = crate::models::format_other_income_channel_label(&credit.channel);
            let neg_amount = -credit.net_settled_amount;
            let desc = match credit.reference_no.as_deref() {
                Some(r) if !r.trim().is_empty() => format!(
                    "Less: {} Credit — {} ({}, Ref: {})",
                    channel_label, credit.title, credit.income_date, r
                ),
                _ => format!(
                    "Less: {} Credit — {} ({})",
                    channel_label, credit.title, credit.income_date
                ),
            };
            sqlx::query(
                r#"
                INSERT INTO document_items (
                    document_id, sort_order, item_code, description, quantity, unit, unit_price, discount_rate, line_total
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
                "#,
            )
            .bind(invoice_id)
            .bind(next_sort)
            .bind("Credit")
            .bind(&desc)
            .bind("1.00")
            .bind("lot")
            .bind(fmt_dec(neg_amount))
            .bind("0.00")
            .bind(fmt_dec(neg_amount))
            .execute(&self.pool)
            .await?;

            sqlx::query(
                "UPDATE other_income SET applied_invoice_id = ?, applied_at = ? WHERE id = ?",
            )
            .bind(invoice_id)
            .bind(&today)
            .bind(credit.id)
            .execute(&self.pool)
            .await?;

            next_sort += 1;
            added_credit_total += credit.net_settled_amount;
        }

        let new_subtotal = doc.subtotal - added_credit_total;
        let new_total = (new_subtotal - doc.discount_amount).max(Decimal::ZERO);
        let new_status = if doc.paid_amount >= new_total && new_total > Decimal::ZERO {
            "Paid".to_string()
        } else {
            doc.status.clone()
        };

        sqlx::query(
            "UPDATE documents SET subtotal = ?, total_amount = ?, status = ? WHERE id = ?",
        )
        .bind(fmt_dec(new_subtotal))
        .bind(fmt_dec(new_total))
        .bind(&new_status)
        .bind(invoice_id)
        .execute(&self.pool)
        .await?;

        self.record_log(
            actor,
            "APPLY_OTHER_INCOME_CREDITS",
            "documents",
            Some(invoice_id),
            Some(serde_json::json!({ "credit_ids": credit_ids, "total_credited": fmt_dec(added_credit_total) }).to_string()),
        )
        .await?;

        self.get_document(invoice_id).await
    }
}


impl SqliteDal {
    fn resolve_other_income_primary_amount(
        primary_cur: &str,
        orig_cur: &str,
        net_orig: Decimal,
        settle_cur: &str,
        net_settled: Decimal,
    ) -> Option<Decimal> {
        if settle_cur.trim().eq_ignore_ascii_case(primary_cur.trim()) {
            Some(net_settled)
        } else if orig_cur.trim().eq_ignore_ascii_case(primary_cur.trim()) {
            Some(net_orig)
        } else {
            None
        }
    }

    async fn commit_other_income_attachment(
        &self,
        staging_token: &str,
        income_date: &str,
        channel: &str,
        ref_no: Option<&str>,
    ) -> CrmResult<String> {
        let staged_path = self.config.staging_dir().join(staging_token);
        if !staged_path.exists() {
            return Err(CrmError::StagingFileNotFound(staging_token.to_string()));
        }
        let original_name = staging_token
            .split_once("__")
            .map(|(_, name)| name.to_string())
            .unwrap_or_else(|| staging_token.to_string());

        let prefs = self.get_preferences().await?;
        let target_dir = if let Some(income_root) = prefs
            .income_record_root_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            std::path::PathBuf::from(income_root)
        } else {
            self.config.vault_root.join("other_income")
        };
        std::fs::create_dir_all(&target_dir)?;

        let safe_ch = sanitize_path_segment(channel);
        let safe_ref = ref_no
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|r| format!("_{}", sanitize_path_segment(r)))
            .unwrap_or_default();
        let safe_orig = sanitize_path_segment(&original_name);
        let base_name = format!("{}_{}{}_{}", income_date, safe_ch, safe_ref, safe_orig);
        let mut final_path = target_dir.join(&base_name);
        if final_path.exists() {
            let short_id = &uuid::Uuid::new_v4().to_string()[..8];
            final_path = target_dir.join(format!("{}_{}", short_id, base_name));
        }

        if std::fs::rename(&staged_path, &final_path).is_err() {
            std::fs::copy(&staged_path, &final_path)?;
            let _ = std::fs::remove_file(&staged_path);
        }

        Ok(final_path.to_string_lossy().to_string())
    }
}
