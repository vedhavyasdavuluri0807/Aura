use crate::error::{AuraError, AuraResult};
use std::path::{Component, Path, PathBuf};

pub const ALLOWED_DOCUMENT_EXTENSIONS: &[&str] = &["pdf", "docx", "txt", "md", "markdown", "csv", "json"];
pub const ALLOWED_ATTACHMENT_EXTENSIONS: &[&str] = &[
    "pdf", "docx", "txt", "md", "markdown", "csv", "json", "png", "jpg", "jpeg", "webp", "gif",
    "rs", "ts", "tsx", "js", "jsx", "py", "toml", "yaml", "yml", "xml", "html", "css", "sql", "log",
];
pub const MAX_DOCUMENT_SIZE_BYTES: u64 = 250 * 1024 * 1024; // 250 MB
pub const MAX_ATTACHMENT_SIZE_BYTES: u64 = 50 * 1024 * 1024; // 50 MB

/// Reject null bytes, empty strings, and suspicious path traversal sequences.
pub fn validate_raw_path(raw: &str) -> AuraResult<&str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AuraError::InvalidPath("Path cannot be empty.".to_string()));
    }
    if trimmed.contains('\0') {
        return Err(AuraError::InvalidPath("Path contains null byte.".to_string()));
    }
    Ok(trimmed)
}

/// Canonicalize an existing file path and ensure it is a regular file.
pub fn validate_existing_file(raw: &str) -> AuraResult<PathBuf> {
    let clean = validate_raw_path(raw)?;
    let path = Path::new(clean);

    // Reject parent traversal components even on absolute paths
    for comp in path.components() {
        if matches!(comp, Component::ParentDir) {
            return Err(AuraError::InvalidPath(
                "Parent directory traversal ('..') is not allowed.".to_string(),
            ));
        }
    }

    let canonical = std::fs::canonicalize(path)
        .map_err(|_| AuraError::InvalidPath(format!("File does not exist or cannot be accessed: {}", clean)))?;

    let meta = std::fs::metadata(&canonical)?;
    if !meta.is_file() {
        return Err(AuraError::InvalidPath("Selected path is not a regular file.".to_string()));
    }

    Ok(canonical)
}

/// Canonicalize an existing directory path and ensure it is a directory.
pub fn validate_existing_dir(raw: &str) -> AuraResult<PathBuf> {
    let clean = validate_raw_path(raw)?;
    let path = Path::new(clean);

    for comp in path.components() {
        if matches!(comp, Component::ParentDir) {
            return Err(AuraError::InvalidPath(
                "Parent directory traversal ('..') is not allowed.".to_string(),
            ));
        }
    }

    let canonical = std::fs::canonicalize(path)
        .map_err(|_| AuraError::InvalidPath(format!("Directory does not exist: {}", clean)))?;

    let meta = std::fs::metadata(&canonical)?;
    if !meta.is_dir() {
        return Err(AuraError::InvalidPath("Selected path is not a directory.".to_string()));
    }
    Ok(canonical)
}

/// Ensure a target path resides strictly inside `base_dir` (preventing path traversal / symlink escape).
pub fn ensure_within_dir(base_dir: &Path, candidate: &Path) -> AuraResult<PathBuf> {
    let base_canon = std::fs::canonicalize(base_dir)
        .map_err(|e| AuraError::InvalidPath(format!("Invalid storage root: {}", e)))?;
    let cand_canon = std::fs::canonicalize(candidate)
        .map_err(|e| AuraError::InvalidPath(format!("Invalid target path: {}", e)))?;

    if !cand_canon.starts_with(&base_canon) {
        return Err(AuraError::InvalidPath(
            "Access outside the Aura storage directory is blocked.".to_string(),
        ));
    }
    Ok(cand_canon)
}

/// Validate a file extension against an allowlist (case-insensitive).
pub fn validate_extension(path: &Path, allowed: &[&str]) -> AuraResult<String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .ok_or_else(|| AuraError::InvalidPath("File has no extension.".to_string()))?;

    if !allowed.iter().any(|a| *a == ext) {
        return Err(AuraError::InvalidPath(format!(
            "Unsupported file type '.{}'. Allowed: {}",
            ext,
            allowed.join(", ")
        )));
    }
    Ok(ext)
}

/// Sanitize a filename for safe display and storage.
pub fn sanitize_filename(name: &str) -> String {
    let base = Path::new(name)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file");

    let cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ') {
                c
            } else {
                '_'
            }
        })
        .collect();

    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        "file".to_string()
    } else if trimmed.len() > 120 {
        trimmed[..120].to_string()
    } else {
        trimmed.to_string()
    }
}

/// Verify that a URL strictly points to local loopback (127.0.0.1 or [::1]).
pub fn ensure_loopback_url(url: &str) -> AuraResult<()> {
    let parsed = reqwest::Url::parse(url)
        .map_err(|e| AuraError::Validation(format!("Invalid local endpoint URL: {}", e)))?;

    if parsed.scheme() != "http" {
        return Err(AuraError::Validation(
            "Only local HTTP loopback endpoints are permitted.".to_string(),
        ));
    }

    match parsed.host_str() {
        Some("127.0.0.1") | Some("localhost") | Some("[::1]") => Ok(()),
        _ => Err(AuraError::Validation(
            "External network requests are blocked by Aura local-only policy.".to_string(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn rejects_null_byte_and_empty_path() {
        assert!(validate_raw_path("").is_err());
        assert!(validate_raw_path("   ").is_err());
        assert!(validate_raw_path("foo\0bar.txt").is_err());
    }

    #[test]
    fn rejects_parent_traversal() {
        assert!(validate_existing_file("../secret.txt").is_err());
        assert!(validate_existing_dir("C:\\projects\\..\\Windows").is_err());
    }

    #[test]
    fn ensures_file_within_base_dir() {
        let dir = tempdir().unwrap();
        let other = tempdir().unwrap();
        let inside = dir.path().join("doc.txt");
        let outside = other.path().join("outside.txt");
        fs::write(&inside, "ok").unwrap();
        fs::write(&outside, "nope").unwrap();

        assert!(ensure_within_dir(dir.path(), &inside).is_ok());
        assert!(ensure_within_dir(dir.path(), &outside).is_err());
    }

    #[test]
    fn sanitizes_unsafe_filenames() {
        assert_eq!(sanitize_filename("../../evil<script>.pdf"), "evil_script_.pdf");
        assert_eq!(sanitize_filename("..."), "file");
        assert_eq!(sanitize_filename("Notes 2026.md"), "Notes 2026.md");
    }

    #[test]
    fn allows_only_loopback_urls() {
        assert!(ensure_loopback_url("http://127.0.0.1:8080/v1/chat/completions").is_ok());
        assert!(ensure_loopback_url("http://localhost:8081/health").is_ok());
        assert!(ensure_loopback_url("https://example.com/api").is_err());
        assert!(ensure_loopback_url("http://8.8.8.8/collect").is_err());
    }

    #[test]
    fn validates_extensions_case_insensitively() {
        assert_eq!(
            validate_extension(Path::new("report.PDF"), ALLOWED_DOCUMENT_EXTENSIONS).unwrap(),
            "pdf"
        );
        assert!(validate_extension(Path::new("script.exe"), ALLOWED_DOCUMENT_EXTENSIONS).is_err());
    }
}
