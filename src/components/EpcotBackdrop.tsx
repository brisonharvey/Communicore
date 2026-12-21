import { useMemo } from 'react';
import type { MonorailStripe, ThemePreset } from '../types/commands';

const STEP_X = 36;
const STEP_Y = STEP_X * 0.8660254; // Equilateral triangle height (~31.18)

interface StarlightProps {
  id: string;
  cx: number;
  cy: number;
  ray: number;
  color: string;
}

function Starlight({ id, cx, cy, ray, color }: StarlightProps) {
  const inner = 1.05;
  const points = [
    `${cx},${cy - ray}`,
    `${cx + inner},${cy - inner}`,
    `${cx + ray},${cy}`,
    `${cx + inner},${cy + inner}`,
    `${cx},${cy + ray}`,
    `${cx - inner},${cy + inner}`,
    `${cx - ray},${cy}`,
    `${cx - inner},${cy - inner}`,
  ].join(' ');

  return (
    <g>
      <defs>
        <radialGradient id={id} cx="50%" cy="50%" r="50%">
          <stop offset="0%" stopColor="#ffffff" stopOpacity="0.72" />
          <stop offset="28%" stopColor={color} stopOpacity="0.34" />
          <stop offset="100%" stopColor={color} stopOpacity="0" />
        </radialGradient>
      </defs>
      <circle cx={cx} cy={cy} r={ray * 1.2} fill={`url(#${id})`} />
      <polygon points={points} fill="#f0f9ff" fillOpacity="0.82" />
    </g>
  );
}

const MONORAIL_HEX: Record<MonorailStripe, string> = {
  coral: '#fb7185',
  lime: '#a3e635',
  teal: '#2dd4bf',
  gold: '#facc15',
  blue: '#38bdf8',
};

function themePalette(theme: ThemePreset, stripe: MonorailStripe): [string, string, string] {
  switch (theme) {
    case 'epcot82':
      return ['#14b8a6', '#f59e0b', '#f97316'];
    case 'monorail': {
      const accent = MONORAIL_HEX[stripe] ?? '#fb7185';
      return ['#e2e8f0', accent, accent];
    }
    case 'tron_grid':
      return ['#22d3ee', '#38bdf8', '#0ea5e9'];
    case 'haunted_mansion':
      return ['#a855f7', '#34d399', '#2dd4bf'];
    case 'beacon_of_magic':
    default:
      return ['#c084fc', '#f472b6', '#fb7185'];
  }
}

interface EpcotBackdropProps {
  theme?: ThemePreset;
  monorailStripe?: MonorailStripe;
}

/**
 * Purely decorative SVG backdrop rendering the Spaceship Earth geodesic
 * equilateral-triangle lattice and delicate 4-point starlight glints.
 */
export function EpcotBackdrop({
  theme = 'beacon_of_magic',
  monorailStripe = 'coral',
}: EpcotBackdropProps) {
  const [c1, c2, c3] = themePalette(theme, monorailStripe);

  const meshPath = useMemo(() => {
    const startX = 396;
    const endX = 684;
    const height = 520;
    const rows = Math.ceil(height / STEP_Y) + 1;
    const cols = Math.ceil((endX - startX) / STEP_X) + 2;
    const segments: string[] = [];

    for (let r = -1; r <= rows; r += 1) {
      const yTop = r * STEP_Y;
      const yBot = (r + 1) * STEP_Y;
      const xOff = r % 2 === 0 ? 0 : STEP_X * 0.5;
      for (let c = -1; c <= cols; c += 1) {
        const x = startX + c * STEP_X + xOff;
        segments.push(`M${x.toFixed(1)},${yTop.toFixed(1)}L${(x + STEP_X).toFixed(1)},${yTop.toFixed(1)}`);
        segments.push(
          `M${x.toFixed(1)},${yTop.toFixed(1)}L${(x + STEP_X * 0.5).toFixed(1)},${yBot.toFixed(1)}`
        );
        segments.push(
          `M${(x + STEP_X).toFixed(1)},${yTop.toFixed(1)}L${(x + STEP_X * 0.5).toFixed(1)},${yBot.toFixed(1)}`
        );
      }
    }
    return segments.join('');
  }, []);

  return (
    <svg
      aria-hidden="true"
      viewBox="0 0 672 512"
      preserveAspectRatio="xMaxYMin slice"
      className="pointer-events-none absolute inset-0 w-full h-full z-0"
    >
      <defs>
        <linearGradient id="epcot-mesh-grad" x1="396" y1="0" x2="672" y2="360" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#94a3b8" stopOpacity="0" />
          <stop offset="45%" stopColor={c1} stopOpacity="0.12" />
          <stop offset="80%" stopColor={c2} stopOpacity="0.17" />
          <stop offset="100%" stopColor={c3} stopOpacity="0.19" />
        </linearGradient>
      </defs>

      <path d={meshPath} stroke="url(#epcot-mesh-grad)" strokeWidth="0.75" fill="none" />

      <Starlight id="star-zenith" cx={336} cy={3.5} ray={6.5} color={c2} />
      <Starlight id="star-cyan" cx={614} cy={46} ray={8.0} color={c1} />
      <Starlight id="star-pink" cx={644} cy={172} ray={6.5} color={c2} />
      <Starlight id="star-rose" cx={568} cy={312} ray={6.0} color={c3} />
    </svg>
  );
}
