use crate::error::{AuraError, AuraResult};
use crate::llama::OpenAiMessage;
use crate::models::{
    Attachment, ChatMessage, Citation, Conversation, SendMessageRequest, StreamDonePayload,
    StreamEventPayload,
};
use crate::rag::{build_rag_context, parsers, search_knowledge_base};
use crate::security::{
    ensure_within_dir, sanitize_filename, validate_existing_file, validate_extension,
    ALLOWED_ATTACHMENT_EXTENSIONS, MAX_ATTACHMENT_SIZE_BYTES,
};
use crate::state::AppState;
use base64::Engine;
use chrono::Utc;
use serde_json::json;
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

#[tauri::command]
pub fn list_conversations(
    state: State<'_, AppState>,
    search: Option<String>,
) -> AuraResult<Vec<Conversation>> {
    state.db.list_conversations(search.as_deref())
}

#[tauri::command]
pub fn create_conversation(
    state: State<'_, AppState>,
    title: Option<String>,
    model_id: Option<String>,
    knowledge_base_id: Option<String>,
) -> AuraResult<Conversation> {
    let now = Utc::now().timestamp_millis();
    let settings = state.db.get_settings()?;
    let conv = Conversation {
        id: Uuid::new_v4().to_string(),
        title: title
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| "New Chat".to_string()),
        model_id: model_id.or(settings.default_model_id),
        knowledge_base_id,
        system_prompt: None,
        message_count: 0,
        last_message_preview: None,
        created_at: now,
        updated_at: now,
    };
    state.db.create_conversation(&conv)?;
    Ok(conv)
}

#[tauri::command]
pub fn update_conversation(
    state: State<'_, AppState>,
    conversation_id: String,
    title: Option<String>,
    model_id: Option<Option<String>>,
    knowledge_base_id: Option<Option<String>>,
    system_prompt: Option<Option<String>>,
) -> AuraResult<Conversation> {
    state.db.update_conversation(
        &conversation_id,
        title.as_deref(),
        model_id.as_ref().map(|o| o.as_deref()),
        knowledge_base_id.as_ref().map(|o| o.as_deref()),
        system_prompt.as_ref().map(|o| o.as_deref()),
    )?;
    state
        .db
        .get_conversation(&conversation_id)?
        .ok_or_else(|| AuraError::NotFound("Conversation not found.".to_string()))
}

#[tauri::command]
pub async fn delete_conversation(
    state: State<'_, AppState>,
    conversation_id: String,
) -> AuraResult<()> {
    let _ = state.llama.cancel_generation(&conversation_id).await;
    let paths = state.db.delete_conversation(&conversation_id)?;
    for p in paths {
        let cand = PathBuf::from(&p);
        if let Ok(safe) = ensure_within_dir(&state.attachments_dir, &cand) {
            let _ = std::fs::remove_file(safe);
        }
    }
    Ok(())
}

#[tauri::command]
pub fn list_messages(
    state: State<'_, AppState>,
    conversation_id: String,
) -> AuraResult<Vec<ChatMessage>> {
    state.db.list_messages(&conversation_id)
}

#[tauri::command]
pub async fn add_attachment(
    state: State<'_, AppState>,
    file_path: String,
) -> AuraResult<Attachment> {
    let source = validate_existing_file(&file_path)?;
    let ext = validate_extension(&source, ALLOWED_ATTACHMENT_EXTENSIONS)?;
    let meta = std::fs::metadata(&source)?;
    if meta.len() > MAX_ATTACHMENT_SIZE_BYTES {
        return Err(AuraError::Validation(
            "Attachment exceeds the 50 MB size limit.".to_string(),
        ));
    }

    let attachments_dir = state.attachments_dir.clone();
    let filename = sanitize_filename(
        source
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("attachment"),
    );

    let is_image = matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif");
    let mime_type = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "pdf" => "application/pdf",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "json" => "application/json",
        "csv" => "text/csv",
        "md" | "markdown" => "text/markdown",
        _ => "text/plain",
    }
    .to_string();

    let id = Uuid::new_v4().to_string();
    let dest_name = format!("{}_{}", &id[..8], filename);
    let dest_path = attachments_dir.join(&dest_name);
    let ext_clone = ext.clone();
    let file_size = meta.len();

    let extracted_text = tokio::task::spawn_blocking(move || -> AuraResult<Option<String>> {
        std::fs::create_dir_all(&attachments_dir)?;
        std::fs::copy(&source, &dest_path)?;

        if is_image {
            return Ok(None);
        }

        match parsers::parse_document(&dest_path, &ext_clone) {
            Ok(doc) => {
                let joined = doc
                    .segments
                    .into_iter()
                    .map(|s| s.text)
                    .collect::<Vec<_>>()
                    .join("\n\n");
                // Cap extracted inline attachment context to 24,000 chars for prompt sanity
                let truncated: String = joined.chars().take(24000).collect();
                Ok(Some(truncated))
            }
            Err(_) => Ok(None),
        }
    })
    .await
    .map_err(|e| AuraError::Io(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())))??;

    let att = Attachment {
        id,
        message_id: None,
        filename,
        mime_type,
        file_size,
        storage_path: state
            .attachments_dir
            .join(&dest_name)
            .to_string_lossy()
            .into_owned(),
        extracted_text,
        is_image,
        created_at: Utc::now().timestamp_millis(),
    };

    state.db.insert_attachment(&att)?;
    Ok(att)
}

