import { create } from 'zustand';
import { auraApi, defaultSettings, isTauriRuntime } from '@/lib/tauri';
import type {
  AppSettings,
  Attachment,
  ChatMessage,
  Citation,
  Conversation,
  DocumentRecord,
  IndexingProgressPayload,
  KnowledgeBase,
  ModelRecord,
  ModelStatusPayload,
  PageRoute,
  StreamDonePayload,
  StreamEventPayload,
  SystemInfo,
  ThemeMode,
  ToastItem,
  AuraProject,
  AuraSkill,
} from '@/types';

interface AuraState {
  initialized: boolean;
  isDesktop: boolean;
  activeRoute: PageRoute;
  sidebarCollapsed: boolean;
  settings: AppSettings;
  systemInfo: SystemInfo | null;
  cacheCount: number;

  // Models
  models: ModelRecord[];
  modelsLoading: boolean;

  // Chat
  conversations: Conversation[];
  activeConversationId: string | null;
  messages: ChatMessage[];
  messagesLoading: boolean;
  streamingByConv: Record<string, boolean>;
  selectedModelId: string | null;
  selectedKnowledgeBaseId: string | null;
  pendingAttachments: Attachment[];

  // RAG
  knowledgeBases: KnowledgeBase[];
  activeKbId: string | null;
  documents: DocumentRecord[];
  indexingProgress: Record<string, IndexingProgressPayload>;

  // Toasts
  toasts: ToastItem[];
  projects: AuraProject[];
  skills: AuraSkill[];
  activeProjectId: string | null;

  // Actions
  init: () => Promise<void>;
  setRoute: (route: PageRoute) => void;
  setActiveProject: (projectId: string | null) => void;
  toggleSidebar: () => void;
  setTheme: (theme: ThemeMode) => Promise<void>;
  saveSettings: (patch: Partial<AppSettings>) => Promise<void>;
  refreshSystemInfo: () => Promise<void>;
  refreshCacheStats: () => Promise<void>;
  clearCache: () => Promise<void>;

  // Models actions
  refreshModels: () => Promise<void>;
  importModel: (filePath: string, copyToAuraDir: boolean) => Promise<ModelRecord | null>;
  scanDirectory: (dir: string) => Promise<number>;
  startModel: (modelId: string) => Promise<void>;
  stopModel: (modelId: string) => Promise<void>;
  deleteModel: (modelId: string, deleteFromDisk: boolean) => Promise<void>;
  setSelectedModelId: (modelId: string | null) => void;

  // Chat actions
  refreshConversations: (search?: string) => Promise<void>;
  newChat: (kbId?: string | null) => Promise<Conversation | null>;
  openConversation: (conversationId: string) => Promise<void>;
  renameConversation: (conversationId: string, title: string) => Promise<void>;
  deleteConversation: (conversationId: string) => Promise<void>;
  setSelectedKnowledgeBaseId: (kbId: string | null) => void;
  addAttachmentsFromPaths: (paths: string[]) => Promise<void>;
  removePendingAttachment: (id: string) => Promise<void>;
  sendMessage: (content: string) => Promise<void>;
  stopGeneration: (conversationId?: string) => Promise<void>;
  regenerateResponse: (assistantMessageId: string) => Promise<void>;
  editAndResend: (userMessageId: string, newContent: string) => Promise<void>;

  // RAG actions
  refreshKnowledgeBases: () => Promise<void>;
  selectKnowledgeBase: (kbId: string | null) => Promise<void>;
  createKnowledgeBase: (name: string, description: string) => Promise<KnowledgeBase | null>;
  updateKnowledgeBase: (id: string, name: string, description: string) => Promise<void>;
  deleteKnowledgeBase: (id: string) => Promise<void>;
  importDocuments: (kbId: string, paths: string[]) => Promise<void>;
  reindexDocument: (documentId: string) => Promise<void>;
  deleteDocument: (documentId: string) => Promise<void>;

