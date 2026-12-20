use crate::db::Database;
use crate::llama::LlamaManager;
use std::path::PathBuf;
use std::sync::Arc;

pub struct AppState {
    pub db: Arc<Database>,
    pub llama: Arc<LlamaManager>,
    pub data_dir: PathBuf,
    pub models_dir: PathBuf,
    pub documents_dir: PathBuf,
    pub attachments_dir: PathBuf,
}
