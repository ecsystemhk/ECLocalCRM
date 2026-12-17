use crate::error::CrmError;
use crate::models::*;
use crate::numbering::NumberingPatternEngine;
use crate::pdf_engine::{PdfConverterDiagnostics, PdfConverterEngine, PortableLibreOfficeSetupStatus};
use crate::repositories::*;
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use chrono::{NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use tower_http::cors::{Any, CorsLayer};

impl IntoResponse for CrmError {
    fn into_response(self) -> Response {
        let status = match self {
            CrmError::ClientNotFound(_) | CrmError::DocumentNotFound(_) | CrmError::StagingFileNotFound(_) => {
                StatusCode::NOT_FOUND
            }
            CrmError::DuplicateCustomerNo(_) | CrmError::InsufficientMandayBalance { .. } | CrmError::Validation(_) => {
                StatusCode::BAD_REQUEST
            }
            CrmError::AccessDenied(_) => StatusCode::FORBIDDEN,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        (status, Json(self.to_structured())).into_response()
    }
}

#[derive(Debug, Deserialize)]
pub struct PreviewNumberRequest {
    pub doc_type: String,
    pub pattern: String,
    pub reset_policy: String,
    pub date: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct PreviewNumberResponse {
    pub ok: bool,
    pub preview: String,
    pub period_key: String,
}

#[derive(Debug, Deserialize)]
pub struct UpdateNumberingRequest {
    pub quote_pattern: String,
    pub invoice_pattern: String,
    pub receipt_pattern: String,
    pub sequence_reset_policy: String,
}

#[derive(Debug, Deserialize)]
pub struct StageAttachmentRequest {
    pub file_name: String,
    #[serde(default)]
    pub content_text: String,
    pub content_base64: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CommitAttachmentRequest {
    pub client_id: i64,
    pub staging_token: String,
    pub category: String,
    pub attachment_type: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CancelAttachmentRequest {
    pub staging_token: String,
}

#[derive(Debug, Deserialize)]
pub struct TestGenerateTemplateRequest {
    pub doc_type: String,
}

#[derive(Debug, Deserialize)]
pub struct CompileDocumentRequest {
    pub template_id: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateExportPreferencesRequest {
    pub export_root_path: Option<String>,
    pub export_file_naming: String,
    pub income_record_root_path: Option<String>,
    #[serde(default)]
    pub date_format: Option<String>,
    #[serde(default)]
    pub amount_decimal_mode: Option<String>,
    #[serde(default)]
    pub default_currency: Option<String>,
    #[serde(default)]
    pub default_payment_term: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateRevisionRequest {
    pub custom_variant_tag: Option<String>,
    pub updated_items: Option<Vec<DocumentItemInput>>,
}

pub fn is_allowed_local_origin(origin: &str) -> bool {
    let o = origin.trim().trim_end_matches('/');
    matches!(
        o,
        "http://127.0.0.1:5173"
            | "http://localhost:5173"
            | "http://127.0.0.1:1420"
            | "http://localhost:1420"
            | "http://127.0.0.1:3721"
            | "http://localhost:3721"
            | "tauri://localhost"
            | "http://tauri.localhost"
            | "https://tauri.localhost"
    )
}

pub fn is_allowed_local_host(host: &str) -> bool {
    let h = host.trim().to_ascii_lowercase();
    let hostname = if let Some(rest) = h.strip_prefix('[') {
        rest.split(']').next().unwrap_or("")
    } else {
        h.split(':').next().unwrap_or("")
    };
    matches!(
        hostname,
        "127.0.0.1" | "localhost" | "::1" | "tauri.localhost"
    )
}

fn extract_origin_from_referer(referer: &str) -> Option<String> {
    let trimmed = referer.trim();
    let scheme_end = trimmed.find("://")?;
    let after_scheme = &trimmed[scheme_end + 3..];
    let authority_end = after_scheme
        .find(|c| matches!(c, '/' | '?' | '#'))
        .unwrap_or(after_scheme.len());
    Some(trimmed[..scheme_end + 3 + authority_end].to_string())
}

fn extract_query_param<'a>(query: Option<&'a str>, key: &str) -> Option<&'a str> {
    let q = query?;
    for pair in q.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key && !v.is_empty() {
                return Some(v);
            }
        }
    }
    None
}

fn is_asset_query_token_path(path: &str) -> bool {
    path == "/api/company-profile/logo"
        || path == "/api/files/view"
        || (path.starts_with("/api/support-cases/attachments/") && path.ends_with("/content"))
}

async fn local_api_security_guard(
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> Result<Response, StatusCode> {
    if let Some(host) = req
        .headers()
        .get(axum::http::header::HOST)
        .and_then(|v| v.to_str().ok())
    {
        if !is_allowed_local_host(host) {
            return Err(StatusCode::FORBIDDEN);
        }
    }

    let origin_header = req
        .headers()
        .get(axum::http::header::ORIGIN)
        .and_then(|v| v.to_str().ok());

    if let Some(origin) = origin_header {
        if !is_allowed_local_origin(origin) {
            return Err(StatusCode::FORBIDDEN);
        }
    }

    if let Some(fetch_site) = req.headers().get("sec-fetch-site").and_then(|v| v.to_str().ok()) {
        if fetch_site.eq_ignore_ascii_case("cross-site") {
            let allowed_by_origin = origin_header.map(is_allowed_local_origin).unwrap_or(false);
            let allowed_by_safe_referer = (req.method() == axum::http::Method::GET
                || req.method() == axum::http::Method::HEAD)
                && req
                    .headers()
                    .get(axum::http::header::REFERER)
                    .and_then(|v| v.to_str().ok())
                    .and_then(extract_origin_from_referer)
                    .map(|o| is_allowed_local_origin(&o))
                    .unwrap_or(false);
            if !allowed_by_origin && !allowed_by_safe_referer {
                return Err(StatusCode::FORBIDDEN);
            }
        }
    }

    if let Ok(expected_token) = std::env::var("EC_CRM_API_TOKEN") {
        let expected = expected_token.trim();
        if !expected.is_empty() {
            let allow_query_token = (req.method() == axum::http::Method::GET
                || req.method() == axum::http::Method::HEAD)
                && is_asset_query_token_path(req.uri().path());
            let provided = req
                .headers()
                .get(axum::http::header::AUTHORIZATION)
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.strip_prefix("Bearer "))
                .or_else(|| req.headers().get("x-api-token").and_then(|v| v.to_str().ok()))
                .or_else(|| {
                    if allow_query_token {
                        extract_query_param(req.uri().query(), "token")
                    } else {
                        None
                    }
                })
                .map(str::trim);
            if provided != Some(expected) {
                return Err(StatusCode::UNAUTHORIZED);
            }
        }
    }

    Ok(next.run(req).await)
}

pub fn build_api_router(dal: SqliteDal) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(tower_http::cors::AllowOrigin::predicate(|origin, _req| {
            origin.to_str().map(is_allowed_local_origin).unwrap_or(false)
        }))
        .allow_methods(Any)
        .allow_headers(Any);

    let router = Router::new()
        .route("/api/status", get(handle_status))
        .route("/api/company-profile", get(handle_get_company_profile).put(handle_update_company_profile))
        .route("/api/company-profile/logo", get(handle_get_company_logo).post(handle_upload_company_logo))
        .route("/api/preferences", get(handle_get_preferences))
        .route("/api/preferences/numbering", post(handle_update_numbering))
        .route("/api/preferences/export", post(handle_update_export_preferences))
        .route("/api/preferences/vault", get(handle_get_vault_config).post(handle_update_vault_config))
        .route("/api/system/pick-folder", post(handle_pick_folder))
        .route("/api/numbering/preview", post(handle_preview_numbering))
        .route("/api/templates", get(handle_list_templates))
        .route("/api/templates/upload", post(handle_upload_template))
        .route("/api/templates/:id/default", axum::routing::put(handle_set_default_template))
        .route("/api/templates/:id/preview", post(handle_preview_template))
        .route("/api/templates/test-generate", post(handle_test_generate_template))
        .route("/api/files/view", get(handle_view_file))
        .route("/api/files/open", post(handle_open_file))
        .route("/api/backups", get(handle_list_backups).post(handle_create_backup))
        .route("/api/pdf-converters", get(handle_get_pdf_converters))
        .route(
            "/api/pdf-converters/portable-libreoffice/status",
            get(handle_get_portable_lo_status),
        )
        .route(
            "/api/pdf-converters/portable-libreoffice/setup",
            post(handle_start_portable_lo_setup),
        )
        .route("/api/clients", get(handle_list_clients).post(handle_create_client))
        .route(
            "/api/clients/:id",
            get(handle_get_client)
                .put(handle_update_client)
                .delete(handle_delete_client),
        )
        .route("/api/clients/:id/attachments", get(handle_list_client_attachments))
        .route("/api/clients/:id/mandays", get(handle_client_mandays))
        .route("/api/mandays/packages", post(handle_create_manday_package))
        .route(
            "/api/mandays/packages/:id",
            axum::routing::put(handle_update_manday_package).delete(handle_delete_manday_package),
        )
        .route("/api/mandays/deduct", post(handle_deduct_manday))
        .route(
            "/api/mandays/logs/:id",
            axum::routing::put(handle_update_manday_log).delete(handle_delete_manday_log),
        )
        .route("/api/documents", get(handle_list_documents).post(handle_create_document))
        .route(
            "/api/documents/:id",
            axum::routing::put(handle_update_document_metadata).delete(handle_delete_document),
        )
        .route("/api/documents/lineage/:base_number", get(handle_get_lineage))
        .route("/api/documents/:id/revision", post(handle_create_revision))
        .route("/api/documents/:id/convert-to-invoice", post(handle_convert_to_invoice))
        .route("/api/documents/:id/apply-credits", post(handle_apply_credits_to_invoice))
        .route("/api/other-income", get(handle_list_other_income).post(handle_create_other_income))
        .route(
            "/api/other-income/:id",
            axum::routing::put(handle_update_other_income).delete(handle_delete_other_income),
        )
        .route("/api/documents/:id/payments", get(handle_list_payments).post(handle_record_payment))
        .route("/api/payments/:payment_id", axum::routing::put(handle_update_payment))
        .route("/api/documents/:id/compile", post(handle_compile_document))
        .route("/api/attachments/stage", post(handle_stage_attachment))
        .route("/api/attachments/commit", post(handle_commit_attachment))
        .route("/api/attachments/cancel", post(handle_cancel_attachment))
        .route("/api/attachments", get(handle_list_attachments_by_category))
        .route("/api/attachments/:id", axum::routing::delete(handle_delete_attachment))
        .route("/api/dashboard", get(handle_dashboard_summary))
        .route("/api/recurring", get(handle_list_recurring).post(handle_create_recurring))
        .route(
            "/api/recurring/:id",
            axum::routing::put(handle_update_recurring).delete(handle_delete_recurring),
        )
        .route("/api/recurring/due", get(handle_list_due_recurring))
        .route("/api/recurring/batch-generate", post(handle_batch_generate_recurring))
        .route("/api/recurring/:id/generate-invoice", post(handle_generate_recurring_invoice))
        .route("/api/recurring/:id/items", get(handle_get_recurring_items))
        .route("/api/recurring/:id/toggle", axum::routing::put(handle_toggle_recurring))
        .route("/api/support-cases", get(handle_list_support_cases).post(handle_create_support_case))
        .route(
            "/api/support-cases/:id",
            get(handle_get_support_case)
                .put(handle_update_support_case)
                .delete(handle_delete_support_case),
        )
        .route("/api/support-cases/:id/messages", post(handle_add_case_message))
        .route(
            "/api/support-cases/messages/:msg_id",
            axum::routing::put(handle_update_case_message).delete(handle_delete_case_message),
        )
        .route("/api/support-cases/:id/deduct-mandays", post(handle_deduct_case_mandays))
        .route("/api/support-cases/attachments/:att_id/content", get(handle_case_attachment_content))
        .route("/api/integrations", get(handle_list_integrations))
        .route("/api/integrations/:provider", axum::routing::put(handle_update_integration))
        .route("/api/integrations/:provider/sync", post(handle_trigger_provider_sync))
        .route("/api/integrations/staging", get(handle_list_sync_staging))
        .route("/api/integrations/staging/:id/approve", post(handle_approve_sync_staging))
        .route("/api/integrations/staging/:id/ignore", post(handle_ignore_sync_staging))
        .route("/api/integrations/outlook/draft", post(handle_draft_outlook_email))
        .route("/api/system/open-url", post(handle_open_external_url))
        .route(
            "/api/message-templates",
            get(handle_get_message_templates).put(handle_update_message_templates),
        )
        .route(
            "/api/extensions",
            get(handle_get_custom_extensions).put(handle_update_custom_extensions),
        )
        .route("/api/audit-logs", get(handle_list_audit_logs));

    #[cfg(feature = "it-pack")]
    let router = router
        .route("/api/integrations/domain-ssl", get(handle_list_domain_ssl))
        .route("/api/integrations/domain-ssl/probe", post(handle_probe_domain_ssl))
        .route("/api/domain-ssl", get(handle_list_client_domain_ssl).post(handle_create_client_domain_ssl))
        .route(
            "/api/domain-ssl/:id",
            axum::routing::put(handle_update_client_domain_ssl).delete(handle_delete_client_domain_ssl),
        )
        .route("/api/domain-ssl/:id/renew", post(handle_renew_client_domain_ssl));

    router
        .layer(axum::middleware::from_fn(local_api_security_guard))
        .layer(cors)
        .with_state(dal)
}

async fn handle_status(State(dal): State<SqliteDal>) -> Result<Json<SystemStatusReport>, CrmError> {
    Ok(Json(dal.system_status().await?))
}

async fn handle_get_preferences(State(dal): State<SqliteDal>) -> Result<Json<SystemPreferences>, CrmError> {
    Ok(Json(dal.get_preferences().await?))
}

async fn handle_update_numbering(
    State(dal): State<SqliteDal>,
    Json(req): Json<UpdateNumberingRequest>,
) -> Result<Json<SystemPreferences>, CrmError> {
    let prefs = dal
        .update_numbering_patterns(
            &req.quote_pattern,
            &req.invoice_pattern,
            &req.receipt_pattern,
            &req.sequence_reset_policy,
            ActorSource::Gui,
        )
        .await?;
    Ok(Json(prefs))
}

async fn handle_update_export_preferences(
    State(dal): State<SqliteDal>,
    Json(req): Json<UpdateExportPreferencesRequest>,
) -> Result<Json<SystemPreferences>, CrmError> {
    let prefs = dal
        .update_export_preferences(
            req.export_root_path,
            &req.export_file_naming,
            req.income_record_root_path,
            req.date_format,
            req.amount_decimal_mode,
            req.default_currency,
            req.default_payment_term,
            ActorSource::Gui,
        )
        .await?;
    Ok(Json(prefs))
}

async fn handle_pick_folder() -> Result<Json<serde_json::Value>, CrmError> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        let ps_script = r#"
Add-Type -AssemblyName System.Windows.Forms
$dlg = New-Object System.Windows.Forms.FolderBrowserDialog
$dlg.Description = 'Select Root Export Folder for CRM Word & PDF Files'
$dlg.ShowNewFolderButton = $true
if ($dlg.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {
  Write-Output $dlg.SelectedPath
}
"#;
        let output = std::process::Command::new("powershell")
            .args(["-NoProfile", "-STA", "-Command", ps_script])
            .creation_flags(CREATE_NO_WINDOW)
            .output()?;
        let selected = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let path_val = if selected.is_empty() { None } else { Some(selected) };
        return Ok(Json(serde_json::json!({ "path": path_val })));
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok(Json(serde_json::json!({ "path": null })))
    }
}

async fn handle_preview_numbering(
    State(dal): State<SqliteDal>,
    Json(req): Json<PreviewNumberRequest>,
) -> Result<Json<PreviewNumberResponse>, CrmError> {
    let date = req
        .date
        .as_deref()
        .and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
        .unwrap_or_else(|| Utc::now().date_naive());
    let period_key = NumberingPatternEngine::period_key_for_date(&req.reset_policy, date);
    let preview = NumberingPatternEngine::preview_next(
        &dal.pool,
        &req.doc_type,
        &req.pattern,
        &req.reset_policy,
        date,
    )
    .await?;
    Ok(Json(PreviewNumberResponse {
        ok: true,
        preview,
        period_key,
    }))
}

async fn handle_list_clients(
    State(dal): State<SqliteDal>,
    Query(filter): Query<ClientFilter>,
) -> Result<Json<Vec<Client>>, CrmError> {
    Ok(Json(dal.list_clients(filter).await?))
}

async fn handle_create_client(
    State(dal): State<SqliteDal>,
    Json(input): Json<CreateClientInput>,
) -> Result<Json<Client>, CrmError> {
    Ok(Json(dal.create_client(input, ActorSource::Gui).await?))
}

async fn handle_client_mandays(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
) -> Result<Json<ClientMandaySummary>, CrmError> {
    Ok(Json(dal.get_client_summary(id).await?))
}

async fn handle_create_manday_package(
    State(dal): State<SqliteDal>,
    Json(input): Json<CreateMandayPackageInput>,
) -> Result<Json<MandayPackage>, CrmError> {
    Ok(Json(dal.create_package(input, ActorSource::Gui).await?))
}

async fn handle_update_manday_package(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
    Json(input): Json<UpdateMandayPackageInput>,
) -> Result<Json<MandayPackage>, CrmError> {
    Ok(Json(dal.update_package(id, input, ActorSource::Gui).await?))
}

async fn handle_delete_manday_package(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
) -> Result<Json<serde_json::Value>, CrmError> {
    dal.delete_package(id, ActorSource::Gui).await?;
    Ok(Json(serde_json::json!({ "ok": true, "id": id })))
}

async fn handle_deduct_manday(
    State(dal): State<SqliteDal>,
    Json(input): Json<DeductMandayInput>,
) -> Result<Json<DeductMandayResult>, CrmError> {
    Ok(Json(dal.deduct_task(input, ActorSource::Gui).await?))
}

async fn handle_update_manday_log(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
    Json(input): Json<UpdateMandayLogInput>,
) -> Result<Json<MandayLog>, CrmError> {
    Ok(Json(dal.update_log(id, input, ActorSource::Gui).await?))
}

async fn handle_delete_manday_log(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
) -> Result<Json<serde_json::Value>, CrmError> {
    dal.delete_log(id, ActorSource::Gui).await?;
    Ok(Json(serde_json::json!({ "ok": true, "id": id })))
}

async fn handle_list_documents(
    State(dal): State<SqliteDal>,
) -> Result<Json<Vec<Document>>, CrmError> {
    Ok(Json(dal.list_documents(None, false).await?))
}

async fn handle_create_document(
    State(dal): State<SqliteDal>,
    Json(input): Json<CreateDocumentInput>,
) -> Result<Json<Document>, CrmError> {
    Ok(Json(dal.create_document(input, ActorSource::Gui).await?))
}

async fn handle_stage_attachment(
    State(dal): State<SqliteDal>,
    Json(req): Json<StageAttachmentRequest>,
) -> Result<Json<StagedAttachment>, CrmError> {
    let bytes = if let Some(b64) = req.content_base64.as_deref().filter(|s| !s.trim().is_empty()) {
        decode_base64(b64)?
    } else {
        req.content_text.into_bytes()
    };
    Ok(Json(dal.stage_attachment(&req.file_name, &bytes).await?))
}

async fn handle_commit_attachment(
    State(dal): State<SqliteDal>,
    Json(req): Json<CommitAttachmentRequest>,
) -> Result<Json<ClientAttachment>, CrmError> {
    Ok(Json(
        dal.commit_attachment(
            req.client_id,
            &req.staging_token,
            &req.category,
            req.attachment_type,
            req.notes,
            ActorSource::Gui,
        )
        .await?,
    ))
}

#[derive(Debug, Deserialize)]
pub struct AttachmentCategoryQuery {
    pub category: Option<String>,
}

async fn handle_list_attachments_by_category(
    State(dal): State<SqliteDal>,
    Query(q): Query<AttachmentCategoryQuery>,
) -> Result<Json<Vec<ClientAttachmentWithClient>>, CrmError> {
    let cat = q.category.unwrap_or_else(|| "PaymentProof".to_string());
    Ok(Json(dal.list_attachments_by_category(&cat).await?))
}

async fn handle_cancel_attachment(
    State(dal): State<SqliteDal>,
    Json(req): Json<CancelAttachmentRequest>,
) -> Result<Json<serde_json::Value>, CrmError> {
    dal.cancel_staged_attachment(&req.staging_token).await?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

#[derive(Debug, Deserialize)]
pub struct DeleteAttachmentQuery {
    pub delete_file: Option<bool>,
}

async fn handle_delete_attachment(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
    Query(q): Query<DeleteAttachmentQuery>,
) -> Result<Json<serde_json::Value>, CrmError> {
    dal.delete_attachment(id, q.delete_file.unwrap_or(false), ActorSource::Gui)
        .await?;
    Ok(Json(serde_json::json!({ "ok": true, "id": id })))
}

async fn handle_update_document_metadata(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
    Json(input): Json<UpdateDocumentMetadataInput>,
) -> Result<Json<Document>, CrmError> {
    Ok(Json(
        dal.update_document_metadata(id, input, ActorSource::Gui).await?,
    ))
}

async fn handle_list_audit_logs(
    State(dal): State<SqliteDal>,
) -> Result<Json<Vec<AuditLog>>, CrmError> {
    Ok(Json(dal.list_logs(50).await?))
}

async fn handle_list_templates(
    State(dal): State<SqliteDal>,
) -> Result<Json<Vec<DocumentTemplate>>, CrmError> {
    Ok(Json(dal.list_templates().await?))
}

async fn handle_get_pdf_converters(
    State(dal): State<SqliteDal>,
) -> Result<Json<PdfConverterDiagnostics>, CrmError> {
    Ok(Json(PdfConverterEngine::detect(&dal.config.vault_root)))
}

async fn handle_get_portable_lo_status(
    State(dal): State<SqliteDal>,
) -> Result<Json<PortableLibreOfficeSetupStatus>, CrmError> {
    Ok(Json(PdfConverterEngine::get_portable_setup_status(
        &dal.config.vault_root,
    )))
}

async fn handle_start_portable_lo_setup(
    State(dal): State<SqliteDal>,
) -> Result<Json<PortableLibreOfficeSetupStatus>, CrmError> {
    let status = PdfConverterEngine::start_portable_setup(dal.config.vault_root.clone());
    let _ = dal
        .record_log(
            ActorSource::Gui,
            "START_PORTABLE_LIBREOFFICE_SETUP",
            "system_tools",
            None,
            None,
        )
        .await;
    Ok(Json(status))
}

async fn handle_test_generate_template(
    State(dal): State<SqliteDal>,
    Json(req): Json<TestGenerateTemplateRequest>,
) -> Result<Json<CompiledDocumentArtifact>, CrmError> {
    Ok(Json(
        dal.test_generate_sample_document(&req.doc_type, ActorSource::Gui)
            .await?,
    ))
}

async fn handle_compile_document(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
    Json(req): Json<CompileDocumentRequest>,
) -> Result<Json<CompiledDocumentArtifact>, CrmError> {
    Ok(Json(
        dal.compile_document_files(id, req.template_id, ActorSource::Gui)
            .await?,
    ))
}

async fn handle_get_company_profile(
    State(dal): State<SqliteDal>,
) -> Result<Json<CompanyProfile>, CrmError> {
    Ok(Json(dal.get_company_profile().await?))
}

#[derive(Debug, Deserialize)]
struct UploadLogoInput {
    file_name: String,
    content_base64: String,
}

async fn handle_upload_company_logo(
    State(dal): State<SqliteDal>,
    Json(input): Json<UploadLogoInput>,
) -> Result<Json<CompanyProfile>, CrmError> {
    Ok(Json(
        dal.save_company_logo(&input.file_name, &input.content_base64, ActorSource::Gui)
            .await?,
    ))
}

async fn handle_get_company_logo(State(dal): State<SqliteDal>) -> Result<Response, CrmError> {
    let profile = dal.get_company_profile().await?;
    let path_str = profile
        .logo_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| CrmError::Validation("No company logo configured".into()))?;
    let bytes = std::fs::read(path_str)
        .map_err(|e| CrmError::Validation(format!("Logo file not readable: {}", e)))?;
    let ctype = if path_str.to_ascii_lowercase().ends_with(".jpg")
        || path_str.to_ascii_lowercase().ends_with(".jpeg")
    {
        "image/jpeg"
    } else {
        "image/png"
    };
    Ok((
        StatusCode::OK,
        [(axum::http::header::CONTENT_TYPE, ctype)],
        bytes,
    )
        .into_response())
}

async fn handle_get_client(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
) -> Result<Json<Client>, CrmError> {
    Ok(Json(dal.get_client(id).await?))
}

async fn handle_update_client(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
    Json(input): Json<UpdateClientInput>,
) -> Result<Json<Client>, CrmError> {
    Ok(Json(dal.update_client(id, input, ActorSource::Gui).await?))
}

async fn handle_delete_client(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
) -> Result<Json<serde_json::Value>, CrmError> {
    dal.delete_client(id, ActorSource::Gui).await?;
    Ok(Json(serde_json::json!({ "ok": true, "id": id })))
}

async fn handle_list_client_attachments(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
) -> Result<Json<Vec<ClientAttachment>>, CrmError> {
    Ok(Json(dal.list_client_attachments(id).await?))
}

async fn handle_get_lineage(
    State(dal): State<SqliteDal>,
    Path(base_number): Path<String>,
) -> Result<Json<Vec<Document>>, CrmError> {
    Ok(Json(dal.get_revision_lineage(&base_number).await?))
}

async fn handle_create_revision(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
    Json(req): Json<CreateRevisionRequest>,
) -> Result<Json<Document>, CrmError> {
    Ok(Json(
        dal.create_revision(id, req.custom_variant_tag, req.updated_items, ActorSource::Gui)
            .await?,
    ))
}

async fn handle_convert_to_invoice(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
) -> Result<Json<Document>, CrmError> {
    Ok(Json(
        dal.convert_quotation_to_invoice(id, ActorSource::Gui)
            .await?,
    ))
}

async fn handle_list_payments(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
) -> Result<Json<Vec<Payment>>, CrmError> {
    Ok(Json(dal.list_document_payments(id).await?))
}

async fn handle_record_payment(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
    Json(input): Json<RecordPaymentInput>,
) -> Result<Json<RecordPaymentResult>, CrmError> {
    Ok(Json(
        dal.record_payment(id, input, ActorSource::Gui).await?,
    ))
}

async fn handle_update_payment(
    State(dal): State<SqliteDal>,
    Path(payment_id): Path<i64>,
    Json(input): Json<UpdatePaymentInput>,
) -> Result<Json<Payment>, CrmError> {
    Ok(Json(
        dal.update_payment(payment_id, input, ActorSource::Gui).await?,
    ))
}

#[derive(Debug, Serialize)]
pub struct DeleteDocumentResponse {
    pub ok: bool,
    pub restored_document: Option<Document>,
}

async fn handle_delete_document(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
) -> Result<Json<DeleteDocumentResponse>, CrmError> {
    let restored = dal.delete_document(id, ActorSource::Gui).await?;
    Ok(Json(DeleteDocumentResponse {
        ok: true,
        restored_document: restored,
    }))
}

#[derive(Debug, Deserialize)]
pub struct AsOfQuery {
    pub as_of: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ListRecurringQuery {
    pub only_active: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct BatchGenerateRequest {
    pub as_of_date: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ToggleRecurringRequest {
    pub is_active: bool,
}

fn default_today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

async fn handle_dashboard_summary(
    State(dal): State<SqliteDal>,
    Query(q): Query<AsOfQuery>,
) -> Result<Json<DashboardSummary>, CrmError> {
    let as_of = q.as_of.unwrap_or_else(default_today);
    Ok(Json(dal.get_dashboard_summary(&as_of).await?))
}

async fn handle_list_recurring(
    State(dal): State<SqliteDal>,
    Query(q): Query<ListRecurringQuery>,
) -> Result<Json<Vec<RecurringSchedule>>, CrmError> {
    Ok(Json(dal.list_schedules(q.only_active.unwrap_or(false)).await?))
}

async fn handle_create_recurring(
    State(dal): State<SqliteDal>,
    Json(input): Json<CreateRecurringScheduleInput>,
) -> Result<Json<RecurringSchedule>, CrmError> {
    Ok(Json(dal.create_schedule(input, ActorSource::Gui).await?))
}

async fn handle_list_due_recurring(
    State(dal): State<SqliteDal>,
    Query(q): Query<AsOfQuery>,
) -> Result<Json<Vec<RecurringSchedule>>, CrmError> {
    let as_of = q.as_of.unwrap_or_else(default_today);
    Ok(Json(dal.list_due_schedules(&as_of).await?))
}

async fn handle_batch_generate_recurring(
    State(dal): State<SqliteDal>,
    Json(req): Json<BatchGenerateRequest>,
) -> Result<Json<BatchGenerateInvoicesResult>, CrmError> {
    let as_of = req.as_of_date.unwrap_or_else(default_today);
    Ok(Json(
        dal.batch_generate_due_invoices(&as_of, ActorSource::Gui).await?,
    ))
}

#[derive(Debug, Deserialize, Default)]
pub struct GenerateScheduleInvoiceRequest {
    pub issue_date: Option<String>,
}

async fn handle_generate_recurring_invoice(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
    req: Option<Json<GenerateScheduleInvoiceRequest>>,
) -> Result<Json<GenerateScheduleInvoiceResult>, CrmError> {
    let issue_date = req.and_then(|Json(r)| r.issue_date);
    Ok(Json(
        dal.generate_schedule_invoice(id, issue_date.as_deref(), ActorSource::Gui)
            .await?,
    ))
}

async fn handle_get_recurring_items(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
) -> Result<Json<Vec<RecurringScheduleItem>>, CrmError> {
    Ok(Json(dal.get_schedule_items(id).await?))
}

async fn handle_toggle_recurring(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
    Json(req): Json<ToggleRecurringRequest>,
) -> Result<Json<RecurringSchedule>, CrmError> {
    Ok(Json(
        dal.toggle_schedule_active(id, req.is_active, ActorSource::Gui)
            .await?,
    ))
}

async fn handle_update_recurring(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
    Json(input): Json<UpdateRecurringScheduleInput>,
) -> Result<Json<RecurringSchedule>, CrmError> {
    Ok(Json(dal.update_schedule(id, input, ActorSource::Gui).await?))
}

async fn handle_delete_recurring(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
) -> Result<Json<serde_json::Value>, CrmError> {
    dal.delete_schedule(id, ActorSource::Gui).await?;
    Ok(Json(serde_json::json!({ "ok": true, "id": id })))
}

async fn handle_update_company_profile(
    State(dal): State<SqliteDal>,
    Json(input): Json<UpdateCompanyProfileInput>,
) -> Result<Json<CompanyProfile>, CrmError> {
    Ok(Json(
        dal.update_company_profile(input, ActorSource::Gui).await?,
    ))
}

async fn handle_upload_template(
    State(dal): State<SqliteDal>,
    Json(input): Json<UploadTemplateInput>,
) -> Result<Json<DocumentTemplate>, CrmError> {
    Ok(Json(dal.upload_template(input, ActorSource::Gui).await?))
}

async fn handle_set_default_template(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
) -> Result<Json<DocumentTemplate>, CrmError> {
    Ok(Json(dal.set_default_template(id, ActorSource::Gui).await?))
}

async fn handle_list_backups(
    State(dal): State<SqliteDal>,
) -> Result<Json<Vec<BackupSnapshot>>, CrmError> {
    Ok(Json(dal.list_backups().await?))
}

async fn handle_create_backup(
    State(dal): State<SqliteDal>,
) -> Result<Json<BackupSnapshot>, CrmError> {
    Ok(Json(dal.create_backup("manual", 7, ActorSource::Gui).await?))
}

#[derive(Debug, Deserialize)]
pub struct FilePathQuery {
    pub path: String,
}

#[derive(Debug, Deserialize)]
pub struct OpenFileRequest {
    pub path: String,
    pub reveal_in_folder: Option<bool>,
}

async fn handle_preview_template(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
) -> Result<Json<CompiledDocumentArtifact>, CrmError> {
    Ok(Json(dal.preview_template(id).await?))
}

const ALLOWED_LOCAL_FILE_EXTENSIONS: &[&str] = &[
    "pdf", "docx", "dotx", "doc", "xlsx", "xls", "csv", "pptx", "ppt", "txt", "md", "rtf", "odt",
    "ods", "png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "tif", "tiff",
];

// Macro-capable legacy Office formats and script-capable SVG images stay viewable / revealable,
// but must never be passed directly to cmd /C start.
const DISALLOWED_SHELL_OPEN_EXTENSIONS: &[&str] = &[
    "svg", "doc", "xls", "ppt", "docm", "xlsm", "pptm", "dotm", "xltm", "potm",
];

fn canonical_norm_key(p: &std::path::Path) -> String {
    let s = p.to_string_lossy().replace('/', "\\");
    let stripped = s.strip_prefix(r"\\?\").unwrap_or(&s);
    stripped.trim_end_matches('\\').to_ascii_lowercase()
}

fn path_is_within_root(candidate_abs: &std::path::Path, root_abs: &std::path::Path) -> bool {
    let c = canonical_norm_key(candidate_abs);
    let r = canonical_norm_key(root_abs);
    if r.is_empty() {
        return false;
    }
    c == r || c.starts_with(&format!("{}\\", r))
}

pub(crate) async fn validate_authorized_local_path(
    dal: &SqliteDal,
    raw_path: &str,
    allow_directory: bool,
    for_shell_execute: bool,
) -> Result<std::path::PathBuf, CrmError> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() {
        return Err(CrmError::Validation("Path cannot be empty".into()));
    }
    let path = std::path::PathBuf::from(trimmed);
    if !path.exists() {
        return Err(CrmError::DocumentNotFound(format!("File not found: {}", raw_path)));
    }
    let abs = std::fs::canonicalize(&path)?;

    let blocked_tools = [
        dal.config.vault_root.join("tools"),
        PdfConverterEngine::preferred_portable_tools_dir(&dal.config.vault_root),
    ];
    for tdir in &blocked_tools {
        if let Ok(t_abs) = std::fs::canonicalize(tdir) {
            if path_is_within_root(&abs, &t_abs) {
                return Err(CrmError::AccessDenied(
                    "Opening or executing files inside the tools directory is not permitted."
                        .into(),
                ));
            }
        }
    }

    let mut allowed_roots: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(vr) = std::fs::canonicalize(&dal.config.vault_root) {
        allowed_roots.push(vr);
    }
    if let Ok(prefs) = dal.get_preferences().await {
        if let Some(exp) = prefs
            .export_root_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            if let Ok(er) = std::fs::canonicalize(exp) {
                allowed_roots.push(er);
            }
        }
        if let Some(inc) = prefs
            .income_record_root_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            if let Ok(ir) = std::fs::canonicalize(inc) {
                allowed_roots.push(ir);
            }
        }
    }

    let in_allowed_root = allowed_roots.iter().any(|r| path_is_within_root(&abs, r));
    if !in_allowed_root {
        let is_registered = !abs.is_dir() && dal.is_registered_crm_file_path(&abs, trimmed).await;
        if !is_registered {
            return Err(CrmError::AccessDenied(
                "Path is outside configured CRM vault and export directories.".into(),
            ));
        }
    }

    if abs.is_dir() {
        if !allow_directory {
            return Err(CrmError::AccessDenied(
                "Viewing a directory is not permitted.".into(),
            ));
        }
        return Ok(abs);
    }

    let ext = abs
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if !ALLOWED_LOCAL_FILE_EXTENSIONS.contains(&ext.as_str()) {
        return Err(CrmError::AccessDenied(format!(
            "File extension '.{}' is not allowed for direct viewing or shell opening.",
            ext
        )));
    }
    if for_shell_execute && DISALLOWED_SHELL_OPEN_EXTENSIONS.contains(&ext.as_str()) {
        return Err(CrmError::AccessDenied(format!(
            "Direct shell opening is disabled for '.{}' files for security; use Reveal in Folder or preview instead.",
            ext
        )));
    }

    Ok(abs)
}

async fn handle_view_file(
    State(dal): State<SqliteDal>,
    Query(q): Query<FilePathQuery>,
) -> Result<Response, CrmError> {
    let abs = validate_authorized_local_path(&dal, &q.path, false, false).await?;
    let bytes = std::fs::read(&abs)?;
    let lower = abs.to_string_lossy().to_ascii_lowercase();
    let content_type = if lower.ends_with(".pdf") {
        "application/pdf"
    } else if lower.ends_with(".docx") || lower.ends_with(".dotx") {
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
    } else if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg"
    } else if lower.ends_with(".svg") {
        "image/svg+xml"
    } else {
        "application/octet-stream"
    };
    Ok((
        [
            (axum::http::header::CONTENT_TYPE, content_type),
            (axum::http::header::CONTENT_DISPOSITION, "inline"),
            (
                axum::http::header::CONTENT_SECURITY_POLICY,
                "default-src 'none'; img-src 'self' data:; style-src 'unsafe-inline'; sandbox",
            ),
        ],
        bytes,
    )
        .into_response())
}

async fn handle_open_file(
    State(dal): State<SqliteDal>,
    Json(req): Json<OpenFileRequest>,
) -> Result<Json<serde_json::Value>, CrmError> {
    let reveal = req.reveal_in_folder.unwrap_or(false);
    let abs = validate_authorized_local_path(&dal, &req.path, true, !reveal).await?;
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        let clean_path = abs
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .replace('/', "\\");
        if abs.is_dir() {
            let _ = std::process::Command::new("explorer.exe")
                .arg(&clean_path)
                .creation_flags(CREATE_NO_WINDOW)
                .spawn();
        } else if reveal {
            // explorer.exe requires /select,"<path>" without quoting the /select, flag itself
            let _ = std::process::Command::new("explorer.exe")
                .raw_arg(format!("/select,\"{}\"", clean_path))
                .creation_flags(CREATE_NO_WINDOW)
                .spawn();
        } else if PdfConverterEngine::try_open_office_document(&dal.config.vault_root, &abs) {
            // Opened directly via detected Office / LibreOffice Portable editor
        } else {
            let _ = std::process::Command::new("cmd")
                .args(["/C", "start", "", &clean_path])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn();
        }
    }
    Ok(Json(serde_json::json!({ "ok": true, "path": req.path })))
}

