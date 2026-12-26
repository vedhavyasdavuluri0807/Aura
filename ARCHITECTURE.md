# Aura Architecture

## Overview

Aura separates its desktop shell into a reactive React + TypeScript frontend and an asynchronous Rust + Tauri 2 backend. All state, conversations, document chunks, vector embeddings, and cached embeddings live locally in SQLite inside the application data directory.

```text
┌──────────────────────────────────────────────────────────────────────┐
│                         React + TypeScript UI                        │
│  Welcome | Chat (Virtualized) | Models | Documents | History | Set. │
│                      Zustand Store + Tauri Events                    │
└───────────────────────────────┬──────────────────────────────────────┘
                                │ Tauri IPC (invoke / emit)
┌───────────────────────────────▼──────────────────────────────────────┐
│                         Rust Backend (Tauri 2)                       │
│  ┌──────────────┐  ┌──────────────────┐  ┌────────────────────────┐  │
│  │  SQLite DB   │  │   Model Manager  │  │      RAG Engine        │  │
│  │  (WAL mode)  │  │  VEDH + Process  │  │  Parsers / Chunker /   │  │
│  │              │  │   vedh-cli   │  │  Embeddings / Search   │  │
│  └──────────────┘  └────────┬─────────┘  └───────────┬────────────┘  │
└─────────────────────────────┼────────────────────────┼───────────────┘
                              │ CLI arguments/JSON     │
                              ▼ (127.0.0.1:<port>)     ▼
                       vedh-cli child        Pure-Rust local
                       (ephemeral API key)       embedder (384-d)
```

## Key Modules

### Frontend (`src/`)

- `src/store/useAuraStore.ts`: Single Zustand store coordinating navigation, settings, models, conversations, streaming tokens, RAG progress, and notifications.
- `src/lib/tauri.ts`: Typed wrapper over Tauri `invoke`, `listen`, and native file dialogs.
- `src/pages/`:
  - `WelcomePage.tsx`: Onboarding screen, quick actions, and live RAM/disk/runtime summary.
  - `ChatPage.tsx`: Virtualized message list (`@tanstack/react-virtual`), model selector, streaming indicator, stop, regenerate, edit/resend, attachments, and citations.
  - `ModelsPage.tsx`: VEDH import, directory scanning, RAM/storage validation feedback, start/stop/unload/delete controls.
  - `DocumentsPage.tsx`: Knowledge base CRUD, document import, indexing progress, chunk inspector, re-index/delete, and semantic search tester.
  - `HistoryPage.tsx`: Searchable, date-grouped conversation list with rename and delete actions.
  - `SettingsPage.tsx`: Theme toggle (dark/light/system), `vedh-cli` path, inference sliders, chunking/retrieval settings, embedding cache management, and privacy status.
- `src/components/chat/MarkdownContent.tsx`: Renders Markdown with `react-markdown`, `remark-gfm`, and `rehype-highlight` with raw HTML disabled so scripts inside model output or documents can never execute.

### Backend (`src-tauri/src/`)

- `db.rs`: SQLite persistence layer using WAL mode and foreign key cascades across:
  - `settings`
  - `models`
  - `knowledge_bases`
  - `conversations`
  - `messages`
  - `attachments`
  - `documents`
  - `document_chunks` (stores serialized `f32` little-endian vector BLOBs alongside text and page/section metadata)
  - `embedding_cache` (SHA-256 keyed cache per embedding model)
- `gguf.rs`: Pure-Rust GGUF v2/v3 header parser validating magic bytes and extracting model name, architecture, quantization (`general.file_type` with filename fallback), context length, embedding length, parameter size label, and conservative RAM estimate.
- `qwen.rs` loads Qwen2-family GGUF weights with Candle on CPU. The runtime serializes generation and releases the KV cache after each response.
- `vedh.rs` validates local exports and queues CPU generation through vedh-cli. Each request starts a child process, parses one JSON result and releases the weights on exit. Prompts are visible in process arguments.
- `rag/`:
  - `parsers.rs`: Local text extraction for PDF (`lopdf`, per-page metadata), DOCX (`zip` + `quick-xml`, heading/section tracking, zip-bomb cap), Markdown (heading sections), CSV (header-labeled row windows), JSON (object key / array batch sections), and plain text.
  - `chunker.rs`: UTF-8-safe overlapping chunker snapping to natural paragraph/sentence/word boundaries while preserving page and section metadata.
  - `embeddings.rs`: Built-in deterministic 384-dim offline embedder (sublinear TF unigrams + prefix stems + char trigrams + bigrams, L2-normalized). Search uses hybrid scoring (70% cosine similarity + 30% exact token recall).
  - `mod.rs`: Background indexing pipeline emitting `rag:progress` events, SQLite cache lookup/insert, semantic search, and numbered citation context builder.
- `security.rs`: Path validation, null-byte and `..` rejection, `ensure_within_dir` canonicalization check, extension allowlists, filename sanitization, and `ensure_loopback_url` enforcement.

## Data Flow

### Streaming Chat with RAG

1. User submits a message (plus optional pending attachments and selected knowledge base).
2. Backend persists the user message and links attachments in SQLite.
3. A background Tokio task queries the attached knowledge base (if any) using hybrid vector search and immediately emits `chat:stream` with retrieved citations.
4. The backend constructs the prompt payload with system prompt, grounded excerpts, conversation history, and attachment text/images, then streams from `http://127.0.0.1:<port>/v1/chat/completions`.
5. Batched deltas emit `chat:stream` events; stopping sets the cancellation flag, halts the stream, saves the partial message, and emits `chat:done`.

### Document Indexing

1. User selects one or more files via native dialog.
2. Backend validates path, extension, size, and free disk space, copies the file into Aura's local `documents/<kb_id>/` directory, and inserts a `pending` record.
3. A background task parses the document (`spawn_blocking`), chunks text with configured size/overlap, checks `embedding_cache` by SHA-256 hash, computes missing embeddings locally, writes chunks/vectors in a SQLite transaction, and emits `rag:progress` events.

## Privacy & Security Guarantees

- Aura uses a local executable for generation. Only select a trusted build.
- **Strict CSP**: `tauri.conf.json` restricts `connect-src` to `'self'`, Tauri IPC, and `http://127.0.0.1:*`.
- **Zero Telemetry**: Telemetry is disabled unconditionally at both UI and database layers.
- **No Code Execution in Documents**: Parsers extract plain text only; `quick-xml` avoids external entity expansion; Markdown rendering disables raw HTML.
- **Path Traversal Protection**: All file operations canonicalize paths, reject traversal components, verify extensions, and confine deletions to Aura's managed subdirectories.