#[tauri::command]
pub fn remove_attachment(state: State<'_, AppState>, attachment_id: String) -> AuraResult<()> {
    if let Some(att) = state.db.get_attachment(&attachment_id)? {
        let cand = PathBuf::from(&att.storage_path);
        if let Ok(safe) = ensure_within_dir(&state.attachments_dir, &cand) {
            let _ = std::fs::remove_file(safe);
        }
    }
    state.db.delete_attachment(&attachment_id)
}

#[tauri::command]
pub async fn send_message(
    app: AppHandle,
    state: State<'_, AppState>,
    request: SendMessageRequest,
) -> AuraResult<ChatMessage> {
    let trimmed = request.content.trim();
    if trimmed.is_empty() && request.attachment_ids.is_empty() {
        return Err(AuraError::Validation(
            "Message cannot be empty.".to_string(),
        ));
    }

    let conv = state
        .db
        .get_conversation(&request.conversation_id)?
        .ok_or_else(|| AuraError::NotFound("Conversation not found.".to_string()))?;

    // Auto-title conversation on first user message
    if conv.message_count == 0 && conv.title == "New Chat" && !trimmed.is_empty() {
        let title: String = trimmed.chars().take(52).collect();
        let clean_title = if trimmed.chars().count() > 52 {
            format!("{}…", title.trim_end())
        } else {
            title
        };
        let _ = state
            .db
            .update_conversation(&conv.id, Some(&clean_title), None, None, None);
    }

    let now = Utc::now().timestamp_millis();
    let user_msg_id = Uuid::new_v4().to_string();
    let mut user_msg = ChatMessage {
        id: user_msg_id.clone(),
        conversation_id: conv.id.clone(),
        role: "user".to_string(),
        content: trimmed.to_string(),
        model_id: request.model_id.clone().or(conv.model_id.clone()),
        citations: Vec::new(),
        attachments: Vec::new(),
        token_count: None,
        generation_ms: None,
        stopped: false,
        error: None,
        created_at: now,
    };

    state.db.insert_message(&user_msg)?;
    if !request.attachment_ids.is_empty() {
        user_msg.attachments = state
            .db
            .link_attachments_to_message(&user_msg_id, &request.attachment_ids)?;
    }

    // Spawn streaming assistant response in background so UI never blocks
    let db = state.db.clone();
    let llama = state.llama.clone();
    let conv_id = conv.id.clone();
    let model_id = request.model_id.or(conv.model_id);
    let kb_id = request.knowledge_base_id.or(conv.knowledge_base_id);
    let conv_sys_prompt = conv.system_prompt;
    let query_text = trimmed.to_string();

    spawn_assistant_generation(
        app,
        db,
        llama,
        conv_id,
        model_id,
        kb_id,
        conv_sys_prompt,
        query_text,
    );

    Ok(user_msg)
}

#[tauri::command]
pub async fn regenerate_response(
    app: AppHandle,
    state: State<'_, AppState>,
    conversation_id: String,
    assistant_message_id: String,
    model_id: Option<String>,
    knowledge_base_id: Option<String>,
) -> AuraResult<()> {
    let conv = state
        .db
        .get_conversation(&conversation_id)?
        .ok_or_else(|| AuraError::NotFound("Conversation not found.".to_string()))?;

    state
        .db
        .delete_messages_from(&conversation_id, &assistant_message_id)?;

    let history = state.db.list_messages(&conversation_id)?;
    let last_user_text = history
        .iter()
        .rev()
        .find(|m| m.role == "user")
        .map(|m| m.content.clone())
        .unwrap_or_default();

    spawn_assistant_generation(
        app,
        state.db.clone(),
        state.llama.clone(),
        conversation_id,
        model_id.or(conv.model_id),
        knowledge_base_id.or(conv.knowledge_base_id),
        conv.system_prompt,
        last_user_text,
    );

    Ok(())
}

