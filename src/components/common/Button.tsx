import { cn } from '@/lib/cn';
import type { ButtonHTMLAttributes } from 'react';

type Variant = 'primary' | 'secondary' | 'ghost' | 'danger';
type Size = 'sm' | 'md' | 'lg' | 'icon';

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: Variant;
  size?: Size;
}

const variantClasses: Record<Variant, string> = {
  primary:
    'bg-aura-accent text-white shadow-sm hover:brightness-110 active:brightness-95 disabled:opacity-45 border border-white/15',
  secondary:
    'glass-subtle text-aura-ink hover:bg-black/[0.04] dark:hover:bg-white/[0.08] disabled:opacity-45',
  ghost:
    'text-aura-inkMuted hover:text-aura-ink hover:bg-black/[0.05] dark:hover:bg-white/[0.07] disabled:opacity-45',
  danger:
    'bg-rose-500/15 text-rose-600 dark:text-rose-300 border border-rose-500/25 hover:bg-rose-500/25 disabled:opacity-45',
};

const sizeClasses: Record<Size, string> = {
  sm: 'h-8 px-3 text-xs gap-1.5 rounded-lg',
  md: 'h-9 px-3.5 text-sm gap-2 rounded-xl',
  lg: 'h-11 px-5 text-sm gap-2 rounded-xl',
  icon: 'h-8 w-8 rounded-lg justify-center',
};

export function Button({
  variant = 'secondary',
  size = 'md',
  className,
  type = 'button',
  ...props
}: ButtonProps) {
  return (
    <button
      type={type}
      className={cn(
        'inline-flex items-center font-medium transition-all duration-150 focus:outline-none focus-visible:ring-2 focus-visible:ring-aura-accent/50 disabled:pointer-events-none select-none cursor-pointer',
        variantClasses[variant],
        sizeClasses[size],
        className,
      )}
      {...props}
    />
  );
}
