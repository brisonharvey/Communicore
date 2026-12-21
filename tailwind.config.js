/** @type {import('tailwindcss').Config} */
export default {
  content: ['./index.html', './src/**/*.{ts,tsx}'],
  theme: {
    extend: {
      colors: {
        epcot: {
          obsidian: '#0c0e1a',
          surface: '#12192a',
          slate: '#222e44',
          border: 'rgba(186, 230, 253, 0.24)',
          cyan: '#7dd3fc',
          ice: '#bae6fd',
          violet: '#c084fc',
          lavender: '#d8b4fe',
          indigo: '#c084fc',
          pink: '#f472b6',
          magenta: '#ec4899',
          rose: '#fb7185',
          emerald: '#4ade80',
          text: '#f1f5f9',
          bright: '#f8fafc',
          muted: '#94a3b8',
        },
      },
      fontFamily: {
        sans: ['Outfit', 'Inter', 'Cantarell', 'Ubuntu', 'system-ui', 'sans-serif'],
        display: ['Montserrat', 'Outfit', 'Inter', 'sans-serif'],
        mono: ['JetBrains Mono', 'Ubuntu Mono', 'ui-monospace', 'monospace'],
      },
    },
  },
  plugins: [],
};
