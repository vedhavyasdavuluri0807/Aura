import { Lock, Loader2 } from 'lucide-react';
import { useAuraStore } from '@/store/useAuraStore';

export function StatusBar() {
  const models = useAuraStore((s) => s.models);
  const indexingProgress = useAuraStore((s) => s.indexingProgress);
  const runningModel = models.find((m) => m.status === 'running');
  const activeIndexing = Object.values(indexingProgress);

  return (
    <footer className="h-7 shrink-0 px-3.5 flex items-center justify-between text-[11px] text-aura-inkSubtle border-t border-[var(--aura-glass-border)] glass-panel rounded-none select-none">
      <div className="flex items-center gap-3 min-w-0">
        <span className="inline-flex items-center gap-1.5">
          <span
            className={
              runningModel
                ? 'h-1.5 w-1.5 rounded-full bg-emerald-400'
                : 'h-1.5 w-1.5 rounded-full bg-slate-400/60'
            }
          />
          <span className="truncate max-w-[260px]">
            {runningModel
              ? `${runningModel.name} (${runningModel.quantization})`
              : 'No model running'}
          </span>
        </span>

        {activeIndexing.length > 0 && (
          <span className="inline-flex items-center gap-1.5 text-aura-accent">
            <Loader2 className="h-3 w-3 animate-spin" />
            <span className="truncate max-w-[280px]">
              {activeIndexing[0].filename}: {Math.round(activeIndexing[0].progress * 100)}%
            </span>
          </span>
        )}
      </div>

      <div className="flex items-center gap-3">
        <span className="inline-flex items-center gap-1 text-emerald-600 dark:text-emerald-400/90">
          <Lock className="h-3 w-3" />
          <span>Local only</span>
        </span>
      </div>
    </footer>
  );
}
