import { cn } from '@/lib/cn';

interface AuraLogoProps {
  size?: number;
  className?: string;
}

/**
 * Original luminous geometric orb mark for Aura.
 */
export function AuraLogo({ size = 28, className }: AuraLogoProps) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 64 64"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      className={cn('shrink-0', className)}
      aria-label="Aura"
    >
      <defs>
        <linearGradient
          id="auraRingGrad"
          x1="10"
          y1="10"
          x2="54"
          y2="54"
          gradientUnits="userSpaceOnUse"
        >
          <stop offset="0%" stopColor="#7DD3FC" />
          <stop offset="50%" stopColor="#818CF8" />
          <stop offset="100%" stopColor="#C084FC" />
        </linearGradient>
        <radialGradient id="auraCoreGlow" cx="50%" cy="50%" r="50%">
          <stop offset="0%" stopColor="#818CF8" stopOpacity="0.45" />
          <stop offset="100%" stopColor="#818CF8" stopOpacity="0" />
        </radialGradient>
      </defs>
      <circle cx="32" cy="32" r="28" fill="url(#auraCoreGlow)" />
      <circle cx="32" cy="32" r="19" stroke="url(#auraRingGrad)" strokeWidth="5.5" />
      <circle
        cx="32"
        cy="32"
        r="6"
        fill="currentColor"
        className="text-slate-100 dark:text-white"
      />
    </svg>
  );
}
