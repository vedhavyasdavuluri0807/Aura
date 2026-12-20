pub mod chunker;
pub mod embeddings;
pub mod parsers;

use crate::db::Database;
use crate::error::AuraResult;
use crate::llama::LlamaManager;
use crate::models::{
    AppSettings, Citation, DocumentChunk, DocumentRecord, IndexingProgressPayload, SearchResult,
};
use std::path::Path;
use std::sync::Arc;
use uuid::Uuid;

/// Index (or re-index) a document completely locally, caching embeddings in SQLite.
pub async fn index_document<F>(
    db: &Arc<Database>,
    llama: &Arc<LlamaManager>,
    settings: &AppSettings,
    doc: &DocumentRecord,
    mut on_progress: F,
) -> AuraResult<DocumentRecord>
where
    F: FnMut(IndexingProgressPayload),
{
    let emit = |on_progress: &mut F, stage: &str, progress: f32, message: &str| {
        on_progress(IndexingProgressPayload {
            document_id: doc.id.clone(),
            knowledge_base_id: doc.knowledge_base_id.clone(),
            filename: doc.filename.clone(),
            stage: stage.to_string(),
            progress,
            message: message.to_string(),
        });
    };

    db.update_document_status(&doc.id, "indexing", None, doc.page_count, 0, &doc.embedding_model)?;
    emit(&mut on_progress, "parsing", 0.1, "Extracting text locally...");

    let storage_path = Path::new(&doc.storage_path).to_path_buf();
    let file_type = doc.file_type.clone();
    let parsed = match tokio::task::spawn_blocking(move || parsers::parse_document(&storage_path, &file_type))
        .await
    {
        Ok(Ok(p)) => p,
        Ok(Err(e)) => {
            let msg = e.to_string();
            let _ = db.update_document_status(&doc.id, "error", Some(&msg), None, 0, &doc.embedding_model);
            emit(&mut on_progress, "error", 1.0, &msg);
            return Err(e);
        }
        Err(e) => {
            let msg = format!("Document parsing task failed: {}", e);
            let _ = db.update_document_status(&doc.id, "error", Some(&msg), None, 0, &doc.embedding_model);
            emit(&mut on_progress, "error", 1.0, &msg);
            return Err(crate::error::AuraError::DocumentParse(msg));
        }
    };

    emit(&mut on_progress, "chunking", 0.3, "Splitting document into chunks...");

    let chunk_size = settings.chunk_size;
    let chunk_overlap = settings.chunk_overlap;
    let segments = parsed.segments;
    let page_count = parsed.page_count;

    let text_chunks = tokio::task::spawn_blocking(move || {
        chunker::chunk_segments(&segments, chunk_size, chunk_overlap)
    })
    .await
    .map_err(|e| crate::error::AuraError::DocumentParse(format!("Chunking failed: {}", e)))?;

    if text_chunks.is_empty() {
        let msg = "No text chunks could be created from this document.".to_string();
        let _ = db.update_document_status(&doc.id, "error", Some(&msg), page_count, 0, &doc.embedding_model);
        emit(&mut on_progress, "error", 1.0, &msg);
        return Err(crate::error::AuraError::DocumentParse(msg));
    }

    // Decide embedding backend: running local llama.cpp embedding model if available, else built-in pure-Rust offline embedder
    let remote_local_emb = llama
        .get_running_embedding_endpoint(settings.embedding_model_id.as_deref())
        .await;
    let active_embed_model = if remote_local_emb.is_some() {
        settings
            .embedding_model_id
            .clone()
            .unwrap_or_else(|| "llama-local-embed".to_string())
    } else {
        embeddings::LOCAL_EMBED_MODEL_ID.to_string()
    };

    let total = text_chunks.len();
    let mut rows_to_store: Vec<(DocumentChunk, String, Vec<u8>)> = Vec::with_capacity(total);

    for (i, tc) in text_chunks.into_iter().enumerate() {
        let text_hash = embeddings::hash_text(&tc.content);
        let cached = db.get_cached_embedding(&text_hash, &active_embed_model)?;

        let vec_bytes = if let Some(hit) = cached {
            hit
        } else {
            let mut vec = if let Some((port, ref api_key)) = remote_local_emb {
                match llama.request_local_embedding(port, api_key, &tc.content).await {
                    Ok(mut v) => {
                        embeddings::l2_normalize(&mut v);
                        v
                    }
                    Err(_) => {
                        // Graceful fallback to built-in offline embedder if local server fails
                        let content_clone = tc.content.clone();
                        tokio::task::spawn_blocking(move || embeddings::embed_local(&content_clone))
                            .await
                            .unwrap_or_else(|_| vec![0.0; embeddings::LOCAL_EMBED_DIMS])
                    }
                }
            } else {
                let content_clone = tc.content.clone();
                tokio::task::spawn_blocking(move || embeddings::embed_local(&content_clone))
                    .await
                    .unwrap_or_else(|_| vec![0.0; embeddings::LOCAL_EMBED_DIMS])
            };
            embeddings::l2_normalize(&mut vec);
            let bytes = embeddings::vector_to_bytes(&vec);
            let _ = db.put_cached_embedding(&text_hash, &active_embed_model, vec.len(), &bytes);
            bytes
        };

        let chunk_record = DocumentChunk {
            id: Uuid::new_v4().to_string(),
            knowledge_base_id: doc.knowledge_base_id.clone(),
            document_id: doc.id.clone(),
            filename: doc.filename.clone(),
            chunk_index: tc.chunk_index,
            content: tc.content,
            page: tc.page,
            section: tc.section,
            token_count: tc.token_count,
            embedding_model: active_embed_model.clone(),
        };
        rows_to_store.push((chunk_record, text_hash, vec_bytes));

        if i % 4 == 0 || i + 1 == total {
            let p = 0.35 + 0.55 * ((i + 1) as f32 / total as f32);
            emit(
                &mut on_progress,
                "embedding",
                p,
                &format!("Embedding chunk {} of {}...", i + 1, total),
            );
        }
    }

    emit(&mut on_progress, "storing", 0.94, "Saving vectors to local SQLite store...");
    let chunk_count = rows_to_store.len();
    db.replace_document_chunks(&doc.id, &rows_to_store)?;
    db.update_document_status(
        &doc.id,
        "indexed",
        None,
        page_count,
        chunk_count,
        &active_embed_model,
    )?;

    emit(
        &mut on_progress,
        "done",
        1.0,
        &format!("Indexed {} chunks locally.", chunk_count),
    );

    let updated = db
        .get_document(&doc.id)?
        .unwrap_or_else(|| doc.clone());
    Ok(updated)
}

