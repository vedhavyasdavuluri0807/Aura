import { ChevronDown, Cpu, Loader2, Play, Square } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { useAuraStore } from '@/store/useAuraStore';
import { cn } from '@/lib/cn';

export function ModelSelector() {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  const models = useAuraStore((s) => s.models);
  const selectedModelId = useAuraStore((s) => s.selectedModelId);
  const setSelectedModelId = useAuraStore((s) => s.setSelectedModelId);
  const startModel = useAuraStore((s) => s.startModel);
  const stopModel = useAuraStore((s) => s.stopModel);
  const setRoute = useAuraStore((s) => s.setRoute);

  const chatModels = models.filter((m) => !m.isEmbedding);
  const selected = chatModels.find((m) => m.id === selectedModelId) ?? null;

  useEffect(() => {
    const onOutside = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    document.addEventListener('mousedown', onOutside);
    return () => document.removeEventListener('mousedown', onOutside);
  }, []);

  return (
    <div ref={ref} className="relative">
      <button
        type="button"
        onClick={() => setOpen((v) => !v)}
        className="flex items-center gap-2 h-8 px-3 rounded-xl glass-subtle text-xs font-medium text-aura-ink hover:bg-black/[0.04] dark:hover:bg-white/[0.08] transition-colors cursor-pointer max-w-[260px]"
      >
        <span
          className={cn(
            'h-2 w-2 rounded-full shrink-0',
            selected?.status === 'running'
              ? 'bg-emerald-400'
              : selected?.status === 'starting'
                ? 'bg-amber-400 animate-pulse'
                : 'bg-slate-400/60',
          )}
        />
        <span className="truncate">{selected ? selected.name : 'Select model'}</span>
        {selected && (
          <span className="text-[10px] text-aura-inkSubtle shrink-0">{selected.quantization}</span>
        )}
        <ChevronDown className="h-3.5 w-3.5 text-aura-inkSubtle shrink-0" />
      </button>

      {open && (
        <div className="absolute left-0 top-10 z-40 w-80 glass-panel-strong rounded-2xl p-1.5 animate-aura-fade-in">
          {chatModels.length === 0 ? (
            <div className="p-3 text-center">
              <Cpu className="h-5 w-5 mx-auto text-aura-inkSubtle mb-1.5" />
              <p className="text-xs text-aura-inkMuted">No models imported yet.</p>
              <button
                type="button"
                onClick={() => {
                  setOpen(false);
                  setRoute('models');
                }}
                className="mt-2 text-xs font-medium text-aura-accent hover:underline cursor-pointer"
              >
                Import a local model
              </button>
            </div>
          ) : (
            <div className="space-y-0.5 max-h-72 overflow-y-auto">
              {chatModels.map((m) => {
                const isSelected = m.id === selectedModelId;
                return (
                  <div
                    key={m.id}
                    className={cn(
                      'flex items-center gap-2 px-2.5 py-2 rounded-xl transition-colors',
                      isSelected
                        ? 'bg-aura-accent/14 border border-aura-accent/25'
                        : 'hover:bg-black/[0.04] dark:hover:bg-white/[0.06] border border-transparent',
                    )}
                  >
                    <button
                      type="button"
                      onClick={() => {
                        setSelectedModelId(m.id);
                        setOpen(false);
                      }}
                      className="flex-1 min-w-0 text-left cursor-pointer"
                    >
                      <div className="flex items-center gap-1.5">
                        <span
                          className={cn(
                            'h-1.5 w-1.5 rounded-full shrink-0',
                            m.status === 'running'
                              ? 'bg-emerald-400'
                              : m.status === 'error'
                                ? 'bg-rose-400'
                                : 'bg-slate-400/60',
                          )}
                        />
                        <span className="text-xs font-medium text-aura-ink truncate">{m.name}</span>
                      </div>
                      <p className="text-[10px] text-aura-inkSubtle mt-0.5 truncate">
                        {m.quantization} · {m.architecture}
                      </p>
                    </button>

                    {m.status === 'starting' || m.status === 'unloading' ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin text-aura-accent shrink-0" />
                    ) : m.status === 'running' ? (
                      <button
                        type="button"
                        onClick={() => void stopModel(m.id)}
                        className="h-7 w-7 rounded-lg flex items-center justify-center text-rose-500 hover:bg-rose-500/15 cursor-pointer"
                        title="Stop and unload"
                      >
                        <Square className="h-3 w-3" />
                      </button>
                    ) : (
                      <button
                        type="button"
                        onClick={() => void startModel(m.id)}
                        className="h-7 w-7 rounded-lg flex items-center justify-center text-emerald-500 hover:bg-emerald-500/15 cursor-pointer"
                        title="Start model"
                      >
                        <Play className="h-3 w-3" />
                      </button>
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
