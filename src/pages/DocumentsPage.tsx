import {
  AlertCircle,
  BookOpen,
  CheckCircle2,
  Eye,
  FileText,
  Loader2,
  Plus,
  RefreshCw,
  Search,
  Trash2,
  Upload,
} from 'lucide-react';
import { useState } from 'react';
import { Badge } from '@/components/common/Badge';
import { Button } from '@/components/common/Button';
import { EmptyState } from '@/components/common/EmptyState';
import { GlassCard } from '@/components/common/GlassCard';
import { Modal } from '@/components/common/Modal';
import { formatBytes } from '@/lib/format';
import { auraApi } from '@/lib/tauri';
import { useAuraStore } from '@/store/useAuraStore';
import { cn } from '@/lib/cn';
import type { DocumentChunk, DocumentRecord, SearchResult } from '@/types';

export function DocumentsPage() {
  const [createOpen, setCreateOpen] = useState(false);
  const [kbName, setKbName] = useState('');
  const [kbDesc, setKbDesc] = useState('');
  const [query, setQuery] = useState('');
  const [searching, setSearching] = useState(false);
  const [searchResults, setSearchResults] = useState<SearchResult[] | null>(null);
  const [chunksModalDoc, setChunksModalDoc] = useState<DocumentRecord | null>(null);
  const [chunks, setChunks] = useState<DocumentChunk[]>([]);

  const isDesktop = useAuraStore((s) => s.isDesktop);
  const knowledgeBases = useAuraStore((s) => s.knowledgeBases);
  const activeKbId = useAuraStore((s) => s.activeKbId);
  const documents = useAuraStore((s) => s.documents);
  const indexingProgress = useAuraStore((s) => s.indexingProgress);
  const selectKnowledgeBase = useAuraStore((s) => s.selectKnowledgeBase);
  const createKnowledgeBase = useAuraStore((s) => s.createKnowledgeBase);
  const deleteKnowledgeBase = useAuraStore((s) => s.deleteKnowledgeBase);
  const importDocuments = useAuraStore((s) => s.importDocuments);
  const reindexDocument = useAuraStore((s) => s.reindexDocument);
  const deleteDocument = useAuraStore((s) => s.deleteDocument);
  const pushToast = useAuraStore((s) => s.pushToast);

  const activeKb = knowledgeBases.find((k) => k.id === activeKbId) ?? null;

  const handleCreateKb = async () => {
    const trimmed = kbName.trim();
    if (!trimmed) return;
    await createKnowledgeBase(trimmed, kbDesc.trim());
    setKbName('');
    setKbDesc('');
    setCreateOpen(false);
  };

  const handleImportDocs = async () => {
    if (!isDesktop || !activeKbId) return;
    const paths = await auraApi.pickDocuments();
    if (paths.length > 0) {
      await importDocuments(activeKbId, paths);
    }
  };

  const handleSearch = async () => {
    if (!isDesktop || !activeKbId || !query.trim()) return;
    setSearching(true);
    try {
      const results = await auraApi.searchKnowledgeBase(activeKbId, query.trim());
      setSearchResults(results);
    } catch (err) {
      pushToast({ type: 'error', title: 'Search failed', message: String(err) });
    } finally {
      setSearching(false);
    }
  };

  const openChunks = async (doc: DocumentRecord) => {
    setChunksModalDoc(doc);
    setChunks([]);
    if (!isDesktop) return;
    try {
      const list = await auraApi.listDocumentChunks(doc.id);
      setChunks(list);
    } catch {
      // ignore
    }
  };

  return (
    <div className="h-full flex min-h-0">
      {/* Knowledge base sidebar list */}
      <div className="w-64 shrink-0 border-r border-[var(--aura-glass-border)] glass-subtle rounded-none flex flex-col p-3 gap-3">
        <div className="flex items-center justify-between px-1">
          <span className="text-xs font-semibold uppercase tracking-wider text-aura-inkSubtle">
            Knowledge Bases
          </span>
          <Button
            variant="ghost"
            size="icon"
            onClick={() => setCreateOpen(true)}
            title="New knowledge base"
            aria-label="New knowledge base"
          >
            <Plus className="h-4 w-4" />
          </Button>
        </div>

        <div className="flex-1 overflow-y-auto space-y-1">
          {knowledgeBases.length === 0 ? (
            <p className="text-xs text-aura-inkSubtle px-2 py-4">
              Create a knowledge base to start indexing local files.
            </p>
          ) : (
            knowledgeBases.map((kb) => {
              const selected = kb.id === activeKbId;
              return (
                <button
                  key={kb.id}
                  type="button"
                  onClick={() => {
                    setSearchResults(null);
                    void selectKnowledgeBase(kb.id);
                  }}
                  className={cn(
                    'w-full text-left p-2.5 rounded-xl transition-all cursor-pointer border',
                    selected
                      ? 'bg-aura-accent/15 border-aura-accent/25 text-aura-ink'
                      : 'border-transparent hover:bg-black/[0.04] dark:hover:bg-white/[0.06] text-aura-inkMuted',
                  )}
                >
                  <div className="flex items-center gap-2">
                    <BookOpen className="h-3.5 w-3.5 shrink-0 text-aura-accent" />
                    <span className="text-xs font-semibold truncate">{kb.name}</span>
                  </div>
                  <p className="text-[10px] text-aura-inkSubtle mt-1">
                    {kb.documentCount} doc{kb.documentCount === 1 ? '' : 's'} · {kb.chunkCount}{' '}
                    chunks
                  </p>
                </button>
              );
            })
          )}
        </div>
      </div>

      {/* Main panel */}
      <div className="flex-1 min-w-0 overflow-y-auto p-6">
        {!activeKb ? (
          <GlassCard className="max-w-xl mx-auto mt-10">
            <EmptyState
              icon={<BookOpen className="h-6 w-6" />}
              title="No knowledge base selected"
              description="Organize PDF, DOCX, TXT, Markdown, CSV, and JSON files into local knowledge bases for semantic search and cited answers. Files are never uploaded."
              action={
                <Button variant="primary" onClick={() => setCreateOpen(true)}>
                  <Plus className="h-4 w-4" />
                  <span>Create Knowledge Base</span>
                </Button>
              }
            />
          </GlassCard>
        ) : (
          <div className="max-w-4xl mx-auto space-y-6">
            <div className="flex flex-wrap items-start justify-between gap-4">
              <div>
                <h1 className="text-xl font-semibold text-aura-ink">{activeKb.name}</h1>
                <p className="text-xs text-aura-inkMuted mt-1">
                  {activeKb.description || 'Local document index · never uploaded'}
                </p>
              </div>
              <div className="flex items-center gap-2">
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={() => void deleteKnowledgeBase(activeKb.id)}
                >
                  <Trash2 className="h-3.5 w-3.5 text-rose-500" />
                  <span>Delete KB</span>
                </Button>
                <Button
                  variant="primary"
                  onClick={() => void handleImportDocs()}
                  disabled={!isDesktop}
                >
                  <Upload className="h-4 w-4" />
                  <span>Import Files</span>
                </Button>
              </div>
            </div>

            {/* Semantic search test bar */}
            <GlassCard className="p-3.5 space-y-3">
              <div className="flex items-center gap-2">
                <div className="relative flex-1">
                  <Search className="h-4 w-4 text-aura-inkSubtle absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
                  <input
                    value={query}
                    onChange={(e) => setQuery(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter') void handleSearch();
                    }}
                    placeholder="Test semantic search across this knowledge base…"
                    className="w-full h-9 pl-9 pr-3 rounded-xl glass-input text-xs select-text"
                  />
                </div>
                <Button
                  variant="secondary"
                  size="sm"
                  onClick={() => void handleSearch()}
                  disabled={searching || !query.trim() || !isDesktop}
                >
                  {searching ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : 'Search'}
                </Button>
              </div>

              {searchResults !== null && (
                <div className="space-y-2 pt-1">
                  <div className="flex items-center justify-between text-[11px] text-aura-inkSubtle">
                    <span>{searchResults.length} matching chunk(s)</span>
                    <button
                      type="button"
                      onClick={() => setSearchResults(null)}
                      className="hover:text-aura-ink cursor-pointer"
                    >
                      Clear
                    </button>
                  </div>
                  {searchResults.length === 0 ? (
                    <p className="text-xs text-aura-inkMuted py-2">
                      No chunks exceeded the similarity threshold.
                    </p>
                  ) : (
                    searchResults.map((res, i) => (
                      <div
                        key={res.chunk.id}
                        className="glass-subtle rounded-xl p-3 text-xs space-y-1"
                      >
                        <div className="flex items-center justify-between gap-2">
                          <span className="font-semibold text-aura-ink truncate">
                            [{i + 1}] {res.chunk.filename}
                            {res.chunk.page !== null ? ` · Page ${res.chunk.page}` : ''}
                            {res.chunk.section ? ` · ${res.chunk.section}` : ''}
                          </span>
                          <Badge tone="accent">{Math.round(res.score * 100)}%</Badge>
                        </div>
                        <p className="text-aura-inkMuted leading-relaxed line-clamp-3 select-text">
                          {res.chunk.content}
                        </p>
                      </div>
                    ))
                  )}
                </div>
              )}
            </GlassCard>

            {/* Documents list */}
            {documents.length === 0 ? (
              <GlassCard>
                <EmptyState
                  icon={<FileText className="h-6 w-6" />}
                  title="No documents yet"
                  description="Import PDF, DOCX, TXT, Markdown, CSV, or JSON files. Aura parses, chunks, and embeds them locally inside SQLite."
                  action={
                    <Button
                      variant="primary"
                      onClick={() => void handleImportDocs()}
                      disabled={!isDesktop}
                    >
                      <Upload className="h-4 w-4" />
                      <span>Import Documents</span>
                    </Button>
                  }
                />
              </GlassCard>
            ) : (
              <div className="space-y-2.5">
                {documents.map((doc) => {
                  const prog = indexingProgress[doc.id];
                  return (
                    <GlassCard key={doc.id} className="p-4 space-y-2">
                      <div className="flex flex-wrap items-center justify-between gap-3">
                        <div className="min-w-0 flex-1 space-y-1">
                          <div className="flex flex-wrap items-center gap-2">
                            <FileText className="h-4 w-4 text-aura-accent shrink-0" />
                            <span className="text-sm font-medium text-aura-ink truncate">
                              {doc.filename}
                            </span>
                            <Badge>{doc.fileType.toUpperCase()}</Badge>
                            {doc.status === 'indexed' && (
                              <Badge tone="success">
                                <CheckCircle2 className="h-3 w-3" />
                                Indexed
                              </Badge>
                            )}
                            {(doc.status === 'indexing' || doc.status === 'pending' || prog) && (
                              <Badge tone="warning">
                                <Loader2 className="h-3 w-3 animate-spin" />
                                Indexing
                              </Badge>
                            )}
                            {doc.status === 'error' && (
                              <Badge tone="danger">
                                <AlertCircle className="h-3 w-3" />
                                Error
                              </Badge>
                            )}
                          </div>
                          <div className="flex flex-wrap gap-x-4 text-[11px] text-aura-inkSubtle">
                            <span>{formatBytes(doc.fileSize)}</span>
                            {doc.pageCount !== null && <span>{doc.pageCount} pages</span>}
                            <span>{doc.chunkCount} chunks</span>
                            <span className="font-mono">{doc.embeddingModel}</span>
                          </div>
                        </div>

                        <div className="flex items-center gap-1.5 shrink-0">
                          {doc.status === 'indexed' && (
                            <Button
                              variant="ghost"
                              size="icon"
                              onClick={() => void openChunks(doc)}
                              title="Inspect chunks"
                              aria-label="Inspect chunks"
                            >
                              <Eye className="h-4 w-4" />
                            </Button>
                          )}
                          <Button
                            variant="ghost"
                            size="icon"
                            onClick={() => void reindexDocument(doc.id)}
                            title="Re-index document"
                            aria-label="Re-index document"
                          >
                            <RefreshCw className="h-4 w-4" />
                          </Button>
                          <Button
                            variant="ghost"
                            size="icon"
                            onClick={() => void deleteDocument(doc.id)}
                            title="Delete document"
                            aria-label="Delete document"
                          >
                            <Trash2 className="h-4 w-4 text-aura-inkSubtle hover:text-rose-500" />
                          </Button>
                        </div>
                      </div>

                      {prog && (
                        <div className="space-y-1 pt-1">
                          <div className="h-1.5 w-full rounded-full bg-black/[0.08] dark:bg-white/[0.08] overflow-hidden">
                            <div
                              className="h-full bg-aura-accent rounded-full transition-all duration-200"
                              style={{ width: `${Math.round(prog.progress * 100)}%` }}
                            />
                          </div>
                          <p className="text-[11px] text-aura-inkSubtle">{prog.message}</p>
                        </div>
                      )}

                      {doc.errorMessage && (
                        <p className="text-xs text-rose-500 flex items-start gap-1.5 pt-1">
                          <AlertCircle className="h-3.5 w-3.5 shrink-0 mt-0.5" />
                          <span>{doc.errorMessage}</span>
                        </p>
                      )}
                    </GlassCard>
                  );
                })}
              </div>
            )}
          </div>
        )}
      </div>

      {/* Create KB modal */}
      <Modal
        open={createOpen}
        title="New Knowledge Base"
        onClose={() => setCreateOpen(false)}
        footer={
          <>
            <Button variant="ghost" onClick={() => setCreateOpen(false)}>
              Cancel
            </Button>
            <Button
              variant="primary"
              onClick={() => void handleCreateKb()}
              disabled={!kbName.trim()}
            >
              Create
            </Button>
          </>
        }
      >
        <div className="space-y-3">
          <div>
            <label className="block text-xs font-medium text-aura-inkMuted mb-1">Name</label>
            <input
              value={kbName}
              onChange={(e) => setKbName(e.target.value)}
              placeholder="e.g. Research Notes"
              className="w-full h-9 px-3 rounded-xl glass-input text-sm select-text"
              autoFocus
            />
          </div>
          <div>
            <label className="block text-xs font-medium text-aura-inkMuted mb-1">Description</label>
            <textarea
              value={kbDesc}
              onChange={(e) => setKbDesc(e.target.value)}
              rows={2}
              placeholder="Optional description"
              className="w-full px-3 py-2 rounded-xl glass-input text-sm resize-none select-text"
            />
          </div>
        </div>
      </Modal>

      {/* Inspect Chunks modal */}
      <Modal
        open={chunksModalDoc !== null}
        title={chunksModalDoc ? `Chunks · ${chunksModalDoc.filename}` : 'Chunks'}
        onClose={() => setChunksModalDoc(null)}
      >
        <div className="max-h-96 overflow-y-auto space-y-2.5 pr-1">
          {chunks.length === 0 ? (
            <p className="text-xs text-aura-inkSubtle py-4 text-center">No chunks found.</p>
          ) : (
            chunks.map((c) => (
              <div key={c.id} className="glass-subtle rounded-xl p-3 text-xs space-y-1">
                <div className="flex items-center justify-between text-[11px] text-aura-inkSubtle">
                  <span>
                    Chunk #{c.chunkIndex + 1}
                    {c.page !== null ? ` · Page ${c.page}` : ''}
                    {c.section ? ` · ${c.section}` : ''}
                  </span>
                  <span>~{c.tokenCount} tok</span>
                </div>
                <p className="text-aura-inkMuted leading-relaxed whitespace-pre-wrap select-text">
                  {c.content}
                </p>
              </div>
            ))
          )}
        </div>
      </Modal>
    </div>
  );
}
