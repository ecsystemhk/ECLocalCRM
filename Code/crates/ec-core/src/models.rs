use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActorSource {
    #[serde(rename = "GUI")]
    Gui,
    #[serde(rename = "CLI")]
    Cli,
    #[serde(rename = "MIGRATION")]
    Migration,
    #[serde(rename = "INTEGRATION_SYNC")]
    IntegrationSync,
}

impl ActorSource {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Gui => "GUI",
            Self::Cli => "CLI",
            Self::Migration => "MIGRATION",
            Self::IntegrationSync => "INTEGRATION_SYNC",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompanyProfile {
    pub id: i64,
    pub company_name_en: String,
    pub company_name_tc: String,
    pub br_number: String,
    pub email: String,
    pub phone: String,
    pub address_en: String,
    pub address_tc: String,
    pub logo_path: Option<String>,
    pub bank_name: String,
    pub bank_account_no: String,
    pub bank_account_name: String,
    pub fps_id: String,
    pub payment_instructions_en: String,
    pub payment_instructions_tc: String,
    #[serde(default)]
    pub prepared_by_name: String,
    #[serde(default)]
    pub prepared_by_title: String,
    #[serde(default)]
    pub prepared_by_phone: String,
    #[serde(default)]
    pub prepared_by_email: String,
}

fn default_payment_term_code() -> String {
    "NET_30".to_string()
}

pub fn normalize_payment_term(raw: Option<&str>) -> Option<String> {
    let trimmed = raw?.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("SYSTEM_DEFAULT") {
        return None;
    }
    let upper = trimmed.to_uppercase();
    match upper.as_str() {
        "DUE_ON_RECEIPT" | "NET_7" | "NET_14" | "NET_15" | "NET_30" | "NET_45" | "NET_60"
        | "EOM" | "EOM_NEXT" => Some(upper),
        _ => {
            if let Some(rest) = upper.strip_prefix("CUSTOM:") {
                if let Ok(days) = rest.trim().parse::<i64>() {
                    return Some(format!("CUSTOM:{}", days.max(0)));
                }
            } else if let Ok(days) = upper.parse::<i64>() {
                return Some(format!("CUSTOM:{}", days.max(0)));
            }
            None
        }
    }
}

pub fn payment_term_to_approx_days(term: &str) -> i64 {
    match normalize_payment_term(Some(term)).as_deref() {
        Some("DUE_ON_RECEIPT") => 0,
        Some("NET_7") => 7,
        Some("NET_14") => 14,
        Some("NET_15") => 15,
        Some("NET_30") => 30,
        Some("NET_45") => 45,
        Some("NET_60") => 60,
        Some("EOM") => 30,
        Some("EOM_NEXT") => 60,
        Some(other) => other
            .strip_prefix("CUSTOM:")
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(30)
            .max(0),
        None => 30,
    }
}

pub fn resolve_effective_payment_term(
    client_term: Option<&str>,
    system_term: &str,
    fallback_days: i64,
) -> String {
    if let Some(t) = normalize_payment_term(client_term) {
        return t;
    }
    if let Some(t) = normalize_payment_term(Some(system_term)) {
        return t;
    }
    match fallback_days.max(0) {
        0 => "DUE_ON_RECEIPT".to_string(),
        7 => "NET_7".to_string(),
        14 => "NET_14".to_string(),
        15 => "NET_15".to_string(),
        30 => "NET_30".to_string(),
        45 => "NET_45".to_string(),
        60 => "NET_60".to_string(),
        d => format!("CUSTOM:{}", d),
    }
}

fn last_day_of_month(year: i32, month: u32) -> chrono::NaiveDate {
    let (next_year, next_month) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    chrono::NaiveDate::from_ymd_opt(next_year, next_month, 1)
        .and_then(|d| d.pred_opt())
        .unwrap_or_else(|| chrono::NaiveDate::from_ymd_opt(year, month, 28).unwrap())
}

pub fn compute_due_date_for_term(issue_date: chrono::NaiveDate, term: &str) -> chrono::NaiveDate {
    use chrono::Datelike;
    match normalize_payment_term(Some(term)).as_deref() {
        Some("DUE_ON_RECEIPT") => issue_date,
        Some("NET_7") => issue_date + chrono::Days::new(7),
        Some("NET_14") => issue_date + chrono::Days::new(14),
        Some("NET_15") => issue_date + chrono::Days::new(15),
        Some("NET_30") => issue_date + chrono::Days::new(30),
        Some("NET_45") => issue_date + chrono::Days::new(45),
        Some("NET_60") => issue_date + chrono::Days::new(60),
        Some("EOM") => last_day_of_month(issue_date.year(), issue_date.month()),
        Some("EOM_NEXT") => {
            let (ny, nm) = if issue_date.month() == 12 {
                (issue_date.year() + 1, 1)
            } else {
                (issue_date.year(), issue_date.month() + 1)
            };
            last_day_of_month(ny, nm)
        }
        Some(other) => {
            let days = other
                .strip_prefix("CUSTOM:")
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(30);
            issue_date + chrono::Days::new(days)
        }
        None => issue_date + chrono::Days::new(30),
    }
}

pub fn format_payment_term_label(term: &str) -> String {
    match normalize_payment_term(Some(term)).as_deref() {
        Some("DUE_ON_RECEIPT") => "Due on Receipt".to_string(),
        Some("NET_7") => "Net 7".to_string(),
        Some("NET_14") => "Net 14".to_string(),
        Some("NET_15") => "Net 15".to_string(),
        Some("NET_30") => "Net 30".to_string(),
        Some("NET_45") => "Net 45".to_string(),
        Some("NET_60") => "Net 60".to_string(),
        Some("EOM") => "End of Month (EOM)".to_string(),
        Some("EOM_NEXT") => "End of Next Month".to_string(),
        Some(other) => {
            if let Some(d) = other.strip_prefix("CUSTOM:") {
                format!("Net {} Days", d)
            } else {
                "Net 30".to_string()
            }
        }
        None => "Net 30".to_string(),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemPreferences {
    pub id: i64,
    pub default_language: String,
    pub default_currency: String,
    pub default_payment_terms_days: i64,
    #[serde(default = "default_payment_term_code")]
    pub default_payment_term: String,
    pub quote_pattern: String,
    pub invoice_pattern: String,
    pub receipt_pattern: String,
    pub sequence_reset_policy: String,
    pub pdf_converter_type: String,
    pub export_root_path: Option<String>,
    pub export_file_naming: String,
    pub income_record_root_path: Option<String>,
    #[serde(default)]
    pub date_format: String,
    #[serde(default)]
    pub amount_decimal_mode: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientProjectEntry {
    pub name: String,
    pub status: String,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub owner_email: Option<String>,
    #[serde(default)]
    pub owner_phone: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Client {
    pub id: i64,
    pub customer_no: Option<String>,
    pub customer_code: Option<String>,
    pub company_name: String,
    pub contact_person: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub billing_address: Option<String>,
    pub is_visible: bool,
    pub status: String,
    pub notes: Option<String>,
    #[serde(default)]
    pub projects: Vec<ClientProjectEntry>,
    #[serde(default)]
    pub case_pattern: Option<String>,
    #[serde(default)]
    pub payment_term: Option<String>,
    pub external_source: Option<String>,
    pub external_id: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CreateClientInput {
    pub customer_no: Option<String>,
    pub company_name: String,
    pub contact_person: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub billing_address: Option<String>,
    pub is_visible: Option<bool>,
    pub status: Option<String>,
    pub notes: Option<String>,
    #[serde(default)]
    pub projects: Option<Vec<ClientProjectEntry>>,
    #[serde(default)]
    pub case_pattern: Option<String>,
    #[serde(default)]
    pub payment_term: Option<String>,
    pub external_source: Option<String>,
    pub external_id: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ClientFilter {
    pub search: Option<String>,
    pub status: Option<String>,
    pub only_visible: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateClientInput {
    pub customer_no: Option<String>,
    pub company_name: String,
    pub contact_person: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub billing_address: Option<String>,
    pub is_visible: bool,
    pub status: String,
    pub notes: Option<String>,
    #[serde(default)]
    pub projects: Option<Vec<ClientProjectEntry>>,
    #[serde(default)]
    pub case_pattern: Option<String>,
    #[serde(default)]
    pub payment_term: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Payment {
    pub id: i64,
    pub invoice_id: i64,
    pub payment_date: String,
    pub amount: Decimal,
    #[serde(default)]
    pub bank_charge: Decimal,
    #[serde(default)]
    pub net_amount: Decimal,
    pub payment_method: String,
    pub reference_no: Option<String>,
    pub receipt_doc_id: Option<i64>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordPaymentInput {
    pub payment_date: String,
    pub amount: Decimal,
    #[serde(default)]
    pub bank_charge: Option<Decimal>,
    #[serde(default)]
    pub net_amount: Option<Decimal>,
    #[serde(default = "default_payment_method")]
    pub payment_method: String,
    #[serde(default)]
    pub reference_no: Option<String>,
    #[serde(default)]
    pub generate_receipt: bool,
    #[serde(default)]
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdatePaymentInput {
    pub payment_date: String,
    pub amount: Decimal,
    #[serde(default)]
    pub bank_charge: Option<Decimal>,
    #[serde(default)]
    pub net_amount: Option<Decimal>,
    pub payment_method: String,
    #[serde(default)]
    pub reference_no: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
}

fn default_payment_method() -> String {
    "bank_transfer".to_string()
}

pub const LEGACY_PAYMENT_METHOD_MAP: &[(&str, &str)] = &[
    ("Bank Transfer", "bank_transfer"),
    ("Wire / TT Bank Transfer", "wire_transfer"),
    ("TT Bank Transfer", "wire_transfer"),
    ("FPS", "instant_payment"),
    ("Instant Payment", "instant_payment"),
    ("Cheque", "cheque"),
    ("PayPal", "paypal"),
    ("Bank Transfer / Cheque", "bank_or_cheque"),
];

pub const LEGACY_CHANNEL_MAP: &[(&str, &str)] = &[
    ("Payment Platform", "payment_platform"),
    ("App Store / In-App Purchase", "app_store"),
    ("Advertising Revenue", "advertising"),
    ("Sponsorship / Donation", "sponsorship"),
    ("Donation / Grant", "sponsorship"),
    ("Affiliate / Referral", "affiliate"),
    ("Partner / Vendor Rebate", "rebate"),
    ("Cloud / Partner Rebate", "rebate"),
    ("Instant Payment / Mobile Wallet", "instant_payment"),
    ("PayMe / FPS", "instant_payment"),
    ("Bank Interest", "bank_interest"),
    ("Grant / Subsidy", "grant"),
    ("Other", "other"),
];

pub const LEGACY_ATTACHMENT_TYPE_MAP: &[(&str, &str)] = &[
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

pub fn normalize_payment_method(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return default_payment_method();
    }
    for (legacy, code) in LEGACY_PAYMENT_METHOD_MAP {
        if trimmed.eq_ignore_ascii_case(legacy) {
            return (*code).to_string();
        }
    }
    trimmed.to_string()
}

pub fn format_payment_method_label(code_or_raw: &str) -> &str {
    match code_or_raw.trim() {
        "bank_transfer" => "Bank Transfer",
        "wire_transfer" => "Wire / TT Bank Transfer",
        "instant_payment" => "Instant Payment",
        "cheque" => "Cheque",
        "paypal" => "PayPal",
        "bank_or_cheque" => "Bank Transfer / Cheque",
        other => other,
    }
}

pub fn normalize_other_income_channel(raw: &str) -> String {
    let trimmed = raw.trim();
    for (legacy, code) in LEGACY_CHANNEL_MAP {
        if trimmed.eq_ignore_ascii_case(legacy) {
            return (*code).to_string();
        }
    }
    trimmed.to_string()
}

pub fn format_other_income_channel_label(code_or_raw: &str) -> &str {
    match code_or_raw.trim() {
        "payment_platform" => "Payment Platform",
        "app_store" => "App Store",
        "advertising" => "Advertising",
        "sponsorship" => "Sponsorship / Donation",
        "affiliate" => "Affiliate / Referral",
        "rebate" => "Partner / Vendor Rebate",
        "instant_payment" => "Instant Payment",
        "bank_interest" => "Bank Interest",
        "grant" => "Grant / Subsidy",
        "other" => "Other",
        other => other,
    }
}

pub fn normalize_attachment_type(raw: Option<&str>) -> String {
    let Some(trimmed) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return "other_document".to_string();
    };
    for (legacy, code) in LEGACY_ATTACHMENT_TYPE_MAP {
        if trimmed.eq_ignore_ascii_case(legacy) {
            return (*code).to_string();
        }
    }
    trimmed.to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordPaymentResult {
    pub invoice: Document,
    pub payment: Payment,
    pub receipt: Option<Document>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StagedAttachment {
    pub staging_token: String,
    pub file_name: String,
    pub staging_path: String,
    pub file_size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientAttachment {
    pub id: i64,
    pub client_id: i64,
    pub file_name: String,
    pub category: String,
    pub attachment_type: String,
    pub file_path: String,
    pub file_size: i64,
    pub notes: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientAttachmentWithClient {
    pub id: i64,
    pub client_id: i64,
    pub customer_no: Option<String>,
    pub company_name: String,
    pub file_name: String,
    pub category: String,
    pub attachment_type: String,
    pub file_path: String,
    pub file_size: i64,
    pub notes: Option<String>,
    pub created_at: String,
    #[serde(default = "default_attachment_source_kind")]
    pub source_kind: String,
}

fn default_attachment_source_kind() -> String {
    "Client".to_string()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DocumentItemInput {
    #[serde(default)]
    pub item_code: Option<String>,
    pub description: String,
    pub quantity: Decimal,
    pub unit: String,
    pub unit_price: Decimal,
    pub discount_rate: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentItem {
    pub id: i64,
    pub document_id: i64,
    pub sort_order: i64,
    #[serde(default)]
    pub item_code: Option<String>,
    pub description: String,
    pub quantity: Decimal,
    pub unit: String,
    pub unit_price: Decimal,
    pub discount_rate: Decimal,
    pub line_total: Decimal,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CreateDocumentInput {
    pub client_id: i64,
    pub doc_type: String,
    pub custom_doc_number: Option<String>,
    pub reference: Option<String>,
    pub issue_date: String,
    pub due_date: Option<String>,
    pub currency: Option<String>,
    pub discount_amount: Option<Decimal>,
    pub terms_conditions: Option<String>,
    pub notes: Option<String>,
    pub items: Vec<DocumentItemInput>,
    #[serde(default)]
    pub appendix_title: Option<String>,
    #[serde(default)]
    pub appendix_image_data: Option<String>,
    #[serde(default)]
    pub hide_qty_price: bool,
    #[serde(default)]
    pub target_completion_date: Option<String>,
    #[serde(default)]
    pub is_locked: bool,
    #[serde(default)]
    pub manday_table_mode: bool,
    #[serde(default)]
    pub discount_label: Option<String>,
    #[serde(default)]
    pub prepared_for: Option<String>,
    #[serde(default)]
    pub prepared_by: Option<String>,
    #[serde(default)]
    pub recurring_schedule_id: Option<i64>,
    #[serde(default)]
    pub settled_by_mandays: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Document {
    pub id: i64,
    pub client_id: i64,
    pub doc_type: String,
    pub doc_number: String,
    pub base_number: String,
    pub variant_tag: String,
    pub revision_parent_id: Option<i64>,
    pub is_latest_revision: bool,
    pub reference: Option<String>,
    pub parent_id: Option<i64>,
    pub issue_date: String,
    pub due_date: Option<String>,
    pub currency: String,
    pub subtotal: Decimal,
    pub discount_amount: Decimal,
    pub total_amount: Decimal,
    pub paid_amount: Decimal,
    pub status: String,
    pub terms_conditions: Option<String>,
    pub notes: Option<String>,
    pub docx_path: Option<String>,
    pub pdf_path: Option<String>,
    pub items: Vec<DocumentItem>,
    #[serde(default)]
    pub appendix_title: Option<String>,
    #[serde(default)]
    pub appendix_image_data: Option<String>,
    #[serde(default)]
    pub hide_qty_price: bool,
    #[serde(default)]
    pub target_completion_date: Option<String>,
    #[serde(default)]
    pub is_locked: bool,
    #[serde(default)]
    pub manday_table_mode: bool,
    #[serde(default)]
    pub discount_label: Option<String>,
    #[serde(default)]
    pub prepared_for: Option<String>,
    #[serde(default)]
    pub prepared_by: Option<String>,
    #[serde(default)]
    pub recurring_schedule_id: Option<i64>,
    #[serde(default)]
    pub settled_by_mandays: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateDocumentMetadataInput {
    pub issue_date: String,
    pub status: String,
    pub total_amount: Decimal,
    pub notes: Option<String>,
    #[serde(default)]
    pub due_date: Option<String>,
    #[serde(default)]
    pub discount_amount: Option<Decimal>,
    #[serde(default)]
    pub items: Option<Vec<DocumentItemInput>>,
    #[serde(default)]
    pub reference: Option<String>,
    #[serde(default)]
    pub appendix_title: Option<String>,
    #[serde(default)]
    pub appendix_image_data: Option<String>,
    #[serde(default)]
    pub clear_appendix: Option<bool>,
    #[serde(default)]
    pub hide_qty_price: Option<bool>,
    #[serde(default)]
    pub target_completion_date: Option<String>,
    #[serde(default)]
    pub is_locked: Option<bool>,
    #[serde(default)]
    pub terms_conditions: Option<String>,
    #[serde(default)]
    pub manday_table_mode: Option<bool>,
    #[serde(default)]
    pub discount_label: Option<String>,
    #[serde(default)]
    pub prepared_for: Option<String>,
    #[serde(default)]
    pub prepared_by: Option<String>,
    #[serde(default)]
    pub recurring_schedule_id: Option<i64>,
    #[serde(default)]
    pub settled_by_mandays: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MandayPackage {
    pub id: i64,
    pub client_id: i64,
    pub package_name: String,
    pub project_name: Option<String>,
    pub invoice_id: Option<i64>,
    pub purchased_days: Decimal,
    pub consumed_days: Decimal,
    pub remaining_days: Decimal,
    pub unit_rate: Decimal,
    pub total_amount: Decimal,
    pub purchase_date: String,
    pub expiry_date: Option<String>,
    pub status: String,
    pub notes: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateMandayPackageInput {
    pub client_id: i64,
    pub package_name: String,
    #[serde(default)]
    pub project_name: Option<String>,
    pub invoice_id: Option<i64>,
    pub purchased_days: Decimal,
    pub unit_rate: Decimal,
    pub purchase_date: String,
    pub expiry_date: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateMandayPackageInput {
    pub package_name: String,
    #[serde(default)]
    pub project_name: Option<String>,
    pub purchased_days: Decimal,
    pub consumed_days: Option<Decimal>,
    pub unit_rate: Decimal,
    pub purchase_date: String,
    pub status: Option<String>,
    pub notes: Option<String>,
    #[serde(default)]
    pub invoice_id: Option<i64>,
    #[serde(default)]
    pub unlink_invoice: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MandayLog {
    pub id: i64,
    pub package_id: Option<i64>,
    pub client_id: i64,
    pub project_name: Option<String>,
    pub task_date: String,
    pub task_title: String,
    pub task_description: Option<String>,
    pub performed_by: Option<String>,
    pub days_spent: Decimal,
    pub balance_after: Decimal,
    pub reference_no: Option<String>,
    pub external_source: Option<String>,
    pub external_id: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateMandayLogInput {
    #[serde(default)]
    pub package_id: Option<i64>,
    pub task_date: String,
    pub task_title: String,
    pub performed_by: Option<String>,
    pub days_spent: Decimal,
    pub reference_no: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeductMandayInput {
    pub client_id: i64,
    #[serde(default)]
    pub package_id: Option<i64>,
    #[serde(default)]
    pub project_name: Option<String>,
    pub task_date: String,
    pub task_title: String,
    pub task_description: Option<String>,
    pub performed_by: Option<String>,
    pub days_spent: Decimal,
    pub reference_no: Option<String>,
    pub allow_overage: bool,
    pub dry_run: bool,
    pub external_source: Option<String>,
    pub external_id: Option<String>,
    #[serde(default)]
    pub hide_qty_price: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageDeductionSlice {
    pub package_id: Option<i64>,
    pub package_name: String,
    pub deducted_days: Decimal,
    pub package_remaining_after: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeductMandayResult {
    pub dry_run: bool,
    pub client_id: i64,
    pub days_spent: Decimal,
    pub balance_before: Decimal,
    pub balance_after: Decimal,
    pub slices: Vec<PackageDeductionSlice>,
    pub logs_created: Vec<MandayLog>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientMandaySummary {
    pub client_id: i64,
    pub total_purchased: Decimal,
    pub total_consumed: Decimal,
    pub remaining_balance: Decimal,
    pub is_low_balance: bool,
    pub packages: Vec<MandayPackage>,
    pub logs: Vec<MandayLog>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecurringSchedule {
    pub id: i64,
    pub client_id: i64,
    pub title: String,
    pub frequency: String,
    pub billing_day: i64,
    pub advance_notice_days: i64,
    pub next_billing_date: String,
    pub next_bill_year: Option<String>,
    pub with_hosting: bool,
    pub hosting_provider: Option<String>,
    pub hosting_cost: Decimal,
    pub amount: Decimal,
    pub year_amount: Decimal,
    pub net_margin: Decimal,
    pub is_active: bool,
    pub status: String,
    pub domain_url: Option<String>,
    pub ssl_expiry_date: Option<String>,
    pub domain_expiry_date: Option<String>,
    pub external_source: Option<String>,
    pub external_id: Option<String>,
    #[serde(default)]
    pub hide_qty_price: bool,
    #[serde(default)]
    pub project_name: Option<String>,
    #[serde(default)]
    pub billing_month_offset: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecurringScheduleItem {
    pub id: i64,
    pub schedule_id: i64,
    pub sort_order: i64,
    #[serde(default)]
    pub item_code: Option<String>,
    pub description: String,
    pub quantity: Decimal,
    pub unit: String,
    pub unit_price: Decimal,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RecurringScheduleItemInput {
    #[serde(default)]
    pub item_code: Option<String>,
    pub description: String,
    pub quantity: Decimal,
    pub unit: String,
    pub unit_price: Decimal,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CreateRecurringScheduleInput {
    pub client_id: i64,
    pub title: String,
    pub frequency: String,
    pub billing_day: i64,
    pub advance_notice_days: Option<i64>,
    pub next_billing_date: String,
    pub next_bill_year: Option<String>,
    pub with_hosting: bool,
    pub hosting_provider: Option<String>,
    pub hosting_cost: Decimal,
    pub amount: Decimal,
    pub year_amount: Decimal,
    pub domain_url: Option<String>,
    pub ssl_expiry_date: Option<String>,
    pub domain_expiry_date: Option<String>,
    pub external_source: Option<String>,
    pub external_id: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub items: Option<Vec<RecurringScheduleItemInput>>,
    #[serde(default)]
    pub hide_qty_price: bool,
    #[serde(default)]
    pub project_name: Option<String>,
    #[serde(default)]
    pub billing_month_offset: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateRecurringScheduleInput {
    pub title: String,
    pub frequency: String,
    #[serde(default)]
    pub billing_day: Option<i64>,
    pub next_billing_date: String,
    pub with_hosting: bool,
    pub hosting_provider: Option<String>,
    pub hosting_cost: Decimal,
    pub amount: Decimal,
    pub year_amount: Decimal,
    pub is_active: bool,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub domain_url: Option<String>,
    #[serde(default)]
    pub external_id: Option<String>,
    #[serde(default)]
    pub items: Option<Vec<RecurringScheduleItemInput>>,
    #[serde(default)]
    pub hide_qty_price: Option<bool>,
    #[serde(default)]
    pub project_name: Option<String>,
    #[serde(default)]
    pub billing_month_offset: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerateScheduleInvoiceResult {
    pub invoice: Document,
    pub updated_schedule: RecurringSchedule,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchGenerateInvoicesResult {
    pub generated_count: usize,
    pub invoices: Vec<Document>,
    pub updated_schedules: Vec<RecurringSchedule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LowMandayClientAlert {
    pub client_id: i64,
    pub customer_no: Option<String>,
    pub company_name: String,
    pub remaining_balance: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CashflowPoint {
    pub label: String,
    pub invoiced: Decimal,
    pub received: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnbilledArItem {
    pub client_id: i64,
    pub customer_no: Option<String>,
    pub company_name: String,
    pub title: String,
    pub reference: String,
    pub amount: Decimal,
    #[serde(default)]
    pub target_completion_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardSummary {
    pub as_of_date: String,
    pub outstanding_ar: Decimal,
    pub mrr: Decimal,
    pub ytd_invoiced: Decimal,
    pub ytd_collected: Decimal,
    pub fy_start_date: String,
    pub fy_invoiced: Decimal,
    pub fy_collected: Decimal,
    pub open_quotes_value: Decimal,
    pub due_schedules: Vec<RecurringSchedule>,
    pub upcoming_renewals: Vec<RecurringSchedule>,
    pub low_manday_clients: Vec<LowMandayClientAlert>,
    pub overdue_invoices: Vec<Document>,
    pub unbilled_ar_items: Vec<UnbilledArItem>,
    pub recent_documents: Vec<Document>,
    pub cashflow_series: Vec<CashflowPoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLog {
    pub id: i64,
    pub actor_source: String,
    pub action: String,
    pub entity_type: String,
    pub entity_id: Option<i64>,
    pub payload_json: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentTemplate {
    pub id: i64,
    pub template_name: String,
    pub doc_type: String,
    pub language: String,
    pub file_name: String,
    pub file_path: String,
    pub is_default: bool,
    pub placeholders: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledDocumentArtifact {
    pub ok: bool,
    pub doc_type: String,
    pub doc_number: String,
    pub template_name: String,
    pub docx_path: String,
    pub docx_size_bytes: u64,
    pub pdf_path: String,
    pub pdf_size_bytes: u64,
    pub converter_tier_used: String,
    pub placeholders_replaced: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SchemaRevisionInfo {
    pub rev_code: String,
    pub rev_number: i64,
    pub description: String,
    pub core_version: String,
    pub applied_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemStatusReport {
    pub ok: bool,
    pub environment: String,
    pub backend_version: String,
    pub sql_revision: String,
    pub sql_revisions: Vec<SchemaRevisionInfo>,
    pub database_url: String,
    pub vault_root: String,
    pub journal_mode: String,
    pub foreign_keys_enabled: bool,
    pub table_count: usize,
    pub tables: Vec<String>,
    pub client_count: i64,
    pub document_count: i64,
    pub manday_package_count: i64,
    pub quote_preview: String,
    pub invoice_preview: String,
    pub receipt_preview: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploadTemplateInput {
    pub template_name: String,
    pub doc_type: String,
    pub language: String,
    pub file_name: String,
    pub content_base64: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateCompanyProfileInput {
    pub company_name_en: String,
    pub company_name_tc: Option<String>,
    pub br_number: Option<String>,
    pub address_en: Option<String>,
    pub address_tc: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub bank_name: Option<String>,
    pub bank_account_no: Option<String>,
    pub bank_account_name: Option<String>,
    pub fps_id: Option<String>,
    pub payment_instructions_en: Option<String>,
    pub payment_instructions_tc: Option<String>,
    #[serde(default)]
    pub logo_path: Option<String>,
    #[serde(default)]
    pub clear_logo: Option<bool>,
    #[serde(default)]
    pub prepared_by_name: Option<String>,
    #[serde(default)]
    pub prepared_by_title: Option<String>,
    #[serde(default)]
    pub prepared_by_phone: Option<String>,
    #[serde(default)]
    pub prepared_by_email: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupSnapshot {
    pub filename: String,
    pub file_path: String,
    pub size_bytes: u64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SupportCase {
    pub id: i64,
    pub case_number: String,
    pub client_id: i64,
    pub project_name: Option<String>,
    pub title: String,
    pub category: String,
    pub priority: String,
    pub status: String,
    pub reported_by: Option<String>,
    pub assigned_to: Option<String>,
    pub is_chargeable: bool,
    pub estimated_days: Decimal,
    #[serde(default)]
    pub time_spent_hours: Decimal,
    pub deducted_log_id: Option<i64>,
    pub deducted_days: Decimal,
    pub opened_date: String,
    pub resolved_date: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    #[serde(default)]
    pub message_count: i64,
    #[serde(default)]
    pub attachment_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SupportCaseAttachment {
    pub id: i64,
    pub case_id: i64,
    pub message_id: Option<i64>,
    pub file_name: String,
    pub file_path: String,
    pub file_size_bytes: i64,
    pub mime_type: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SupportCaseMessage {
    pub id: i64,
    pub case_id: i64,
    pub sender_role: String,
    pub sender_name: String,
    pub body: String,
    pub created_at: String,
    #[serde(default)]
    pub attachments: Vec<SupportCaseAttachment>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SupportCaseDetail {
    pub case_info: SupportCase,
    pub messages: Vec<SupportCaseMessage>,
    pub attachments: Vec<SupportCaseAttachment>,
    pub deducted_log: Option<MandayLog>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SupportCaseFilter {
    pub client_id: Option<i64>,
    pub project_name: Option<String>,
    pub status: Option<String>,
    pub only_active: Option<bool>,
    pub only_chargeable: Option<bool>,
    pub search: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateSupportCaseInput {
    pub client_id: i64,
    pub project_name: Option<String>,
    pub custom_case_number: Option<String>,
    pub title: String,
    pub category: Option<String>,
    pub priority: Option<String>,
    pub status: Option<String>,
    pub reported_by: Option<String>,
    pub assigned_to: Option<String>,
    #[serde(default)]
    pub is_chargeable: bool,
    #[serde(default)]
    pub estimated_days: Option<Decimal>,
    #[serde(default)]
    pub time_spent_hours: Option<Decimal>,
    pub opened_date: Option<String>,
    #[serde(default)]
    pub resolved_date: Option<String>,
    pub initial_message: Option<String>,
    pub initial_sender_role: Option<String>,
    pub initial_sender_name: Option<String>,
    #[serde(default)]
    pub staged_file_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateSupportCaseInput {
    pub project_name: Option<String>,
    pub title: String,
    pub category: String,
    pub priority: String,
    pub status: String,
    pub reported_by: Option<String>,
    pub assigned_to: Option<String>,
    pub is_chargeable: bool,
    pub estimated_days: Decimal,
    #[serde(default)]
    pub time_spent_hours: Option<Decimal>,
    pub opened_date: String,
    pub resolved_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddCaseMessageInput {
    pub sender_role: String,
    pub sender_name: String,
    pub body: String,
    #[serde(default)]
    pub staged_file_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateCaseMessageInput {
    pub sender_role: String,
    pub sender_name: String,
    pub body: String,
    #[serde(default)]
    pub staged_file_ids: Vec<String>,
    #[serde(default)]
    pub delete_attachment_ids: Vec<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeductCaseMandaysInput {
    pub package_id: Option<i64>,
    pub task_date: String,
    pub task_title: Option<String>,
    pub task_description: Option<String>,
    pub performed_by: Option<String>,
    pub days_spent: Decimal,
    #[serde(default)]
    pub allow_overage: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntegrationConfig {
    pub id: i64,
    pub provider: String,
    pub is_enabled: bool,
    pub config_json: Option<String>,
    pub has_secret: bool,
    pub last_sync_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateIntegrationConfigInput {
    pub is_enabled: bool,
    pub config_json: Option<String>,
    #[serde(default)]
    pub api_secret: Option<String>,
    #[serde(default)]
    pub clear_secret: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncStagingItem {
    pub id: i64,
    pub provider: String,
    pub external_id: String,
    pub client_id: Option<i64>,
    pub item_type: String,
    pub payload_json: String,
    pub status: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApproveSyncStagingInput {
    pub client_id: Option<i64>,
    pub project_name: Option<String>,
    pub days_spent: Option<Decimal>,
    pub hosting_cost: Option<Decimal>,
    pub schedule_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutlookDraftInput {
    #[serde(default)]
    pub document_id: Option<i64>,
    #[serde(default)]
    pub client_id: Option<i64>,
    #[serde(default)]
    pub project_name: Option<String>,
    pub recipient_email: Option<String>,
    pub subject: Option<String>,
    pub body: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageTemplatesConfig {
    pub outlook_doc_subject: String,
    pub outlook_doc_body: String,
    pub outlook_general_subject: String,
    pub outlook_general_body: String,
    pub whatsapp_invoice_body: String,
    pub whatsapp_quote_body: String,
    pub whatsapp_general_body: String,
}

impl Default for MessageTemplatesConfig {
    fn default() -> Self {
        Self {
            outlook_doc_subject: "[{{CompanyName}}] {{DocType}} {{DocNumber}} — {{ClientName}}".to_string(),
            outlook_doc_body: "Dear {{ContactName}},\n\nPlease find attached {{DocType}} {{DocNumber}} ({{Currency}} {{Amount}}) for your review.\n\n您好 {{ContactName}}，\n隨函附上 {{DocType}} {{DocNumber}}（金額：{{Currency}} {{Amount}}），請查閱。\n\nBest regards,\n{{CompanyName}}\n{{CompanyNameTC}}".to_string(),
            outlook_general_subject: "[{{CompanyName}}] Project Update — {{ClientName}} {{ProjectName}}".to_string(),
            outlook_general_body: "Dear {{ContactName}},\n\nWriting to follow up regarding {{ClientName}} {{ProjectName}}.\n\n您好 {{ContactName}}，\n謹此跟進貴司 {{ProjectName}} 相關事宜。\n\nBest regards,\n{{CompanyName}}\n{{CompanyNameTC}}".to_string(),
            whatsapp_invoice_body: "您好 {{ContactName}} ({{ClientName}})，\n溫馨提示：貴司發票編號 {{DocNumber}} 金額為 {{Currency}} {{Amount}}。如已安排付款請隨時告知，謝謝！\n\nDear {{ContactName}},\nGentle reminder regarding Invoice {{DocNumber}} ({{Currency}} {{Amount}}). Please let us know once payment has been arranged. Thank you!".to_string(),
            whatsapp_quote_body: "您好 {{ContactName}} ({{ClientName}})，\n跟進貴司報價單編號 {{DocNumber}}（金額：{{Currency}} {{Amount}}）。請問對此報價有任何問題或需要調整的地方嗎？謝謝！\n\nDear {{ContactName}},\nFollowing up on Quotation {{DocNumber}} ({{Currency}} {{Amount}}). Please let us know if you have any questions or would like to proceed. Thank you!".to_string(),
            whatsapp_general_body: "您好 {{ContactName}} ({{ClientName}})，\n想跟進一下貴司 {{ProjectName}} 的最新情況，請問方便聯絡嗎？謝謝！\n\nDear {{ContactName}},\nFollowing up regarding {{ClientName}} {{ProjectName}}. Please let us know when you are available to chat. Thank you!".to_string(),
        }
    }
}

#[cfg(feature = "it-pack")]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DomainSslCheckItem {
    pub schedule_id: i64,
    pub client_id: i64,
    pub title: String,
    pub domain_url: String,
    pub ssl_expiry_date: Option<String>,
    pub domain_expiry_date: Option<String>,
    pub days_remaining: Option<i64>,
    pub status: String,
}

#[cfg(feature = "it-pack")]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientDomainSslEntry {
    pub id: i64,
    pub client_id: i64,
    pub project_name: Option<String>,
    pub item_type: String,
    pub domain_name: String,
    pub provider: String,
    pub reference_link: Option<String>,
    pub expiry_date: String,
    pub days_remaining: Option<i64>,
    pub status: String,
    pub notes: Option<String>,
    pub created_at: String,
}

#[cfg(feature = "it-pack")]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertClientDomainSslInput {
    pub client_id: i64,
    pub project_name: Option<String>,
    pub item_type: String,
    pub domain_name: String,
    pub provider: String,
    pub reference_link: Option<String>,
    pub expiry_date: String,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OtherIncomeEntry {
    pub id: i64,
    pub income_date: String,
    pub channel: String,
    pub title: String,
    pub original_currency: String,
    pub gross_amount: Decimal,
    pub platform_fee: Decimal,
    pub net_original_amount: Decimal,
    pub exchange_rate: Option<Decimal>,
    pub settlement_currency: String,
    pub net_settled_amount: Decimal,
    #[serde(default)]
    pub primary_currency_amount: Option<Decimal>,
    pub reference_no: Option<String>,
    pub client_id: Option<i64>,
    pub client_name: Option<String>,
    pub project_name: Option<String>,
    pub is_client_credit: bool,
    pub applied_invoice_id: Option<i64>,
    pub applied_invoice_number: Option<String>,
    pub applied_at: Option<String>,
    #[serde(default)]
    pub attachment_path: Option<String>,
    pub notes: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CreateOtherIncomeInput {
    pub income_date: String,
    pub channel: String,
    pub title: String,
    pub original_currency: String,
    pub gross_amount: Decimal,
    #[serde(default)]
    pub platform_fee: Decimal,
    #[serde(default)]
    pub exchange_rate: Option<Decimal>,
    #[serde(default)]
    pub settlement_currency: Option<String>,
    pub net_settled_amount: Decimal,
    #[serde(default)]
    pub reference_no: Option<String>,
    #[serde(default)]
    pub client_id: Option<i64>,
    #[serde(default)]
    pub project_name: Option<String>,
    #[serde(default)]
    pub is_client_credit: bool,
    #[serde(default)]
    pub attachment_staging_token: Option<String>,
    #[serde(default)]
    pub attachment_path: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateOtherIncomeInput {
    pub income_date: String,
    pub channel: String,
    pub title: String,
    pub original_currency: String,
    pub gross_amount: Decimal,
    #[serde(default)]
    pub platform_fee: Decimal,
    #[serde(default)]
    pub exchange_rate: Option<Decimal>,
    #[serde(default)]
    pub settlement_currency: Option<String>,
    pub net_settled_amount: Decimal,
    #[serde(default)]
    pub reference_no: Option<String>,
    #[serde(default)]
    pub client_id: Option<i64>,
    #[serde(default)]
    pub project_name: Option<String>,
    #[serde(default)]
    pub is_client_credit: bool,
    #[serde(default)]
    pub attachment_staging_token: Option<String>,
    #[serde(default)]
    pub attachment_path: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
}
