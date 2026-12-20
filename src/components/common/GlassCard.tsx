import { cn } from '@/lib/cn';
import type { HTMLAttributes } from 'react';

interface GlassCardProps extends HTMLAttributes<HTMLDivElement> {
  elevated?: boolean;
  subtle?: boolean;
}

export function GlassCard({
  className,
  elevated = false,
  subtle = false,
  ...props
}: GlassCardProps) {
  return (
    <div
      className={cn(
        'rounded-card transition-all duration-150',
        elevated ? 'glass-panel-strong' : subtle ? 'glass-subtle' : 'glass-panel',
        className,
      )}
      {...props}
    />
  );
}
