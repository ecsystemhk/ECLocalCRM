use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppEnvironment {
    Development,
    TestMemory,
    TestUi,
    Production,
}

impl AppEnvironment {
    pub fn from_str_name(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "test" | "test_memory" | "memory" => Self::TestMemory,
            "test_ui" | "playwright" | "e2e" => Self::TestUi,
            "prod" | "production" => Self::Production,
            _ => Self::Development,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Development => "development",
            Self::TestMemory => "test_memory",
            Self::TestUi => "test_ui",
            Self::Production => "production",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StorageConfig {
    #[serde(default)]
    pub vault_root_override: Option<String>,
}

pub fn resolve_storage_config_path(db_path: Option<&Path>) -> Option<PathBuf> {
    db_path
        .and_then(|p| p.parent())
        .map(|parent| parent.join("storage_config.json"))
}

pub fn load_storage_config(db_path: Option<&Path>) -> StorageConfig {
    if let Some(cfg_path) = resolve_storage_config_path(db_path) {
        if cfg_path.exists() {
            if let Some(cfg) = std::fs::read_to_string(&cfg_path)
                .ok()
                .and_then(|raw| serde_json::from_str::<StorageConfig>(&raw).ok())
            {
                return cfg;
            }
        }
    }
    StorageConfig::default()
}

pub fn save_storage_config(db_path: Option<&Path>, cfg: &StorageConfig) -> std::io::Result<()> {
    if let Some(cfg_path) = resolve_storage_config_path(db_path) {
        if let Some(parent) = cfg_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(cfg)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        std::fs::write(&cfg_path, json)?;
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvironmentConfig {
    pub environment: AppEnvironment,
    pub database_url: String,
    pub database_path: Option<PathBuf>,
    pub vault_root: PathBuf,
}

impl EnvironmentConfig {
    pub fn resolve(env: AppEnvironment, base_dir: impl AsRef<Path>) -> Self {
        let base = base_dir.as_ref();
        match env {
            AppEnvironment::Development => {
                let db_path = base.join("data").join("dev_database.sqlite");
                let default_vault = base.join("data").join("dev_vault");
                let vault_root = load_storage_config(Some(&db_path))
                    .vault_root_override
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(PathBuf::from)
                    .unwrap_or(default_vault);
                Self {
                    environment: env,
                    database_url: format!("sqlite://{}?mode=rwc", db_path.to_string_lossy().replace('\\', "/")),
                    database_path: Some(db_path),
                    vault_root,
                }
            }
            AppEnvironment::TestMemory => {
                let vault_root = base.join("data").join("test_mem_vault").join(uuid::Uuid::new_v4().to_string());
                Self {
                    environment: env,
                    database_url: "sqlite::memory:".to_string(),
                    database_path: None,
                    vault_root,
                }
            }
            AppEnvironment::TestUi => {
                let db_path = base.join("data").join("test_database.sqlite");
                let vault_root = base.join("data").join("test_vault");
                Self {
                    environment: env,
                    database_url: format!("sqlite://{}?mode=rwc", db_path.to_string_lossy().replace('\\', "/")),
                    database_path: Some(db_path),
                    vault_root,
                }
            }
            AppEnvironment::Production => {
                let prod_root = base.join("data");
                let db_path = prod_root.join("database.sqlite");
                let default_vault = prod_root.join("vault");
                let vault_root = load_storage_config(Some(&db_path))
                    .vault_root_override
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(PathBuf::from)
                    .unwrap_or(default_vault);
                Self {
                    environment: env,
                    database_url: format!("sqlite://{}?mode=rwc", db_path.to_string_lossy().replace('\\', "/")),
                    database_path: Some(db_path),
                    vault_root,
                }
            }
        }
    }

    pub fn staging_dir(&self) -> PathBuf {
        self.vault_root.join("staging")
    }

    pub fn clients_dir(&self) -> PathBuf {
        self.vault_root.join("clients")
    }

    pub fn backups_dir(&self) -> PathBuf {
        self.vault_root.join("backups")
    }

    pub fn documents_dir(&self) -> PathBuf {
        self.vault_root.join("documents")
    }

    pub fn templates_dir(&self) -> PathBuf {
        self.vault_root.join("templates")
    }

    pub fn ensure_directories(&self) -> std::io::Result<()> {
        if let Some(ref db_path) = self.database_path {
            if let Some(parent) = db_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
        }
        std::fs::create_dir_all(self.staging_dir())?;
        std::fs::create_dir_all(self.clients_dir())?;
        std::fs::create_dir_all(self.backups_dir())?;
        std::fs::create_dir_all(self.documents_dir())?;
        std::fs::create_dir_all(self.templates_dir())?;
        Ok(())
    }
}
