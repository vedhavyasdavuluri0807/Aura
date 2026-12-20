use aura_lib::db::Database;
use aura_lib::gguf::parse_gguf_metadata;
use aura_lib::llama::LlamaManager;
use aura_lib::models::{
    AppSettings, ChatMessage, Conversation, DocumentRecord, KnowledgeBase, ModelRecord, ModelStatus,
};
use aura_lib::rag::{build_rag_context, index_document, search_knowledge_base};
use aura_lib::security::{ensure_loopback_url, validate_existing_file};
use lopdf::{dictionary, Document, Object, Stream};
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use tempfile::tempdir;

/// Generate a valid multi-page PDF on disk containing distinct text on Page 1 and Page 2.
fn create_test_pdf(path: &Path) {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
    });
    let resources_id = doc.add_object(dictionary! {
        "Font" => dictionary! {
            "F1" => font_id,
        },
    });

    let p1_content = Stream::new(
        dictionary! {},
        b"BT /F1 12 Tf 72 720 Td (Aura stores all documents locally inside SQLite with zero cloud uploads.) Tj ET".to_vec(),
    );
    let p1_content_id = doc.add_object(p1_content);
    let page1_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        "Resources" => resources_id,
        "Contents" => p1_content_id,
    });

    let p2_content = Stream::new(
        dictionary! {},
        b"BT /F1 12 Tf 72 720 Td (Quarterly revenue reached 42 million dollars with 18 percent operating margin.) Tj ET".to_vec(),
    );
    let p2_content_id = doc.add_object(p2_content);
    let page2_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        "Resources" => resources_id,
        "Contents" => p2_content_id,
    });

    let pages = dictionary! {
        "Type" => "Pages",
        "Kids" => vec![page1_id.into(), page2_id.into()],
        "Count" => 2,
    };
    doc.objects.insert(pages_id, Object::Dictionary(pages));
    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);
    doc.save(path).expect("failed to write test PDF");
}

fn create_test_gguf(path: &Path) {
    let mut data = Vec::new();
    data.extend_from_slice(b"GGUF");
    data.extend_from_slice(&3u32.to_le_bytes());
    data.extend_from_slice(&0u64.to_le_bytes());
    data.extend_from_slice(&3u64.to_le_bytes());

    let push_kv_str = |buf: &mut Vec<u8>, k: &str, v: &str| {
        buf.extend_from_slice(&(k.len() as u64).to_le_bytes());
        buf.extend_from_slice(k.as_bytes());
        buf.extend_from_slice(&8u32.to_le_bytes());
        buf.extend_from_slice(&(v.len() as u64).to_le_bytes());
        buf.extend_from_slice(v.as_bytes());
    };

    push_kv_str(&mut data, "general.name", "Aura Local 7B");
    push_kv_str(&mut data, "general.architecture", "llama");

    let key = "general.file_type";
    data.extend_from_slice(&(key.len() as u64).to_le_bytes());
    data.extend_from_slice(key.as_bytes());
    data.extend_from_slice(&4u32.to_le_bytes());
    data.extend_from_slice(&15u32.to_le_bytes()); // Q4_K_M

    let mut f = std::fs::File::create(path).unwrap();
    f.write_all(&data).unwrap();
}