  // Event handlers
  handleStreamEvent: (payload: StreamEventPayload) => void;
  handleStreamDone: (payload: StreamDonePayload) => void;
  handleRagProgress: (payload: IndexingProgressPayload) => void;
  handleModelStatus: (payload: ModelStatusPayload) => void;

  // Notifications
  pushToast: (toast: Omit<ToastItem, 'id'>) => void;
  dismissToast: (id: string) => void;
}

export function applyThemeToDom(theme: ThemeMode): void {
  if (typeof document === 'undefined') return;
  const root = document.documentElement;
  const prefersDark =
    typeof window !== 'undefined' &&
    window.matchMedia &&
    window.matchMedia('(prefers-color-scheme: dark)').matches;
  const useDark = theme === 'dark' || (theme === 'system' && prefersDark);
  root.classList.toggle('dark', useDark);
}

let eventsBound = false;

export const useAuraStore = create<AuraState>((set, get) => ({
  initialized: false,
  isDesktop: isTauriRuntime(),
  activeRoute: 'welcome',
  sidebarCollapsed: false,
  settings: defaultSettings,
  systemInfo: null,
  cacheCount: 0,

  models: [],
  modelsLoading: false,

  conversations: [],
  activeConversationId: null,
  messages: [],
  messagesLoading: false,
  streamingByConv: {},
  selectedModelId: null,
  selectedKnowledgeBaseId: null,
  pendingAttachments: [],

  knowledgeBases: [],
  activeKbId: null,
  documents: [],
  indexingProgress: {},

  toasts: [],
  projects: [
    {
      id: 'aura-workspace',
      name: 'Aura Workspace',
      description: 'Build, research, and organize work with your local AI team.',
      updatedAt: Date.now(),
      taskCount: 8,
      agentCount: 5,
    },
  ],
  skills: [
    {
      id: 'coding',
      name: 'Coding',
      description: 'Plan, write, refactor, and review code.',
      category: 'Development',
      icon: '⌘',
      status: 'ready',
      enabled: true,
    },
    {
      id: 'research',
      name: 'Research',
      description: 'Break down topics and produce source-aware notes.',
      category: 'Research',
      icon: '◎',
      status: 'ready',
      enabled: true,
    },
    {
      id: 'documents',
      name: 'Document Analyst',
      description: 'Extract, compare, and summarize your documents.',
      category: 'Documents',
      icon: '▤',
      status: 'ready',
      enabled: true,
    },
    {
      id: 'github',
      name: 'GitHub Developer',
      description: 'Review repositories, issues, branches, and pull requests.',
      category: 'Development',
      icon: '◉',
      status: 'coming-soon',
      enabled: false,
    },
    {
      id: 'productivity',
      name: 'Study Planner',
      description: 'Turn goals into small, trackable study sessions.',
      category: 'Productivity',
      icon: '✦',
      status: 'coming-soon',
      enabled: false,
    },
  ],
  activeProjectId: 'aura-workspace',

  init: async () => {
    const desktop = isTauriRuntime();
    set({ isDesktop: desktop });

    if (!desktop) {
      applyThemeToDom(defaultSettings.theme);
      set({ initialized: true });
      return;
    }

    if (!eventsBound) {
      eventsBound = true;
      void auraApi.onChatStream((p) => get().handleStreamEvent(p));
      void auraApi.onChatDone((p) => get().handleStreamDone(p));
      void auraApi.onRagProgress((p) => get().handleRagProgress(p));
      void auraApi.onModelStatus((p) => get().handleModelStatus(p));
    }

    try {
      const [settings, systemInfo, models, conversations, kbs, cacheCount] = await Promise.all([
        auraApi.getSettings(),
        auraApi.getSystemInfo(),
        auraApi.listModels(),
        auraApi.listConversations(),
        auraApi.listKnowledgeBases(),
        auraApi.getCacheStats(),
      ]);

      applyThemeToDom(settings.theme);

      const runningModel = models.find((m) => m.status === 'running');
      const preferredModel = runningModel?.id ?? settings.defaultModelId ?? models[0]?.id ?? null;

      const activeKbId = kbs[0]?.id ?? null;
      let docs: DocumentRecord[] = [];
      if (activeKbId) {
        docs = await auraApi.listDocuments(activeKbId);
      }

      set({
        settings,
        systemInfo,
        models,
        conversations,
        knowledgeBases: kbs,
        activeKbId,
        documents: docs,
        cacheCount,
        selectedModelId: preferredModel,
        activeRoute: settings.onboardingCompleted && conversations.length > 0 ? 'chat' : 'welcome',
        initialized: true,
      });

      if (settings.onboardingCompleted && conversations.length > 0) {
        await get().openConversation(conversations[0].id);
      }
    } catch (err) {
      get().pushToast({
        type: 'error',
        title: 'Initialization error',
        message: String(err),
      });
      set({ initialized: true });
    }
  },

  setRoute: (route) => set({ activeRoute: route }),
  setActiveProject: (projectId) => set({ activeProjectId: projectId }),
  toggleSidebar: () => set((s) => ({ sidebarCollapsed: !s.sidebarCollapsed })),

  setTheme: async (theme) => {
    applyThemeToDom(theme);
    await get().saveSettings({ theme });
  },

  saveSettings: async (patch) => {
    const next = { ...get().settings, ...patch, telemetryEnabled: false };
    set({ settings: next });
    if (patch.theme) applyThemeToDom(patch.theme);
    if (!get().isDesktop) return;
    try {
      const saved = await auraApi.updateSettings(next);
      set({ settings: saved });
    } catch (err) {
      get().pushToast({
        type: 'error',
        title: 'Could not save settings',
        message: String(err),
      });
    }
  },

  refreshSystemInfo: async () => {
    if (!get().isDesktop) return;
    try {
      const systemInfo = await auraApi.getSystemInfo();
      set({ systemInfo });
    } catch {
      // ignore
    }
  },

  refreshCacheStats: async () => {
    if (!get().isDesktop) return;
    try {
      const cacheCount = await auraApi.getCacheStats();
      set({ cacheCount });
    } catch {
      // ignore
    }
  },

  clearCache: async () => {
    if (!get().isDesktop) return;
    try {
      await auraApi.clearEmbeddingCache();
      set({ cacheCount: 0 });
      get().pushToast({ type: 'success', title: 'Embedding cache cleared' });
    } catch (err) {
      get().pushToast({ type: 'error', title: 'Failed to clear cache', message: String(err) });
    }
  },

  // ─── Models ────────────────────────────────────────────────────────────────

  refreshModels: async () => {
    if (!get().isDesktop) return;
    set({ modelsLoading: true });
    try {
      const models = await auraApi.listModels();
      set({ models, modelsLoading: false });
    } catch (err) {
      set({ modelsLoading: false });
      get().pushToast({ type: 'error', title: 'Failed to load models', message: String(err) });
    }
  },

  importModel: async (filePath, copyToAuraDir) => {
    if (!get().isDesktop) return null;
    try {
      const imported = await auraApi.importModel(filePath, copyToAuraDir);
      await get().refreshModels();
      if (!get().selectedModelId) {
        set({ selectedModelId: imported.id });
      }
      get().pushToast({
        type: 'success',
        title: 'Model imported',
        message: `${imported.name} (${imported.quantization})`,
      });
      return imported;
    } catch (err) {
      get().pushToast({ type: 'error', title: 'Model import failed', message: String(err) });
      return null;
    }
  },

  scanDirectory: async (dir) => {
    if (!get().isDesktop) return 0;
    try {
      const added = await auraApi.scanModelDirectory(dir);
      await get().refreshModels();
      get().pushToast({
        type: added.length > 0 ? 'success' : 'info',
        title: added.length > 0 ? `Found ${added.length} model(s)` : 'No new compatible models found',
      });
      return added.length;
    } catch (err) {
      get().pushToast({ type: 'error', title: 'Directory scan failed', message: String(err) });
      return 0;
    }
  },

  startModel: async (modelId) => {
    if (!get().isDesktop) return;
    try {
      await auraApi.startModel(modelId);
      set({ selectedModelId: modelId });
      await get().refreshModels();
      await get().refreshSystemInfo();
      get().pushToast({ type: 'success', title: 'Model started locally' });
    } catch (err) {
      await get().refreshModels();
      get().pushToast({ type: 'error', title: 'Failed to start model', message: String(err) });
    }
  },

  stopModel: async (modelId) => {
    if (!get().isDesktop) return;
    try {
      await auraApi.stopModel(modelId);
      await get().refreshModels();
      await get().refreshSystemInfo();
      get().pushToast({ type: 'info', title: 'Model unloaded and memory released' });
    } catch (err) {
      get().pushToast({ type: 'error', title: 'Failed to stop model', message: String(err) });
    }
  },

  deleteModel: async (modelId, deleteFromDisk) => {
    if (!get().isDesktop) return;
    try {
      await auraApi.deleteModel(modelId, deleteFromDisk);
      await get().refreshModels();
      if (get().selectedModelId === modelId) {
        const next = get().models[0]?.id ?? null;
        set({ selectedModelId: next });
      }
      get().pushToast({ type: 'info', title: 'Model removed' });
    } catch (err) {
      get().pushToast({ type: 'error', title: 'Failed to remove model', message: String(err) });
    }
  },

  setSelectedModelId: (modelId) => {
    set({ selectedModelId: modelId });
    const convId = get().activeConversationId;
    if (convId && get().isDesktop) {
      void auraApi.updateConversation({ conversationId: convId, modelId });
    }
  },

  // ─── Chat ──────────────────────────────────────────────────────────────────

  refreshConversations: async (search) => {
    if (!get().isDesktop) return;
    try {
      const conversations = await auraApi.listConversations(search);
      set({ conversations });
    } catch {
      // ignore
    }
  },

  newChat: async (kbId) => {
    if (!get().isDesktop) {
      set({ activeRoute: 'chat', activeConversationId: null, messages: [] });
      return null;
    }
    try {
      const conv = await auraApi.createConversation(
        'New Chat',
        get().selectedModelId,
        kbId !== undefined ? kbId : get().selectedKnowledgeBaseId,
      );
      set((s) => ({
        conversations: [conv, ...s.conversations],
        activeConversationId: conv.id,
        messages: [],
        pendingAttachments: [],
        activeRoute: 'chat',
      }));
      return conv;
    } catch (err) {
      get().pushToast({ type: 'error', title: 'Failed to create chat', message: String(err) });
      return null;
    }
  },

  openConversation: async (conversationId) => {
    if (!get().isDesktop) return;
    set({ activeConversationId: conversationId, messagesLoading: true, activeRoute: 'chat' });
    try {
      const messages = await auraApi.listMessages(conversationId);
      const conv = get().conversations.find((c) => c.id === conversationId);
      set({
        messages,
        messagesLoading: false,
        pendingAttachments: [],
        selectedModelId: conv?.modelId ?? get().selectedModelId,
        selectedKnowledgeBaseId: conv?.knowledgeBaseId ?? null,
      });
    } catch (err) {
      set({ messagesLoading: false });
      get().pushToast({ type: 'error', title: 'Failed to open chat', message: String(err) });
    }
  },

  renameConversation: async (conversationId, title) => {
    if (!get().isDesktop) return;
    try {
      const updated = await auraApi.updateConversation({ conversationId, title });
      set((s) => ({
        conversations: s.conversations.map((c) => (c.id === conversationId ? updated : c)),
      }));
    } catch (err) {
      get().pushToast({ type: 'error', title: 'Rename failed', message: String(err) });
    }
  },

  deleteConversation: async (conversationId) => {
    if (!get().isDesktop) return;
    try {
      await auraApi.deleteConversation(conversationId);
      set((s) => {
        const remaining = s.conversations.filter((c) => c.id !== conversationId);
        const isCurrent = s.activeConversationId === conversationId;
        return {
          conversations: remaining,
          activeConversationId: isCurrent ? null : s.activeConversationId,
          messages: isCurrent ? [] : s.messages,
        };
      });
    } catch (err) {
      get().pushToast({ type: 'error', title: 'Delete failed', message: String(err) });
    }
  },

  setSelectedKnowledgeBaseId: (kbId) => {
    set({ selectedKnowledgeBaseId: kbId });
    const convId = get().activeConversationId;
    if (convId && get().isDesktop) {
      void auraApi.updateConversation({ conversationId: convId, knowledgeBaseId: kbId });
    }
  },

  addAttachmentsFromPaths: async (paths) => {
    if (!get().isDesktop || paths.length === 0) return;
    for (const p of paths) {
      try {
        const att = await auraApi.addAttachment(p);
        set((s) => ({ pendingAttachments: [...s.pendingAttachments, att] }));
      } catch (err) {
        get().pushToast({ type: 'error', title: 'Attachment failed', message: String(err) });
      }
    }
  },

  removePendingAttachment: async (id) => {
    set((s) => ({ pendingAttachments: s.pendingAttachments.filter((a) => a.id !== id) }));
    if (get().isDesktop) {
      try {
        await auraApi.removeAttachment(id);
      } catch {
        // ignore
      }
    }
  },

  sendMessage: async (content) => {
    const trimmed = content.trim();
    const pending = get().pendingAttachments;
    if (!trimmed && pending.length === 0) return;

    if (!get().isDesktop) {
      get().pushToast({
        type: 'info',
        title: 'Desktop runtime required',
        message: 'Launch Aura via Tauri to send messages to local models.',
      });
      return;
    }

    let convId = get().activeConversationId;
    if (!convId) {
      const created = await get().newChat();
      if (!created) return;
      convId = created.id;
    }

    set((s) => ({
      pendingAttachments: [],
      streamingByConv: { ...s.streamingByConv, [convId!]: true },
    }));

    try {
      const userMsg = await auraApi.sendMessage({
        conversationId: convId,
        content: trimmed,
        modelId: get().selectedModelId,
        knowledgeBaseId: get().selectedKnowledgeBaseId,
        attachmentIds: pending.map((a) => a.id),
      });

      set((s) => ({
        messages: [...s.messages, userMsg],
      }));
      await get().refreshConversations();
    } catch (err) {
      set((s) => ({
        streamingByConv: { ...s.streamingByConv, [convId!]: false },
      }));
      get().pushToast({ type: 'error', title: 'Failed to send message', message: String(err) });
    }
  },

  stopGeneration: async (conversationId) => {
    const target = conversationId ?? get().activeConversationId;
    if (!target || !get().isDesktop) return;
    try {
      await auraApi.stopGeneration(target);
    } catch {
      // ignore
    }
  },

  regenerateResponse: async (assistantMessageId) => {
    const convId = get().activeConversationId;
    if (!convId || !get().isDesktop) return;
    set((s) => ({
      streamingByConv: { ...s.streamingByConv, [convId]: true },
    }));
    try {
      await auraApi.regenerateResponse({
        conversationId: convId,
        assistantMessageId,
        modelId: get().selectedModelId,
        knowledgeBaseId: get().selectedKnowledgeBaseId,
      });
      const updated = await auraApi.listMessages(convId);
      set({ messages: updated });
    } catch (err) {
      set((s) => ({
        streamingByConv: { ...s.streamingByConv, [convId]: false },
      }));
      get().pushToast({ type: 'error', title: 'Regenerate failed', message: String(err) });
    }
  },

  editAndResend: async (userMessageId, newContent) => {
    const convId = get().activeConversationId;
    if (!convId || !get().isDesktop) return;
    set((s) => ({
      streamingByConv: { ...s.streamingByConv, [convId]: true },
    }));
    try {
      await auraApi.editAndResend({
        conversationId: convId,
        userMessageId,
        newContent,
        modelId: get().selectedModelId,
        knowledgeBaseId: get().selectedKnowledgeBaseId,
      });
      const updated = await auraApi.listMessages(convId);
      set({ messages: updated });
    } catch (err) {
      set((s) => ({
        streamingByConv: { ...s.streamingByConv, [convId]: false },
      }));
      get().pushToast({ type: 'error', title: 'Edit failed', message: String(err) });
    }
  },

  // ─── RAG ───────────────────────────────────────────────────────────────────

  refreshKnowledgeBases: async () => {
    if (!get().isDesktop) return;
    try {
      const kbs = await auraApi.listKnowledgeBases();
      set({ knowledgeBases: kbs });
    } catch {
      // ignore
    }
  },

  selectKnowledgeBase: async (kbId) => {
    set({ activeKbId: kbId, documents: [] });
    if (!kbId || !get().isDesktop) return;
    try {
      const docs = await auraApi.listDocuments(kbId);
      set({ documents: docs });
    } catch (err) {
      get().pushToast({ type: 'error', title: 'Failed to load documents', message: String(err) });
    }
  },

  createKnowledgeBase: async (name, description) => {
    if (!get().isDesktop) return null;
    try {
      const kb = await auraApi.createKnowledgeBase(name, description);
      await get().refreshKnowledgeBases();
      set({ activeKbId: kb.id, documents: [] });
      get().pushToast({ type: 'success', title: 'Knowledge base created', message: kb.name });
      return kb;
    } catch (err) {
      get().pushToast({
        type: 'error',
        title: 'Could not create knowledge base',
        message: String(err),
      });
      return null;
    }
  },

  updateKnowledgeBase: async (id, name, description) => {
    if (!get().isDesktop) return;
    try {
      await auraApi.updateKnowledgeBase(id, name, description);
      await get().refreshKnowledgeBases();
    } catch (err) {
      get().pushToast({ type: 'error', title: 'Update failed', message: String(err) });
    }
  },

  deleteKnowledgeBase: async (id) => {
    if (!get().isDesktop) return;
    try {
      await auraApi.deleteKnowledgeBase(id);
      const remaining = get().knowledgeBases.filter((k) => k.id !== id);
      const nextId = get().activeKbId === id ? (remaining[0]?.id ?? null) : get().activeKbId;
      set({
        knowledgeBases: remaining,
        selectedKnowledgeBaseId:
          get().selectedKnowledgeBaseId === id ? null : get().selectedKnowledgeBaseId,
      });
      await get().selectKnowledgeBase(nextId);
      get().pushToast({ type: 'info', title: 'Knowledge base deleted' });
    } catch (err) {
      get().pushToast({ type: 'error', title: 'Delete failed', message: String(err) });
    }
  },

  importDocuments: async (kbId, paths) => {
    if (!get().isDesktop || paths.length === 0) return;
    try {
      await auraApi.importDocuments(kbId, paths);
      if (get().activeKbId === kbId) {
        const docs = await auraApi.listDocuments(kbId);
        set({ documents: docs });
      }
      await get().refreshKnowledgeBases();
      get().pushToast({
        type: 'info',
        title: `Indexing ${paths.length} document(s) locally`,
      });
    } catch (err) {
      get().pushToast({ type: 'error', title: 'Document import failed', message: String(err) });
    }
  },

  reindexDocument: async (documentId) => {
    if (!get().isDesktop) return;
    try {
      await auraApi.reindexDocument(documentId);
      if (get().activeKbId) {
        const docs = await auraApi.listDocuments(get().activeKbId!);
        set({ documents: docs });
      }
    } catch (err) {
      get().pushToast({ type: 'error', title: 'Re-index failed', message: String(err) });
    }
  },

  deleteDocument: async (documentId) => {
    if (!get().isDesktop) return;
    try {
      await auraApi.deleteDocument(documentId);
      set((s) => ({ documents: s.documents.filter((d) => d.id !== documentId) }));
      await get().refreshKnowledgeBases();
      get().pushToast({ type: 'info', title: 'Document deleted' });
    } catch (err) {
      get().pushToast({ type: 'error', title: 'Delete failed', message: String(err) });
    }
  },

  // ─── Event handlers ────────────────────────────────────────────────────────

  handleStreamEvent: (payload) => {
    const { conversationId, messageId, fullContent, citations } = payload;
    if (get().activeConversationId !== conversationId) return;

    set((s) => {
      const idx = s.messages.findIndex((m) => m.id === messageId);
      if (idx === -1) {
        const assistantMsg: ChatMessage = {
          id: messageId,
          conversationId,
          role: 'assistant',
          content: fullContent,
          modelId: s.selectedModelId,
          citations: citations as Citation[],
          attachments: [],
          tokenCount: null,
          generationMs: null,
          stopped: false,
          error: null,
          createdAt: Date.now(),
        };
        return { messages: [...s.messages, assistantMsg] };
      }
      const next = [...s.messages];
      next[idx] = {
        ...next[idx],
        content: fullContent,
        citations: citations.length > 0 ? citations : next[idx].citations,
      };
      return { messages: next };
    });
  },

  handleStreamDone: (payload) => {
    const {
      conversationId,
      messageId,
      fullContent,
      citations,
      stopped,
      error,
      tokenCount,
      generationMs,
    } = payload;
    set((s) => {
      const streamingByConv = { ...s.streamingByConv, [conversationId]: false };
      if (s.activeConversationId !== conversationId) {
        return { streamingByConv };
      }
      const idx = s.messages.findIndex((m) => m.id === messageId);
      if (idx === -1) {
        const msg: ChatMessage = {
          id: messageId,
          conversationId,
          role: 'assistant',
          content: fullContent,
          modelId: s.selectedModelId,
          citations,
          attachments: [],
          tokenCount,
          generationMs,
          stopped,
          error,
          createdAt: Date.now(),
        };
        return { streamingByConv, messages: [...s.messages, msg] };
      }
      const next = [...s.messages];
      next[idx] = {
        ...next[idx],
        content: fullContent,
        citations,
        stopped,
        error,
        tokenCount,
        generationMs,
      };
      return { streamingByConv, messages: next };
    });
    void get().refreshConversations();
  },

  handleRagProgress: (payload) => {
    set((s) => ({
      indexingProgress: {
        ...s.indexingProgress,
        [payload.documentId]: payload,
      },
    }));

    if (payload.stage === 'done' || payload.stage === 'error') {
      void get().refreshKnowledgeBases();
      void get().refreshCacheStats();
      if (get().activeKbId === payload.knowledgeBaseId) {
        void auraApi.listDocuments(payload.knowledgeBaseId).then((docs) => {
          set({ documents: docs });
        });
      }
      if (payload.stage === 'error') {
        get().pushToast({
          type: 'error',
          title: `Failed to index ${payload.filename}`,
          message: payload.message,
        });
      }
      // Clear progress chip shortly after completion
      window.setTimeout(() => {
        set((s) => {
          const copy = { ...s.indexingProgress };
          delete copy[payload.documentId];
          return { indexingProgress: copy };
        });
      }, 2200);
    }
  },

  handleModelStatus: (payload) => {
    set((s) => ({
      models: s.models.map((m) =>
        m.id === payload.modelId
          ? {
              ...m,
              status: payload.status,
              activePort: payload.port,
              lastError: payload.error,
            }
          : m,
      ),
    }));
  },

  pushToast: (toast) => {
    const id = `${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;
    set((s) => ({ toasts: [...s.toasts.slice(-4), { ...toast, id }] }));
    window.setTimeout(() => get().dismissToast(id), toast.type === 'error' ? 6000 : 3800);
  },

  dismissToast: (id) => {
    set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) }));
  },
}));
