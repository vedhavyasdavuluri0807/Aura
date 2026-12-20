import { AlertCircle, CheckCircle2, Info, X } from 'lucide-react';
import { useAuraStore } from '@/store/useAuraStore';
import { cn } from '@/lib/cn';

export function ToastContainer() {
  const toasts = useAuraStore((s) => s.toasts);
  const dismiss = useAuraStore((s) => s.dismissToast);

  if (toasts.length === 0) return null;

  return (
    <div className="fixed bottom-11 right-4 z-50 flex flex-col gap-2 w-80 pointer-events-none">
      {toasts.map((t) => {
        const Icon =
          t.type === 'success'
            ? CheckCircle2
            : t.type === 'error' || t.type === 'warning'
              ? AlertCircle
              : Info;
        return (
          <div
            key={t.id}
            className={cn(
              'glass-panel-strong pointer-events-auto flex items-start gap-2.5 rounded-xl px-3.5 py-2.5 animate-aura-fade-in border',
              t.type === 'error' && 'border-rose-500/35',
              t.type === 'success' && 'border-emerald-500/30',
              t.type === 'warning' && 'border-amber-500/30',
            )}
          >
            <Icon
              className={cn(
                'h-4 w-4 mt-0.5 shrink-0',
                t.type === 'success' && 'text-emerald-500',
                t.type === 'error' && 'text-rose-500',
                t.type === 'warning' && 'text-amber-500',
                t.type === 'info' && 'text-aura-accent',
              )}
            />
            <div className="flex-1 min-w-0">
              <p className="text-xs font-semibold text-aura-ink">{t.title}</p>
              {t.message && (
                <p className="text-[11px] text-aura-inkMuted mt-0.5 break-words leading-relaxed">
                  {t.message}
                </p>
              )}
            </div>
            <button
              onClick={() => dismiss(t.id)}
              className="text-aura-inkSubtle hover:text-aura-ink p-0.5 rounded"
              aria-label="Dismiss"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        );
      })}
    </div>
  );
}
