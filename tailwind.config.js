/** @type {import('tailwindcss').Config} */
export default {
  content: ['./index.html', './src/**/*.{ts,tsx}'],
  darkMode: 'class',
  theme: {
    extend: {
      fontFamily: {
        sans: [
          'Inter',
          'Segoe UI Variable',
          'SF Pro Text',
          '-apple-system',
          'BlinkMacSystemFont',
          'Segoe UI',
          'sans-serif',
        ],
        mono: [
          'JetBrains Mono',
          'Cascadia Code',
          'SF Mono',
          'Fira Code',
          'Consolas',
          'monospace',
        ],
      },
      colors: {
        aura: {
          accent: 'rgb(var(--aura-accent) / <alpha-value>)',
          accentSoft: 'rgb(var(--aura-accent-soft) / <alpha-value>)',
          surface: 'rgb(var(--aura-surface) / <alpha-value>)',
          surfaceElevated: 'rgb(var(--aura-surface-elevated) / <alpha-value>)',
          border: 'rgb(var(--aura-border) / <alpha-value>)',
          ink: 'rgb(var(--aura-ink) / <alpha-value>)',
          inkMuted: 'rgb(var(--aura-ink-muted) / <alpha-value>)',
          inkSubtle: 'rgb(var(--aura-ink-subtle) / <alpha-value>)',
        },
      },
      borderRadius: {
        glass: '16px',
        card: '14px',
      },
      boxShadow: {
        glass: 'var(--aura-shadow-glass)',
        elevated: 'var(--aura-shadow-elevated)',
        glow: 'var(--aura-shadow-glow)',
      },
      keyframes: {
        'aura-pulse': {
          '0%, 100%': { opacity: '0.55', transform: 'scale(1)' },
          '50%': { opacity: '0.85', transform: 'scale(1.04)' },
        },
        'aura-fade-in': {
          '0%': { opacity: '0', transform: 'translateY(6px)' },
          '100%': { opacity: '1', transform: 'translateY(0)' },
        },
        'aura-cursor': {
          '0%, 49%': { opacity: '1' },
          '50%, 100%': { opacity: '0' },
        },
      },
      animation: {
        'aura-pulse': 'aura-pulse 8s ease-in-out infinite',
        'aura-fade-in': 'aura-fade-in 0.22s ease-out',
        'aura-cursor': 'aura-cursor 0.9s steps(1, end) infinite',
      },
    },
  },
  plugins: [],
};