async fn handle_list_support_cases(
    State(dal): State<SqliteDal>,
    Query(filter): Query<SupportCaseFilter>,
) -> Result<Json<Vec<SupportCase>>, CrmError> {
    Ok(Json(dal.list_support_cases(filter).await?))
}

async fn handle_create_support_case(
    State(dal): State<SqliteDal>,
    Json(input): Json<CreateSupportCaseInput>,
) -> Result<Json<SupportCaseDetail>, CrmError> {
    Ok(Json(dal.create_support_case(input, ActorSource::Gui).await?))
}

async fn handle_get_support_case(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
) -> Result<Json<SupportCaseDetail>, CrmError> {
    Ok(Json(dal.get_support_case_detail(id).await?))
}

async fn handle_update_support_case(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
    Json(input): Json<UpdateSupportCaseInput>,
) -> Result<Json<SupportCaseDetail>, CrmError> {
    Ok(Json(dal.update_support_case(id, input, ActorSource::Gui).await?))
}

async fn handle_delete_support_case(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
) -> Result<Json<serde_json::Value>, CrmError> {
    dal.delete_support_case(id, ActorSource::Gui).await?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn handle_add_case_message(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
    Json(input): Json<AddCaseMessageInput>,
) -> Result<Json<SupportCaseMessage>, CrmError> {
    Ok(Json(dal.add_case_message(id, input, ActorSource::Gui).await?))
}

async fn handle_update_case_message(
    State(dal): State<SqliteDal>,
    Path(msg_id): Path<i64>,
    Json(input): Json<UpdateCaseMessageInput>,
) -> Result<Json<SupportCaseMessage>, CrmError> {
    Ok(Json(
        dal.update_case_message(msg_id, input, ActorSource::Gui).await?,
    ))
}

async fn handle_delete_case_message(
    State(dal): State<SqliteDal>,
    Path(msg_id): Path<i64>,
) -> Result<Json<serde_json::Value>, CrmError> {
    dal.delete_case_message(msg_id, ActorSource::Gui).await?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn handle_deduct_case_mandays(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
    Json(input): Json<DeductCaseMandaysInput>,
) -> Result<Json<SupportCaseDetail>, CrmError> {
    Ok(Json(dal.deduct_case_mandays(id, input, ActorSource::Gui).await?))
}

async fn handle_case_attachment_content(
    State(dal): State<SqliteDal>,
    Path(att_id): Path<i64>,
) -> Result<impl axum::response::IntoResponse, CrmError> {
    let att = dal.get_case_attachment(att_id).await?;
    let bytes = std::fs::read(&att.file_path)?;
    Ok((
        [(axum::http::header::CONTENT_TYPE, att.mime_type)],
        bytes,
    ))
}

#[derive(Debug, Deserialize)]
struct SyncStagingQuery {
    status: Option<String>,
}

async fn handle_list_integrations(
    State(dal): State<SqliteDal>,
) -> Result<Json<Vec<IntegrationConfig>>, CrmError> {
    Ok(Json(dal.list_integrations().await?))
}

async fn handle_update_integration(
    State(dal): State<SqliteDal>,
    Path(provider): Path<String>,
    Json(input): Json<UpdateIntegrationConfigInput>,
) -> Result<Json<IntegrationConfig>, CrmError> {
    Ok(Json(
        dal.update_integration(&provider, input, ActorSource::Gui).await?,
    ))
}

async fn handle_trigger_provider_sync(
    State(dal): State<SqliteDal>,
    Path(provider): Path<String>,
) -> Result<Json<Vec<SyncStagingItem>>, CrmError> {
    Ok(Json(
        dal.trigger_provider_sync(&provider, ActorSource::Gui).await?,
    ))
}

async fn handle_list_sync_staging(
    State(dal): State<SqliteDal>,
    Query(q): Query<SyncStagingQuery>,
) -> Result<Json<Vec<SyncStagingItem>>, CrmError> {
    Ok(Json(dal.list_sync_staging(q.status.as_deref()).await?))
}

async fn handle_approve_sync_staging(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
    Json(input): Json<ApproveSyncStagingInput>,
) -> Result<Json<SyncStagingItem>, CrmError> {
    Ok(Json(
        dal.approve_sync_staging(id, input, ActorSource::Gui).await?,
    ))
}

async fn handle_ignore_sync_staging(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
) -> Result<Json<SyncStagingItem>, CrmError> {
    Ok(Json(dal.ignore_sync_staging(id, ActorSource::Gui).await?))
}

#[cfg(feature = "it-pack")]
async fn handle_list_domain_ssl(
    State(dal): State<SqliteDal>,
) -> Result<Json<Vec<DomainSslCheckItem>>, CrmError> {
    Ok(Json(dal.list_domain_ssl_status().await?))
}

#[cfg(feature = "it-pack")]
async fn handle_probe_domain_ssl(
    State(dal): State<SqliteDal>,
) -> Result<Json<Vec<DomainSslCheckItem>>, CrmError> {
    Ok(Json(dal.probe_domain_ssl(ActorSource::Gui).await?))
}

async fn handle_draft_outlook_email(
    State(dal): State<SqliteDal>,
    Json(input): Json<OutlookDraftInput>,
) -> Result<Json<serde_json::Value>, CrmError> {
    let data = dal.draft_outlook_email(input, ActorSource::Gui).await?;
    let to = data
        .get("to")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("recipient");
    let doc_no = data
        .get("doc_number")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty() && *s != "GENERAL");
    let message = match doc_no {
        Some(d) => format!("Outlook draft opened for {} ({}).", to, d),
        None => format!("Outlook email draft opened for {}.", to),
    };
    Ok(Json(serde_json::json!({ "status": "ok", "message": message, "data": data })))
}

#[derive(Debug, Deserialize)]
struct OpenUrlBody {
    url: String,
}

async fn handle_open_external_url(
    Json(body): Json<OpenUrlBody>,
) -> Result<Json<serde_json::Value>, CrmError> {
    let url = body.url.trim();
    if !(url.starts_with("https://") || url.starts_with("http://") || url.starts_with("whatsapp://") || url.starts_with("mailto:")) {
        return Err(CrmError::Validation("Unsupported URL scheme".into()));
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        let _ = std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", url])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn handle_get_custom_extensions(
    State(dal): State<SqliteDal>,
) -> Result<Json<crate::custom_extensions::CustomExtensionsConfig>, CrmError> {
    Ok(Json(dal.get_custom_extensions()))
}

async fn handle_update_custom_extensions(
    State(dal): State<SqliteDal>,
    Json(cfg): Json<crate::custom_extensions::CustomExtensionsConfig>,
) -> Result<Json<crate::custom_extensions::CustomExtensionsConfig>, CrmError> {
    Ok(Json(dal.update_custom_extensions(cfg)?))
}

async fn handle_get_message_templates(
    State(dal): State<SqliteDal>,
) -> Result<Json<MessageTemplatesConfig>, CrmError> {
    Ok(Json(dal.get_message_templates().await?))
}

async fn handle_update_message_templates(
    State(dal): State<SqliteDal>,
    Json(cfg): Json<MessageTemplatesConfig>,
) -> Result<Json<MessageTemplatesConfig>, CrmError> {
    Ok(Json(dal.update_message_templates(cfg).await?))
}

#[cfg(feature = "it-pack")]
#[derive(Debug, Deserialize)]
struct ClientDomainSslQuery {
    client_id: Option<i64>,
}

#[cfg(feature = "it-pack")]
async fn handle_list_client_domain_ssl(
    State(dal): State<SqliteDal>,
    Query(q): Query<ClientDomainSslQuery>,
) -> Result<Json<Vec<ClientDomainSslEntry>>, CrmError> {
    Ok(Json(dal.list_client_domain_ssl(q.client_id).await?))
}

#[cfg(feature = "it-pack")]
async fn handle_create_client_domain_ssl(
    State(dal): State<SqliteDal>,
    Json(input): Json<UpsertClientDomainSslInput>,
) -> Result<Json<ClientDomainSslEntry>, CrmError> {
    Ok(Json(dal.create_client_domain_ssl(input, ActorSource::Gui).await?))
}

#[cfg(feature = "it-pack")]
async fn handle_update_client_domain_ssl(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
    Json(input): Json<UpsertClientDomainSslInput>,
) -> Result<Json<ClientDomainSslEntry>, CrmError> {
    Ok(Json(dal.update_client_domain_ssl(id, input, ActorSource::Gui).await?))
}

#[cfg(feature = "it-pack")]
async fn handle_delete_client_domain_ssl(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
) -> Result<Json<serde_json::Value>, CrmError> {
    dal.delete_client_domain_ssl(id, ActorSource::Gui).await?;
    Ok(Json(serde_json::json!({ "ok": true, "id": id })))
}

#[cfg(feature = "it-pack")]
#[derive(Debug, Deserialize)]
struct RenewDomainSslBody {
    #[serde(default)]
    years: Option<u32>,
}

#[cfg(feature = "it-pack")]
async fn handle_renew_client_domain_ssl(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
    body: Option<Json<RenewDomainSslBody>>,
) -> Result<Json<ClientDomainSslEntry>, CrmError> {
    let years = body.and_then(|b| b.years).unwrap_or(1);
    Ok(Json(dal.renew_client_domain_ssl(id, years, ActorSource::Gui).await?))
}

#[derive(Debug, Serialize)]
struct VaultConfigResponse {
    vault_root: String,
    vault_root_override: Option<String>,
    default_vault_root: String,
    restart_required: bool,
    copied_files: usize,
}

#[derive(Debug, Deserialize)]
struct UpdateVaultConfigRequest {
    vault_root_override: Option<String>,
    #[serde(default)]
    copy_existing: bool,
}

fn default_vault_root_for(cfg: &crate::config::EnvironmentConfig) -> std::path::PathBuf {
    match (&cfg.environment, &cfg.database_path) {
        (crate::config::AppEnvironment::Development, Some(db)) => {
            db.parent().unwrap_or_else(|| std::path::Path::new(".")).join("dev_vault")
        }
        (crate::config::AppEnvironment::Production, Some(db)) => {
            db.parent().unwrap_or_else(|| std::path::Path::new(".")).join("vault")
        }
        _ => cfg.vault_root.clone(),
    }
}

fn copy_dir_recursive(src: &std::path::Path, dst: &std::path::Path) -> std::io::Result<usize> {
    if !src.exists() {
        return Ok(0);
    }
    std::fs::create_dir_all(dst)?;
    let mut count = 0usize;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        if file_type.is_dir() {
            if entry.file_name() == "staging" {
                continue;
            }
            count += copy_dir_recursive(&src_path, &dst_path)?;
        } else if file_type.is_file() {
            std::fs::copy(&src_path, &dst_path)?;
            count += 1;
        }
    }
    Ok(count)
}

async fn handle_get_vault_config(
    State(dal): State<SqliteDal>,
) -> Result<Json<VaultConfigResponse>, CrmError> {
    let storage_cfg = crate::config::load_storage_config(dal.config.database_path.as_deref());
    let default_vault = default_vault_root_for(&dal.config);
    let effective_target = storage_cfg
        .vault_root_override
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| default_vault.clone());
    let restart_required = effective_target != dal.config.vault_root;

    Ok(Json(VaultConfigResponse {
        vault_root: dal.config.vault_root.to_string_lossy().to_string(),
        vault_root_override: storage_cfg.vault_root_override,
        default_vault_root: default_vault.to_string_lossy().to_string(),
        restart_required,
        copied_files: 0,
    }))
}

