# Aura

Aura is a local desktop AI application built with Tauri 2, React, TypeScript, Rust, SQLite, and a Rust CPU runtime with optional VEDH CLI support.

## Features

- **Glassmorphism Interface**: Translucent dark and light modes with sidebar navigation across Welcome, Chat, Models, Documents, History, and Settings.
- **Local text chat** streams Qwen responses through Rust and Candle. Aura saves conversations in SQLite. VEDH CLI replies appear after generation completes.
- **Documents** use the built-in offline embedder. Reindex documents previously indexed with a separate embedding model.
- **Workspace preview** includes Projects, Skills and Teamwork screens with sample data. Agents do not execute tasks.

## Prerequisites

- Node.js 20+
- Rust (`stable`, 1.78+)
- C/C++ build toolchain for your OS (Visual Studio Build Tools or MinGW/WinLibs on Windows, Xcode CLT on macOS, `build-essential` + WebKitGTK on Linux)
- A supported model export. The VEDH CLI is optional for Qwen.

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

## Qwen on CPU

Import a trusted single-file Qwen2 or Qwen2.5 Instruct GGUF (architecture `qwen2`) beside the matching Hugging Face `tokenizer.json`. Use a separate folder for each tokenizer. Click Start, then select the model in Chat. Aura uses Candle in process, with ChatML formatting, incremental text output and cancellation. Unload to free weights. Other GGUF architectures, multimodal input and split weights are unsupported.

## Connecting VEDH

1. Build vedh-cli from [VEDH-AI](https://github.com/vedhavyasdavuluri0807/VEDH-AI/tree/e464805dd7ce4b2761596a99cd0b8a89756666cb/rust) with `cargo build --release -p vedh-cli` in its Rust workspace.
2. In Settings → Inference, browse to the trusted vedh-cli or vedh-cli.exe binary. Restart active models after changing this path.
3. Put the matching tokenizer.json, config.json and exactly one of model.safetensors, model.vedhq or model.vedhq4 in one directory. Select config.json in Models → Import model. Unsupported GGUF records stay hidden.
4. Start runs the CLI info check. Each generation reloads the weights. Aura queues requests to limit memory use.

**Privacy limitation** — Only the VEDH CLI receives chat history, instructions and retrieved excerpts in process arguments. Local monitoring tools may record them. Avoid sensitive prompts. Input is limited to 24,000 UTF-8 bytes and OS argument limits apply. Images are unsupported.

## Using Documents & Citations

1. Open **Documents** and create a knowledge base.
2. Click **Import Files** to add PDF, DOCX, TXT, Markdown, CSV, or JSON documents.
3. Indexing runs in the background with live progress events. You can test semantic retrieval directly on the Documents page.
4. In **Chat**, select the knowledge base in the composer toolbar and ask questions to receive grounded responses with expandable citations (`filename`, `page`, or `section`).
5. Use the per-document controls to inspect chunks, re-index, or delete documents.

## Architecture

See [ARCHITECTURE.md](ARCHITECTURE.md) for the system design, data flow, storage schema, and security boundaries.
