import {
  ArrowRight,
  Cpu,
  FileText,
  HardDrive,
  Lock,
  MemoryStick,
  MessageSquare,
} from 'lucide-react';
import { AuraLogo } from '@/components/common/AuraLogo';
import { Button } from '@/components/common/Button';
import { GlassCard } from '@/components/common/GlassCard';
import { formatBytes } from '@/lib/format';
import { useAuraStore } from '@/store/useAuraStore';

export function WelcomePage() {
  const setRoute = useAuraStore((s) => s.setRoute);
  const newChat = useAuraStore((s) => s.newChat);
  const saveSettings = useAuraStore((s) => s.saveSettings);
  const systemInfo = useAuraStore((s) => s.systemInfo);
  const models = useAuraStore((s) => s.models);
  const knowledgeBases = useAuraStore((s) => s.knowledgeBases);

  const handleGetStarted = async () => {
    await saveSettings({ onboardingCompleted: true });
    await newChat();
  };

  return (
    <div className="h-full overflow-y-auto px-6 py-10 flex flex-col items-center justify-center">
      <div className="w-full max-w-4xl space-y-8 animate-aura-fade-in">
        <div className="text-center space-y-4">
          <div className="inline-flex h-20 w-20 items-center justify-center rounded-3xl glass-panel-strong shadow-glow">
            <AuraLogo size={46} />
          </div>
          <h1 className="text-4xl font-semibold tracking-tight text-aura-ink">Aura</h1>
          <div className="flex items-center justify-center gap-3 pt-2">
            <Button variant="primary" size="lg" onClick={() => void handleGetStarted()}>
              <MessageSquare className="h-4 w-4" />
              <span>Open Chat</span>
              <ArrowRight className="h-4 w-4" />
            </Button>
            <Button variant="secondary" size="lg" onClick={() => setRoute('models')}>
              <Cpu className="h-4 w-4" />
              <span>Import Model</span>
            </Button>
          </div>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
          <GlassCard
            className="p-5 cursor-pointer hover:border-aura-accent/35"
            onClick={() => setRoute('models')}
          >
            <div className="h-10 w-10 rounded-xl bg-aura-accent/15 flex items-center justify-center text-aura-accent mb-3.5">
              <Cpu className="h-5 w-5" />
            </div>
            <h2 className="text-sm font-semibold text-aura-ink">Local Models</h2>
            <p className="text-xs text-aura-inkMuted mt-1.5 leading-relaxed">
              Import GGUF models, inspect quantization and context limits, and manage RAM cleanly.
            </p>
            <p className="text-[11px] font-medium text-aura-accent mt-3">
              {models.length} installed
            </p>
          </GlassCard>

          <GlassCard
            className="p-5 cursor-pointer hover:border-aura-accent/35"
            onClick={() => setRoute('documents')}
          >
            <div className="h-10 w-10 rounded-xl bg-sky-500/15 flex items-center justify-center text-sky-400 mb-3.5">
              <FileText className="h-5 w-5" />
            </div>
            <h2 className="text-sm font-semibold text-aura-ink">Documents</h2>
            <p className="text-xs text-aura-inkMuted mt-1.5 leading-relaxed">
              Index PDF, DOCX, TXT, Markdown, CSV, and JSON files locally with cited answers.
            </p>
            <p className="text-[11px] font-medium text-sky-400 mt-3">
              {knowledgeBases.length} knowledge base{knowledgeBases.length === 1 ? '' : 's'}
            </p>
          </GlassCard>

          <GlassCard
            className="p-5 cursor-pointer hover:border-aura-accent/35"
            onClick={() => setRoute('settings')}
          >
            <div className="h-10 w-10 rounded-xl bg-emerald-500/15 flex items-center justify-center text-emerald-400 mb-3.5">
              <Lock className="h-5 w-5" />
            </div>
            <h2 className="text-sm font-semibold text-aura-ink">Private Storage</h2>
            <p className="text-xs text-aura-inkMuted mt-1.5 leading-relaxed">
              Local SQLite storage, cached embeddings, zero telemetry, and no document uploads.
            </p>
            <p className="text-[11px] font-medium text-emerald-400 mt-3">Local only</p>
          </GlassCard>
        </div>

        {systemInfo && (
          <GlassCard
            subtle
            className="px-5 py-3.5 flex flex-wrap items-center justify-between gap-4 text-xs"
          >
            <div className="flex items-center gap-2 text-aura-inkMuted">
              <MemoryStick className="h-4 w-4 text-aura-accent" />
              <span>
                RAM:{' '}
                <strong className="text-aura-ink">
                  {formatBytes(systemInfo.availableMemoryBytes)}
                </strong>{' '}
                free of {formatBytes(systemInfo.totalMemoryBytes)}
              </span>
            </div>
            <div className="flex items-center gap-2 text-aura-inkMuted">
              <HardDrive className="h-4 w-4 text-sky-400" />
              <span>
                Storage:{' '}
                <strong className="text-aura-ink">{formatBytes(systemInfo.diskFreeBytes)}</strong>{' '}
                free
              </span>
            </div>
            <div className="flex items-center gap-2 text-aura-inkMuted">
              <Cpu className="h-4 w-4 text-emerald-400" />
              <span>
                llama.cpp:{' '}
                <strong className="text-aura-ink">
                  {systemInfo.llamaServerDetected ? 'Detected' : 'Not detected'}
                </strong>
              </span>
            </div>
          </GlassCard>
        )}
      </div>
    </div>
  );
}
