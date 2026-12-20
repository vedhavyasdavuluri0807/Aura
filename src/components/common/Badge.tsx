import { cn } from '@/lib/cn';
import type { HTMLAttributes } from 'react';

type Tone = 'neutral' | 'accent' | 'success' | 'warning' | 'danger';

interface BadgeProps extends HTMLAttributes<HTMLSpanElement> {
  tone?: Tone;
}

const tones: Record<Tone, string> = {
  neutral: 'bg-black/[0.05] dark:bg-white/[0.07] text-aura-inkMuted border-transparent',
  accent: 'bg-aura-accent/15 text-aura-accent border-aura-accent/25',
  success: 'bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border-emerald-500/25',
  warning: 'bg-amber-500/15 text-amber-700 dark:text-amber-300 border-amber-500/25',
  danger: 'bg-rose-500/15 text-rose-700 dark:text-rose-300 border-rose-500/25',
};

export function Badge({ tone = 'neutral', className, ...props }: BadgeProps) {
  return (
    <span
      className={cn(
        'inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-[11px] font-medium leading-4',
        tones[tone],
        className,
      )}
      {...props}
    />
  );
}
