import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { open } from '@tauri-apps/plugin-dialog';
import type {
  AppSettings,
  Attachment,
  ChatMessage,
  Conversation,
  DocumentChunk,
  DocumentRecord,
  IndexingProgressPayload,
  KnowledgeBase,
  ModelRecord,
  ModelStatusPayload,
  SearchResult,
  StreamDonePayload,
  StreamEventPayload,
  SystemInfo,
} from '@/types';

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export const defaultSettings: AppSettings = {
  theme: 'dark',
  defaultModelId: null,
  modelDirectories: [],
  vedhCliPath: null,
  systemPrompt:
    'You are Aura, a helpful local assistant. When provided with document excerpts, answer accurately using only the supported facts and cite sources like [1], [2].',
  temperature: 0.7,
  topP: 0.9,
  maxTokens: 1024,
  contextLength: 4096,
  gpuLayers: 0,
  chunkSize: 900,
  chunkOverlap: 150,
  ragTopK: 5,
  ragMinScore: 0.12,
  embeddingModelId: null,
  onboardingCompleted: false,
  localOnlyMode: true,
  telemetryEnabled: false,
};

export const auraApi = {
  // App & settings
  getSystemInfo: (): Promise<SystemInfo> => invoke('get_system_info'),
  getSettings: (): Promise<AppSettings> => invoke('get_settings'),
  updateSettings: (settings: AppSettings): Promise<AppSettings> =>
    invoke('update_settings', { settings }),
  getCacheStats: (): Promise<number> => invoke('get_cache_stats'),
  clearEmbeddingCache: (): Promise<void> => invoke('clear_embedding_cache'),

  // Models
  listModels: (): Promise<ModelRecord[]> => invoke('list_models'),
  importModel: (filePath: string, copyToAuraDir: boolean): Promise<ModelRecord> =>
    invoke('import_model', { filePath, copyToAuraDir }),
  scanModelDirectory: (directoryPath: string): Promise<ModelRecord[]> =>
    invoke('scan_model_directory', { directoryPath }),
  startModel: (modelId: string): Promise<ModelRecord> => invoke('start_model', { modelId }),
  stopModel: (modelId: string): Promise<ModelRecord> => invoke('stop_model', { modelId }),
  deleteModel: (modelId: string, deleteFileFromDisk: boolean): Promise<void> =>
    invoke('delete_model', { modelId, deleteFileFromDisk }),

  // Conversations & chat
  listConversations: (search?: string): Promise<Conversation[]> =>
    invoke('list_conversations', { search: search ?? null }),
  createConversation: (
    title?: string,
    modelId?: string | null,
    knowledgeBaseId?: string | null,
  ): Promise<Conversation> =>
    invoke('create_conversation', {
      title: title ?? null,
      modelId: modelId ?? null,
      knowledgeBaseId: knowledgeBaseId ?? null,
    }),
  updateConversation: (params: {
    conversationId: string;
    title?: string;
    modelId?: string | null;
    knowledgeBaseId?: string | null;
    systemPrompt?: string | null;
  }): Promise<Conversation> =>
    invoke('update_conversation', {
      conversationId: params.conversationId,
      title: params.title,
      modelId: params.modelId,
      knowledgeBaseId: params.knowledgeBaseId,
      systemPrompt: params.systemPrompt,
    }),
  deleteConversation: (conversationId: string): Promise<void> =>
    invoke('delete_conversation', { conversationId }),
  listMessages: (conversationId: string): Promise<ChatMessage[]> =>
    invoke('list_messages', { conversationId }),
  addAttachment: (filePath: string): Promise<Attachment> => invoke('add_attachment', { filePath }),
  removeAttachment: (attachmentId: string): Promise<void> =>
    invoke('remove_attachment', { attachmentId }),
  sendMessage: (request: {
    conversationId: string;
    content: string;
    modelId: string | null;
    knowledgeBaseId: string | null;
    attachmentIds: string[];
  }): Promise<ChatMessage> => invoke('send_message', { request }),
  regenerateResponse: (params: {
    conversationId: string;
    assistantMessageId: string;
    modelId: string | null;
    knowledgeBaseId: string | null;
  }): Promise<void> => invoke('regenerate_response', params),
  editAndResend: (params: {
    conversationId: string;
    userMessageId: string;
    newContent: string;
    modelId: string | null;
    knowledgeBaseId: string | null;
  }): Promise<ChatMessage> => invoke('edit_and_resend', params),
  stopGeneration: (conversationId: string): Promise<boolean> =>
    invoke('stop_generation', { conversationId }),

  // RAG & Knowledge Bases
  listKnowledgeBases: (): Promise<KnowledgeBase[]> => invoke('list_knowledge_bases'),
  createKnowledgeBase: (name: string, description?: string): Promise<KnowledgeBase> =>
    invoke('create_knowledge_base', { name, description: description ?? '' }),
  updateKnowledgeBase: (
    knowledgeBaseId: string,
    name: string,
    description: string,
  ): Promise<void> => invoke('update_knowledge_base', { knowledgeBaseId, name, description }),
  deleteKnowledgeBase: (knowledgeBaseId: string): Promise<void> =>
    invoke('delete_knowledge_base', { knowledgeBaseId }),
  listDocuments: (knowledgeBaseId: string): Promise<DocumentRecord[]> =>
    invoke('list_documents', { knowledgeBaseId }),
  importDocuments: (knowledgeBaseId: string, filePaths: string[]): Promise<DocumentRecord[]> =>
    invoke('import_documents', { knowledgeBaseId, filePaths }),
  reindexDocument: (documentId: string): Promise<DocumentRecord> =>
    invoke('reindex_document', { documentId }),
  deleteDocument: (documentId: string): Promise<void> => invoke('delete_document', { documentId }),
  listDocumentChunks: (documentId: string): Promise<DocumentChunk[]> =>
    invoke('list_document_chunks', { documentId }),
  searchKnowledgeBase: (
    knowledgeBaseId: string,
    query: string,
    topK?: number,
    minScore?: number,
  ): Promise<SearchResult[]> =>
    invoke('search_knowledge_base_cmd', {
      knowledgeBaseId,
      query,
      topK: topK ?? null,
      minScore: minScore ?? null,
    }),

  // Native dialogs
  pickModelFile: async (): Promise<string | null> => {
    const selected = await open({
      multiple: false,
      title: 'Import model',
      filters: [{ name: 'Qwen GGUF or VEDH config', extensions: ['gguf', 'json'] }],
    });
    return typeof selected === 'string' ? selected : null;
  },
  pickDirectory: async (title = 'Select Directory'): Promise<string | null> => {
    const selected = await open({ directory: true, multiple: false, title });
    return typeof selected === 'string' ? selected : null;
  },
  pickDocuments: async (): Promise<string[]> => {
    const selected = await open({
      multiple: true,
      title: 'Import Documents',
      filters: [
        {
          name: 'Supported Documents',
          extensions: ['pdf', 'docx', 'txt', 'md', 'markdown', 'csv', 'json'],
        },
      ],
    });
    if (!selected) return [];
    return Array.isArray(selected) ? selected : [selected];
  },
  pickAttachments: async (): Promise<string[]> => {
    const selected = await open({
      multiple: true,
      title: 'Attach Files',
      filters: [
        {
          name: 'Documents & Images',
          extensions: [
            'pdf',
            'docx',
            'txt',
            'md',
            'csv',
            'json',
            'png',
            'jpg',
            'jpeg',
            'webp',
            'gif',
            'ts',
            'tsx',
            'js',
            'py',
            'rs',
          ],
        },
      ],
    });
    if (!selected) return [];
    return Array.isArray(selected) ? selected : [selected];
  },
  pickExecutable: async (): Promise<string | null> => {
    const selected = await open({
      multiple: false,
      title: 'Select vedh-cli Binary',
    });
    return typeof selected === 'string' ? selected : null;
  },

  // Events
  onChatStream: (cb: (payload: StreamEventPayload) => void): Promise<UnlistenFn> =>
    listen<StreamEventPayload>('chat:stream', (e) => cb(e.payload)),
  onChatDone: (cb: (payload: StreamDonePayload) => void): Promise<UnlistenFn> =>
    listen<StreamDonePayload>('chat:done', (e) => cb(e.payload)),
  onRagProgress: (cb: (payload: IndexingProgressPayload) => void): Promise<UnlistenFn> =>
    listen<IndexingProgressPayload>('rag:progress', (e) => cb(e.payload)),
  onModelStatus: (cb: (payload: ModelStatusPayload) => void): Promise<UnlistenFn> =>
    listen<ModelStatusPayload>('model:status', (e) => cb(e.payload)),
};
