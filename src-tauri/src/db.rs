use crate::error::AuraResult;
use crate::models::{
    AppSettings, Attachment, ChatMessage, Citation, Conversation, DocumentChunk, DocumentRecord,
    KnowledgeBase, ModelRecord, ModelStatus,
};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;
use std::sync::Mutex;

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open(path: &Path) -> AuraResult<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON; PRAGMA synchronous = NORMAL;")?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.migrate()?;
        db.reset_transient_states()?;
        Ok(db)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> AuraResult<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&self) -> AuraResult<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS models (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                file_path TEXT NOT NULL UNIQUE,
                file_size INTEGER NOT NULL,
                architecture TEXT NOT NULL,
                quantization TEXT NOT NULL,
                context_length INTEGER NOT NULL,
                embedding_length INTEGER,
                parameter_count TEXT,
                estimated_ram_bytes INTEGER NOT NULL,
                status TEXT NOT NULL DEFAULT 'stopped',
                last_error TEXT,
                is_embedding INTEGER NOT NULL DEFAULT 0,
                copied_locally INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL,
                last_used_at INTEGER
            );

            CREATE TABLE IF NOT EXISTS knowledge_bases (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS conversations (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                model_id TEXT,
                knowledge_base_id TEXT,
                system_prompt TEXT,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS messages (
                id TEXT PRIMARY KEY,
                conversation_id TEXT NOT NULL,
                role TEXT NOT NULL,
                content TEXT NOT NULL,
                model_id TEXT,
                citations_json TEXT NOT NULL DEFAULT '[]',
                token_count INTEGER,
                generation_ms INTEGER,
                stopped INTEGER NOT NULL DEFAULT 0,
                error TEXT,
                created_at INTEGER NOT NULL,
                FOREIGN KEY (conversation_id) REFERENCES conversations(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS attachments (
                id TEXT PRIMARY KEY,
                message_id TEXT,
                filename TEXT NOT NULL,
                mime_type TEXT NOT NULL,
                file_size INTEGER NOT NULL,
                storage_path TEXT NOT NULL,
                extracted_text TEXT,
                is_image INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL,
                FOREIGN KEY (message_id) REFERENCES messages(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS documents (
                id TEXT PRIMARY KEY,
                knowledge_base_id TEXT NOT NULL,
                filename TEXT NOT NULL,
                file_type TEXT NOT NULL,
                source_path TEXT NOT NULL,
                storage_path TEXT NOT NULL,
                file_size INTEGER NOT NULL,
                content_hash TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'pending',
                error_message TEXT,
                page_count INTEGER,
                chunk_count INTEGER NOT NULL DEFAULT 0,
                embedding_model TEXT NOT NULL DEFAULT 'aura-local-embed-v1',
                created_at INTEGER NOT NULL,
                indexed_at INTEGER,
                FOREIGN KEY (knowledge_base_id) REFERENCES knowledge_bases(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS document_chunks (
                id TEXT PRIMARY KEY,
                knowledge_base_id TEXT NOT NULL,
                document_id TEXT NOT NULL,
                chunk_index INTEGER NOT NULL,
                content TEXT NOT NULL,
                page INTEGER,
                section TEXT,
                token_count INTEGER NOT NULL,
                text_hash TEXT NOT NULL,
                vector BLOB NOT NULL,
                embedding_model TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                FOREIGN KEY (knowledge_base_id) REFERENCES knowledge_bases(id) ON DELETE CASCADE,
                FOREIGN KEY (document_id) REFERENCES documents(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS embedding_cache (
                text_hash TEXT NOT NULL,
                embedding_model TEXT NOT NULL,
                dims INTEGER NOT NULL,
                vector BLOB NOT NULL,
                created_at INTEGER NOT NULL,
                PRIMARY KEY (text_hash, embedding_model)
            );

            CREATE INDEX IF NOT EXISTS idx_messages_conv ON messages(conversation_id, created_at);
            CREATE INDEX IF NOT EXISTS idx_attachments_msg ON attachments(message_id);
            CREATE INDEX IF NOT EXISTS idx_documents_kb ON documents(knowledge_base_id);
            CREATE INDEX IF NOT EXISTS idx_chunks_kb ON document_chunks(knowledge_base_id);
            CREATE INDEX IF NOT EXISTS idx_chunks_doc ON document_chunks(document_id);
            "#,
        )?;
        Ok(())
    }

    fn reset_transient_states(&self) -> AuraResult<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE models SET status = 'stopped' WHERE status IN ('starting', 'running', 'unloading')",
            [],
        )?;
        conn.execute(
            "UPDATE documents SET status = 'error', error_message = 'Indexing interrupted when Aura closed. Click Re-index to resume.' WHERE status = 'indexing'",
            [],
        )?;
        Ok(())
    }

    // ─── Settings ────────────────────────────────────────────────────────────────

    pub fn get_settings(&self) -> AuraResult<AppSettings> {
        let conn = self.conn.lock().unwrap();
        let val: Option<String> = conn
            .query_row("SELECT value FROM settings WHERE key = 'app_settings'", [], |row| {
                row.get(0)
            })
            .optional()?;
        match val {
            Some(json) => {
                let mut settings: AppSettings = serde_json::from_str(&json).unwrap_or_default();
                // Enforce privacy invariants regardless of persisted JSON
                settings.telemetry_enabled = false;
                Ok(settings)
            }
            None => Ok(AppSettings::default()),
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> AuraResult<AppSettings> {
        let mut sanitized = settings.clone();
        sanitized.telemetry_enabled = false;
        sanitized.chunk_size = sanitized.chunk_size.clamp(200, 4000);
        sanitized.chunk_overlap = sanitized.chunk_overlap.min(sanitized.chunk_size / 2);
        sanitized.rag_top_k = sanitized.rag_top_k.clamp(1, 20);
        sanitized.rag_min_score = sanitized.rag_min_score.clamp(0.0, 1.0);
        sanitized.temperature = sanitized.temperature.clamp(0.0, 2.0);
        sanitized.top_p = sanitized.top_p.clamp(0.05, 1.0);
        sanitized.max_tokens = sanitized.max_tokens.clamp(64, 16384);
        sanitized.context_length = sanitized.context_length.clamp(512, 131072);

        let json = serde_json::to_string(&sanitized)?;
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO settings (key, value) VALUES ('app_settings', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![json],
        )?;
        Ok(sanitized)
    }

    // ─── Models ──────────────────────────────────────────────────────────────────

    pub fn upsert_model(&self, model: &ModelRecord) -> AuraResult<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO models (
                id, name, file_path, file_size, architecture, quantization, context_length,
                embedding_length, parameter_count, estimated_ram_bytes, status, last_error,
                is_embedding, copied_locally, created_at, last_used_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)
            ON CONFLICT(file_path) DO UPDATE SET
                name = excluded.name,
                file_size = excluded.file_size,
                architecture = excluded.architecture,
                quantization = excluded.quantization,
                context_length = excluded.context_length,
                embedding_length = excluded.embedding_length,
                parameter_count = excluded.parameter_count,
                estimated_ram_bytes = excluded.estimated_ram_bytes,
                is_embedding = excluded.is_embedding",
            params![
                model.id,
                model.name,
                model.file_path,
                model.file_size as i64,
                model.architecture,
                model.quantization,
                model.context_length as i64,
                model.embedding_length.map(|v| v as i64),
                model.parameter_count,
                model.estimated_ram_bytes as i64,
                model.status.as_str(),
                model.last_error,
                if model.is_embedding { 1 } else { 0 },
                if model.copied_locally { 1 } else { 0 },
                model.created_at,
                model.last_used_at,
            ],
        )?;
        Ok(())
    }

    pub fn list_models(&self) -> AuraResult<Vec<ModelRecord>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, name, file_path, file_size, architecture, quantization, context_length,
                    embedding_length, parameter_count, estimated_ram_bytes, status, last_error,
                    is_embedding, copied_locally, created_at, last_used_at
             FROM models ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(ModelRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                file_path: row.get(2)?,
                file_size: row.get::<_, i64>(3)? as u64,
                architecture: row.get(4)?,
                quantization: row.get(5)?,
                context_length: row.get::<_, i64>(6)? as u32,
                embedding_length: row.get::<_, Option<i64>>(7)?.map(|v| v as u32),
                parameter_count: row.get(8)?,
                estimated_ram_bytes: row.get::<_, i64>(9)? as u64,
                status: ModelStatus::from_db(&row.get::<_, String>(10)?),
                last_error: row.get(11)?,
                is_embedding: row.get::<_, i64>(12)? != 0,
                copied_locally: row.get::<_, i64>(13)? != 0,
                active_port: None,
                created_at: row.get(14)?,
                last_used_at: row.get(15)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_model(&self, id: &str) -> AuraResult<Option<ModelRecord>> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT id, name, file_path, file_size, architecture, quantization, context_length,
                    embedding_length, parameter_count, estimated_ram_bytes, status, last_error,
                    is_embedding, copied_locally, created_at, last_used_at
             FROM models WHERE id = ?1",
            params![id],
            |row| {
                Ok(ModelRecord {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    file_path: row.get(2)?,
                    file_size: row.get::<_, i64>(3)? as u64,
                    architecture: row.get(4)?,
                    quantization: row.get(5)?,
                    context_length: row.get::<_, i64>(6)? as u32,
                    embedding_length: row.get::<_, Option<i64>>(7)?.map(|v| v as u32),
                    parameter_count: row.get(8)?,
                    estimated_ram_bytes: row.get::<_, i64>(9)? as u64,
                    status: ModelStatus::from_db(&row.get::<_, String>(10)?),
                    last_error: row.get(11)?,
                    is_embedding: row.get::<_, i64>(12)? != 0,
                    copied_locally: row.get::<_, i64>(13)? != 0,
                    active_port: None,
                    created_at: row.get(14)?,
                    last_used_at: row.get(15)?,
                })
            },
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn set_model_status(
        &self,
        id: &str,
        status: ModelStatus,
        last_error: Option<&str>,
    ) -> AuraResult<()> {
        let conn = self.conn.lock().unwrap();
        let now = Utc::now().timestamp_millis();
        if status == ModelStatus::Running {
            conn.execute(
                "UPDATE models SET status = ?1, last_error = ?2, last_used_at = ?3 WHERE id = ?4",
                params![status.as_str(), last_error, now, id],
            )?;
        } else {
            conn.execute(
                "UPDATE models SET status = ?1, last_error = ?2 WHERE id = ?3",
                params![status.as_str(), last_error, id],
            )?;
        }
        Ok(())
    }

    pub fn delete_model(&self, id: &str) -> AuraResult<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM models WHERE id = ?1", params![id])?;
        Ok(())
    }

    // ─── Conversations ───────────────────────────────────────────────────────────

    pub fn create_conversation(&self, conv: &Conversation) -> AuraResult<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO conversations (id, title, model_id, knowledge_base_id, system_prompt, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                conv.id,
                conv.title,
                conv.model_id,
                conv.knowledge_base_id,
                conv.system_prompt,
                conv.created_at,
                conv.updated_at,
            ],
        )?;
        Ok(())
    }

    pub fn list_conversations(&self, search: Option<&str>) -> AuraResult<Vec<Conversation>> {
        let conn = self.conn.lock().unwrap();
        let sql = r#"
            SELECT c.id, c.title, c.model_id, c.knowledge_base_id, c.system_prompt,
                   c.created_at, c.updated_at,
                   (SELECT COUNT(*) FROM messages m WHERE m.conversation_id = c.id) AS msg_count,
                   (SELECT substr(m.content, 1, 140) FROM messages m WHERE m.conversation_id = c.id ORDER BY m.created_at DESC LIMIT 1) AS preview
            FROM conversations c
            WHERE (?1 IS NULL OR c.title LIKE ?2 OR EXISTS (
                SELECT 1 FROM messages m WHERE m.conversation_id = c.id AND m.content LIKE ?2
            ))
            ORDER BY c.updated_at DESC
        "#;
        let query_str = search.map(|s| s.trim()).filter(|s| !s.is_empty());
        let like = query_str.map(|s| format!("%{}%", s));
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt.query_map(params![query_str, like], |row| {
            Ok(Conversation {
                id: row.get(0)?,
                title: row.get(1)?,
                model_id: row.get(2)?,
                knowledge_base_id: row.get(3)?,
                system_prompt: row.get(4)?,
                created_at: row.get(5)?,
                updated_at: row.get(6)?,
                message_count: row.get::<_, i64>(7)? as usize,
                last_message_preview: row.get(8)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_conversation(&self, id: &str) -> AuraResult<Option<Conversation>> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            r#"
            SELECT c.id, c.title, c.model_id, c.knowledge_base_id, c.system_prompt,
                   c.created_at, c.updated_at,
                   (SELECT COUNT(*) FROM messages m WHERE m.conversation_id = c.id),
                   (SELECT substr(m.content, 1, 140) FROM messages m WHERE m.conversation_id = c.id ORDER BY m.created_at DESC LIMIT 1)
            FROM conversations c WHERE c.id = ?1
            "#,
            params![id],
            |row| {
                Ok(Conversation {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    model_id: row.get(2)?,
                    knowledge_base_id: row.get(3)?,
                    system_prompt: row.get(4)?,
                    created_at: row.get(5)?,
                    updated_at: row.get(6)?,
                    message_count: row.get::<_, i64>(7)? as usize,
                    last_message_preview: row.get(8)?,
                })
            },
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn update_conversation(
        &self,
        id: &str,
        title: Option<&str>,
        model_id: Option<Option<&str>>,
        knowledge_base_id: Option<Option<&str>>,
        system_prompt: Option<Option<&str>>,
    ) -> AuraResult<()> {
        let conn = self.conn.lock().unwrap();
        let now = Utc::now().timestamp_millis();
        if let Some(t) = title {
            conn.execute(
                "UPDATE conversations SET title = ?1, updated_at = ?2 WHERE id = ?3",
                params![t, now, id],
            )?;
        }
        if let Some(m) = model_id {
            conn.execute(
                "UPDATE conversations SET model_id = ?1, updated_at = ?2 WHERE id = ?3",
                params![m, now, id],
            )?;
        }
        if let Some(kb) = knowledge_base_id {
            conn.execute(
                "UPDATE conversations SET knowledge_base_id = ?1, updated_at = ?2 WHERE id = ?3",
                params![kb, now, id],
            )?;
        }
        if let Some(sp) = system_prompt {
            conn.execute(
                "UPDATE conversations SET system_prompt = ?1, updated_at = ?2 WHERE id = ?3",
                params![sp, now, id],
            )?;
        }
        Ok(())
    }

    pub fn touch_conversation(&self, id: &str) -> AuraResult<()> {
        let conn = self.conn.lock().unwrap();
        let now = Utc::now().timestamp_millis();
        conn.execute(
            "UPDATE conversations SET updated_at = ?1 WHERE id = ?2",
            params![now, id],
        )?;
        Ok(())
    }

    pub fn delete_conversation(&self, id: &str) -> AuraResult<Vec<String>> {
        let conn = self.conn.lock().unwrap();
        // Collect attachment storage paths to clean up files on disk
        let mut stmt = conn.prepare(
            "SELECT a.storage_path FROM attachments a
             INNER JOIN messages m ON a.message_id = m.id
             WHERE m.conversation_id = ?1",
        )?;
        let paths: Vec<String> = stmt
            .query_map(params![id], |r| r.get(0))?
            .filter_map(|r| r.ok())
            .collect();
        drop(stmt);

        conn.execute("DELETE FROM conversations WHERE id = ?1", params![id])?;
        Ok(paths)
    }

    // ─── Messages & Attachments ──────────────────────────────────────────────────

    pub fn insert_message(&self, msg: &ChatMessage) -> AuraResult<()> {
        let conn = self.conn.lock().unwrap();
        let citations_json = serde_json::to_string(&msg.citations)?;
        conn.execute(
            "INSERT INTO messages (id, conversation_id, role, content, model_id, citations_json, token_count, generation_ms, stopped, error, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                msg.id,
                msg.conversation_id,
                msg.role,
                msg.content,
                msg.model_id,
                citations_json,
                msg.token_count.map(|v| v as i64),
                msg.generation_ms.map(|v| v as i64),
                if msg.stopped { 1 } else { 0 },
                msg.error,
                msg.created_at,
            ],
        )?;
        conn.execute(
            "UPDATE conversations SET updated_at = ?1 WHERE id = ?2",
            params![msg.created_at, msg.conversation_id],
        )?;
        Ok(())
    }

    pub fn update_message_completion(
        &self,
        id: &str,
        content: &str,
        citations: &[Citation],
        token_count: Option<u32>,
        generation_ms: Option<u64>,
        stopped: bool,
        error: Option<&str>,
    ) -> AuraResult<()> {
        let conn = self.conn.lock().unwrap();
        let citations_json = serde_json::to_string(citations)?;
        conn.execute(
            "UPDATE messages SET content = ?1, citations_json = ?2, token_count = ?3, generation_ms = ?4, stopped = ?5, error = ?6 WHERE id = ?7",
            params![
                content,
                citations_json,
                token_count.map(|v| v as i64),
                generation_ms.map(|v| v as i64),
                if stopped { 1 } else { 0 },
                error,
                id,
            ],
        )?;
        Ok(())
    }

    pub fn list_messages(&self, conversation_id: &str) -> AuraResult<Vec<ChatMessage>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, conversation_id, role, content, model_id, citations_json, token_count, generation_ms, stopped, error, created_at
             FROM messages WHERE conversation_id = ?1 ORDER BY created_at ASC, rowid ASC",
        )?;
        let rows = stmt.query_map(params![conversation_id], |row| {
            let citations_str: String = row.get(5)?;
            let citations: Vec<Citation> = serde_json::from_str(&citations_str).unwrap_or_default();
            Ok(ChatMessage {
                id: row.get(0)?,
                conversation_id: row.get(1)?,
                role: row.get(2)?,
                content: row.get(3)?,
                model_id: row.get(4)?,
                citations,
                attachments: Vec::new(),
                token_count: row.get::<_, Option<i64>>(6)?.map(|v| v as u32),
                generation_ms: row.get::<_, Option<i64>>(7)?.map(|v| v as u64),
                stopped: row.get::<_, i64>(8)? != 0,
                error: row.get(9)?,
                created_at: row.get(10)?,
            })
        })?;
        let mut messages = Vec::new();
        for r in rows {
            messages.push(r?);
        }
        drop(stmt);

        for msg in &mut messages {
            let mut att_stmt = conn.prepare(
                "SELECT id, message_id, filename, mime_type, file_size, storage_path, extracted_text, is_image, created_at
                 FROM attachments WHERE message_id = ?1 ORDER BY created_at ASC",
            )?;
            let att_rows = att_stmt.query_map(params![msg.id], |row| {
                Ok(Attachment {
                    id: row.get(0)?,
                    message_id: row.get(1)?,
                    filename: row.get(2)?,
                    mime_type: row.get(3)?,
                    file_size: row.get::<_, i64>(4)? as u64,
                    storage_path: row.get(5)?,
                    extracted_text: row.get(6)?,
                    is_image: row.get::<_, i64>(7)? != 0,
                    created_at: row.get(8)?,
                })
            })?;
            for a in att_rows {
                msg.attachments.push(a?);
            }
        }
        Ok(messages)
    }

    pub fn delete_messages_from(&self, conversation_id: &str, message_id: &str) -> AuraResult<()> {
        let conn = self.conn.lock().unwrap();
        let rowid: Option<i64> = conn
            .query_row(
                "SELECT rowid FROM messages WHERE id = ?1 AND conversation_id = ?2",
                params![message_id, conversation_id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(rid) = rowid {
            conn.execute(
                "DELETE FROM messages WHERE conversation_id = ?1 AND rowid >= ?2",
                params![conversation_id, rid],
            )?;
        }
        Ok(())
    }

    pub fn delete_messages_after(&self, conversation_id: &str, message_id: &str) -> AuraResult<()> {
        let conn = self.conn.lock().unwrap();
        let rowid: Option<i64> = conn
            .query_row(
                "SELECT rowid FROM messages WHERE id = ?1 AND conversation_id = ?2",
                params![message_id, conversation_id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(rid) = rowid {
            conn.execute(
                "DELETE FROM messages WHERE conversation_id = ?1 AND rowid > ?2",
                params![conversation_id, rid],
            )?;
        }
        Ok(())
    }

    pub fn insert_attachment(&self, att: &Attachment) -> AuraResult<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO attachments (id, message_id, filename, mime_type, file_size, storage_path, extracted_text, is_image, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                att.id,
                att.message_id,
                att.filename,
                att.mime_type,
                att.file_size as i64,
                att.storage_path,
                att.extracted_text,
                if att.is_image { 1 } else { 0 },
                att.created_at,
            ],
        )?;
        Ok(())
    }

    pub fn link_attachments_to_message(&self, message_id: &str, attachment_ids: &[String]) -> AuraResult<Vec<Attachment>> {
        let conn = self.conn.lock().unwrap();
        let mut linked = Vec::new();
        for att_id in attachment_ids {
            conn.execute(
                "UPDATE attachments SET message_id = ?1 WHERE id = ?2",
                params![message_id, att_id],
            )?;
            let att: Option<Attachment> = conn
                .query_row(
                    "SELECT id, message_id, filename, mime_type, file_size, storage_path, extracted_text, is_image, created_at
                     FROM attachments WHERE id = ?1",
                    params![att_id],
                    |row| {
                        Ok(Attachment {
                            id: row.get(0)?,
                            message_id: row.get(1)?,
                            filename: row.get(2)?,
                            mime_type: row.get(3)?,
                            file_size: row.get::<_, i64>(4)? as u64,
                            storage_path: row.get(5)?,
                            extracted_text: row.get(6)?,
                            is_image: row.get::<_, i64>(7)? != 0,
                            created_at: row.get(8)?,
                        })
                    },
                )
                .optional()?;
            if let Some(a) = att {
                linked.push(a);
            }
        }
        Ok(linked)
    }

    pub fn get_attachment(&self, id: &str) -> AuraResult<Option<Attachment>> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT id, message_id, filename, mime_type, file_size, storage_path, extracted_text, is_image, created_at
             FROM attachments WHERE id = ?1",
            params![id],
            |row| {
                Ok(Attachment {
                    id: row.get(0)?,
                    message_id: row.get(1)?,
                    filename: row.get(2)?,
                    mime_type: row.get(3)?,
                    file_size: row.get::<_, i64>(4)? as u64,
                    storage_path: row.get(5)?,
                    extracted_text: row.get(6)?,
                    is_image: row.get::<_, i64>(7)? != 0,
                    created_at: row.get(8)?,
                })
            },
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn delete_attachment(&self, id: &str) -> AuraResult<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM attachments WHERE id = ?1", params![id])?;
        Ok(())
    }

    // ─── Knowledge Bases ─────────────────────────────────────────────────────────

    pub fn create_knowledge_base(&self, kb: &KnowledgeBase) -> AuraResult<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO knowledge_bases (id, name, description, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![kb.id, kb.name, kb.description, kb.created_at, kb.updated_at],
        )?;
        Ok(())
    }

    pub fn list_knowledge_bases(&self) -> AuraResult<Vec<KnowledgeBase>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            r#"
            SELECT kb.id, kb.name, kb.description, kb.created_at, kb.updated_at,
                   (SELECT COUNT(*) FROM documents d WHERE d.knowledge_base_id = kb.id) AS doc_count,
                   (SELECT COUNT(*) FROM document_chunks c WHERE c.knowledge_base_id = kb.id) AS chunk_count
            FROM knowledge_bases kb
            ORDER BY kb.updated_at DESC
            "#,
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(KnowledgeBase {
                id: row.get(0)?,
                name: row.get(1)?,
                description: row.get(2)?,
                created_at: row.get(3)?,
                updated_at: row.get(4)?,
                document_count: row.get::<_, i64>(5)? as usize,
                chunk_count: row.get::<_, i64>(6)? as usize,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn update_knowledge_base(&self, id: &str, name: &str, description: &str) -> AuraResult<()> {
        let conn = self.conn.lock().unwrap();
        let now = Utc::now().timestamp_millis();
        conn.execute(
            "UPDATE knowledge_bases SET name = ?1, description = ?2, updated_at = ?3 WHERE id = ?4",
            params![name, description, now, id],
        )?;
        Ok(())
    }

    pub fn delete_knowledge_base(&self, id: &str) -> AuraResult<Vec<String>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT storage_path FROM documents WHERE knowledge_base_id = ?1",
        )?;
        let paths: Vec<String> = stmt
            .query_map(params![id], |r| r.get(0))?
            .filter_map(|r| r.ok())
            .collect();
        drop(stmt);

        conn.execute("DELETE FROM knowledge_bases WHERE id = ?1", params![id])?;
        Ok(paths)
    }

    // ─── Documents & Chunks ──────────────────────────────────────────────────────

    pub fn insert_document(&self, doc: &DocumentRecord) -> AuraResult<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO documents (
                id, knowledge_base_id, filename, file_type, source_path, storage_path,
                file_size, content_hash, status, error_message, page_count, chunk_count,
                embedding_model, created_at, indexed_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                doc.id,
                doc.knowledge_base_id,
                doc.filename,
                doc.file_type,
                doc.source_path,
                doc.storage_path,
                doc.file_size as i64,
                doc.content_hash,
                doc.status,
                doc.error_message,
                doc.page_count.map(|v| v as i64),
                doc.chunk_count as i64,
                doc.embedding_model,
                doc.created_at,
                doc.indexed_at,
            ],
        )?;
        conn.execute(
            "UPDATE knowledge_bases SET updated_at = ?1 WHERE id = ?2",
            params![doc.created_at, doc.knowledge_base_id],
        )?;
        Ok(())
    }

    pub fn get_document(&self, id: &str) -> AuraResult<Option<DocumentRecord>> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT id, knowledge_base_id, filename, file_type, source_path, storage_path,
                    file_size, content_hash, status, error_message, page_count, chunk_count,
                    embedding_model, created_at, indexed_at
             FROM documents WHERE id = ?1",
            params![id],
            |row| {
                Ok(DocumentRecord {
                    id: row.get(0)?,
                    knowledge_base_id: row.get(1)?,
                    filename: row.get(2)?,
                    file_type: row.get(3)?,
                    source_path: row.get(4)?,
                    storage_path: row.get(5)?,
                    file_size: row.get::<_, i64>(6)? as u64,
                    content_hash: row.get(7)?,
                    status: row.get(8)?,
                    error_message: row.get(9)?,
                    page_count: row.get::<_, Option<i64>>(10)?.map(|v| v as u32),
                    chunk_count: row.get::<_, i64>(11)? as usize,
                    embedding_model: row.get(12)?,
                    created_at: row.get(13)?,
                    indexed_at: row.get(14)?,
                })
            },
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn list_documents(&self, knowledge_base_id: &str) -> AuraResult<Vec<DocumentRecord>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, knowledge_base_id, filename, file_type, source_path, storage_path,
                    file_size, content_hash, status, error_message, page_count, chunk_count,
                    embedding_model, created_at, indexed_at
             FROM documents WHERE knowledge_base_id = ?1 ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map(params![knowledge_base_id], |row| {
            Ok(DocumentRecord {
                id: row.get(0)?,
                knowledge_base_id: row.get(1)?,
                filename: row.get(2)?,
                file_type: row.get(3)?,
                source_path: row.get(4)?,
                storage_path: row.get(5)?,
                file_size: row.get::<_, i64>(6)? as u64,
                content_hash: row.get(7)?,
                status: row.get(8)?,
                error_message: row.get(9)?,
                page_count: row.get::<_, Option<i64>>(10)?.map(|v| v as u32),
                chunk_count: row.get::<_, i64>(11)? as usize,
                embedding_model: row.get(12)?,
                created_at: row.get(13)?,
                indexed_at: row.get(14)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn update_document_status(
        &self,
        id: &str,
        status: &str,
        error_message: Option<&str>,
        page_count: Option<u32>,
        chunk_count: usize,
        embedding_model: &str,
    ) -> AuraResult<()> {
        let conn = self.conn.lock().unwrap();
        let indexed_at = if status == "indexed" {
            Some(Utc::now().timestamp_millis())
        } else {
            None
        };
        conn.execute(
            "UPDATE documents SET status = ?1, error_message = ?2, page_count = ?3, chunk_count = ?4, embedding_model = ?5, indexed_at = COALESCE(?6, indexed_at) WHERE id = ?7",
            params![
                status,
                error_message,
                page_count.map(|v| v as i64),
                chunk_count as i64,
                embedding_model,
                indexed_at,
                id,
            ],
        )?;
        Ok(())
    }

    pub fn replace_document_chunks(
        &self,
        document_id: &str,
        chunks: &[(DocumentChunk, String, Vec<u8>)], // (chunk, text_hash, vector_bytes)
    ) -> AuraResult<()> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM document_chunks WHERE document_id = ?1",
            params![document_id],
        )?;
        let now = Utc::now().timestamp_millis();
        {
            let mut stmt = tx.prepare(
                "INSERT INTO document_chunks (
                    id, knowledge_base_id, document_id, chunk_index, content, page, section,
                    token_count, text_hash, vector, embedding_model, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            )?;
            for (chunk, text_hash, vec_bytes) in chunks {
                stmt.execute(params![
                    chunk.id,
                    chunk.knowledge_base_id,
                    chunk.document_id,
                    chunk.chunk_index as i64,
                    chunk.content,
                    chunk.page.map(|v| v as i64),
                    chunk.section,
                    chunk.token_count as i64,
                    text_hash,
                    vec_bytes,
                    chunk.embedding_model,
                    now,
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn delete_document_chunks(&self, document_id: &str) -> AuraResult<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM document_chunks WHERE document_id = ?1",
            params![document_id],
        )?;
        Ok(())
    }

    pub fn delete_document(&self, document_id: &str) -> AuraResult<Option<String>> {
        let conn = self.conn.lock().unwrap();
        let storage_path: Option<String> = conn
            .query_row(
                "SELECT storage_path FROM documents WHERE id = ?1",
                params![document_id],
                |r| r.get(0),
            )
            .optional()?;
        conn.execute("DELETE FROM documents WHERE id = ?1", params![document_id])?;
        Ok(storage_path)
    }

    pub fn list_document_chunks(&self, document_id: &str) -> AuraResult<Vec<DocumentChunk>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT c.id, c.knowledge_base_id, c.document_id, d.filename, c.chunk_index,
                    c.content, c.page, c.section, c.token_count, c.embedding_model
             FROM document_chunks c
             INNER JOIN documents d ON d.id = c.document_id
             WHERE c.document_id = ?1
             ORDER BY c.chunk_index ASC",
        )?;
        let rows = stmt.query_map(params![document_id], |row| {
            Ok(DocumentChunk {
                id: row.get(0)?,
                knowledge_base_id: row.get(1)?,
                document_id: row.get(2)?,
                filename: row.get(3)?,
                chunk_index: row.get::<_, i64>(4)? as usize,
                content: row.get(5)?,
                page: row.get::<_, Option<i64>>(6)?.map(|v| v as u32),
                section: row.get(7)?,
                token_count: row.get::<_, i64>(8)? as usize,
                embedding_model: row.get(9)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn load_kb_vectors(&self, knowledge_base_id: &str) -> AuraResult<Vec<(DocumentChunk, Vec<u8>)>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT c.id, c.knowledge_base_id, c.document_id, d.filename, c.chunk_index,
                    c.content, c.page, c.section, c.token_count, c.embedding_model, c.vector
             FROM document_chunks c
             INNER JOIN documents d ON d.id = c.document_id
             WHERE c.knowledge_base_id = ?1 AND d.status = 'indexed'",
        )?;
        let rows = stmt.query_map(params![knowledge_base_id], |row| {
            let chunk = DocumentChunk {
                id: row.get(0)?,
                knowledge_base_id: row.get(1)?,
                document_id: row.get(2)?,
                filename: row.get(3)?,
                chunk_index: row.get::<_, i64>(4)? as usize,
                content: row.get(5)?,
                page: row.get::<_, Option<i64>>(6)?.map(|v| v as u32),
                section: row.get(7)?,
                token_count: row.get::<_, i64>(8)? as usize,
                embedding_model: row.get(9)?,
            };
            let vec_bytes: Vec<u8> = row.get(10)?;
            Ok((chunk, vec_bytes))
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    // ─── Embedding Cache ─────────────────────────────────────────────────────────

    pub fn get_cached_embedding(
        &self,
        text_hash: &str,
        embedding_model: &str,
    ) -> AuraResult<Option<Vec<u8>>> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT vector FROM embedding_cache WHERE text_hash = ?1 AND embedding_model = ?2",
            params![text_hash, embedding_model],
            |r| r.get(0),
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn put_cached_embedding(
        &self,
        text_hash: &str,
        embedding_model: &str,
        dims: usize,
        vector_bytes: &[u8],
    ) -> AuraResult<()> {
        let conn = self.conn.lock().unwrap();
        let now = Utc::now().timestamp_millis();
        conn.execute(
            "INSERT INTO embedding_cache (text_hash, embedding_model, dims, vector, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(text_hash, embedding_model) DO NOTHING",
            params![text_hash, embedding_model, dims as i64, vector_bytes, now],
        )?;
        Ok(())
    }

    pub fn count_cached_embeddings(&self) -> AuraResult<usize> {
        let conn = self.conn.lock().unwrap();
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM embedding_cache", [], |r| r.get(0))?;
        Ok(count as usize)
    }

    pub fn clear_embedding_cache(&self) -> AuraResult<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM embedding_cache", [])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_persist_and_enforce_telemetry_disabled() {
        let db = Database::open_in_memory().unwrap();
        let mut s = AppSettings::default();
        s.theme = "light".to_string();
        s.telemetry_enabled = true;
        s.chunk_size = 640;
        let saved = db.save_settings(&s).unwrap();
        assert!(!saved.telemetry_enabled);

        let loaded = db.get_settings().unwrap();
        assert_eq!(loaded.theme, "light");
        assert!(!loaded.telemetry_enabled);
        assert_eq!(loaded.chunk_size, 640);
    }

    #[test]
    fn conversations_and_messages_roundtrip_and_cascade_delete() {
        let db = Database::open_in_memory().unwrap();
        let conv = Conversation {
            id: "c1".into(),
            title: "Test Chat".into(),
            model_id: None,
            knowledge_base_id: None,
            system_prompt: None,
            message_count: 0,
            last_message_preview: None,
            created_at: 100,
            updated_at: 100,
        };
        db.create_conversation(&conv).unwrap();

        let msg = ChatMessage {
            id: "m1".into(),
            conversation_id: "c1".into(),
            role: "user".into(),
            content: "Hello Aura".into(),
            model_id: None,
            citations: vec![],
            attachments: vec![],
            token_count: None,
            generation_ms: None,
            stopped: false,
            error: None,
            created_at: 101,
        };
        db.insert_message(&msg).unwrap();

        let list = db.list_conversations(Some("Hello")).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].message_count, 1);

        db.delete_conversation("c1").unwrap();
        assert!(db.list_messages("c1").unwrap().is_empty());
    }
}
