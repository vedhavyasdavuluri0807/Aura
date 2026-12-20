use crate::error::{AuraError, AuraResult};
use crate::models::{DocumentChunk, DocumentRecord, KnowledgeBase, SearchResult};
use crate::rag::{embeddings, index_document, search_knowledge_base};
use crate::security::{
    ensure_within_dir, sanitize_filename, validate_existing_file, validate_extension,
    ALLOWED_DOCUMENT_EXTENSIONS, MAX_DOCUMENT_SIZE_BYTES,
};
use crate::state::AppState;
use chrono::Utc;
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

#[tauri::command]
pub fn list_knowledge_bases(state: State<'_, AppState>) -> AuraResult<Vec<KnowledgeBase>> {
    state.db.list_knowledge_bases()
}

#[tauri::command]
pub fn create_knowledge_base(
    state: State<'_, AppState>,
    name: String,
    description: Option<String>,
) -> AuraResult<KnowledgeBase> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(AuraError::Validation(
            "Knowledge base name cannot be empty.".to_string(),
        ));
    }
    let now = Utc::now().timestamp_millis();
    let kb = KnowledgeBase {
        id: Uuid::new_v4().to_string(),
        name: trimmed.to_string(),
        description: description.unwrap_or_default().trim().to_string(),
        document_count: 0,
        chunk_count: 0,
        created_at: now,
        updated_at: now,
    };
    state.db.create_knowledge_base(&kb)?;
    Ok(kb)
}

#[tauri::command]
pub fn update_knowledge_base(
    state: State<'_, AppState>,
    knowledge_base_id: String,
    name: String,
    description: String,
) -> AuraResult<()> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(AuraError::Validation(
            "Knowledge base name cannot be empty.".to_string(),
        ));
    }
    state
        .db
        .update_knowledge_base(&knowledge_base_id, trimmed, description.trim())
}

#[tauri::command]
pub fn delete_knowledge_base(
    state: State<'_, AppState>,
    knowledge_base_id: String,
) -> AuraResult<()> {
    let paths = state.db.delete_knowledge_base(&knowledge_base_id)?;
    for p in paths {
        let cand = PathBuf::from(&p);
        if let Ok(safe) = ensure_within_dir(&state.documents_dir, &cand) {
            let _ = std::fs::remove_file(safe);
        }
    }
    Ok(())
}

#[tauri::command]
pub fn list_documents(
    state: State<'_, AppState>,
    knowledge_base_id: String,
) -> AuraResult<Vec<DocumentRecord>> {
    state.db.list_documents(&knowledge_base_id)
}

#[tauri::command]
pub async fn import_documents(
    app: AppHandle,
    state: State<'_, AppState>,
    knowledge_base_id: String,
    file_paths: Vec<String>,
) -> AuraResult<Vec<DocumentRecord>> {
    if file_paths.is_empty() {
        return Ok(Vec::new());
    }

    let settings = state.db.get_settings()?;
    let mut created_docs = Vec::new();

    for raw_path in file_paths {
        let source = validate_existing_file(&raw_path)?;
        let ext = validate_extension(&source, ALLOWED_DOCUMENT_EXTENSIONS)?;
        let meta = std::fs::metadata(&source)?;
        let file_size = meta.len();

        if file_size > MAX_DOCUMENT_SIZE_BYTES {
            return Err(AuraError::Validation(format!(
                "File '{}' exceeds the 250 MB document size limit.",
                source.file_name().and_then(|n| n.to_str()).unwrap_or("document")
            )));
        }

        let docs_dir = state.documents_dir.join(&knowledge_base_id);
        let safe_name = sanitize_filename(
            source
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("document"),
        );
        let doc_id = Uuid::new_v4().to_string();
        let dest_path = docs_dir.join(format!("{}_{}", &doc_id[..8], safe_name));
        let source_clone = source.clone();
        let dest_clone = dest_path.clone();

        let content_hash = tokio::task::spawn_blocking(move || -> AuraResult<String> {
            std::fs::create_dir_all(&docs_dir)?;
            let free = fs2::available_space(&docs_dir).unwrap_or(u64::MAX);
            if free < file_size.saturating_add(32 * 1024 * 1024) {
                return Err(AuraError::InsufficientStorage(
                    "Insufficient disk space to store this document locally.".to_string(),
                ));
            }
            std::fs::copy(&source_clone, &dest_clone)?;
            let bytes = std::fs::read(&dest_clone)?;
            let mut hasher = Sha256::new();
            hasher.update(&bytes);
            Ok(hex::encode(hasher.finalize()))
        })
        .await
        .map_err(|e| AuraError::Io(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())))??;

        let doc = DocumentRecord {
            id: doc_id,
            knowledge_base_id: knowledge_base_id.clone(),
            filename: safe_name,
            file_type: ext,
            source_path: source.to_string_lossy().into_owned(),
            storage_path: dest_path.to_string_lossy().into_owned(),
            file_size,
            content_hash,
            status: "pending".to_string(),
            error_message: None,
            page_count: None,
            chunk_count: 0,
            embedding_model: embeddings::LOCAL_EMBED_MODEL_ID.to_string(),
            created_at: Utc::now().timestamp_millis(),
            indexed_at: None,
        };

        state.db.insert_document(&doc)?;
        created_docs.push(doc.clone());

        // Kick off non-blocking local indexing in background task
        let db = state.db.clone();
        let llama = state.llama.clone();
        let settings_clone = settings.clone();
        let app_clone = app.clone();
        tokio::spawn(async move {
            let _ = index_document(&db, &llama, &settings_clone, &doc, |progress| {
                let _ = app_clone.emit("rag:progress", progress);
            })
            .await;
        });
    }

    Ok(created_docs)
}

#[tauri::command]
pub async fn reindex_document(
    app: AppHandle,
    state: State<'_, AppState>,
    document_id: String,
) -> AuraResult<DocumentRecord> {
    let doc = state
        .db
        .get_document(&document_id)?
        .ok_or_else(|| AuraError::NotFound("Document not found.".to_string()))?;
    let settings = state.db.get_settings()?;

    state.db.delete_document_chunks(&document_id)?;

    let db = state.db.clone();
    let llama = state.llama.clone();
    let doc_clone = doc.clone();
    let app_clone = app.clone();
    tokio::spawn(async move {
        let _ = index_document(&db, &llama, &settings, &doc_clone, |progress| {
            let _ = app_clone.emit("rag:progress", progress);
        })
        .await;
    });

    Ok(doc)
}

#[tauri::command]
pub fn delete_document(state: State<'_, AppState>, document_id: String) -> AuraResult<()> {
    if let Some(storage_path) = state.db.delete_document(&document_id)? {
        let cand = PathBuf::from(&storage_path);
        if let Ok(safe) = ensure_within_dir(&state.documents_dir, &cand) {
            let _ = std::fs::remove_file(safe);
        }
    }
    Ok(())
}

#[tauri::command]
pub fn list_document_chunks(
    state: State<'_, AppState>,
    document_id: String,
) -> AuraResult<Vec<DocumentChunk>> {
    state.db.list_document_chunks(&document_id)
}

#[tauri::command]
pub async fn search_knowledge_base_cmd(
    state: State<'_, AppState>,
    knowledge_base_id: String,
    query: String,
    top_k: Option<usize>,
    min_score: Option<f32>,
) -> AuraResult<Vec<SearchResult>> {
    let settings = state.db.get_settings()?;
    search_knowledge_base(
        &state.db,
        &state.llama,
        &settings,
        &knowledge_base_id,
        &query,
        top_k,
        min_score,
    )
    .await
}
