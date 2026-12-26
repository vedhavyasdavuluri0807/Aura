import { FolderKanban, Plus, Sparkles } from 'lucide-react';
import { GlassCard } from '@/components/common/GlassCard';
import { Button } from '@/components/common/Button';
import { useAuraStore } from '@/store/useAuraStore';

export function ProjectsPage() {
  const projects = useAuraStore((s) => s.projects);
  const activeProjectId = useAuraStore((s) => s.activeProjectId);
  const setActiveProject = useAuraStore((s) => s.setActiveProject);
  const setRoute = useAuraStore((s) => s.setRoute);

  return (
    <div className="h-full overflow-y-auto p-6 md:p-8">
      <div className="max-w-5xl mx-auto space-y-6">
        <header className="flex items-start justify-between gap-4">
          <div>
            <p className="text-xs uppercase tracking-[0.2em] text-aura-accent font-semibold">
              Aura Workspace · Sample project
            </p>
            <h1 className="text-2xl font-semibold mt-1">Projects</h1>
            <p className="text-sm text-aura-inkMuted mt-1">
              Keep conversations, documents, skills, and AI teams together.
            </p>
          </div>
          <Button disabled title="Preview only" variant="primary" size="sm">
            <Plus className="h-4 w-4" /> New project
          </Button>
        </header>

        <div className="grid gap-4 md:grid-cols-2">
          {projects.map((project) => {
            const active = project.id === activeProjectId;
            return (
              <GlassCard key={project.id} elevated={active} className="p-5">
                <div className="flex items-start justify-between gap-3">
                  <div className="h-10 w-10 rounded-xl bg-aura-accent/15 text-aura-accent flex items-center justify-center">
                    <FolderKanban className="h-5 w-5" />
                  </div>
                  {active && (
                    <span className="text-[11px] px-2 py-1 rounded-full bg-emerald-500/15 text-emerald-600 dark:text-emerald-300">
                      Active
                    </span>
                  )}
                </div>
                <h2 className="font-semibold mt-4">{project.name}</h2>
                <p className="text-sm text-aura-inkMuted mt-1 leading-relaxed">
                  {project.description}
                </p>
                <div className="flex gap-4 mt-5 text-xs text-aura-inkSubtle">
                  <span>{project.taskCount} tasks</span>
                  <span>{project.agentCount} agents</span>
                </div>
                <Button
                  className="mt-5 w-full"
                  size="sm"
                  onClick={() => {
                    setActiveProject(project.id);
                    setRoute('teamwork');
                  }}
                >
                  <Sparkles className="h-3.5 w-3.5" /> Open workspace
                </Button>
              </GlassCard>
            );
          })}
        </div>
      </div>
    </div>
  );
}
