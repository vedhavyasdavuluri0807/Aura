import {
  AlertCircle,
  Cpu,
  FolderOpen,
  FolderSearch,
  HardDrive,
  Loader2,
  MemoryStick,
  Play,
  Plus,
  Square,
  Trash2,
} from 'lucide-react';
import { useState } from 'react';
import { Badge } from '@/components/common/Badge';
import { Button } from '@/components/common/Button';
import { EmptyState } from '@/components/common/EmptyState';
import { GlassCard } from '@/components/common/GlassCard';
import { Modal } from '@/components/common/Modal';
import { formatBytes, formatContextLength } from '@/lib/format';
import { auraApi } from '@/lib/tauri';
import { useAuraStore } from '@/store/useAuraStore';
import type { ModelRecord } from '@/types';

export function ModelsPage() {
  const [copyOnImport, setCopyOnImport] = useState(false);
  const [deleteTarget, setDeleteTarget] = useState<ModelRecord | null>(null);
  const [deleteFile, setDeleteFile] = useState(false);

  const isDesktop = useAuraStore((s) => s.isDesktop);
  const models = useAuraStore((s) => s.models);
  const settings = useAuraStore((s) => s.settings);
  const systemInfo = useAuraStore((s) => s.systemInfo);
  const importModel = useAuraStore((s) => s.importModel);
  const scanDirectory = useAuraStore((s) => s.scanDirectory);
  const startModel = useAuraStore((s) => s.startModel);
  const stopModel = useAuraStore((s) => s.stopModel);
  const deleteModel = useAuraStore((s) => s.deleteModel);
  const saveSettings = useAuraStore((s) => s.saveSettings);

  const handleImport = async () => {
    if (!isDesktop) return;
    const path = await auraApi.pickModelFile();
    if (path) {
      await importModel(path, copyOnImport);
    }
  };

  const handleAddDirectory = async () => {
    if (!isDesktop) return;
    const dir = await auraApi.pickDirectory('Select Models Directory');
    if (!dir) return;
    if (!settings.modelDirectories.includes(dir)) {
      await saveSettings({ modelDirectories: [...settings.modelDirectories, dir] });
    }
    await scanDirectory(dir);
  };

  const statusBadge = (model: ModelRecord) => {
    switch (model.status) {
      case 'running':
        return <Badge tone="success">Running</Badge>;
      case 'starting':
        return <Badge tone="warning">Starting…</Badge>;
      case 'unloading':
        return <Badge tone="warning">Unloading…</Badge>;
      case 'error':
        return <Badge tone="danger">Error</Badge>;
      default:
        return <Badge tone="neutral">Stopped</Badge>;
    }
  };

  return (
    <div className="h-full overflow-y-auto px-6 py-6">
      <div className="max-w-5xl mx-auto space-y-6">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div>
            <h1 className="text-xl font-semibold text-aura-ink">Models</h1>
            <p className="text-xs text-aura-inkMuted mt-1">
              Manage local GGUF models and memory allocation.
            </p>
          </div>
          <div className="flex items-center gap-2">
            <label className="hidden sm:flex items-center gap-2 text-xs text-aura-inkMuted mr-2 cursor-pointer">
              <input
                type="checkbox"
                checked={copyOnImport}
                onChange={(e) => setCopyOnImport(e.target.checked)}
                className="rounded accent-aura-accent"
              />
              <span>Copy to Aura folder</span>
            </label>
            <Button
              variant="secondary"
              onClick={() => void handleAddDirectory()}
              disabled={!isDesktop}
            >
              <FolderSearch className="h-4 w-4" />
              <span>Scan Folder</span>
            </Button>
            <Button variant="primary" onClick={() => void handleImport()} disabled={!isDesktop}>
              <Plus className="h-4 w-4" />
              <span>Import GGUF</span>
            </Button>
          </div>
        </div>

        {/* System capacity bar */}
        {systemInfo && (
          <GlassCard
            subtle
            className="p-4 flex flex-wrap items-center justify-between gap-4 text-xs"
          >
            <div className="flex items-center gap-2.5">
              <MemoryStick className="h-4 w-4 text-aura-accent" />
              <span className="text-aura-inkMuted">
                Available RAM:{' '}
                <strong className="text-aura-ink">
                  {formatBytes(systemInfo.availableMemoryBytes)}
                </strong>{' '}
                / {formatBytes(systemInfo.totalMemoryBytes)}
              </span>
            </div>
            <div className="flex items-center gap-2.5">
              <HardDrive className="h-4 w-4 text-sky-400" />
              <span className="text-aura-inkMuted">
                Free Storage:{' '}
                <strong className="text-aura-ink">{formatBytes(systemInfo.diskFreeBytes)}</strong>
              </span>
            </div>
            <div className="flex items-center gap-2.5">
              <Cpu className="h-4 w-4 text-emerald-400" />
              <span className="text-aura-inkMuted">
                Runtime:{' '}
                <strong className="text-aura-ink">
                  {systemInfo.llamaServerDetected ? 'llama-server ready' : 'llama-server missing'}
                </strong>
              </span>
            </div>
          </GlassCard>
        )}

        {/* Models list */}
        {models.length === 0 ? (
          <GlassCard>
            <EmptyState
              icon={<Cpu className="h-6 w-6" />}
              title="No models imported"
              description="Import a local .gguf file or scan a folder containing GGUF models. Aura remains fully usable for document indexing and search without a model."
              action={
                <Button variant="primary" onClick={() => void handleImport()} disabled={!isDesktop}>
                  <Plus className="h-4 w-4" />
                  <span>Import GGUF Model</span>
                </Button>
              }
            />
          </GlassCard>
        ) : (
          <div className="space-y-3">
            {models.map((m) => {
              const busy = m.status === 'starting' || m.status === 'unloading';
              const lowRam =
                systemInfo !== null &&
                m.status !== 'running' &&
                m.estimatedRamBytes > systemInfo.availableMemoryBytes;

              return (
                <GlassCard key={m.id} className="p-4">
                  <div className="flex flex-wrap items-start justify-between gap-4">
                    <div className="min-w-0 flex-1 space-y-1.5">
                      <div className="flex flex-wrap items-center gap-2">
                        <h3 className="text-sm font-semibold text-aura-ink truncate">{m.name}</h3>
                        {statusBadge(m)}
                        {m.isEmbedding && <Badge tone="accent">Embedding</Badge>}
                      </div>

                      <div className="flex flex-wrap gap-x-4 gap-y-1 text-xs text-aura-inkMuted">
                        <span>
                          Size: <strong className="text-aura-ink">{formatBytes(m.fileSize)}</strong>
                        </span>
                        <span>
                          Quant: <strong className="text-aura-ink">{m.quantization}</strong>
                        </span>
                        <span>
                          Context:{' '}
                          <strong className="text-aura-ink">
                            {formatContextLength(m.contextLength)}
                          </strong>
                        </span>
                        <span>
                          Arch: <strong className="text-aura-ink">{m.architecture}</strong>
                        </span>
                        <span>
                          Est. RAM:{' '}
                          <strong className="text-aura-ink">
                            {formatBytes(m.estimatedRamBytes)}
                          </strong>
                        </span>
                        {m.activePort && (
                          <span className="text-emerald-500">127.0.0.1:{m.activePort}</span>
                        )}
                      </div>

                      <p
                        className="text-[11px] text-aura-inkSubtle truncate font-mono"
                        title={m.filePath}
                      >
                        {m.filePath}
                      </p>

                      {lowRam && (
                        <p className="inline-flex items-center gap-1.5 text-[11px] text-amber-500 pt-0.5">
                          <AlertCircle className="h-3.5 w-3.5 shrink-0" />
                          <span>Estimated memory exceeds currently available RAM.</span>
                        </p>
                      )}

                      {m.lastError && (
                        <p className="inline-flex items-start gap-1.5 text-xs text-rose-500 pt-0.5">
                          <AlertCircle className="h-3.5 w-3.5 shrink-0 mt-0.5" />
                          <span className="break-words">{m.lastError}</span>
                        </p>
                      )}
                    </div>

                    <div className="flex items-center gap-2 shrink-0">
                      {m.status === 'running' ? (
                        <Button
                          variant="secondary"
                          size="sm"
                          onClick={() => void stopModel(m.id)}
                          disabled={busy}
                        >
                          <Square className="h-3.5 w-3.5 text-rose-500" />
                          <span>Unload</span>
                        </Button>
                      ) : (
                        <Button
                          variant="primary"
                          size="sm"
                          onClick={() => void startModel(m.id)}
                          disabled={busy}
                        >
                          {busy ? (
                            <Loader2 className="h-3.5 w-3.5 animate-spin" />
                          ) : (
                            <Play className="h-3.5 w-3.5" />
                          )}
                          <span>{busy ? 'Loading…' : 'Start'}</span>
                        </Button>
                      )}
                      <Button
                        variant="ghost"
                        size="icon"
                        onClick={() => {
                          setDeleteTarget(m);
                          setDeleteFile(false);
                        }}
                        title="Delete model"
                        aria-label="Delete model"
                      >
                        <Trash2 className="h-4 w-4 text-aura-inkSubtle hover:text-rose-500" />
                      </Button>
                    </div>
                  </div>
                </GlassCard>
              );
            })}
          </div>
        )}

        {/* Configured directories */}
        <GlassCard subtle className="p-4 space-y-3">
          <div className="flex items-center justify-between">
            <h2 className="text-xs font-semibold uppercase tracking-wider text-aura-inkSubtle">
              Watched Model Directories
            </h2>
            <Button
              variant="ghost"
              size="sm"
              onClick={() => void handleAddDirectory()}
              disabled={!isDesktop}
            >
              <FolderOpen className="h-3.5 w-3.5" />
              <span>Add Folder</span>
            </Button>
          </div>
          {settings.modelDirectories.length === 0 ? (
            <p className="text-xs text-aura-inkSubtle">No extra model folders configured.</p>
          ) : (
            <div className="space-y-1.5">
              {settings.modelDirectories.map((dir) => (
                <div
                  key={dir}
                  className="flex items-center justify-between gap-2 px-3 py-2 rounded-lg glass-subtle text-xs"
                >
                  <span className="font-mono text-aura-inkMuted truncate">{dir}</span>
                  <div className="flex items-center gap-1.5 shrink-0">
                    <Button variant="ghost" size="sm" onClick={() => void scanDirectory(dir)}>
                      Rescan
                    </Button>
                    <Button
                      variant="ghost"
                      size="icon"
                      onClick={() =>
                        void saveSettings({
                          modelDirectories: settings.modelDirectories.filter((d) => d !== dir),
                        })
                      }
                      aria-label="Remove directory"
                    >
                      <Trash2 className="h-3.5 w-3.5 text-aura-inkSubtle hover:text-rose-500" />
                    </Button>
                  </div>
                </div>
              ))}
            </div>
          )}
        </GlassCard>
      </div>

      <Modal
        open={deleteTarget !== null}
        title="Remove model"
        onClose={() => setDeleteTarget(null)}
        footer={
          <>
            <Button variant="ghost" onClick={() => setDeleteTarget(null)}>
              Cancel
            </Button>
            <Button
              variant="danger"
              onClick={() => {
                if (deleteTarget) {
                  void deleteModel(deleteTarget.id, deleteFile);
                }
                setDeleteTarget(null);
              }}
            >
              Remove
            </Button>
          </>
        }
      >
        <div className="space-y-3 text-sm text-aura-inkMuted">
          <p>
            Remove <strong className="text-aura-ink">{deleteTarget?.name}</strong> from Aura? If it
            is running, it will be stopped and unloaded first.
          </p>
          {deleteTarget?.copiedLocally && (
            <label className="flex items-center gap-2 text-xs cursor-pointer">
              <input
                type="checkbox"
                checked={deleteFile}
                onChange={(e) => setDeleteFile(e.target.checked)}
                className="accent-rose-500"
              />
              <span>Also delete the copied .gguf file from Aura storage</span>
            </label>
          )}
        </div>
      </Modal>
    </div>
  );
}
