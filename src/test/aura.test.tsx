import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { describe, expect, it, vi, beforeEach } from 'vitest';
import { App } from '@/App';
import { MarkdownContent } from '@/components/chat/MarkdownContent';
import { formatBytes, formatContextLength, groupByDateLabel } from '@/lib/format';
import { useAuraStore } from '@/store/useAuraStore';

describe('format helpers', () => {
  it('formats byte sizes cleanly', () => {
    expect(formatBytes(0)).toBe('0 B');
    expect(formatBytes(1024)).toBe('1.00 KB');
    expect(formatBytes(4 * 1024 * 1024 * 1024)).toBe('4.00 GB');
  });

  it('formats context lengths', () => {
    expect(formatContextLength(0)).toBe('—');
    expect(formatContextLength(4096)).toBe('4K');
    expect(formatContextLength(8192)).toBe('8K');
    expect(formatContextLength(512)).toBe('512');
  });

  it('groups timestamps by date label', () => {
    expect(groupByDateLabel(Date.now())).toBe('Today');
    expect(groupByDateLabel(Date.now() - 86_400_000)).toBe('Yesterday');
  });
});

describe('MarkdownContent', () => {
  it('renders markdown headings, code blocks with copy button, and escapes raw HTML', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.assign(navigator, {
      clipboard: { writeText },
    });

    render(
      <MarkdownContent
        content={'## Summary\n\n```ts\nconst aura = "local";\n```\n\n<script>alert(1)</script>'}
      />,
    );

    expect(screen.getByRole('heading', { name: 'Summary' })).toBeInTheDocument();
    const copyBtn = screen.getByRole('button', { name: 'Copy code' });
    fireEvent.click(copyBtn);

    await waitFor(() => {
      expect(writeText).toHaveBeenCalledWith('const aura = "local";');
    });

    // Raw HTML script tag must never execute or appear as a script node
    expect(document.querySelector('script')).toBeNull();
  });
});

describe('Aura App Shell', () => {
  beforeEach(() => {
    useAuraStore.setState({
      initialized: false,
      isDesktop: false,
      activeRoute: 'welcome',
      models: [],
      conversations: [],
      messages: [],
      knowledgeBases: [],
    });
  });

  it('starts cleanly without any model installed and navigates between all pages', async () => {
    render(<App />);

    // Branded strictly as Aura
    expect(screen.getAllByText('Aura').length).toBeGreaterThan(0);

    // Navigate to Models page
    fireEvent.click(screen.getByRole('button', { name: 'Models' }));
    expect(await screen.findByText('No models imported')).toBeInTheDocument();

    // Navigate to Documents page
    fireEvent.click(screen.getByRole('button', { name: 'Documents' }));
    expect(await screen.findByText('No knowledge base selected')).toBeInTheDocument();

    // Navigate to History page
    fireEvent.click(screen.getByRole('button', { name: 'History' }));
    expect(await screen.findByText('No conversations yet')).toBeInTheDocument();

    // Navigate to Settings page and toggle theme
    fireEvent.click(screen.getByRole('button', { name: 'Settings' }));
    expect(await screen.findByText('Telemetry Disabled')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: 'Light' }));
    expect(document.documentElement.classList.contains('dark')).toBe(false);

    fireEvent.click(screen.getByRole('button', { name: 'Dark' }));
    expect(document.documentElement.classList.contains('dark')).toBe(true);
  });
});
