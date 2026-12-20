use crate::error::{AuraError, AuraResult};
use crate::llama::LlamaManager;
use crate::models::{AppSettings, SystemInfo};
use crate::security::validate_existing_dir;
use crate::state::AppState;
use sysinfo::System;
use tauri::State;

#[tauri::command]
pub async fn get_system_info(state: State<'_, AppState>) -> AuraResult<SystemInfo> {
    let settings = state.db.get_settings()?;
    let data_dir = state.data_dir.clone();

    let info = tokio::task::spawn_blocking(move || {
        let mut sys = System::new_all();
        sys.refresh_memory();
        let disk_free = fs2::available_space(&data_dir).unwrap_or(0);
        let llama_detected = LlamaManager::discover_llama_server(settings.llama_server_path.as_deref())
            .map(|p| p.to_string_lossy().into_owned());

        SystemInfo {
            os: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
            total_memory_bytes: sys.total_memory(),
            available_memory_bytes: sys.available_memory(),
            cpu_cores: sys.cpus().len().max(1),
            disk_free_bytes: disk_free,
            data_dir: data_dir.to_string_lossy().into_owned(),
            llama_server_detected: llama_detected,
            app_version: env!("CARGO_PKG_VERSION").to_string(),
        }
    })
    .await
    .map_err(|e| AuraError::Io(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())))?;

    Ok(info)
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> AuraResult<AppSettings> {
    state.db.get_settings()
}

#[tauri::command]
pub fn update_settings(
    state: State<'_, AppState>,
    settings: AppSettings,
) -> AuraResult<AppSettings> {
    // Validate configured model directories exist (or filter empty)
    let mut cleaned = settings;
    cleaned.model_directories = cleaned
        .model_directories
        .into_iter()
        .map(|d| d.trim().to_string())
        .filter(|d| !d.is_empty())
        .collect();
    for dir in &cleaned.model_directories {
        validate_existing_dir(dir)?;
    }
    state.db.save_settings(&cleaned)
}

#[tauri::command]
pub fn get_cache_stats(state: State<'_, AppState>) -> AuraResult<usize> {
    state.db.count_cached_embeddings()
}

#[tauri::command]
pub fn clear_embedding_cache(state: State<'_, AppState>) -> AuraResult<()> {
    state.db.clear_embedding_cache()
}