async fn handle_update_vault_config(
    State(dal): State<SqliteDal>,
    Json(req): Json<UpdateVaultConfigRequest>,
) -> Result<Json<VaultConfigResponse>, CrmError> {
    let trimmed_override = req
        .vault_root_override
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let default_vault = default_vault_root_for(&dal.config);
    let target_path = trimmed_override
        .as_deref()
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| default_vault.clone());

    std::fs::create_dir_all(&target_path)?;

    let mut copied_files = 0usize;
    if req.copy_existing && target_path != dal.config.vault_root && dal.config.vault_root.exists() {
        let src_canon = std::fs::canonicalize(&dal.config.vault_root)
            .unwrap_or_else(|_| dal.config.vault_root.clone());
        let dst_canon =
            std::fs::canonicalize(&target_path).unwrap_or_else(|_| target_path.clone());
        if dst_canon.starts_with(&src_canon) && dst_canon != src_canon {
            return Err(CrmError::Validation(
                "Target vault folder cannot be inside the current vault folder when copying existing files.".into(),
            ));
        }
        copied_files = copy_dir_recursive(&dal.config.vault_root, &target_path)?;
    }

    let new_cfg = crate::config::StorageConfig {
        vault_root_override: trimmed_override.clone(),
    };
    crate::config::save_storage_config(dal.config.database_path.as_deref(), &new_cfg)?;

    let restart_required = target_path != dal.config.vault_root;
    Ok(Json(VaultConfigResponse {
        vault_root: dal.config.vault_root.to_string_lossy().to_string(),
        vault_root_override: trimmed_override,
        default_vault_root: default_vault.to_string_lossy().to_string(),
        restart_required,
        copied_files,
    }))
}


