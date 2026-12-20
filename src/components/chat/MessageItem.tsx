import {
  Check,
  Copy,
  FileText,
  Pencil,
  RotateCcw,
  Square,
  AlertCircle,
  BookOpen,
} from 'lucide-react';
import { useState } from 'react';
import { AuraLogo } from '@/components/common/AuraLogo';
import { Badge } from '@/components/common/Badge';
import { Button } from '@/components/common/Button';
import { MarkdownContent } from './MarkdownContent';
import { formatDuration } from '@/lib/format';
import { cn } from '@/lib/cn';
import type { ChatMessage } from '@/types';

interface MessageItemProps {
  message: ChatMessage;
  isStreaming: boolean;
  canMutate: boolean;
  onRegenerate: (assistantMessageId: string) => void;
  onEditAndResend: (userMessageId: string, newContent: string) => void;
}

export function MessageItem({
  message,
  isStreaming,
  canMutate,
  onRegenerate,
  onEditAndResend,
}: MessageItemProps) {
  const [copied, setCopied] = useState(false);
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(message.content);
  const [expandedCitation, setExpandedCitation] = useState<number | null>(null);

  const isUser = message.role === 'user';

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(message.content);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1600);
    } catch {
      // ignore
    }
  };

  const handleSaveEdit = () => {
    const trimmed = draft.trim();
    if (!trimmed) return;
    setEditing(false);
    onEditAndResend(message.id, trimmed);
  };

  return (
    <div
      className={cn(
        'group flex gap-3.5 px-4 sm:px-6 py-4 max-w-4xl mx-auto w-full',
        isUser ? 'justify-end' : 'justify-start',
      )}
    >
      {!isUser && (
        <div className="h-8 w-8 rounded-xl glass-panel flex items-center justify-center shrink-0 mt-0.5">
          <AuraLogo size={18} />
        </div>
      )}

      <div className={cn('min-w-0 flex flex-col', isUser ? 'items-end max-w-[78%]' : 'flex-1')}>
        {message.attachments.length > 0 && (
          <div className="flex flex-wrap gap-1.5 mb-2">
            {message.attachments.map((att) => (
              <span
                key={att.id}
                className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg glass-subtle text-[11px] text-aura-inkMuted"
              >
                <FileText className="h-3 w-3 text-aura-accent" />
                <span className="max-w-[180px] truncate">{att.filename}</span>
              </span>
            ))}
          </div>
        )}

        {editing ? (
          <div className="w-full min-w-[280px] glass-panel-strong rounded-2xl p-3 space-y-2.5">
            <textarea
              value={draft}
              onChange={(e) => setDraft(e.target.value)}
              rows={3}
              className="w-full bg-transparent text-sm text-aura-ink resize-none focus:outline-none select-text"
              autoFocus
            />
            <div className="flex justify-end gap-2">
              <Button size="sm" variant="ghost" onClick={() => setEditing(false)}>
                Cancel
              </Button>
              <Button size="sm" variant="primary" onClick={handleSaveEdit}>
                Save & Resend
              </Button>
            </div>
          </div>
        ) : (
          <div
            className={cn(
              'rounded-2xl px-4 py-3',
              isUser
                ? 'bg-aura-accent/18 border border-aura-accent/25 text-aura-ink text-[0.935rem] leading-relaxed select-text whitespace-pre-wrap break-words'
                : 'glass-panel w-full',
            )}
          >
            {isUser ? (
              message.content
            ) : (
              <MarkdownContent
                content={message.content || (isStreaming ? '' : '…')}
                streaming={isStreaming}
              />
            )}

            {message.error && (
              <div className="mt-2.5 flex items-center gap-1.5 text-xs text-rose-500">
                <AlertCircle className="h-3.5 w-3.5 shrink-0" />
                <span>{message.error}</span>
              </div>
            )}
          </div>
        )}

        {/* Citations */}
        {!isUser && message.citations.length > 0 && (
          <div className="mt-2.5 w-full space-y-1.5">
            <div className="flex flex-wrap items-center gap-1.5">
              <span className="inline-flex items-center gap-1 text-[11px] font-medium text-aura-inkSubtle mr-0.5">
                <BookOpen className="h-3 w-3" />
                Sources
              </span>
              {message.citations.map((cit) => {
                const loc =
                  cit.page !== null
                    ? `p. ${cit.page}`
                    : cit.section
                      ? cit.section
                      : `chunk ${cit.chunkIndex + 1}`;
                const active = expandedCitation === cit.index;
                return (
                  <button
                    key={`${cit.documentId}-${cit.index}`}
                    type="button"
                    onClick={() => setExpandedCitation(active ? null : cit.index)}
                    className={cn(
                      'inline-flex items-center gap-1 px-2 py-0.5 rounded-lg text-[11px] border transition-colors cursor-pointer',
                      active
                        ? 'bg-aura-accent/18 border-aura-accent/35 text-aura-accent'
                        : 'glass-subtle text-aura-inkMuted hover:text-aura-ink',
                    )}
                  >
                    <span className="font-semibold">[{cit.index}]</span>
                    <span className="max-w-[140px] truncate">{cit.filename}</span>
                    <span className="text-aura-inkSubtle">· {loc}</span>
                  </button>
                );
              })}
            </div>

            {expandedCitation !== null &&
              (() => {
                const cit = message.citations.find((c) => c.index === expandedCitation);
                if (!cit) return null;
                return (
                  <div className="glass-subtle rounded-xl p-3 text-xs space-y-1 animate-aura-fade-in">
                    <div className="flex items-center justify-between gap-2">
                      <span className="font-semibold text-aura-ink truncate">
                        [{cit.index}] {cit.filename}
                      </span>
                      <Badge tone="accent">{Math.round(cit.score * 100)}% match</Badge>
                    </div>
                    <p className="text-[11px] text-aura-inkSubtle">
                      {cit.page !== null ? `Page ${cit.page}` : ''}
                      {cit.page !== null && cit.section ? ' · ' : ''}
                      {cit.section ?? ''}
                    </p>
                    <p className="text-aura-inkMuted leading-relaxed select-text">{cit.snippet}</p>
                  </div>
                );
              })()}
          </div>
        )}

        {/* Meta & Actions */}
        {!editing && (
          <div className="mt-1.5 flex items-center gap-1 opacity-75 group-hover:opacity-100 transition-opacity">
            <button
              type="button"
              onClick={() => void handleCopy()}
              className="h-6 px-1.5 rounded-md inline-flex items-center gap-1 text-[11px] text-aura-inkSubtle hover:text-aura-ink hover:bg-black/[0.05] dark:hover:bg-white/[0.07] cursor-pointer"
              title="Copy message"
            >
              {copied ? (
                <Check className="h-3 w-3 text-emerald-500" />
              ) : (
                <Copy className="h-3 w-3" />
              )}
              <span>{copied ? 'Copied' : 'Copy'}</span>
            </button>

            {isUser && canMutate && (
              <button
                type="button"
                onClick={() => {
                  setDraft(message.content);
                  setEditing(true);
                }}
                className="h-6 px-1.5 rounded-md inline-flex items-center gap-1 text-[11px] text-aura-inkSubtle hover:text-aura-ink hover:bg-black/[0.05] dark:hover:bg-white/[0.07] cursor-pointer"
                title="Edit and resend"
              >
                <Pencil className="h-3 w-3" />
                <span>Edit</span>
              </button>
            )}

            {!isUser && canMutate && !isStreaming && (
              <button
                type="button"
                onClick={() => onRegenerate(message.id)}
                className="h-6 px-1.5 rounded-md inline-flex items-center gap-1 text-[11px] text-aura-inkSubtle hover:text-aura-ink hover:bg-black/[0.05] dark:hover:bg-white/[0.07] cursor-pointer"
                title="Regenerate response"
              >
                <RotateCcw className="h-3 w-3" />
                <span>Regenerate</span>
              </button>
            )}

            {!isUser && message.stopped && (
              <span className="ml-1 inline-flex items-center gap-1 text-[10px] text-amber-500">
                <Square className="h-2.5 w-2.5 fill-current" />
                Stopped
              </span>
            )}

            {!isUser && (message.tokenCount || message.generationMs) && (
              <span className="ml-1.5 text-[10px] text-aura-inkSubtle">
                {message.tokenCount ? `~${message.tokenCount} tok` : ''}
                {message.tokenCount && message.generationMs ? ' · ' : ''}
                {formatDuration(message.generationMs)}
              </span>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
