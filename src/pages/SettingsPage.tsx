import { FolderOpen, Lock, Monitor, Moon, Sun, Trash2 } from 'lucide-react';
import { AuraLogo } from '@/components/common/AuraLogo';
import { Badge } from '@/components/common/Badge';
import { Button } from '@/components/common/Button';
import { GlassCard } from '@/components/common/GlassCard';
import { auraApi } from '@/lib/tauri';
import { useAuraStore } from '@/store/useAuraStore';
import { cn } from '@/lib/cn';
import type { ThemeMode } from '@/types';

export function SettingsPage() {
  const isDesktop = useAuraStore((s) => s.isDesktop);
  const settings = useAuraStore((s) => s.settings);
  const systemInfo = useAuraStore((s) => s.systemInfo);
  const cacheCount = useAuraStore((s) => s.cacheCount);
  const saveSettings = useAuraStore((s) => s.saveSettings);
  const setTheme = useAuraStore((s) => s.setTheme);
  const clearCache = useAuraStore((s) => s.clearCache);

  const themes: Array<{ mode: ThemeMode; label: string; icon: typeof Moon }> = [
    { mode: 'dark', label: 'Dark', icon: Moon },
    { mode: 'light', label: 'Light', icon: Sun },
    { mode: 'system', label: 'System', icon: Monitor },
  ];

  const handlePickLlamaPath = async () => {
    if (!isDesktop) return;
    const p = await auraApi.pickExecutable();
    if (p) {
      await saveSettings({ llamaServerPath: p });
    }
  };

  return (
    <div className="h-full overflow-y-auto px-6 py-6">
      <div className="max-w-3xl mx-auto space-y-6">
        <div>
          <h1 className="text-xl font-semibold text-aura-ink">Settings</h1>
          <p className="text-xs text-aura-inkMuted mt-1">
            Appearance, runtime parameters, document indexing, and privacy controls.
          </p>
        </div>

        {/* Appearance */}
        <GlassCard className="p-5 space-y-4">
          <h2 className="text-sm font-semibold text-aura-ink">Appearance</h2>
          <div className="grid grid-cols-3 gap-2.5">
            {themes.map(({ mode, label, icon: Icon }) => {
              const active = settings.theme === mode;
              return (
                <button
                  key={mode}
                  type="button"
                  onClick={() => void setTheme(mode)}
                  className={cn(
                    'flex items-center justify-center gap-2 h-11 rounded-xl text-xs font-medium border transition-all cursor-pointer',
                    active
                      ? 'bg-aura-accent/18 border-aura-accent/35 text-aura-accent'
                      : 'glass-subtle text-aura-inkMuted hover:text-aura-ink',
                  )}
                >
                  <Icon className="h-4 w-4" />
                  <span>{label}</span>
                </button>
              );
            })}
          </div>
        </GlassCard>

        {/* Runtime & Generation */}
        <GlassCard className="p-5 space-y-4">
          <h2 className="text-sm font-semibold text-aura-ink">Inference</h2>

          <div className="space-y-1.5">
            <label className="block text-xs font-medium text-aura-inkMuted">
              llama-server Binary Path
            </label>
            <div className="flex gap-2">
              <input
                value={settings.llamaServerPath ?? ''}
                onChange={(e) => void saveSettings({ llamaServerPath: e.target.value || null })}
                placeholder={systemInfo?.llamaServerDetected ?? 'Auto-detected from PATH or system'}
                className="flex-1 h-9 px-3 rounded-xl glass-input text-xs font-mono select-text"
              />
              <Button
                variant="secondary"
                size="sm"
                onClick={() => void handlePickLlamaPath()}
                disabled={!isDesktop}
              >
                <FolderOpen className="h-3.5 w-3.5" />
                <span>Browse</span>
              </Button>
            </div>
          </div>

          <div className="space-y-1.5">
            <label className="block text-xs font-medium text-aura-inkMuted">System Prompt</label>
            <textarea
              value={settings.systemPrompt}
              onChange={(e) => void saveSettings({ systemPrompt: e.target.value })}
              rows={3}
              className="w-full px-3 py-2 rounded-xl glass-input text-xs leading-relaxed resize-none select-text"
            />
          </div>

          <div className="grid grid-cols-1 sm:grid-cols-2 gap-4 pt-1">
            <div className="space-y-1.5">
              <div className="flex justify-between text-xs">
                <span className="text-aura-inkMuted">Temperature</span>
                <span className="font-mono text-aura-ink">{settings.temperature.toFixed(2)}</span>
              </div>
              <input
                type="range"
                min={0}
                max={2}
                step={0.05}
                value={settings.temperature}
                onChange={(e) => void saveSettings({ temperature: parseFloat(e.target.value) })}
                className="w-full aura-slider"
              />
            </div>

            <div className="space-y-1.5">
              <div className="flex justify-between text-xs">
                <span className="text-aura-inkMuted">Top P</span>
                <span className="font-mono text-aura-ink">{settings.topP.toFixed(2)}</span>
              </div>
              <input
                type="range"
                min={0.1}
                max={1}
                step={0.05}
                value={settings.topP}
                onChange={(e) => void saveSettings({ topP: parseFloat(e.target.value) })}
                className="w-full aura-slider"
              />
            </div>

            <div className="space-y-1.5">
              <div className="flex justify-between text-xs">
                <span className="text-aura-inkMuted">Max Tokens</span>
                <span className="font-mono text-aura-ink">{settings.maxTokens}</span>
              </div>
              <input
                type="range"
                min={128}
                max={8192}
                step={128}
                value={settings.maxTokens}
                onChange={(e) => void saveSettings({ maxTokens: parseInt(e.target.value, 10) })}
                className="w-full aura-slider"
              />
            </div>

            <div className="space-y-1.5">
              <div className="flex justify-between text-xs">
                <span className="text-aura-inkMuted">Context Length</span>
                <span className="font-mono text-aura-ink">{settings.contextLength}</span>
              </div>
              <input
                type="range"
                min={512}
                max={32768}
                step={512}
                value={settings.contextLength}
                onChange={(e) => void saveSettings({ contextLength: parseInt(e.target.value, 10) })}
                className="w-full aura-slider"
              />
            </div>

            <div className="space-y-1.5">
              <div className="flex justify-between text-xs">
                <span className="text-aura-inkMuted">GPU Layers</span>
                <span className="font-mono text-aura-ink">
                  {settings.gpuLayers < 0 ? 'All' : settings.gpuLayers}
                </span>
              </div>
              <input
                type="range"
                min={-1}
                max={64}
                step={1}
                value={settings.gpuLayers}
                onChange={(e) => void saveSettings({ gpuLayers: parseInt(e.target.value, 10) })}
                className="w-full aura-slider"
              />
            </div>
          </div>
        </GlassCard>

        {/* RAG & Embeddings */}
        <GlassCard className="p-5 space-y-4">
          <div className="flex items-center justify-between">
            <h2 className="text-sm font-semibold text-aura-ink">Document Indexing</h2>
            <Button
              variant="ghost"
              size="sm"
              onClick={() => void clearCache()}
              disabled={!isDesktop}
            >
              <Trash2 className="h-3.5 w-3.5" />
              <span>Clear Cache ({cacheCount})</span>
            </Button>
          </div>

          <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
            <div className="space-y-1.5">
              <div className="flex justify-between text-xs">
                <span className="text-aura-inkMuted">Chunk Size (chars)</span>
                <span className="font-mono text-aura-ink">{settings.chunkSize}</span>
              </div>
              <input
                type="range"
                min={250}
                max={2400}
                step={50}
                value={settings.chunkSize}
                onChange={(e) => void saveSettings({ chunkSize: parseInt(e.target.value, 10) })}
                className="w-full aura-slider"
              />
            </div>

            <div className="space-y-1.5">
              <div className="flex justify-between text-xs">
                <span className="text-aura-inkMuted">Chunk Overlap (chars)</span>
                <span className="font-mono text-aura-ink">{settings.chunkOverlap}</span>
              </div>
              <input
                type="range"
                min={0}
                max={600}
                step={25}
                value={settings.chunkOverlap}
                onChange={(e) => void saveSettings({ chunkOverlap: parseInt(e.target.value, 10) })}
                className="w-full aura-slider"
              />
            </div>

            <div className="space-y-1.5">
              <div className="flex justify-between text-xs">
                <span className="text-aura-inkMuted">Top-K Results</span>
                <span className="font-mono text-aura-ink">{settings.ragTopK}</span>
              </div>
              <input
                type="range"
                min={1}
                max={12}
                step={1}
                value={settings.ragTopK}
                onChange={(e) => void saveSettings({ ragTopK: parseInt(e.target.value, 10) })}
                className="w-full aura-slider"
              />
            </div>

            <div className="space-y-1.5">
              <div className="flex justify-between text-xs">
                <span className="text-aura-inkMuted">Min Similarity Score</span>
                <span className="font-mono text-aura-ink">{settings.ragMinScore.toFixed(2)}</span>
              </div>
              <input
                type="range"
                min={0}
                max={0.8}
                step={0.02}
                value={settings.ragMinScore}
                onChange={(e) => void saveSettings({ ragMinScore: parseFloat(e.target.value) })}
                className="w-full aura-slider"
              />
            </div>
          </div>
        </GlassCard>

        {/* Privacy */}
        <GlassCard className="p-5 space-y-3">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2">
              <Lock className="h-4 w-4 text-emerald-500" />
              <h2 className="text-sm font-semibold text-aura-ink">Privacy</h2>
            </div>
            <Badge tone="success">Telemetry Disabled</Badge>
          </div>
          <p className="text-xs text-aura-inkMuted leading-relaxed">
            Aura stores conversations, models, vectors, and settings locally in SQLite. External
            network requests and telemetry are disabled at the application level.
          </p>
          {systemInfo && (
            <div className="glass-subtle rounded-xl p-3 text-[11px] font-mono text-aura-inkSubtle break-all">
              Data directory: {systemInfo.dataDir}
            </div>
          )}
        </GlassCard>

        {/* About */}
        <GlassCard className="p-5 flex items-center justify-between gap-4">
          <div className="flex items-center gap-3.5">
            <div className="h-11 w-11 rounded-2xl glass-panel-strong flex items-center justify-center">
              <AuraLogo size={26} />
            </div>
            <div>
              <h2 className="text-sm font-semibold text-aura-ink">Aura</h2>
              <p className="text-xs text-aura-inkSubtle">
                Version {systemInfo?.appVersion ?? '0.1.0'}
              </p>
            </div>
          </div>
          <Badge tone="accent">Local Desktop</Badge>
        </GlassCard>
      </div>
    </div>
  );
}
