import { Check, Copy } from 'lucide-react';
import {
  isValidElement,
  useRef,
  useState,
  type ComponentPropsWithoutRef,
  type ReactNode,
} from 'react';
import ReactMarkdown from 'react-markdown';
import rehypeHighlight from 'rehype-highlight';
import remarkGfm from 'remark-gfm';

interface CodeBlockProps extends ComponentPropsWithoutRef<'code'> {
  node?: unknown;
}

function extractText(node: ReactNode): string {
  if (typeof node === 'string' || typeof node === 'number') {
    return String(node);
  }
  if (Array.isArray(node)) {
    return node.map(extractText).join('');
  }
  if (isValidElement<{ children?: ReactNode }>(node)) {
    return extractText(node.props.children);
  }
  return '';
}

function CodeBlock({ className, children, node: _node, ...props }: CodeBlockProps) {
  const [copied, setCopied] = useState(false);
  const codeRef = useRef<HTMLElement>(null);
  const match = /language-(\w+)/.exec(className ?? '');
  const rawText = extractText(children).replace(/\n$/, '');
  const isBlock = Boolean(match) || rawText.includes('\n');

  if (!isBlock) {
    return (
      <code className={className} {...props}>
        {children}
      </code>
    );
  }

  const language = match?.[1] ?? 'text';

  const handleCopy = async () => {
    const textToCopy = (codeRef.current?.textContent ?? rawText).replace(/\n$/, '');
    try {
      await navigator.clipboard.writeText(textToCopy);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1800);
    } catch {
      // ignore clipboard errors
    }
  };

  return (
    <div className="my-3 rounded-xl overflow-hidden border border-[var(--aura-glass-border)] bg-[var(--aura-code-bg)]">
      <div className="flex items-center justify-between px-3.5 py-1.5 border-b border-[var(--aura-glass-border)] bg-black/[0.03] dark:bg-white/[0.03]">
        <span className="text-[11px] font-mono uppercase tracking-wider text-aura-inkSubtle">
          {language}
        </span>
        <button
          type="button"
          onClick={() => void handleCopy()}
          className="inline-flex items-center gap-1 text-[11px] font-medium text-aura-inkMuted hover:text-aura-ink transition-colors cursor-pointer"
          aria-label="Copy code"
        >
          {copied ? (
            <>
              <Check className="h-3.5 w-3.5 text-emerald-500" />
              <span className="text-emerald-500">Copied</span>
            </>
          ) : (
            <>
              <Copy className="h-3.5 w-3.5" />
              <span>Copy</span>
            </>
          )}
        </button>
      </div>
      <div className="overflow-x-auto p-3.5">
        <code
          ref={codeRef}
          className={`font-mono text-[12.5px] leading-relaxed ${className ?? ''}`}
          {...props}
        >
          {children}
        </code>
      </div>
    </div>
  );
}

interface MarkdownContentProps {
  content: string;
  streaming?: boolean;
}

export function MarkdownContent({ content, streaming = false }: MarkdownContentProps) {
  return (
    <div className="aura-prose select-text">
      {/* Never enable rehype-raw so embedded HTML/scripts from models or docs cannot execute */}
      <ReactMarkdown
        remarkPlugins={[remarkGfm]}
        rehypePlugins={[rehypeHighlight]}
        components={{
          code: CodeBlock,
          pre: ({ children }) => <>{children}</>,
          a: ({ href, children }) => (
            <a href={href} target="_blank" rel="noopener noreferrer">
              {children}
            </a>
          ),
        }}
      >
        {content}
      </ReactMarkdown>
      {streaming && (
        <span className="inline-block w-2 h-4 ml-0.5 align-middle rounded-sm bg-aura-accent animate-aura-cursor" />
      )}
    </div>
  );
}
