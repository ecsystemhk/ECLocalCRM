use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

fn default_fy_start_month() -> u32 {
    1
}

pub fn default_hosting_providers() -> Vec<String> {
    vec![
        "Azure".to_string(),
        "AWS".to_string(),
        "Google Cloud (GCP)".to_string(),
        "Cloudflare".to_string(),
        "DigitalOcean".to_string(),
        "Alibaba Cloud".to_string(),
        "SiteGround".to_string(),
    ]
}

pub fn default_other_income_channels() -> Vec<String> {
    vec![
        "payment_platform".to_string(),
        "app_store".to_string(),
        "advertising".to_string(),
        "sponsorship".to_string(),
        "affiliate".to_string(),
        "rebate".to_string(),
        "instant_payment".to_string(),
        "bank_interest".to_string(),
        "grant".to_string(),
    ]
}

/// Optional, detachable customization & industry pack configuration loaded from `<data_dir>/custom_extensions.json`.
/// When running on a fresh workspace without `custom_extensions.json`, this returns a generic SME configuration
/// (`enable_it_industry_pack` matching compile-time `it-pack` feature, `fiscal_year_start_month = 1`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomExtensionsConfig {
    /// Enables IT Services Industry Pack features:
    /// - Domain & SSL Certificate Expiry Monitor (`domain_ssl`)
    /// - Cloud / Web Hosting Provider options & Domain URL fields on Recurring Contracts
    #[serde(default)]
    pub enable_it_industry_pack: bool,

    /// Fiscal year start month (1 = Jan–Dec calendar year; e.g. 4 = Apr–Mar fiscal year)
    #[serde(default = "default_fy_start_month")]
    pub fiscal_year_start_month: u32,

    /// Configurable hosting providers for the IT Services Industry Pack
    #[serde(default = "default_hosting_providers")]
    pub hosting_providers: Vec<String>,

    /// Configurable Other Income source / channel codes or custom names
    #[serde(default = "default_other_income_channels")]
    pub other_income_channels: Vec<String>,
}

impl Default for CustomExtensionsConfig {
    fn default() -> Self {
        Self {
            enable_it_industry_pack: cfg!(feature = "it-pack"),
            fiscal_year_start_month: 1,
            hosting_providers: if cfg!(feature = "it-pack") {
                default_hosting_providers()
            } else {
                Vec::new()
            },
            other_income_channels: default_other_income_channels(),
        }
    }
}

fn apply_compile_time_pack_gates(mut cfg: CustomExtensionsConfig) -> CustomExtensionsConfig {
    if !cfg!(feature = "it-pack") {
        cfg.enable_it_industry_pack = false;
        cfg.hosting_providers.clear();
    }
    if cfg.other_income_channels.is_empty() {
        cfg.other_income_channels = default_other_income_channels();
    }
    cfg.fiscal_year_start_month = cfg.fiscal_year_start_month.clamp(1, 12);
    cfg
}

pub fn resolve_custom_extensions_path(db_path: Option<&Path>) -> Option<PathBuf> {
    db_path
        .and_then(|p| p.parent())
        .map(|parent| parent.join("custom_extensions.json"))
}

pub fn load_custom_extensions(db_path: Option<&Path>) -> CustomExtensionsConfig {
    if let Some(ext_path) = resolve_custom_extensions_path(db_path) {
        if ext_path.exists() {
            if let Some(cfg) = std::fs::read_to_string(&ext_path)
                .ok()
                .and_then(|raw| serde_json::from_str::<CustomExtensionsConfig>(&raw).ok())
            {
                return apply_compile_time_pack_gates(cfg);
            }
        }
    }
    apply_compile_time_pack_gates(CustomExtensionsConfig::default())
}

pub fn save_custom_extensions(
    db_path: Option<&Path>,
    cfg: &CustomExtensionsConfig,
) -> std::io::Result<()> {
    if let Some(ext_path) = resolve_custom_extensions_path(db_path) {
        if let Some(parent) = ext_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(cfg)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        std::fs::write(&ext_path, &json)?;
    }
    Ok(())
}
