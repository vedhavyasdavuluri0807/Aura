# Aura

Aura is a local desktop AI application built with Tauri 2, React, TypeScript, Rust, SQLite, and `llama.cpp`.

## Features

- **Glassmorphism Interface**: Translucent dark and light modes with sidebar navigation across Welcome, Chat, Models, Documents, History, and Settings.
- **Local GGUF Models**: Import `.gguf` files, scan configurable model directories, inspect size, quantization, architecture, context length, and RAM estimates, and start, stop, unload, or delete models.
- **Streaming Chat**: Persistent conversations stored in SQLite, model selector, Markdown rendering, syntax-highlighted code blocks with copy button, streaming tokens, stop generation, regenerate response, edit and resend, file attachments, and virtualized long chat lists.
- **Local Document RAG**: Multiple knowledge bases supporting PDF, DOCX, TXT, Markdown, CSV, and JSON files. Documents are parsed, split into configurable overlapping chunks, embedded locally, cached in SQLite, and retrieved with hybrid vector + lexical search and inline citations showing filename, page, or section.
- **Privacy and Performance**: Local-only loopback inference (`127.0.0.1`), zero telemetry, no external network requests, path traversal protection, no execution of embedded document code, background Rust tasks for indexing/loading/streaming, and full memory release when models are unloaded.

## Prerequisites

- Node.js 20+
- Rust (`stable`, 1.78+)
- C/C++ build toolchain for your OS (Visual Studio Build Tools or MinGW/WinLibs on Windows, Xcode CLT on macOS, `build-essential` + WebKitGTK on Linux)
- `llama.cpp` (`llama-server` binary) on `PATH` or configured inside **Settings → Inference → llama-server Binary Path**

## Setup

```bash
npm install
```

## Development

```bash
npm run tauri:dev
```

## Production Build

```bash
npm run tauri:build
```

## Testing & Verification

```bash
# Frontend formatting, linting, type checking, unit tests, and production bundle
npm run format:check
npm run lint
npm run typecheck
npm test
npm run build

# Rust backend unit tests
cd src-tauri
cargo test
```

## Importing a Model

1. Open **Models** in the sidebar.
2. Click **Import GGUF** and select a local `.gguf` file (or click **Scan Folder** to discover models in a directory).
3. Optionally enable **Copy to Aura folder** to copy the model into Aura's local storage directory.
4. Click **Start** on the imported model card. Aura validates available RAM, launches `llama-server` on `127.0.0.1` with an ephemeral port and session key, and updates status when ready.
5. Click **Unload** to terminate the process and release model memory.

## Using Documents & Citations

1. Open **Documents** and create a knowledge base.
2. Click **Import Files** to add PDF, DOCX, TXT, Markdown, CSV, or JSON documents.
3. Indexing runs in the background with live progress events. You can test semantic retrieval directly on the Documents page.
4. In **Chat**, select the knowledge base in the composer toolbar and ask questions to receive grounded responses with expandable citations (`filename`, `page`, or `section`).
5. Use the per-document controls to inspect chunks, re-index, or delete documents.

## Architecture

See [ARCHITECTURE.md](ARCHITECTURE.md) for the system design, data flow, storage schema, and security boundaries.
