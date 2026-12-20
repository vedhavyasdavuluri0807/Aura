use crate::error::{AuraError, AuraResult};
use crate::gguf::parse_gguf_metadata;
use crate::models::{ModelRecord, ModelStatus, ModelStatusPayload};
use crate::security::{sanitize_filename, validate_existing_dir, validate_existing_file};
use crate::state::AppState;
use chrono::Utc;
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;
use walkdir::WalkDir;

#[tauri::command]
pub async fn list_models(state: State<'_, AppState>) -> AuraResult<Vec<ModelRecord>> {
    let mut models = state.db.list_models()?;
    let active_ports = state.llama.active_ports().await;

    for m in &mut models {
        if let Some(port) = active_ports.get(&m.id) {
            m.status = ModelStatus::Running;
            m.active_port = Some(*port);
        } else if m.status == ModelStatus::Running {
            m.status = ModelStatus::Stopped;
            m.active_port = None;
        }
    }
    Ok(models)
}

#[tauri::command]
pub async fn import_model(
    state: State<'_, AppState>,
    file_path: String,
    copy_to_aura_dir: bool,
) -> AuraResult<ModelRecord> {
    let source = validate_existing_file(&file_path)?;
    let models_dir = state.models_dir.clone();

    let (target_path, meta, copied_locally) = tokio::task::spawn_blocking(move || -> AuraResult<_> {
        let meta = parse_gguf_metadata(&source)?;

        let (final_path, copied) = if copy_to_aura_dir {
            std::fs::create_dir_all(&models_dir)?;
            let free = fs2::available_space(&models_dir).unwrap_or(u64::MAX);
            // Require file size + 128 MB headroom
            if free < meta.file_size.saturating_add(128 * 1024 * 1024) {
                return Err(AuraError::InsufficientStorage(format!(
                    "Not enough disk space to copy this model ({:.2} GB needed, {:.2} GB free).",
                    meta.file_size as f64 / (1024.0 * 1024.0 * 1024.0),
                    free as f64 / (1024.0 * 1024.0 * 1024.0),
                )));
            }
            let safe_name = sanitize_filename(
                source
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("model.gguf"),
            );
            let dest = models_dir.join(format!("{}_{}", &Uuid::new_v4().to_string()[..8], safe_name));
            std::fs::copy(&source, &dest)?;
            (dest, true)
        } else {
            (source, false)
        };

        Ok((final_path, meta, copied))
    })
    .await
    .map_err(|e| AuraError::InvalidModel(format!("Import task failed: {}", e)))??;

    let now = Utc::now().timestamp_millis();
    let record = ModelRecord {
        id: Uuid::new_v4().to_string(),
        name: meta.name,
        file_path: target_path.to_string_lossy().into_owned(),
        file_size: meta.file_size,
        architecture: meta.architecture,
        quantization: meta.quantization,
        context_length: meta.context_length,
        embedding_length: meta.embedding_length,
        parameter_count: meta.parameter_count,
        estimated_ram_bytes: meta.estimated_ram_bytes,
        status: ModelStatus::Stopped,
        last_error: None,
        is_embedding: meta.is_embedding,
        copied_locally,
        active_port: None,
        created_at: now,
        last_used_at: None,
    };

    state.db.upsert_model(&record)?;
    // Return persisted record (handles duplicate file_path gracefully)
    let all = state.db.list_models()?;
    let saved = all
        .into_iter()
        .find(|m| m.file_path == record.file_path)
        .unwrap_or(record);

    Ok(saved)
}

#[tauri::command]
pub async fn scan_model_directory(
    state: State<'_, AppState>,
    directory_path: String,
) -> AuraResult<Vec<ModelRecord>> {
    let dir = validate_existing_dir(&directory_path)?;
    let existing_paths: std::collections::HashSet<String> = state
        .db
        .list_models()?
        .into_iter()
        .map(|m| m.file_path)
        .collect();

    let found: Vec<(PathBuf, crate::gguf::GgufMetadata)> = tokio::task::spawn_blocking(move || {
        let mut results = Vec::new();
        for entry in WalkDir::new(&dir).max_depth(3).into_iter().flatten() {
            if !entry.file_type().is_file() {
                continue;
            }
            let p = entry.path();
            if p.extension()
                .and_then(|e| e.to_str())
                .map(|s| s.eq_ignore_ascii_case("gguf"))
                .unwrap_or(false)
            {
                let canon = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
                if existing_paths.contains(&canon.to_string_lossy().into_owned()) {
                    continue;
                }
                if let Ok(meta) = parse_gguf_metadata(&canon) {
                    results.push((canon, meta));
                }
            }
        }
        results
    })
    .await
    .map_err(|e| AuraError::InvalidModel(format!("Directory scan failed: {}", e)))?;

    let mut imported = Vec::new();
    let now = Utc::now().timestamp_millis();
    for (path, meta) in found {
        let record = ModelRecord {
            id: Uuid::new_v4().to_string(),
            name: meta.name,
            file_path: path.to_string_lossy().into_owned(),
            file_size: meta.file_size,
            architecture: meta.architecture,
            quantization: meta.quantization,
            context_length: meta.context_length,
            embedding_length: meta.embedding_length,
            parameter_count: meta.parameter_count,
            estimated_ram_bytes: meta.estimated_ram_bytes,
            status: ModelStatus::Stopped,
            last_error: None,
            is_embedding: meta.is_embedding,
            copied_locally: false,
            active_port: None,
            created_at: now,
            last_used_at: None,
        };
        if state.db.upsert_model(&record).is_ok() {
            imported.push(record);
        }
    }

    Ok(imported)
}

