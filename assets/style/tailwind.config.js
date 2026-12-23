/** @type {import('tailwindcss').Config} */
const v = (name) => `rgb(var(--${name}) / <alpha-value>)`;

export default {
  content: ['./src/ui/**/*.rs'],
  darkMode: 'class',
  theme: {
    extend: {
      ringOffsetColor: { DEFAULT: 'transparent' },
      colors: {
        canvas: v('canvas'),
        side: v('side'),
        card: v('card'),
        soft: v('soft'),
        raised: v('raised'),
        line: v('line'),
        ink: { DEFAULT: v('ink'), 2: v('ink-2'), 3: v('ink-3') },
        brand: { DEFAULT: v('brand'), 2: v('brand-2'), soft: v('brand-soft'), ink: v('brand-ink'), on: v('brand-on') },
        violet: v('violet'),
        cyan: v('cyan'),
        ok: v('ok'),
        warn: v('warn'),
        bad: v('bad'),
        info: v('info'),
      },
      fontFamily: {
        sans: ['"Inter"', '"Noto Kufi Arabic"', 'system-ui', 'sans-serif'],
        display: ['"Manrope"', '"Noto Kufi Arabic"', 'system-ui', 'sans-serif'],
      },
      borderRadius: { xl2: '1.25rem', '4xl': '2rem' },
      boxShadow: {
        soft: '0 1px 2px rgb(var(--shadow) / .04), 0 8px 24px -12px rgb(var(--shadow) / .12)',
        lift: '0 2px 4px rgb(var(--shadow) / .05), 0 24px 48px -18px rgb(var(--shadow) / .28)',
        glow: '0 12px 32px -10px rgb(var(--brand) / .55)',
        pop: '0 24px 64px -16px rgb(0 0 0 / .45)',
      },
      keyframes: {
        shimmer: { '100%': { transform: 'translateX(100%)' } },
        pulseDot: { '0%,100%': { opacity: 1 }, '50%': { opacity: 0.35 } },
      },
      animation: {
        shimmer: 'shimmer 1.6s infinite',
        'pulse-dot': 'pulseDot 1.8s ease-in-out infinite',
      },
    },
  },
  plugins: [],
};
