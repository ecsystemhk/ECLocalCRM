use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CrmError {
    #[error("Client not found: {0}")]
    ClientNotFound(String),

    #[error("Duplicate customer number: {0}")]
    DuplicateCustomerNo(String),

    #[error("Document not found: {0}")]
    DocumentNotFound(String),

    #[error("Insufficient man-day balance: requested {requested}, available {available}")]
    InsufficientMandayBalance { requested: String, available: String },

    #[error("Staged attachment not found: {0}")]
    StagingFileNotFound(String),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Access denied: {0}")]
    AccessDenied(String),

    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StructuredErrorResponse {
    pub ok: bool,
    pub error_code: String,
    pub message: String,
}

impl CrmError {
    pub fn error_code(&self) -> &'static str {
        match self {
            Self::ClientNotFound(_) => "ERR_CLIENT_NOT_FOUND",
            Self::DuplicateCustomerNo(_) => "ERR_DUPLICATE_CUSTOMER_NO",
            Self::DocumentNotFound(_) => "ERR_DOCUMENT_NOT_FOUND",
            Self::InsufficientMandayBalance { .. } => "ERR_INSUFFICIENT_MANDAY_BALANCE",
            Self::StagingFileNotFound(_) => "ERR_STAGING_FILE_NOT_FOUND",
            Self::Validation(_) => "ERR_VALIDATION",
            Self::AccessDenied(_) => "ERR_ACCESS_DENIED",
            Self::Database(_) => "ERR_DATABASE",
            Self::Io(_) => "ERR_IO",
        }
    }

    pub fn to_structured(&self) -> StructuredErrorResponse {
        StructuredErrorResponse {
            ok: false,
            error_code: self.error_code().to_string(),
            message: self.to_string(),
        }
    }
}

pub type CrmResult<T> = Result<T, CrmError>;