#[tauri::command]
pub async fn start_model(
    app: AppHandle,
    state: State<'_, AppState>,
    model_id: String,
) -> AuraResult<ModelRecord> {
    let model = state
        .db
        .get_model(&model_id)?
        .ok_or_else(|| AuraError::NotFound("Model not found.".to_string()))?;
    let settings = state.db.get_settings()?;

    state.db.set_model_status(&model_id, ModelStatus::Starting, None)?;
    let _ = app.emit(
        "model:status",
        ModelStatusPayload {
            model_id: model_id.clone(),
            status: ModelStatus::Starting,
            port: None,
            error: None,
        },
    );

    match state.llama.start_model(&model, &settings).await {
        Ok(port) => {
            state.db.set_model_status(&model_id, ModelStatus::Running, None)?;
            let _ = app.emit(
                "model:status",
                ModelStatusPayload {
                    model_id: model_id.clone(),
                    status: ModelStatus::Running,
                    port: Some(port),
                    error: None,
                },
            );
            let mut updated = state.db.get_model(&model_id)?.unwrap_or(model);
            updated.status = ModelStatus::Running;
            updated.active_port = Some(port);
            Ok(updated)
        }
        Err(e) => {
            let msg = e.to_string();
            state
                .db
                .set_model_status(&model_id, ModelStatus::Error, Some(&msg))?;
            let _ = app.emit(
                "model:status",
                ModelStatusPayload {
                    model_id: model_id.clone(),
                    status: ModelStatus::Error,
                    port: None,
                    error: Some(msg),
                },
            );
            Err(e)
        }
    }
}

#[tauri::command]
pub async fn stop_model(
    app: AppHandle,
    state: State<'_, AppState>,
    model_id: String,
) -> AuraResult<ModelRecord> {
    let model = state
        .db
        .get_model(&model_id)?
        .ok_or_else(|| AuraError::NotFound("Model not found.".to_string()))?;

    state.db.set_model_status(&model_id, ModelStatus::Unloading, None)?;
    let _ = app.emit(
        "model:status",
        ModelStatusPayload {
            model_id: model_id.clone(),
            status: ModelStatus::Unloading,
            port: None,
            error: None,
        },
    );

    state.llama.stop_model(&model_id).await?;
    state.db.set_model_status(&model_id, ModelStatus::Stopped, None)?;
    let _ = app.emit(
        "model:status",
        ModelStatusPayload {
            model_id: model_id.clone(),
            status: ModelStatus::Stopped,
            port: None,
            error: None,
        },
    );

    let mut updated = state.db.get_model(&model_id)?.unwrap_or(model);
    updated.status = ModelStatus::Stopped;
    updated.active_port = None;
    Ok(updated)
}

#[tauri::command]
pub async fn delete_model(
    app: AppHandle,
    state: State<'_, AppState>,
    model_id: String,
    delete_file_from_disk: bool,
) -> AuraResult<()> {
    let model = state
        .db
        .get_model(&model_id)?
        .ok_or_else(|| AuraError::NotFound("Model not found.".to_string()))?;

    // Always release memory first
    let _ = state.llama.stop_model(&model_id).await;
    let _ = app.emit(
        "model:status",
        ModelStatusPayload {
            model_id: model_id.clone(),
            status: ModelStatus::Stopped,
            port: None,
            error: None,
        },
    );

    if delete_file_from_disk && model.copied_locally {
        let candidate = PathBuf::from(&model.file_path);
        if let Ok(safe) = crate::security::ensure_within_dir(&state.models_dir, &candidate) {
            let _ = std::fs::remove_file(safe);
        }
    }

    state.db.delete_model(&model_id)?;
    Ok(())
}
