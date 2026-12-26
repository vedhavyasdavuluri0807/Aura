import {
  Clock,
  Cpu,
  FileText,
  FolderKanban,
  MessageSquare,
  PanelLeftClose,
  PanelLeftOpen,
  Plus,
  Settings,
  Sparkles,
  UsersRound,
  Wrench,
} from 'lucide-react';
import { cn } from '@/lib/cn';
import { useAuraStore } from '@/store/useAuraStore';
import type { PageRoute } from '@/types';

const navItems: Array<{ route: PageRoute; label: string; icon: typeof Sparkles }> = [
  { route: 'welcome', label: 'Welcome', icon: Sparkles },
  { route: 'chat', label: 'Chat', icon: MessageSquare },
  { route: 'projects', label: 'Projects', icon: FolderKanban },
  { route: 'skills', label: 'Skills', icon: Wrench },
  { route: 'teamwork', label: 'Teamwork', icon: UsersRound },
  { route: 'models', label: 'Models', icon: Cpu },
  { route: 'documents', label: 'Documents', icon: FileText },
  { route: 'history', label: 'History', icon: Clock },
  { route: 'settings', label: 'Settings', icon: Settings },
];

export function Sidebar() {
  const activeRoute = useAuraStore((s) => s.activeRoute);
  const setRoute = useAuraStore((s) => s.setRoute);
  const collapsed = useAuraStore((s) => s.sidebarCollapsed);
  const toggleSidebar = useAuraStore((s) => s.toggleSidebar);
  const newChat = useAuraStore((s) => s.newChat);
  const conversations = useAuraStore((s) => s.conversations);
  const activeConversationId = useAuraStore((s) => s.activeConversationId);
  const openConversation = useAuraStore((s) => s.openConversation);
  const models = useAuraStore((s) => s.models);
  const kbs = useAuraStore((s) => s.knowledgeBases);

  const runningCount = models.filter((m) => m.status === 'running').length;

  return (
    <aside
      className={cn(
        'shrink-0 h-full flex flex-col glass-panel border-y-0 border-l-0 rounded-none transition-[width] duration-200 z-10',
        collapsed ? 'w-[62px]' : 'w-[248px]',
      )}
    >
      <div className={cn('p-3 flex items-center gap-2', collapsed && 'flex-col px-2')}>
        <button
          onClick={() => void newChat()}
          className={cn(
            'flex-1 flex items-center justify-center gap-2 h-9 rounded-xl bg-aura-accent/90 hover:bg-aura-accent text-white text-xs font-medium shadow-sm transition-all cursor-pointer border border-white/15',
            collapsed && 'w-9 h-9 flex-none px-0',
          )}
          title="New Chat"
        >
          <Plus className="h-4 w-4 shrink-0" />
          {!collapsed && <span>New Chat</span>}
        </button>

        <button
          onClick={toggleSidebar}
          className="h-9 w-9 shrink-0 rounded-xl glass-subtle flex items-center justify-center text-aura-inkMuted hover:text-aura-ink transition-colors cursor-pointer"
          title={collapsed ? 'Expand sidebar' : 'Collapse sidebar'}
          aria-label={collapsed ? 'Expand sidebar' : 'Collapse sidebar'}
        >
          {collapsed ? (
            <PanelLeftOpen className="h-4 w-4" />
          ) : (
            <PanelLeftClose className="h-4 w-4" />
          )}
        </button>
      </div>

      <nav className="px-2 space-y-0.5" aria-label="Primary navigation">
        {navItems.map(({ route, label, icon: Icon }) => {
          const active = activeRoute === route;
          return (
            <button
              key={route}
              onClick={() => setRoute(route)}
              title={collapsed ? label : undefined}
              className={cn(
                'w-full flex items-center gap-2.5 h-9 px-2.5 rounded-xl text-[13px] font-medium transition-all cursor-pointer',
                collapsed && 'justify-center px-0',
                active
                  ? 'bg-aura-accent/16 text-aura-accent border border-aura-accent/25 shadow-sm'
                  : 'text-aura-inkMuted hover:text-aura-ink hover:bg-black/[0.04] dark:hover:bg-white/[0.06] border border-transparent',
              )}
            >
              <Icon className="h-4 w-4 shrink-0" />
              {!collapsed && (
                <>
                  <span className="flex-1 text-left truncate">{label}</span>
                  {route === 'models' && runningCount > 0 && (
                    <span className="h-2 w-2 rounded-full bg-emerald-400 shadow-[0_0_8px_rgba(52,211,153,0.8)]" />
                  )}
                  {route === 'documents' && kbs.length > 0 && (
                    <span className="text-[10px] px-1.5 py-0.5 rounded-full bg-black/[0.05] dark:bg-white/[0.08] text-aura-inkSubtle">
                      {kbs.length}
                    </span>
                  )}
                </>
              )}
            </button>
          );
        })}
      </nav>

      {!collapsed && (
        <div className="mt-5 flex-1 min-h-0 flex flex-col px-2">
          <div className="px-2 pb-1.5 flex items-center justify-between">
            <span className="text-[11px] font-semibold uppercase tracking-wider text-aura-inkSubtle">
              Recent
            </span>
          </div>
          <div className="flex-1 overflow-y-auto space-y-0.5 pr-1">
            {conversations.length === 0 ? (
              <p className="px-2 py-2 text-xs text-aura-inkSubtle">No conversations yet.</p>
            ) : (
              conversations.slice(0, 12).map((conv) => {
                const isSelected = activeRoute === 'chat' && activeConversationId === conv.id;
                return (
                  <button
                    key={conv.id}
                    onClick={() => void openConversation(conv.id)}
                    className={cn(
                      'w-full text-left px-2.5 py-1.5 rounded-lg text-xs truncate transition-colors cursor-pointer',
                      isSelected
                        ? 'bg-black/[0.07] dark:bg-white/[0.09] text-aura-ink font-medium'
                        : 'text-aura-inkMuted hover:bg-black/[0.04] dark:hover:bg-white/[0.05] hover:text-aura-ink',
                    )}
                    title={conv.title}
                  >
                    {conv.title}
                  </button>
                );
              })
            )}
          </div>
        </div>
      )}
    </aside>
  );
}
