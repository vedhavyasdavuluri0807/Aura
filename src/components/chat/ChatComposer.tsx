import { BookOpen, FileText, Paperclip, Send, Square, X } from 'lucide-react';
import { useRef, useState, type KeyboardEvent } from 'react';
import { auraApi } from '@/lib/tauri';
import { useAuraStore } from '@/store/useAuraStore';
import { cn } from '@/lib/cn';

interface ChatComposerProps {
  isStreaming: boolean;
  onSend: (text: string) => void;
  onStop: () => void;
}

export function ChatComposer({ isStreaming, onSend, onStop }: ChatComposerProps) {
  const [text, setText] = useState('');
  const textareaRef = useRef<HTMLTextAreaElement>(null);

  const isDesktop = useAuraStore((s) => s.isDesktop);
  const knowledgeBases = useAuraStore((s) => s.knowledgeBases);
  const selectedKbId = useAuraStore((s) => s.selectedKnowledgeBaseId);
  const setSelectedKbId = useAuraStore((s) => s.setSelectedKnowledgeBaseId);
  const pendingAttachments = useAuraStore((s) => s.pendingAttachments);
  const addAttachmentsFromPaths = useAuraStore((s) => s.addAttachmentsFromPaths);
  const removePendingAttachment = useAuraStore((s) => s.removePendingAttachment);

  const submit = () => {
    if (isStreaming) return;
    if (!text.trim() && pendingAttachments.length === 0) return;
    onSend(text);
    setText('');
    if (textareaRef.current) {
      textareaRef.current.style.height = 'auto';
    }
  };

  const handleKeyDown = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      submit();
    }
  };

  const handleAttach = async () => {
    if (!isDesktop) return;
    const paths = await auraApi.pickAttachments();
    if (paths.length > 0) {
      await addAttachmentsFromPaths(paths);
    }
  };

  const adjustHeight = () => {
    const el = textareaRef.current;
    if (!el) return;
    el.style.height = 'auto';
    el.style.height = `${Math.min(el.scrollHeight, 180)}px`;
  };

  return (
    <div className="px-4 sm:px-6 pb-4 pt-2 max-w-4xl mx-auto w-full">
      <div className="glass-panel-strong rounded-2xl p-2.5 shadow-elevated">
        {pendingAttachments.length > 0 && (
          <div className="flex flex-wrap gap-1.5 px-1.5 pb-2">
            {pendingAttachments.map((att) => (
              <span
                key={att.id}
                className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg bg-aura-accent/12 border border-aura-accent/25 text-xs text-aura-ink"
              >
                <FileText className="h-3.5 w-3.5 text-aura-accent" />
                <span className="max-w-[160px] truncate">{att.filename}</span>
                <button
                  type="button"
                  onClick={() => void removePendingAttachment(att.id)}
                  className="hover:text-rose-500 cursor-pointer"
                  aria-label={`Remove ${att.filename}`}
                >
                  <X className="h-3 w-3" />
                </button>
              </span>
            ))}
          </div>
        )}

        <textarea
          ref={textareaRef}
          value={text}
          onChange={(e) => {
            setText(e.target.value);
            adjustHeight();
          }}
          onKeyDown={handleKeyDown}
          rows={1}
          placeholder="Message Aura…"
          className="w-full resize-none bg-transparent px-2 py-1.5 text-sm text-aura-ink placeholder:text-aura-inkSubtle focus:outline-none max-h-[180px] select-text"
        />

        <div className="flex items-center justify-between gap-2 pt-1.5 px-1">
          <div className="flex items-center gap-1.5 min-w-0">
            <button
              type="button"
              onClick={() => void handleAttach()}
              disabled={!isDesktop}
              title="Attach files"
              aria-label="Attach files"
              className="h-8 w-8 rounded-lg flex items-center justify-center text-aura-inkMuted hover:text-aura-ink hover:bg-black/[0.05] dark:hover:bg-white/[0.07] transition-colors disabled:opacity-40 cursor-pointer"
            >
              <Paperclip className="h-4 w-4" />
            </button>

            <div className="relative flex items-center">
              <BookOpen className="h-3.5 w-3.5 text-aura-inkSubtle absolute left-2.5 pointer-events-none" />
              <select
                value={selectedKbId ?? ''}
                onChange={(e) => setSelectedKbId(e.target.value || null)}
                className="h-8 pl-8 pr-3 rounded-lg glass-subtle text-xs text-aura-inkMuted hover:text-aura-ink focus:outline-none focus:ring-2 focus:ring-aura-accent/40 cursor-pointer max-w-[190px]"
                aria-label="Select knowledge base"
              >
                <option value="" className="bg-slate-900 text-slate-100">
                  No knowledge base
                </option>
                {knowledgeBases.map((kb) => (
                  <option key={kb.id} value={kb.id} className="bg-slate-900 text-slate-100">
                    {kb.name}
                  </option>
                ))}
              </select>
            </div>
          </div>

          {isStreaming ? (
            <button
              type="button"
              onClick={onStop}
              className="h-8 px-3 rounded-xl bg-rose-500/20 hover:bg-rose-500/30 border border-rose-500/35 text-rose-500 dark:text-rose-300 inline-flex items-center gap-1.5 text-xs font-medium transition-colors cursor-pointer"
            >
              <Square className="h-3 w-3 fill-current" />
              <span>Stop</span>
            </button>
          ) : (
            <button
              type="button"
              onClick={submit}
              disabled={!text.trim() && pendingAttachments.length === 0}
              className={cn(
                'h-8 px-3.5 rounded-xl bg-aura-accent text-white inline-flex items-center gap-1.5 text-xs font-medium transition-all cursor-pointer border border-white/15',
                'hover:brightness-110 disabled:opacity-35 disabled:pointer-events-none',
              )}
              aria-label="Send message"
            >
              <Send className="h-3.5 w-3.5" />
              <span>Send</span>
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
