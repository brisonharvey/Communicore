import { useMemo } from 'react';
import { getTimeOfDayPhase, type AtmospherePhase } from '../utils/atmosphere';

interface EpcotBackdropProps {
  timeOfDayAtmosphere?: boolean;
  phaseOverride?: AtmospherePhase;
}

const STEP_X = 36;
const STEP_Y = STEP_X * 0.8660254; // Equilateral triangle height (~31.18)

interface StarlightProps {
  id: string;
  cx: number;
  cy: number;
  ray: number;
  accent: 'a' | 'b' | 'c';
}

function Starlight({ id, cx, cy, ray, accent }: StarlightProps) {
  const inner = 1.05;
  const color = `var(--epcot-accent-${accent})`;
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
          <stop offset="28%" style={{ stopColor: color, stopOpacity: 0.34 }} />
          <stop offset="100%" style={{ stopColor: color, stopOpacity: 0 }} />
        </radialGradient>
      </defs>
      <circle cx={cx} cy={cy} r={ray * 1.2} fill={`url(#${id})`} />
      <polygon points={points} fill="#f0f9ff" fillOpacity="0.82" />
    </g>
  );
}

/**
 * Purely decorative SVG backdrop rendering the Spaceship Earth geodesic
 * equilateral-triangle lattice and delicate 4-point starlight glints.
 * Colors come from the active theme's `--epcot-accent-*` variables.
 */
export function EpcotBackdrop({
  timeOfDayAtmosphere = false,
  phaseOverride,
}: EpcotBackdropProps) {
  const phase = timeOfDayAtmosphere ? (phaseOverride ?? getTimeOfDayPhase()) : null;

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
    <>
      {phase ? (
        <div
          aria-hidden="true"
          data-atmosphere-phase={phase}
          className="pointer-events-none absolute inset-0 z-0 transition-opacity duration-700"
          style={{
            background:
              phase === 'daylight'
                ? 'radial-gradient(ellipse at 18% 0%, rgba(56, 189, 248, 0.14), transparent 58%), radial-gradient(ellipse at 88% 100%, rgba(186, 230, 253, 0.10), transparent 55%)'
                : 'radial-gradient(ellipse at 16% 0%, rgba(99, 102, 241, 0.16), transparent 58%), radial-gradient(ellipse at 86% 100%, rgba(251, 191, 36, 0.12), transparent 55%)',
          }}
        />
      ) : null}
      <svg
      aria-hidden="true"
      viewBox="0 0 672 512"
      preserveAspectRatio="xMaxYMin slice"
      className="pointer-events-none absolute inset-0 w-full h-full z-0"
    >
      <defs>
        <linearGradient id="epcot-mesh-grad" x1="396" y1="0" x2="672" y2="360" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#94a3b8" stopOpacity="0" />
          <stop offset="45%" style={{ stopColor: 'var(--epcot-accent-a)', stopOpacity: 0.12 }} />
          <stop offset="80%" style={{ stopColor: 'var(--epcot-accent-b)', stopOpacity: 0.17 }} />
          <stop offset="100%" style={{ stopColor: 'var(--epcot-accent-c)', stopOpacity: 0.19 }} />
        </linearGradient>
      </defs>

      <path d={meshPath} stroke="url(#epcot-mesh-grad)" strokeWidth="0.75" fill="none" />

      <Starlight id="star-zenith" cx={336} cy={9} ray={6.5} accent="b" />
      <Starlight id="star-cyan" cx={622} cy={96} ray={8.0} accent="a" />
      <Starlight id="star-pink" cx={644} cy={172} ray={6.5} accent="b" />
      <Starlight id="star-rose" cx={568} cy={312} ray={6.0} accent="c" />
    </svg>
    </>
  );
}