#[derive(Deserialize)]
struct OtherIncomeQuery {
    client_id: Option<i64>,
    unapplied_only: Option<bool>,
}

#[derive(Deserialize)]
struct ApplyCreditsBody {
    credit_ids: Vec<i64>,
}

async fn handle_list_other_income(
    State(dal): State<SqliteDal>,
    Query(q): Query<OtherIncomeQuery>,
) -> Result<Json<Vec<OtherIncomeEntry>>, CrmError> {
    Ok(Json(
        dal.list_other_income(q.client_id, q.unapplied_only.unwrap_or(false))
            .await?,
    ))
}

async fn handle_create_other_income(
    State(dal): State<SqliteDal>,
    Json(input): Json<CreateOtherIncomeInput>,
) -> Result<Json<OtherIncomeEntry>, CrmError> {
    Ok(Json(dal.create_other_income(input, ActorSource::Gui).await?))
}

async fn handle_update_other_income(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
    Json(input): Json<UpdateOtherIncomeInput>,
) -> Result<Json<OtherIncomeEntry>, CrmError> {
    Ok(Json(
        dal.update_other_income(id, input, ActorSource::Gui).await?,
    ))
}

async fn handle_delete_other_income(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
) -> Result<Json<serde_json::Value>, CrmError> {
    dal.delete_other_income(id, ActorSource::Gui).await?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn handle_apply_credits_to_invoice(
    State(dal): State<SqliteDal>,
    Path(id): Path<i64>,
    Json(body): Json<ApplyCreditsBody>,
) -> Result<Json<Document>, CrmError> {
    Ok(Json(
        dal.apply_other_income_credits_to_invoice(id, body.credit_ids, ActorSource::Gui)
            .await?,
    ))
}
