use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub theme: String, // "dark" | "light" | "system"
    pub default_model_id: Option<String>,
    pub model_directories: Vec<String>,
    pub llama_server_path: Option<String>,
    pub system_prompt: String,
    pub temperature: f32,
    pub top_p: f32,
    pub max_tokens: u32,
    pub context_length: u32,
    pub gpu_layers: i32,
    pub chunk_size: usize,
    pub chunk_overlap: usize,
    pub rag_top_k: usize,
    pub rag_min_score: f32,
    pub embedding_model_id: Option<String>,
    pub onboarding_completed: bool,
    pub local_only_mode: bool,
    pub telemetry_enabled: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            default_model_id: None,
            model_directories: Vec::new(),
            llama_server_path: None,
            system_prompt: "You are Aura, a helpful local assistant. When provided with document excerpts, answer accurately using only the supported facts and cite sources like [1], [2].".to_string(),
            temperature: 0.7,
            top_p: 0.9,
            max_tokens: 1024,
            context_length: 4096,
            gpu_layers: 0,
            chunk_size: 900,
            chunk_overlap: 150,
            rag_top_k: 5,
            rag_min_score: 0.12,
            embedding_model_id: None,
            onboarding_completed: false,
            local_only_mode: true,
            telemetry_enabled: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemInfo {
    pub os: String,
    pub arch: String,
    pub total_memory_bytes: u64,
    pub available_memory_bytes: u64,
    pub cpu_cores: usize,
    pub disk_free_bytes: u64,
    pub data_dir: String,
    pub llama_server_detected: Option<String>,
    pub app_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ModelStatus {
    Stopped,
    Starting,
    Running,
    Unloading,
    Error,
}

impl ModelStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            ModelStatus::Stopped => "stopped",
            ModelStatus::Starting => "starting",
            ModelStatus::Running => "running",
            ModelStatus::Unloading => "unloading",
            ModelStatus::Error => "error",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "starting" => ModelStatus::Starting,
            "running" => ModelStatus::Running,
            "unloading" => ModelStatus::Unloading,
            "error" => ModelStatus::Error,
            _ => ModelStatus::Stopped,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelRecord {
    pub id: String,
    pub name: String,
    pub file_path: String,
    pub file_size: u64,
    pub architecture: String,
    pub quantization: String,
    pub context_length: u32,
    pub embedding_length: Option<u32>,
    pub parameter_count: Option<String>,
    pub estimated_ram_bytes: u64,
    pub status: ModelStatus,
    pub last_error: Option<String>,
    pub is_embedding: bool,
    pub copied_locally: bool,
    pub active_port: Option<u16>,
    pub created_at: i64,
    pub last_used_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    pub id: String,
    pub title: String,
    pub model_id: Option<String>,
    pub knowledge_base_id: Option<String>,
    pub system_prompt: Option<String>,
    pub message_count: usize,
    pub last_message_preview: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    pub id: String,
    pub message_id: Option<String>,
    pub filename: String,
    pub mime_type: String,
    pub file_size: u64,
    pub storage_path: String,
    pub extracted_text: Option<String>,
    pub is_image: bool,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Citation {
    pub index: usize,
    pub document_id: String,
    pub filename: String,
    pub knowledge_base_id: String,
    pub page: Option<u32>,
    pub section: Option<String>,
    pub chunk_index: usize,
    pub snippet: String,
    pub score: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub id: String,
    pub conversation_id: String,
    pub role: String, // "user" | "assistant" | "system"
    pub content: String,
    pub model_id: Option<String>,
    pub citations: Vec<Citation>,
    pub attachments: Vec<Attachment>,
    pub token_count: Option<u32>,
    pub generation_ms: Option<u64>,
    pub stopped: bool,
    pub error: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KnowledgeBase {
    pub id: String,
    pub name: String,
    pub description: String,
    pub document_count: usize,
    pub chunk_count: usize,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentRecord {
    pub id: String,
    pub knowledge_base_id: String,
    pub filename: String,
    pub file_type: String,
    pub source_path: String,
    pub storage_path: String,
    pub file_size: u64,
    pub content_hash: String,
    pub status: String, // "pending" | "indexing" | "indexed" | "error"
    pub error_message: Option<String>,
    pub page_count: Option<u32>,
    pub chunk_count: usize,
    pub embedding_model: String,
    pub created_at: i64,
    pub indexed_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentChunk {
    pub id: String,
    pub knowledge_base_id: String,
    pub document_id: String,
    pub filename: String,
    pub chunk_index: usize,
    pub content: String,
    pub page: Option<u32>,
    pub section: Option<String>,
    pub token_count: usize,
    pub embedding_model: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    pub chunk: DocumentChunk,
    pub score: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendMessageRequest {
    pub conversation_id: String,
    pub content: String,
    pub model_id: Option<String>,
    pub knowledge_base_id: Option<String>,
    pub attachment_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamEventPayload {
    pub conversation_id: String,
    pub message_id: String,
    pub delta: String,
    pub full_content: String,
    pub citations: Vec<Citation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamDonePayload {
    pub conversation_id: String,
    pub message_id: String,
    pub full_content: String,
    pub citations: Vec<Citation>,
    pub stopped: bool,
    pub error: Option<String>,
    pub token_count: Option<u32>,
    pub generation_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexingProgressPayload {
    pub document_id: String,
    pub knowledge_base_id: String,
    pub filename: String,
    pub stage: String, // "parsing" | "chunking" | "embedding" | "storing" | "done" | "error"
    pub progress: f32, // 0.0 ..= 1.0
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelStatusPayload {
    pub model_id: String,
    pub status: ModelStatus,
    pub port: Option<u16>,
    pub error: Option<String>,
}
