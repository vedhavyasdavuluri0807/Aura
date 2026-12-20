import { Minus, Moon, Square, Sun, X } from 'lucide-react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { AuraLogo } from '@/components/common/AuraLogo';
import { useAuraStore } from '@/store/useAuraStore';

export function TitleBar() {
  const isDesktop = useAuraStore((s) => s.isDesktop);
  const theme = useAuraStore((s) => s.settings.theme);
  const setTheme = useAuraStore((s) => s.setTheme);

  const toggleTheme = () => {
    const isDark = document.documentElement.classList.contains('dark');
    void setTheme(isDark ? 'light' : 'dark');
  };

  const handleMinimize = () => {
    if (isDesktop) void getCurrentWindow().minimize();
  };

  const handleMaximize = () => {
    if (isDesktop) void getCurrentWindow().toggleMaximize();
  };

  const handleClose = () => {
    if (isDesktop) void getCurrentWindow().close();
  };

  return (
    <header
      data-tauri-drag-region
      className="h-10 shrink-0 flex items-center justify-between px-3 border-b border-[var(--aura-glass-border)] glass-panel-strong rounded-none select-none z-20"
    >
      <div className="flex items-center gap-2 pointer-events-none">
        <AuraLogo size={18} />
        <span className="text-xs font-semibold tracking-wide text-aura-ink">Aura</span>
      </div>

      <div className="flex items-center gap-1 no-drag">
        <button
          onClick={toggleTheme}
          title={theme === 'dark' ? 'Switch to light mode' : 'Switch to dark mode'}
          aria-label="Toggle theme"
          className="h-7 w-7 rounded-md flex items-center justify-center text-aura-inkMuted hover:text-aura-ink hover:bg-black/[0.06] dark:hover:bg-white/[0.08] transition-colors"
        >
          {theme === 'light' ? <Moon className="h-3.5 w-3.5" /> : <Sun className="h-3.5 w-3.5" />}
        </button>

        <div className="w-px h-4 bg-[var(--aura-glass-border)] mx-1" />

        <button
          onClick={handleMinimize}
          aria-label="Minimize"
          className="h-7 w-8 rounded-md flex items-center justify-center text-aura-inkMuted hover:text-aura-ink hover:bg-black/[0.06] dark:hover:bg-white/[0.08] transition-colors"
        >
          <Minus className="h-3.5 w-3.5" />
        </button>
        <button
          onClick={handleMaximize}
          aria-label="Maximize"
          className="h-7 w-8 rounded-md flex items-center justify-center text-aura-inkMuted hover:text-aura-ink hover:bg-black/[0.06] dark:hover:bg-white/[0.08] transition-colors"
        >
          <Square className="h-3 w-3" />
        </button>
        <button
          onClick={handleClose}
          aria-label="Close"
          className="h-7 w-8 rounded-md flex items-center justify-center text-aura-inkMuted hover:text-white hover:bg-rose-500 transition-colors"
        >
          <X className="h-3.5 w-3.5" />
        </button>
      </div>
    </header>
  );
}