#[tokio::test]
async fn pdf_index_search_cite_reindex_cache_and_delete() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("aura.sqlite");
    let pdf_path = dir.path().join("annual_report.pdf");
    create_test_pdf(&pdf_path);

    let db = Arc::new(Database::open(&db_path).unwrap());
    let llama = Arc::new(LlamaManager::new());
    let settings = AppSettings::default();

    let kb = KnowledgeBase {
        id: "kb-1".into(),
        name: "Reports".into(),
        description: "Local PDFs".into(),
        document_count: 0,
        chunk_count: 0,
        created_at: 1,
        updated_at: 1,
    };
    db.create_knowledge_base(&kb).unwrap();

    let doc = DocumentRecord {
        id: "doc-1".into(),
        knowledge_base_id: "kb-1".into(),
        filename: "annual_report.pdf".into(),
        file_type: "pdf".into(),
        source_path: pdf_path.to_string_lossy().into_owned(),
        storage_path: pdf_path.to_string_lossy().into_owned(),
        file_size: std::fs::metadata(&pdf_path).unwrap().len(),
        content_hash: "hash1".into(),
        status: "pending".into(),
        error_message: None,
        page_count: None,
        chunk_count: 0,
        embedding_model: "aura-local-embed-v1".into(),
        created_at: 1,
        indexed_at: None,
    };
    db.insert_document(&doc).unwrap();

    // 1. Index the PDF locally and capture progress events
    let mut stages = Vec::new();
    let indexed = index_document(&db, &llama, &settings, &doc, |p| {
        stages.push(p.stage);
    })
    .await
    .unwrap();

    assert_eq!(indexed.status, "indexed");
    assert_eq!(indexed.page_count, Some(2));
    assert_eq!(indexed.chunk_count, 2);
    assert!(stages.contains(&"parsing".to_string()));
    assert!(stages.contains(&"embedding".to_string()));
    assert!(stages.contains(&"done".to_string()));

    let cached_after_first = db.count_cached_embeddings().unwrap();
    assert_eq!(cached_after_first, 2);

    // 2. Ask a question about Page 2 and verify exact page citation
    let results = search_knowledge_base(
        &db,
        &llama,
        &settings,
        "kb-1",
        "What was the quarterly revenue and operating margin?",
        Some(2),
        Some(0.05),
    )
    .await
    .unwrap();
    assert!(!results.is_empty());
    let (ctx, citations) = build_rag_context(&results);
    assert!(ctx.contains("annual_report.pdf"));
    assert_eq!(citations[0].filename, "annual_report.pdf");
    assert_eq!(citations[0].page, Some(2));
    assert!(citations[0].snippet.contains("42 million"));

    // 3. Re-index the PDF and confirm cache is reused (count does not duplicate)
    db.delete_document_chunks("doc-1").unwrap();
    let reindexed = index_document(&db, &llama, &settings, &doc, |_| {}).await.unwrap();
    assert_eq!(reindexed.chunk_count, 2);
    assert_eq!(db.count_cached_embeddings().unwrap(), 2);

    // 4. Delete the document and confirm search yields no results
    db.delete_document("doc-1").unwrap();
    let after_delete = search_knowledge_base(
        &db,
        &llama,
        &settings,
        "kb-1",
        "quarterly revenue",
        Some(2),
        Some(0.05),
    )
    .await
    .unwrap();
    assert!(after_delete.is_empty());
}

#[test]
fn conversations_models_and_settings_persist_across_restart() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("persist.sqlite");
    let gguf_path = dir.path().join("aura-7b-Q4_K_M.gguf");
    create_test_gguf(&gguf_path);

    let meta = parse_gguf_metadata(&gguf_path).unwrap();
    assert_eq!(meta.name, "Aura Local 7B");
    assert_eq!(meta.quantization, "Q4_K_M");

    // Session 1
    {
        let db = Database::open(&db_path).unwrap();
        let mut settings = AppSettings::default();
        settings.theme = "light".into();
        settings.chunk_size = 750;
        db.save_settings(&settings).unwrap();

        db.upsert_model(&ModelRecord {
            id: "m1".into(),
            name: meta.name.clone(),
            file_path: gguf_path.to_string_lossy().into_owned(),
            file_size: meta.file_size,
            architecture: meta.architecture.clone(),
            quantization: meta.quantization.clone(),
            context_length: meta.context_length,
            embedding_length: meta.embedding_length,
            parameter_count: meta.parameter_count.clone(),
            estimated_ram_bytes: meta.estimated_ram_bytes,
            status: ModelStatus::Running,
            last_error: None,
            is_embedding: false,
            copied_locally: false,
            active_port: None,
            created_at: 10,
            last_used_at: Some(20),
        })
        .unwrap();

        db.create_conversation(&Conversation {
            id: "c1".into(),
            title: "PDF Q&A".into(),
            model_id: Some("m1".into()),
            knowledge_base_id: None,
            system_prompt: None,
            message_count: 0,
            last_message_preview: None,
            created_at: 10,
            updated_at: 10,
        })
        .unwrap();

        db.insert_message(&ChatMessage {
            id: "msg1".into(),
            conversation_id: "c1".into(),
            role: "user".into(),
            content: "Summarize the annual report".into(),
            model_id: Some("m1".into()),
            citations: vec![],
            attachments: vec![],
            token_count: None,
            generation_ms: None,
            stopped: false,
            error: None,
            created_at: 11,
        })
        .unwrap();
    }

    // Session 2 (simulated restart)
    {
        let db = Database::open(&db_path).unwrap();
        let settings = db.get_settings().unwrap();
        assert_eq!(settings.theme, "light");
        assert_eq!(settings.chunk_size, 750);
        assert!(!settings.telemetry_enabled);

        // Transient running status resets cleanly to stopped on restart
        let models = db.list_models().unwrap();
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].status, ModelStatus::Stopped);

        let convs = db.list_conversations(None).unwrap();
        assert_eq!(convs.len(), 1);
        assert_eq!(convs[0].title, "PDF Q&A");
        assert_eq!(convs[0].message_count, 1);

        let msgs = db.list_messages("c1").unwrap();
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].content, "Summarize the annual report");
    }

    // Verify local-only & traversal guards
    assert!(ensure_loopback_url("http://127.0.0.1:8080/v1/chat/completions").is_ok());
    assert!(ensure_loopback_url("https://api.example.com/upload").is_err());
    assert!(validate_existing_file("../../../etc/passwd").is_err());
}
