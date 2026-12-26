import { Check, Download, Plus, Search, Wrench } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/common/Button';
import { GlassCard } from '@/components/common/GlassCard';
import { useAuraStore } from '@/store/useAuraStore';

export function SkillsPage() {
  const skills = useAuraStore((s) => s.skills);
  const [query, setQuery] = useState('');
  const [enabled, setEnabled] = useState<Record<string, boolean>>(() =>
    Object.fromEntries(skills.map((skill) => [skill.id, skill.enabled])),
  );
  const filtered = skills.filter((skill) =>
    `${skill.name} ${skill.description} ${skill.category}`
      .toLowerCase()
      .includes(query.toLowerCase()),
  );

  return (
    <div className="h-full overflow-y-auto p-6 md:p-8">
      <div className="max-w-5xl mx-auto space-y-6">
        <header className="flex items-start justify-between gap-4">
          <div>
            <p className="text-xs uppercase tracking-[0.2em] text-aura-accent font-semibold">
              Capability library
            </p>
            <h1 className="text-2xl font-semibold mt-1">Skills</h1>
            <p className="text-sm text-aura-inkMuted mt-1">
              Give Aura reusable abilities with clear permissions and instructions.
            </p>
          </div>
          <Button disabled title="Preview only" variant="primary" size="sm">
            <Plus className="h-4 w-4" /> Create skill
          </Button>
        </header>
        <div className="relative max-w-md">
          <Search className="absolute left-3 top-2.5 h-4 w-4 text-aura-inkSubtle" />
          <input
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            placeholder="Search skills"
            className="glass-input h-9 w-full rounded-xl pl-9 pr-3 text-sm"
          />
        </div>
        <div className="grid gap-4 md:grid-cols-2">
          {filtered.map((skill) => {
            const isEnabled = enabled[skill.id];
            return (
              <GlassCard key={skill.id} className="p-4">
                <div className="flex gap-3">
                  <div className="h-10 w-10 shrink-0 rounded-xl bg-aura-accent/15 text-aura-accent flex items-center justify-center text-lg">
                    {skill.icon}
                  </div>
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <h2 className="font-semibold">{skill.name}</h2>
                      <span className="text-[10px] uppercase tracking-wider text-aura-inkSubtle">
                        {skill.category}
                      </span>
                    </div>
                    <p className="text-sm text-aura-inkMuted mt-1 leading-relaxed">
                      {skill.description}
                    </p>
                    <div className="mt-4 flex items-center justify-between">
                      <span
                        className={
                          skill.status === 'ready'
                            ? 'text-xs text-emerald-600 dark:text-emerald-300'
                            : 'text-xs text-aura-inkSubtle'
                        }
                      >
                        {skill.status === 'ready' ? 'Preview only' : 'Coming soon'}
                      </span>
                      <Button
                        size="sm"
                        disabled={skill.status !== 'ready'}
                        onClick={() =>
                          setEnabled((current) => ({ ...current, [skill.id]: !isEnabled }))
                        }
                      >
                        {isEnabled ? (
                          <>
                            <Check className="h-3.5 w-3.5" /> Enabled
                          </>
                        ) : (
                          <>
                            <Download className="h-3.5 w-3.5" /> Enable
                          </>
                        )}
                      </Button>
                    </div>
                  </div>
                </div>
              </GlassCard>
            );
          })}
        </div>
        <GlassCard subtle className="p-4 flex items-center gap-3 text-sm text-aura-inkMuted">
          <Wrench className="h-4 w-4 text-aura-accent" />
          <span>
            Skills will eventually be installable from local folders, Git repositories, and a
            trusted Aura registry.
          </span>
        </GlassCard>
      </div>
    </div>
  );
}
