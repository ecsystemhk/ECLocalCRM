#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use ec_core::api::build_api_router;
use ec_core::config::{AppEnvironment, EnvironmentConfig};
use ec_core::db::connect_and_migrate;
use ec_core::repositories::{SqliteDal, TemplateRepository, VaultRepository};
use std::path::PathBuf;
use std::time::Duration;

pub async fn start_embedded_core_service(
    env: AppEnvironment,
    base_dir: PathBuf,
    port: u16,
) -> anyhow::Result<()> {
    let config = EnvironmentConfig::resolve(env, &base_dir);
    let pool = connect_and_migrate(&config).await?;
    let dal = SqliteDal::new(pool, config);
    let _ = dal.ensure_default_templates().await;
    let _ = dal.purge_expired_staging(Duration::from_secs(24 * 3600)).await;
    let router = build_api_router(dal);
    let listener = tokio::net::TcpListener::bind(format!("127.0.0.1:{}", port)).await?;
    axum::serve(listener, router).await?;
    Ok(())
}

#[tauri::command]
fn get_api_token() -> String {
    std::env::var("EC_CRM_API_TOKEN").unwrap_or_default()
}

fn main() {
    if std::env::var("EC_CRM_API_TOKEN")
        .map(|s| s.trim().is_empty())
        .unwrap_or(true)
    {
        std::env::set_var("EC_CRM_API_TOKEN", uuid::Uuid::new_v4().to_string());
    }

    let base_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));

    let (tx, rx) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
        rt.block_on(async move {
            let config = EnvironmentConfig::resolve(AppEnvironment::Production, &base_dir);
            match connect_and_migrate(&config).await {
                Ok(pool) => {
                    let dal = SqliteDal::new(pool, config);
                    let _ = dal.ensure_default_templates().await;
                    let _ = dal.purge_expired_staging(Duration::from_secs(24 * 3600)).await;
                    let router = build_api_router(dal);
                    match tokio::net::TcpListener::bind("127.0.0.1:3721").await {
                        Ok(listener) => {
                            let _ = tx.send(());
                            if let Err(err) = axum::serve(listener, router).await {
                                eprintln!("Embedded core service error: {}", err);
                            }
                        }
                        Err(err) => {
                            eprintln!("Failed to bind 127.0.0.1:3721: {}", err);
                            let _ = tx.send(());
                        }
                    }
                }
                Err(err) => {
                    eprintln!("Embedded core DB init error: {}", err);
                    let _ = tx.send(());
                }
            }
        });
    });
    let _ = rx.recv_timeout(Duration::from_secs(5));

    tauri::Builder::default()
        .on_page_load(|webview, _payload| {
            if let Ok(tok) = std::env::var("EC_CRM_API_TOKEN") {
                let _ = webview.eval(&format!("window.__EC_CRM_API_TOKEN__ = {:?};", tok));
            }
        })
        .invoke_handler(tauri::generate_handler![get_api_token])
        .run(tauri::generate_context!())
        .expect("error while running ECLocalCRM desktop application");
}
