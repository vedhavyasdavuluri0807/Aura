import {
  CheckCircle2,
  Circle,
  Clock3,
  Code2,
  FlaskConical,
  GitBranch,
  Play,
  ShieldCheck,
  UsersRound,
} from 'lucide-react';
import { GlassCard } from '@/components/common/GlassCard';
import { Button } from '@/components/common/Button';
import { useAuraStore } from '@/store/useAuraStore';
import type { TeamAgent, TeamTask } from '@/types';

const agents: TeamAgent[] = [
  {
    id: 'coordinator',
    name: 'Aura Coordinator',
    role: 'Coordinator',
    model: 'Local model',
    status: 'working',
  },
  {
    id: 'researcher',
    name: 'Researcher',
    role: 'Researcher',
    model: 'Local model',
    status: 'done',
  },
  {
    id: 'developer',
    name: 'Developer',
    role: 'Developer',
    model: 'Local model',
    status: 'working',
  },
  { id: 'tester', name: 'Tester', role: 'Tester', model: 'Local model', status: 'idle' },
  { id: 'auditor', name: 'Auditor', role: 'Auditor', model: 'Local model', status: 'idle' },
];

const tasks: TeamTask[] = [
  {
    id: 'plan',
    title: 'Define Aura Workspace architecture',
    description: 'Create the first milestone plan and boundaries.',
    assigneeId: 'researcher',
    status: 'done',
  },
  {
    id: 'ui',
    title: 'Build workspace interface',
    description: 'Add projects, skills, and teamwork navigation.',
    assigneeId: 'developer',
    status: 'in-progress',
  },
  {
    id: 'tests',
    title: 'Verify workspace flows',
    description: 'Run type checks and add interaction tests.',
    assigneeId: 'tester',
    status: 'backlog',
  },
  {
    id: 'review',
    title: 'Review permissions and safety',
    description: 'Check approval gates before agent actions.',
    assigneeId: 'auditor',
    status: 'review',
  },
];

const statusIcon = (status: TeamTask['status']) =>
  status === 'done' ? (
    <CheckCircle2 className="h-4 w-4 text-emerald-500" />
  ) : status === 'in-progress' ? (
    <Clock3 className="h-4 w-4 text-aura-accent" />
  ) : status === 'review' ? (
    <ShieldCheck className="h-4 w-4 text-amber-500" />
  ) : (
    <Circle className="h-4 w-4 text-aura-inkSubtle" />
  );

export function TeamworkPage() {
  const activeProject = useAuraStore((s) =>
    s.projects.find((project) => project.id === s.activeProjectId),
  );
  return (
    <div className="h-full overflow-y-auto p-6 md:p-8">
      <div className="max-w-6xl mx-auto space-y-6">
        <header className="flex items-start justify-between gap-4">
          <div>
            <p className="text-xs uppercase tracking-[0.2em] text-aura-accent font-semibold">
              Multi-agent workspace
            </p>
            <h1 className="text-2xl font-semibold mt-1">{activeProject?.name ?? 'Teamwork'}</h1>
            <p className="text-sm text-aura-inkMuted mt-1">
              Coordinate agents, review progress, and keep humans in control.
            </p>
          </div>
          <Button disabled title="Preview only" variant="primary">
            <Play className="h-4 w-4" /> Run team
          </Button>
        </header>
        <GlassCard elevated className="p-4 flex items-center gap-3">
          <div className="h-9 w-9 rounded-xl bg-aura-accent/15 text-aura-accent flex items-center justify-center">
            <UsersRound className="h-4 w-4" />
          </div>
          <div className="flex-1">
            <p className="text-sm font-medium">Preview only · Sample agents and tasks</p>
            <p className="text-xs text-aura-inkMuted mt-0.5">
              The first milestone uses local demo agents. Backend execution and approvals come next.
            </p>
          </div>
          <span className="text-xs text-emerald-600 dark:text-emerald-300">
            5 agents configured
          </span>
        </GlassCard>
        <div className="grid gap-6 lg:grid-cols-[1.35fr_0.65fr]">
          <GlassCard className="p-5">
            <div className="flex items-center justify-between mb-4">
              <h2 className="font-semibold">Milestone board</h2>
              <span className="text-xs text-aura-inkSubtle">4 tasks</span>
            </div>
            <div className="space-y-3">
              {tasks.map((task) => (
                <div
                  key={task.id}
                  className="rounded-xl border border-aura-border/10 bg-black/[0.025] dark:bg-white/[0.025] p-3 flex gap-3"
                >
                  {statusIcon(task.status)}
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <p className="text-sm font-medium">{task.title}</p>
                      <span className="text-[10px] uppercase tracking-wider text-aura-inkSubtle">
                        {task.status.replace('-', ' ')}
                      </span>
                    </div>
                    <p className="text-xs text-aura-inkMuted mt-1">{task.description}</p>
                    <p className="text-[11px] text-aura-inkSubtle mt-2">
                      Assigned to {agents.find((agent) => agent.id === task.assigneeId)?.name}
                    </p>
                  </div>
                </div>
              ))}
            </div>
          </GlassCard>
          <GlassCard className="p-5">
            <h2 className="font-semibold mb-4">Agent team</h2>
            <div className="space-y-3">
              {agents.map((agent) => (
                <div key={agent.id} className="flex items-center gap-3">
                  <div className="h-8 w-8 rounded-lg bg-aura-accent/10 text-aura-accent flex items-center justify-center">
                    {agent.role === 'Developer' ? (
                      <Code2 className="h-4 w-4" />
                    ) : agent.role === 'Tester' ? (
                      <FlaskConical className="h-4 w-4" />
                    ) : agent.role === 'Auditor' ? (
                      <ShieldCheck className="h-4 w-4" />
                    ) : (
                      <UsersRound className="h-4 w-4" />
                    )}
                  </div>
                  <div className="min-w-0 flex-1">
                    <p className="text-sm font-medium truncate">{agent.name}</p>
                    <p className="text-[11px] text-aura-inkSubtle">
                      {agent.role} · {agent.model}
                    </p>
                  </div>
                  <span
                    className={`h-2 w-2 rounded-full ${agent.status === 'working' ? 'bg-aura-accent animate-pulse' : agent.status === 'done' ? 'bg-emerald-400' : 'bg-aura-inkSubtle/40'}`}
                  />
                </div>
              ))}
            </div>
            <div className="mt-5 pt-4 border-t border-aura-border/10 flex items-center gap-2 text-xs text-aura-inkMuted">
              <GitBranch className="h-3.5 w-3.5" /> Isolated branches planned for implementation
              agents
            </div>
          </GlassCard>
        </div>
      </div>
    </div>
  );
}
