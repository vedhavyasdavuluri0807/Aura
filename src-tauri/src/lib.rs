pub mod commands;
pub mod db;
pub mod error;
pub mod gguf;
pub mod vedh;
mod qwen;
pub mod models;
pub mod rag;
pub mod security;
pub mod state;

use db::Database;
use vedh::VedhManager;
use state::AppState;
use std::sync::Arc;
use tauri::{Manager, RunEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .expect("Failed to resolve Aura app data directory");

            let models_dir = data_dir.join("models");
            let documents_dir = data_dir.join("documents");
            let attachments_dir = data_dir.join("attachments");

            std::fs::create_dir_all(&data_dir)?;
            std::fs::create_dir_all(&models_dir)?;
            std::fs::create_dir_all(&documents_dir)?;
            std::fs::create_dir_all(&attachments_dir)?;

            let db_path = data_dir.join("aura.sqlite");
            let db = Arc::new(Database::open(&db_path).expect("Failed to initialize Aura SQLite database"));
            let vedh = Arc::new(VedhManager::new());

            app.manage(AppState {
                db,
                vedh,
                data_dir,
                models_dir,
                documents_dir,
                attachments_dir,
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // App & Settings
            commands::app::get_system_info,
            commands::app::get_settings,
            commands::app::update_settings,
            commands::app::get_cache_stats,
            commands::app::clear_embedding_cache,
            // Models
            commands::models::list_models,
            commands::models::import_model,
            commands::models::scan_model_directory,
            commands::models::start_model,
            commands::models::stop_model,
            commands::models::delete_model,
            // Chat & Conversations
            commands::chat::list_conversations,
            commands::chat::create_conversation,
            commands::chat::update_conversation,
            commands::chat::delete_conversation,
            commands::chat::list_messages,
            commands::chat::add_attachment,
            commands::chat::remove_attachment,
            commands::chat::send_message,
            commands::chat::regenerate_response,
            commands::chat::edit_and_resend,
            commands::chat::stop_generation,
            // RAG & Knowledge Bases
            commands::rag::list_knowledge_bases,
            commands::rag::create_knowledge_base,
            commands::rag::update_knowledge_base,
            commands::rag::delete_knowledge_base,
            commands::rag::list_documents,
            commands::rag::import_documents,
            commands::rag::reindex_document,
            commands::rag::delete_document,
            commands::rag::list_document_chunks,
            commands::rag::search_knowledge_base_cmd,
        ])
        .build(tauri::generate_context!())
        .expect("Failed to build Aura application");

    app.run(|app_handle, event| {
        if let RunEvent::ExitRequested { .. } | RunEvent::Exit = event {
            if let Some(state) = app_handle.try_state::<AppState>() {
                let vedh = state.vedh.clone();
                tauri::async_runtime::block_on(async move {
                    vedh.stop_all().await;
                });
            }
        }
    });
}
