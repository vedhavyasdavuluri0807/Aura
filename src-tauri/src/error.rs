use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AuraError {
    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("Invalid path: {0}")]
    InvalidPath(String),

    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Invalid model file: {0}")]
    InvalidModel(String),

    #[error("Insufficient memory: {0}")]
    InsufficientMemory(String),

    #[error("Insufficient storage: {0}")]
    InsufficientStorage(String),

    #[error("Model runtime error: {0}")]
    ModelRuntime(String),

    #[error("Document parsing error: {0}")]
    DocumentParse(String),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Cancelled")]
    Cancelled,
}

impl Serialize for AuraError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

pub type AuraResult<T> = Result<T, AuraError>;
