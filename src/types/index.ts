export type PageRoute =
  | 'welcome'
  | 'chat'
  | 'projects'
  | 'skills'
  | 'teamwork'
  | 'models'
  | 'documents'
  | 'history'
  | 'settings';

export type ThemeMode = 'dark' | 'light' | 'system';

export type ModelStatus = 'stopped' | 'starting' | 'running' | 'unloading' | 'error';

export interface AppSettings {
  theme: ThemeMode;
  defaultModelId: string | null;
  modelDirectories: string[];
  vedhCliPath: string | null;
  systemPrompt: string;
  temperature: number;
  topP: number;
  maxTokens: number;
  contextLength: number;
  gpuLayers: number;
  chunkSize: number;
  chunkOverlap: number;
  ragTopK: number;
  ragMinScore: number;
  embeddingModelId: string | null;
  onboardingCompleted: boolean;
  localOnlyMode: boolean;
  telemetryEnabled: boolean;
}

export interface SystemInfo {
  os: string;
  arch: string;
  totalMemoryBytes: number;
  availableMemoryBytes: number;
  cpuCores: number;
  diskFreeBytes: number;
  dataDir: string;
  vedhCliDetected: string | null;
  appVersion: string;
}

export interface ModelRecord {
  id: string;
  name: string;
  filePath: string;
  fileSize: number;
  architecture: string;
  quantization: string;
  contextLength: number;
  embeddingLength: number | null;
  parameterCount: string | null;
  estimatedRamBytes: number;
  status: ModelStatus;
  lastError: string | null;
  isEmbedding: boolean;
  copiedLocally: boolean;
  activePort: number | null;
  createdAt: number;
  lastUsedAt: number | null;
}

export interface Conversation {
  id: string;
  title: string;
  modelId: string | null;
  knowledgeBaseId: string | null;
  systemPrompt: string | null;
  messageCount: number;
  lastMessagePreview: string | null;
  createdAt: number;
  updatedAt: number;
}

export interface Attachment {
  id: string;
  messageId: string | null;
  filename: string;
  mimeType: string;
  fileSize: number;
  storagePath: string;
  extractedText: string | null;
  isImage: boolean;
  createdAt: number;
}

export interface Citation {
  index: number;
  documentId: string;
  filename: string;
  knowledgeBaseId: string;
  page: number | null;
  section: string | null;
  chunkIndex: number;
  snippet: string;
  score: number;
}

export interface ChatMessage {
  id: string;
  conversationId: string;
  role: 'user' | 'assistant' | 'system';
  content: string;
  modelId: string | null;
  citations: Citation[];
  attachments: Attachment[];
  tokenCount: number | null;
  generationMs: number | null;
  stopped: boolean;
  error: string | null;
  createdAt: number;
}

export interface KnowledgeBase {
  id: string;
  name: string;
  description: string;
  documentCount: number;
  chunkCount: number;
  createdAt: number;
  updatedAt: number;
}

export interface DocumentRecord {
  id: string;
  knowledgeBaseId: string;
  filename: string;
  fileType: string;
  sourcePath: string;
  storagePath: string;
  fileSize: number;
  contentHash: string;
  status: 'pending' | 'indexing' | 'indexed' | 'error';
  errorMessage: string | null;
  pageCount: number | null;
  chunkCount: number;
  embeddingModel: string;
  createdAt: number;
  indexedAt: number | null;
}

export interface DocumentChunk {
  id: string;
  knowledgeBaseId: string;
  documentId: string;
  filename: string;
  chunkIndex: number;
  content: string;
  page: number | null;
  section: string | null;
  tokenCount: number;
  embeddingModel: string;
}

export interface SearchResult {
  chunk: DocumentChunk;
  score: number;
}

export interface StreamEventPayload {
  conversationId: string;
  messageId: string;
  delta: string;
  fullContent: string;
  citations: Citation[];
}

export interface StreamDonePayload {
  conversationId: string;
  messageId: string;
  fullContent: string;
  citations: Citation[];
  stopped: boolean;
  error: string | null;
  tokenCount: number | null;
  generationMs: number | null;
}

export interface IndexingProgressPayload {
  documentId: string;
  knowledgeBaseId: string;
  filename: string;
  stage: 'parsing' | 'chunking' | 'embedding' | 'storing' | 'done' | 'error';
  progress: number;
  message: string;
}

export interface ModelStatusPayload {
  modelId: string;
  status: ModelStatus;
  port: number | null;
  error: string | null;
}

export interface ToastItem {
  id: string;
  type: 'info' | 'success' | 'warning' | 'error';
  title: string;
  message?: string;
}

export type SkillStatus = 'ready' | 'coming-soon';

export interface AuraSkill {
  id: string;
  name: string;
  description: string;
  category: 'Development' | 'Research' | 'Documents' | 'Productivity';
  icon: string;
  status: SkillStatus;
  enabled: boolean;
}

export type TeamAgentRole = 'Coordinator' | 'Researcher' | 'Developer' | 'Tester' | 'Auditor';

export interface TeamAgent {
  id: string;
  name: string;
  role: TeamAgentRole;
  model: string;
  status: 'idle' | 'working' | 'done';
}

export interface TeamTask {
  id: string;
  title: string;
  description: string;
  assigneeId: string;
  status: 'backlog' | 'in-progress' | 'review' | 'done';
}

export interface AuraProject {
  id: string;
  name: string;
  description: string;
  updatedAt: number;
  taskCount: number;
  agentCount: number;
}
