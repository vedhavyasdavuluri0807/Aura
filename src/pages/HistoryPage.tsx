import { Check, MessageSquare, Pencil, Plus, Search, Trash2, X } from 'lucide-react';
import { useMemo, useState } from 'react';
import { Button } from '@/components/common/Button';
import { EmptyState } from '@/components/common/EmptyState';
import { GlassCard } from '@/components/common/GlassCard';
import { formatRelativeTime, groupByDateLabel } from '@/lib/format';
import { useAuraStore } from '@/store/useAuraStore';

export function HistoryPage() {
  const [search, setSearch] = useState('');
  const [editingId, setEditingId] = useState<string | null>(null);
  const [draftTitle, setDraftTitle] = useState('');

  const conversations = useAuraStore((s) => s.conversations);
  const openConversation = useAuraStore((s) => s.openConversation);
  const renameConversation = useAuraStore((s) => s.renameConversation);
  const deleteConversation = useAuraStore((s) => s.deleteConversation);
  const newChat = useAuraStore((s) => s.newChat);

  const grouped = useMemo(() => {
    const q = search.trim().toLowerCase();
    const filtered = q
      ? conversations.filter(
          (c) =>
            c.title.toLowerCase().includes(q) ||
            (c.lastMessagePreview ?? '').toLowerCase().includes(q),
        )
      : conversations;

    const groups = new Map<string, typeof filtered>();
    for (const c of filtered) {
      const label = groupByDateLabel(c.updatedAt);
      const list = groups.get(label) ?? [];
      list.push(c);
      groups.set(label, list);
    }
    return Array.from(groups.entries());
  }, [conversations, search]);

  const commitRename = async (id: string) => {
    const trimmed = draftTitle.trim();
    setEditingId(null);
    if (trimmed) {
      await renameConversation(id, trimmed);
    }
  };

  return (
    <div className="h-full overflow-y-auto px-6 py-6">
      <div className="max-w-4xl mx-auto space-y-6">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div>
            <h1 className="text-xl font-semibold text-aura-ink">History</h1>
            <p className="text-xs text-aura-inkMuted mt-1">
              {conversations.length} stored conversation{conversations.length === 1 ? '' : 's'}.
            </p>
          </div>
          <Button variant="primary" onClick={() => void newChat()}>
            <Plus className="h-4 w-4" />
            <span>New Chat</span>
          </Button>
        </div>

        <div className="relative">
          <Search className="h-4 w-4 text-aura-inkSubtle absolute left-3.5 top-1/2 -translate-y-1/2 pointer-events-none" />
          <input
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="Search conversations…"
            className="w-full h-10 pl-10 pr-4 rounded-xl glass-input text-sm select-text"
          />
        </div>

        {grouped.length === 0 ? (
          <GlassCard>
            <EmptyState
              icon={<MessageSquare className="h-6 w-6" />}
              title={search ? 'No matching conversations' : 'No conversations yet'}
              description={
                search
                  ? 'Try a different keyword.'
                  : 'Conversations are stored locally in SQLite and persist across restarts.'
              }
              action={
                !search ? (
                  <Button variant="primary" onClick={() => void newChat()}>
                    <Plus className="h-4 w-4" />
                    <span>Start a Chat</span>
                  </Button>
                ) : undefined
              }
            />
          </GlassCard>
        ) : (
          <div className="space-y-6">
            {grouped.map(([label, items]) => (
              <div key={label} className="space-y-2">
                <h2 className="text-[11px] font-semibold uppercase tracking-wider text-aura-inkSubtle px-1">
                  {label}
                </h2>
                <div className="space-y-2">
                  {items.map((conv) => (
                    <GlassCard
                      key={conv.id}
                      className="p-3.5 flex items-center justify-between gap-3 hover:border-aura-accent/30"
                    >
                      {editingId === conv.id ? (
                        <div className="flex-1 flex items-center gap-2">
                          <input
                            value={draftTitle}
                            onChange={(e) => setDraftTitle(e.target.value)}
                            onKeyDown={(e) => {
                              if (e.key === 'Enter') void commitRename(conv.id);
                              if (e.key === 'Escape') setEditingId(null);
                            }}
                            className="flex-1 h-8 px-2.5 rounded-lg glass-input text-sm select-text"
                            autoFocus
                          />
                          <Button
                            variant="ghost"
                            size="icon"
                            onClick={() => void commitRename(conv.id)}
                            aria-label="Save title"
                          >
                            <Check className="h-4 w-4 text-emerald-500" />
                          </Button>
                          <Button
                            variant="ghost"
                            size="icon"
                            onClick={() => setEditingId(null)}
                            aria-label="Cancel rename"
                          >
                            <X className="h-4 w-4" />
                          </Button>
                        </div>
                      ) : (
                        <>
                          <button
                            type="button"
                            onClick={() => void openConversation(conv.id)}
                            className="flex-1 min-w-0 text-left cursor-pointer"
                          >
                            <div className="flex items-center gap-2">
                              <span className="text-sm font-medium text-aura-ink truncate">
                                {conv.title}
                              </span>
                              <span className="text-[11px] text-aura-inkSubtle shrink-0">
                                {conv.messageCount} msg{conv.messageCount === 1 ? '' : 's'}
                              </span>
                            </div>
                            {conv.lastMessagePreview && (
                              <p className="text-xs text-aura-inkMuted truncate mt-0.5">
                                {conv.lastMessagePreview}
                              </p>
                            )}
                          </button>

                          <div className="flex items-center gap-1 shrink-0">
                            <span className="text-[11px] text-aura-inkSubtle mr-2">
                              {formatRelativeTime(conv.updatedAt)}
                            </span>
                            <Button
                              variant="ghost"
                              size="icon"
                              onClick={() => {
                                setEditingId(conv.id);
                                setDraftTitle(conv.title);
                              }}
                              title="Rename"
                              aria-label="Rename conversation"
                            >
                              <Pencil className="h-3.5 w-3.5" />
                            </Button>
                            <Button
                              variant="ghost"
                              size="icon"
                              onClick={() => void deleteConversation(conv.id)}
                              title="Delete"
                              aria-label="Delete conversation"
                            >
                              <Trash2 className="h-3.5 w-3.5 text-aura-inkSubtle hover:text-rose-500" />
                            </Button>
                          </div>
                        </>
                      )}
                    </GlassCard>
                  ))}
                </div>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
