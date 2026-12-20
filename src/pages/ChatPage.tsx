import { useVirtualizer } from '@tanstack/react-virtual';
import { Cpu, Plus, Trash2 } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { AuraLogo } from '@/components/common/AuraLogo';
import { Button } from '@/components/common/Button';
import { ChatComposer } from '@/components/chat/ChatComposer';
import { MessageItem } from '@/components/chat/MessageItem';
import { ModelSelector } from '@/components/chat/ModelSelector';
import { useAuraStore } from '@/store/useAuraStore';

export function ChatPage() {
  const scrollRef = useRef<HTMLDivElement>(null);

  const conversations = useAuraStore((s) => s.conversations);
  const activeConversationId = useAuraStore((s) => s.activeConversationId);
  const messages = useAuraStore((s) => s.messages);
  const streamingByConv = useAuraStore((s) => s.streamingByConv);
  const models = useAuraStore((s) => s.models);
  const newChat = useAuraStore((s) => s.newChat);
  const deleteConversation = useAuraStore((s) => s.deleteConversation);
  const sendMessage = useAuraStore((s) => s.sendMessage);
  const stopGeneration = useAuraStore((s) => s.stopGeneration);
  const regenerateResponse = useAuraStore((s) => s.regenerateResponse);
  const editAndResend = useAuraStore((s) => s.editAndResend);
  const setRoute = useAuraStore((s) => s.setRoute);

  const activeConv = conversations.find((c) => c.id === activeConversationId) ?? null;
  const isStreaming = activeConversationId ? Boolean(streamingByConv[activeConversationId]) : false;
  const hasRunningModel = models.some((m) => m.status === 'running');

  const rowVirtualizer = useVirtualizer({
    count: messages.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => 140,
    overscan: 8,
  });

  // Auto-scroll to newest message during streaming or new message insertion
  const lastContentLen = messages[messages.length - 1]?.content.length ?? 0;
  useEffect(() => {
    if (messages.length === 0) return;
    const el = scrollRef.current;
    if (!el) return;
    const nearBottom = el.scrollHeight - el.scrollTop - el.clientHeight < 220;
    if (nearBottom || isStreaming) {
      el.scrollTop = el.scrollHeight;
    }
  }, [messages.length, lastContentLen, isStreaming]);

  return (
    <div className="h-full flex flex-col min-h-0">
      {/* Top toolbar */}
      <div className="h-14 shrink-0 px-4 sm:px-6 flex items-center justify-between gap-3 border-b border-[var(--aura-glass-border)] glass-subtle rounded-none">
        <div className="flex items-center gap-3 min-w-0">
          <ModelSelector />
          {activeConv && (
            <span className="hidden md:inline text-xs text-aura-inkSubtle truncate max-w-[260px]">
              {activeConv.title}
            </span>
          )}
        </div>

        <div className="flex items-center gap-1.5">
          <Button variant="ghost" size="sm" onClick={() => void newChat()}>
            <Plus className="h-3.5 w-3.5" />
            <span className="hidden sm:inline">New</span>
          </Button>
          {activeConv && (
            <Button
              variant="ghost"
              size="icon"
              onClick={() => void deleteConversation(activeConv.id)}
              title="Delete conversation"
              aria-label="Delete conversation"
            >
              <Trash2 className="h-4 w-4 text-aura-inkSubtle hover:text-rose-500" />
            </Button>
          )}
        </div>
      </div>

      {/* No running model banner */}
      {!hasRunningModel && (
        <div className="mx-4 sm:mx-6 mt-3 px-4 py-2.5 rounded-xl glass-subtle border border-amber-500/25 flex items-center justify-between gap-3 text-xs">
          <div className="flex items-center gap-2 text-aura-inkMuted">
            <Cpu className="h-4 w-4 text-amber-400 shrink-0" />
            <span>
              No model is running. You can still manage knowledge bases or search documents while
              offline.
            </span>
          </div>
          <Button variant="secondary" size="sm" onClick={() => setRoute('models')}>
            Manage Models
          </Button>
        </div>
      )}

      {/* Virtualized message area */}
      <div ref={scrollRef} className="flex-1 min-h-0 overflow-y-auto">
        {messages.length === 0 ? (
          <div className="h-full flex flex-col items-center justify-center text-center px-6 py-12">
            <div className="h-14 w-14 rounded-2xl glass-panel flex items-center justify-center mb-4">
              <AuraLogo size={30} />
            </div>
            <h2 className="text-lg font-semibold text-aura-ink">Aura</h2>
            <p className="text-xs text-aura-inkMuted mt-1.5 max-w-sm">
              Start a conversation, attach local files, or select a knowledge base for cited
              answers.
            </p>
          </div>
        ) : (
          <div
            style={{
              height: `${rowVirtualizer.getTotalSize()}px`,
              width: '100%',
              position: 'relative',
            }}
          >
            {rowVirtualizer.getVirtualItems().map((virtualItem) => {
              const msg = messages[virtualItem.index];
              const isLast = virtualItem.index === messages.length - 1;
              return (
                <div
                  key={msg.id}
                  data-index={virtualItem.index}
                  ref={rowVirtualizer.measureElement}
                  style={{
                    position: 'absolute',
                    top: 0,
                    left: 0,
                    width: '100%',
                    transform: `translateY(${virtualItem.start}px)`,
                  }}
                >
                  <MessageItem
                    message={msg}
                    isStreaming={isStreaming && isLast && msg.role === 'assistant'}
                    canMutate={!isStreaming}
                    onRegenerate={(id) => void regenerateResponse(id)}
                    onEditAndResend={(id, text) => void editAndResend(id, text)}
                  />
                </div>
              );
            })}
          </div>
        )}
      </div>

      <ChatComposer
        isStreaming={isStreaming}
        onSend={(text) => void sendMessage(text)}
        onStop={() => void stopGeneration()}
      />
    </div>
  );
}