#[tauri::command]
pub async fn edit_and_resend(
    app: AppHandle,
    state: State<'_, AppState>,
    conversation_id: String,
    user_message_id: String,
    new_content: String,
    model_id: Option<String>,
    knowledge_base_id: Option<String>,
) -> AuraResult<ChatMessage> {
    let trimmed = new_content.trim();
    if trimmed.is_empty() {
        return Err(AuraError::Validation("Edited message cannot be empty.".to_string()));
    }

    let conv = state
        .db
        .get_conversation(&conversation_id)?
        .ok_or_else(|| AuraError::NotFound("Conversation not found.".to_string()))?;

    state
        .db
        .delete_messages_from(&conversation_id, &user_message_id)?;

    let user_msg = ChatMessage {
        id: Uuid::new_v4().to_string(),
        conversation_id: conversation_id.clone(),
        role: "user".to_string(),
        content: trimmed.to_string(),
        model_id: model_id.clone().or(conv.model_id.clone()),
        citations: Vec::new(),
        attachments: Vec::new(),
        token_count: None,
        generation_ms: None,
        stopped: false,
        error: None,
        created_at: Utc::now().timestamp_millis(),
    };

    state.db.insert_message(&user_msg)?;

    spawn_assistant_generation(
        app,
        state.db.clone(),
        state.llama.clone(),
        conversation_id,
        model_id.or(conv.model_id),
        knowledge_base_id.or(conv.knowledge_base_id),
        conv.system_prompt,
        trimmed.to_string(),
    );

    Ok(user_msg)
}

#[tauri::command]
pub async fn stop_generation(
    state: State<'_, AppState>,
    conversation_id: String,
) -> AuraResult<bool> {
    Ok(state.llama.cancel_generation(&conversation_id).await)
}