/// Semantic + lexical hybrid search over a local knowledge base.
pub async fn search_knowledge_base(
    db: &Arc<Database>,
    llama: &Arc<LlamaManager>,
    settings: &AppSettings,
    knowledge_base_id: &str,
    query: &str,
    top_k: Option<usize>,
    min_score: Option<f32>,
) -> AuraResult<Vec<SearchResult>> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }

    let k = top_k.unwrap_or(settings.rag_top_k).clamp(1, 20);
    let threshold = min_score.unwrap_or(settings.rag_min_score).clamp(0.0, 1.0);

    let stored = db.load_kb_vectors(knowledge_base_id)?;
    if stored.is_empty() {
        return Ok(Vec::new());
    }

    let remote_local_emb = llama
        .get_running_embedding_endpoint(settings.embedding_model_id.as_deref())
        .await;

    let remote_query_vec = if let Some((port, ref api_key)) = remote_local_emb {
        llama.request_local_embedding(port, api_key, q).await.ok().map(|mut v| {
            embeddings::l2_normalize(&mut v);
            v
        })
    } else {
        None
    };

    let local_query_vec = embeddings::embed_local(q);

    let mut results: Vec<SearchResult> = stored
        .into_iter()
        .map(|(chunk, vec_bytes)| {
            let doc_vec = embeddings::bytes_to_vector(&vec_bytes);
            let score = if let Some(ref rq) = remote_query_vec {
                if rq.len() == doc_vec.len() {
                    embeddings::hybrid_score(q, rq, &chunk.content, &doc_vec)
                } else {
                    embeddings::hybrid_score(q, &local_query_vec, &chunk.content, &embeddings::embed_local(&chunk.content))
                }
            } else if local_query_vec.len() == doc_vec.len() {
                embeddings::hybrid_score(q, &local_query_vec, &chunk.content, &doc_vec)
            } else {
                embeddings::hybrid_score(q, &local_query_vec, &chunk.content, &embeddings::embed_local(&chunk.content))
            };
            SearchResult { chunk, score }
        })
        .filter(|r| r.score >= threshold)
        .collect();

    results.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    results.truncate(k);
    Ok(results)
}

/// Convert search results into numbered citations and a grounded prompt context block.
pub fn build_rag_context(results: &[SearchResult]) -> (String, Vec<Citation>) {
    if results.is_empty() {
        return (String::new(), Vec::new());
    }

    let mut context = String::from("Relevant local document excerpts:\n\n");
    let mut citations = Vec::with_capacity(results.len());

    for (i, r) in results.iter().enumerate() {
        let idx = i + 1;
        let location = match (r.chunk.page, r.chunk.section.as_deref()) {
            (Some(p), Some(s)) if !s.eq_ignore_ascii_case(&format!("Page {}", p)) => {
                format!("page {}, {}", p, s)
            }
            (Some(p), _) => format!("page {}", p),
            (None, Some(s)) => s.to_string(),
            (None, None) => format!("chunk {}", r.chunk.chunk_index + 1),
        };

        context.push_str(&format!(
            "[{}] Source: {} ({})\n{}\n\n",
            idx, r.chunk.filename, location, r.chunk.content
        ));

        let snippet: String = r.chunk.content.chars().take(240).collect();
        citations.push(Citation {
            index: idx,
            document_id: r.chunk.document_id.clone(),
            filename: r.chunk.filename.clone(),
            knowledge_base_id: r.chunk.knowledge_base_id.clone(),
            page: r.chunk.page,
            section: r.chunk.section.clone(),
            chunk_index: r.chunk.chunk_index,
            snippet,
            score: r.score,
        });
    }

    context.push_str("Use the excerpts above when relevant and cite them inline using [1], [2], etc. Never fabricate citations.");
    (context, citations)
}