#[allow(clippy::too_many_arguments)]
fn spawn_assistant_generation(
    app: AppHandle,
    db: std::sync::Arc<crate::db::Database>,
    llama: std::sync::Arc<crate::llama::LlamaManager>,
    conversation_id: String,
    model_id: Option<String>,
    knowledge_base_id: Option<String>,
    conv_sys_prompt: Option<String>,
    query_text: String,
) {
    tokio::spawn(async move {
        let settings = match db.get_settings() {
            Ok(s) => s,
            Err(_) => return,
        };

        let assistant_msg_id = Uuid::new_v4().to_string();
        let placeholder = ChatMessage {
            id: assistant_msg_id.clone(),
            conversation_id: conversation_id.clone(),
            role: "assistant".to_string(),
            content: String::new(),
            model_id: model_id.clone(),
            citations: Vec::new(),
            attachments: Vec::new(),
            token_count: None,
            generation_ms: None,
            stopped: false,
            error: None,
            created_at: Utc::now().timestamp_millis(),
        };
        if db.insert_message(&placeholder).is_err() {
            return;
        }

        // 1. Perform local RAG retrieval if a knowledge base is attached
        let (rag_context, citations): (String, Vec<Citation>) =
            if let Some(ref kb_id) = knowledge_base_id {
                match search_knowledge_base(&db, &llama, &settings, kb_id, &query_text, None, None)
                    .await
                {
                    Ok(results) => build_rag_context(&results),
                    Err(_) => (String::new(), Vec::new()),
                }
            } else {
                (String::new(), Vec::new())
            };

        // Emit initial event with citations immediately
        let _ = app.emit(
            "chat:stream",
            StreamEventPayload {
                conversation_id: conversation_id.clone(),
                message_id: assistant_msg_id.clone(),
                delta: String::new(),
                full_content: String::new(),
                citations: citations.clone(),
            },
        );

        // 2. Resolve model to run with
        let active_ports = llama.active_ports().await;
        let resolved_model_id = model_id.filter(|id| active_ports.contains_key(id)).or_else(|| {
            active_ports.keys().next().cloned()
        });

        let Some(target_model_id) = resolved_model_id else {
            let msg = if !citations.is_empty() {
                format!(
                    "No local model is currently running, so I retrieved the most relevant local excerpts from your knowledge base:\n\n{}",
                    citations
                        .iter()
                        .map(|c| {
                            let loc = match (c.page, c.section.as_deref()) {
                                (Some(p), _) => format!("page {}", p),
                                (None, Some(s)) => s.to_string(),
                                (None, None) => format!("chunk {}", c.chunk_index + 1),
                            };
                            format!("- **[{}]** `{}` ({}): {}", c.index, c.filename, loc, c.snippet)
                        })
                        .collect::<Vec<_>>()
                        .join("\n")
                )
            } else {
                "No local model is currently running. Import a GGUF model and click Start in the Models page (or use the model selector above) to generate responses.".to_string()
            };

            let _ = db.update_message_completion(
                &assistant_msg_id,
                &msg,
                &citations,
                None,
                None,
                false,
                if citations.is_empty() {
                    Some("No running model")
                } else {
                    None
                },
            );
            let _ = app.emit(
                "chat:done",
                StreamDonePayload {
                    conversation_id,
                    message_id: assistant_msg_id,
                    full_content: msg,
                    citations,
                    stopped: false,
                    error: None,
                    token_count: None,
                    generation_ms: None,
                },
            );
            return;
        };

        // 3. Build conversation payload with attachments and RAG context
        let mut oai_messages: Vec<OpenAiMessage> = Vec::new();
        let mut sys_prompt = conv_sys_prompt.unwrap_or_else(|| settings.system_prompt.clone());
        if !rag_context.is_empty() {
            sys_prompt.push_str("\n\n");
            sys_prompt.push_str(&rag_context);
        }
        if !sys_prompt.trim().is_empty() {
            oai_messages.push(OpenAiMessage {
                role: "system".to_string(),
                content: json!(sys_prompt),
            });
        }

        let history = db.list_messages(&conversation_id).unwrap_or_default();
        for m in history {
            if m.id == assistant_msg_id {
                continue;
            }
            if m.role == "user" && !m.attachments.is_empty() {
                let mut combined_text = m.content.clone();
                let mut has_image = false;
                let mut content_parts = Vec::new();

                for att in &m.attachments {
                    if att.is_image {
                        if let Ok(bytes) = std::fs::read(&att.storage_path) {
                            let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
                            content_parts.push(json!({
                                "type": "image_url",
                                "image_url": { "url": format!("data:{};base64,{}", att.mime_type, b64) }
                            }));
                            has_image = true;
                        }
                    } else if let Some(ref text) = att.extracted_text {
                        combined_text.push_str(&format!(
                            "\n\n[Attached file: {}]\n{}",
                            att.filename, text
                        ));
                    }
                }

                if has_image {
                    content_parts.insert(0, json!({ "type": "text", "text": combined_text }));
                    oai_messages.push(OpenAiMessage {
                        role: m.role,
                        content: json!(content_parts),
                    });
                } else {
                    oai_messages.push(OpenAiMessage {
                        role: m.role,
                        content: json!(combined_text),
                    });
                }
            } else {
                oai_messages.push(OpenAiMessage {
                    role: m.role,
                    content: json!(m.content),
                });
            }
        }

        // 4. Register cancellation token and stream response
        let cancel_flag = llama.register_generation(&conversation_id).await;
        let app_for_delta = app.clone();
        let conv_for_delta = conversation_id.clone();
        let msg_for_delta = assistant_msg_id.clone();
        let citations_for_delta = citations.clone();

        let result = llama
            .stream_chat_completion(
                &target_model_id,
                oai_messages,
                &settings,
                cancel_flag.clone(),
                |delta, full| {
                    let _ = app_for_delta.emit(
                        "chat:stream",
                        StreamEventPayload {
                            conversation_id: conv_for_delta.clone(),
                            message_id: msg_for_delta.clone(),
                            delta: delta.to_string(),
                            full_content: full.to_string(),
                            citations: citations_for_delta.clone(),
                        },
                    );
                },
            )
            .await;

        llama.unregister_generation(&conversation_id, &cancel_flag).await;

        match result {
            Ok(out) => {
                let _ = db.update_message_completion(
                    &assistant_msg_id,
                    &out.full_content,
                    &citations,
                    out.token_count,
                    Some(out.generation_ms),
                    out.stopped,
                    None,
                );
                let _ = app.emit(
                    "chat:done",
                    StreamDonePayload {
                        conversation_id,
                        message_id: assistant_msg_id,
                        full_content: out.full_content,
                        citations,
                        stopped: out.stopped,
                        error: None,
                        token_count: out.token_count,
                        generation_ms: Some(out.generation_ms),
                    },
                );
            }
            Err(e) => {
                let err_str = e.to_string();
                let _ = db.update_message_completion(
                    &assistant_msg_id,
                    &format!("Generation error: {}", err_str),
                    &citations,
                    None,
                    None,
                    false,
                    Some(&err_str),
                );
                let _ = app.emit(
                    "chat:done",
                    StreamDonePayload {
                        conversation_id,
                        message_id: assistant_msg_id,
                        full_content: format!("Generation error: {}", err_str),
                        citations,
                        stopped: false,
                        error: Some(err_str),
                        token_count: None,
                        generation_ms: None,
                    },
                );
            }
        }
    });
}
