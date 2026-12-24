import { forwardRef } from 'react';
import { DEFAULT_APP_CONFIG, type PrefixConfig } from '../types/commands';

interface SearchBarProps {
  query: string;
  onChange: (value: string) => void;
  isLoading?: boolean;
  activeMode?: string | null;
  prefixes?: PrefixConfig;
  settingsOpen?: boolean;
  onToggleSettings?: () => void;
}

function matchesPrefixToken(start: string, trimmed: string, prefix: string): boolean {
  const p = prefix.toLowerCase();
  if (!p) return false;
  const tl = trimmed.toLowerCase();
  const sl = start.toLowerCase();
  return tl === p || sl.startsWith(`${p} `);
}

export function detectPavilionRing(
  query: string,
  prefixes: PrefixConfig = DEFAULT_APP_CONFIG.prefixes
): string {
  const start = query.trimStart();
  const trimmed = start.trimEnd();
  if (matchesPrefixToken(start, trimmed, prefixes.spotify)) {
    return 'ring-1 ring-inset ring-emerald-400/45 bg-emerald-400/[0.04]';
  }
  if (
    matchesPrefixToken(start, trimmed, prefixes.weather) ||
    (prefixes.weather.toLowerCase() === 'wx' && matchesPrefixToken(start, trimmed, 'weather'))
  ) {
    return 'ring-1 ring-inset ring-sky-400/45 bg-sky-400/[0.04]';
  }
  if (
    matchesPrefixToken(start, trimmed, prefixes.todoistToday) ||
    start.toLowerCase().startsWith(`${prefixes.todoistAdd.toLowerCase()} `)
  ) {
    return 'ring-1 ring-inset ring-epcot-pink/45 bg-epcot-pink/[0.04]';
  }
  if (
    matchesPrefixToken(start, trimmed, prefixes.flights) ||
    (prefixes.flights.toLowerCase() === 'fl' && matchesPrefixToken(start, trimmed, 'flight'))
  ) {
    return 'ring-1 ring-inset ring-epcot-cyan/45 bg-epcot-cyan/[0.04]';
  }
  if (
    matchesPrefixToken(start, trimmed, prefixes.disney) ||
    (prefixes.disney.toLowerCase() === 'wdw' &&
      ['epcot', 'ep', 'mk', 'magic', 'hs', 'dhs', 'hollywood', 'ak', 'dak', 'animal', 'dl', 'dlr', 'disneyland', 'dca', 'disney'].some((p) =>
        matchesPrefixToken(start, trimmed, p)
      ))
  ) {
    return 'ring-1 ring-inset ring-amber-400/45 bg-amber-400/[0.04]';
  }
  if (matchesPrefixToken(start, trimmed, prefixes.gemini)) {
    return 'ring-1 ring-inset ring-epcot-violet/50 bg-epcot-violet/[0.05]';
  }
  return '';
}

function detectBadge(
  query: string,
  prefixes: PrefixConfig
): { label: string; tone: string } | null {
  const start = query.trimStart();
  const trimmed = start.trimEnd();
  if (start.startsWith('=')) {
    return {
      label: 'MATH',
      tone: 'text-epcot-emerald border-epcot-emerald/40 bg-emerald-400/12',
    };
  }
  if (trimmed === '~' || start.startsWith('~/') || start.startsWith('/')) {
    return {
      label: 'FILES',
      tone: 'text-epcot-cyan border-epcot-cyan/45 bg-epcot-cyan/12',
    };
  }
  if (matchesPrefixToken(start, trimmed, prefixes.contentSearch)) {
    return {
      label: 'CONTENT',
      tone: 'text-epcot-cyan border-epcot-cyan/45 bg-epcot-cyan/12',
    };
  }
  if (matchesPrefixToken(start, trimmed, prefixes.spell)) {
    return {
      label: 'SPELL',
      tone: 'text-epcot-lavender border-epcot-lavender/40 bg-epcot-violet/15',
    };
  }
  if (matchesPrefixToken(start, trimmed, prefixes.contacts)) {
    return {
      label: 'CONTACTS',
      tone: 'text-epcot-cyan border-epcot-cyan/45 bg-epcot-cyan/12',
    };
  }
  if (matchesPrefixToken(start, trimmed, prefixes.terminal)) {
    return {
      label: 'SHELL',
      tone: 'text-amber-300 border-amber-400/40 bg-amber-400/12',
    };
  }
  if (matchesPrefixToken(start, trimmed, prefixes.settings)) {
    return {
      label: 'SETTINGS',
      tone: 'text-epcot-cyan border-epcot-cyan/45 bg-epcot-cyan/12',
    };
  }
  if (matchesPrefixToken(start, trimmed, prefixes.gemini)) {
    return {
      label: 'GEMINI',
      tone: 'text-epcot-lavender border-epcot-violet/45 bg-epcot-violet/15',
    };
  }
  if (
    matchesPrefixToken(start, trimmed, prefixes.todoistToday) ||
    start.toLowerCase().startsWith(`${prefixes.todoistAdd.toLowerCase()} `)
  ) {
    return {
      label: 'TODOIST',
      tone: 'text-epcot-pink border-epcot-pink/45 bg-epcot-pink/15',
    };
  }
  if (matchesPrefixToken(start, trimmed, prefixes.spotify)) {
    return {
      label: 'SPOTIFY',
      tone: 'text-epcot-cyan border-epcot-cyan/45 bg-epcot-cyan/12',
    };
  }
  if (matchesPrefixToken(start, trimmed, prefixes.emoji)) {
    return {
      label: 'EMOJI',
      tone: 'text-amber-300 border-amber-400/40 bg-amber-400/12',
    };
  }
  if (matchesPrefixToken(start, trimmed, prefixes.clipboard)) {
    return {
      label: 'CLIPBOARD',
      tone: 'text-epcot-ice border-epcot-cyan/40 bg-sky-400/12',
    };
  }
  if (matchesPrefixToken(start, trimmed, prefixes.bitwarden)) {
    return {
      label: 'BITWARDEN',
      tone: 'text-sky-300 border-sky-400/45 bg-sky-500/15',
    };
  }
  if (matchesPrefixToken(start, trimmed, prefixes.flights)) {
    return {
      label: 'FLIGHTS',
      tone: 'text-epcot-cyan border-epcot-cyan/45 bg-epcot-cyan/12',
    };
  }
  if (
    matchesPrefixToken(start, trimmed, prefixes.disney) ||
    (prefixes.disney.toLowerCase() === 'wdw' &&
      ['epcot', 'ep', 'mk', 'magic', 'hs', 'dhs', 'hollywood', 'ak', 'dak', 'animal', 'dl', 'dlr', 'disneyland', 'dca', 'disney'].some((p) =>
        matchesPrefixToken(start, trimmed, p)
      ))
  ) {
    return {
      label: 'PARKS',
      tone: 'text-epcot-pink border-epcot-pink/45 bg-epcot-pink/12',
    };
  }
  if (matchesPrefixToken(start, trimmed, prefixes.notes)) {
    return {
      label: 'NOTES',
      tone: 'text-amber-200 border-amber-400/40 bg-amber-400/12',
    };
  }
  if (matchesPrefixToken(start, trimmed, prefixes.timers)) {
    return {
      label: 'TIMER',
      tone: 'text-epcot-pink border-epcot-pink/40 bg-epcot-pink/12',
    };
  }
  if (matchesPrefixToken(start, trimmed, prefixes.audio)) {
    return {
      label: 'AUDIO',
      tone: 'text-epcot-lavender border-epcot-lavender/40 bg-epcot-violet/15',
    };
  }
  if (matchesPrefixToken(start, trimmed, prefixes.mic)) {
    return {
      label: 'MIC',
      tone: 'text-epcot-lavender border-epcot-lavender/40 bg-epcot-violet/15',
    };
  }
  if (matchesPrefixToken(start, trimmed, prefixes.weather)) {
    return {
      label: 'WEATHER',
      tone: 'text-sky-300 border-sky-400/45 bg-sky-500/15',
    };
  }
  if (matchesPrefixToken(start, trimmed, prefixes.dictionary)) {
    return {
      label: 'DICT',
      tone: 'text-epcot-lavender border-epcot-lavender/40 bg-epcot-violet/15',
    };
  }
  if (matchesPrefixToken(start, trimmed, prefixes.bookmarks)) {
    return {
      label: 'BOOKMARKS',
      tone: 'text-sky-300 border-sky-400/45 bg-sky-500/15',
    };
  }
  if (
    matchesPrefixToken(start, trimmed, prefixes.calendar) ||
    (prefixes.calendar.toLowerCase() === 'cal' &&
      matchesPrefixToken(start, trimmed, 'calendar'))
  ) {
    return {
      label: 'CALENDAR',
      tone: 'text-amber-200 border-amber-400/40 bg-amber-400/12',
    };
  }
  return null;
}

/**
 * CommuniCore hub emblem. CommuniCore was the central hub of Future World at EPCOT Center,
 * with the pavilions arranged in a ring around it. A globe core sits at the center, eight
 * spokes run out to a ring of pavilion nodes, and all colors come from the active theme.
 */
const HUB_CENTER = 32;
const HUB_PAVILIONS = Array.from({ length: 8 }, (_, i) => {
  const angle = ((i * 45 - 90) * Math.PI) / 180;
  const cos = Math.cos(angle);
  const sin = Math.sin(angle);
  const at = (radius: number) => ({
    x: Number((HUB_CENTER + radius * cos).toFixed(2)),
    y: Number((HUB_CENTER + radius * sin).toFixed(2)),
  });
  return { index: i, inner: at(11), outer: at(23), node: at(27) };
});
const HUB_NODE_ACCENTS = ['a', 'b', 'c'] as const;

function CommuniCoreHubEmblem({ isLoading }: { isLoading: boolean }) {
  return (
    <div className="relative w-9 h-9 shrink-0 flex items-center justify-center" aria-hidden="true">
      <svg viewBox="0 0 64 64" className="w-9 h-9">
        <defs>
          <linearGradient id="hub-grad" x1="8" y1="8" x2="56" y2="56" gradientUnits="userSpaceOnUse">
            <stop offset="0%" style={{ stopColor: 'var(--epcot-accent-a)' }} />
            <stop offset="50%" style={{ stopColor: 'var(--epcot-accent-b)' }} />
            <stop offset="100%" style={{ stopColor: 'var(--epcot-accent-c)' }} />
          </linearGradient>
          <radialGradient id="hub-glow" cx="50%" cy="50%" r="50%">
            <stop offset="0%" style={{ stopColor: 'var(--epcot-accent-c)', stopOpacity: 0.3 }} />
            <stop offset="100%" style={{ stopColor: 'var(--epcot-accent-a)', stopOpacity: 0 }} />
          </radialGradient>
        </defs>

        <circle cx={HUB_CENTER} cy={HUB_CENTER} r="30" fill="url(#hub-glow)" />
        <circle
          cx={HUB_CENTER}
          cy={HUB_CENTER}
          r="27"
          fill="none"
          stroke="url(#hub-grad)"
          strokeWidth="0.9"
          opacity="0.55"
        />

        {/* Spokes and pavilion nodes (rotate while loading) */}
        <g className={isLoading ? 'epcot-hub-spin' : undefined}>
          {HUB_PAVILIONS.map((p) => (
            <line
              key={`spoke-${p.index}`}
              x1={p.inner.x}
              y1={p.inner.y}
              x2={p.outer.x}
              y2={p.outer.y}
              stroke="url(#hub-grad)"
              strokeWidth="1.1"
              strokeLinecap="round"
            />
          ))}
          {HUB_PAVILIONS.map((p) => (
            <circle
              key={`node-${p.index}`}
              cx={p.node.x}
              cy={p.node.y}
              r="2.4"
              style={{
                fill: `var(--epcot-accent-${HUB_NODE_ACCENTS[p.index % HUB_NODE_ACCENTS.length]})`,
              }}
            />
          ))}
        </g>

        {/* Core: a globe, nodding to Spaceship Earth at Future World's entrance */}
        <circle cx={HUB_CENTER} cy={HUB_CENTER} r="9" fill="rgba(15, 23, 42, 0.9)" />
        <circle
          cx={HUB_CENTER}
          cy={HUB_CENTER}
          r="9"
          fill="none"
          stroke="url(#hub-grad)"
          strokeWidth="1.5"
        />
        <ellipse
          cx={HUB_CENTER}
          cy={HUB_CENTER}
          rx="4"
          ry="9"
          fill="none"
          stroke="url(#hub-grad)"
          strokeWidth="0.8"
        />
        <line x1="23" y1="32" x2="41" y2="32" stroke="url(#hub-grad)" strokeWidth="0.8" />
      </svg>
    </div>
  );
}

export const SearchBar = forwardRef<HTMLInputElement, SearchBarProps>(
  function SearchBar(
    {
      query,
      onChange,
      isLoading = false,
      activeMode = null,
      prefixes = DEFAULT_APP_CONFIG.prefixes,
      settingsOpen = false,
      onToggleSettings,
    },
    ref
  ) {
    const badge = activeMode
      ? {
          label: activeMode,
          tone: 'text-epcot-lavender border-epcot-violet/45 bg-epcot-violet/15',
        }
      : detectBadge(query, prefixes);

    const pavilionRing = activeMode ? '' : detectPavilionRing(query, prefixes);

    return (
      <div
        className={`h-[66px] shrink-0 flex items-center gap-3 px-4 transition-colors duration-150 ${pavilionRing}`}
      >
        <CommuniCoreHubEmblem isLoading={isLoading} />

        {badge ? (
          <span
            className={`shrink-0 px-2 py-0.5 rounded-[7px] border font-display text-[9.5px] font-bold tracking-[0.18em] uppercase ${badge.tone}`}
          >
            {badge.label}
          </span>
        ) : null}

        <input
          ref={ref}
          type="text"
          value={query}
          onChange={(event) => onChange(event.target.value)}
          placeholder="Search apps, files, math, or type ? for Gemini..."
          spellCheck={false}
          autoComplete="off"
          autoFocus
          aria-label="Communicore command search"
          className="flex-1 min-w-0 bg-transparent border-none outline-none font-sans text-[17px] leading-none font-normal text-epcot-bright placeholder:text-epcot-muted/75"
        />

        <div className="shrink-0 flex items-center gap-2 text-[11px] text-epcot-muted">
          {query.length === 0 ? (
            <span className="epcot-title text-[10px] select-none" aria-label="Communicore">
              <span className="text-epcot-muted">COMMUNI</span>
              <span className="epcot-wordmark-core">CORE</span>
            </span>
          ) : null}
          {onToggleSettings ? (
            <button
              type="button"
              onClick={onToggleSettings}
              title="Communicore Settings (Ctrl+,)"
              aria-label="Open Communicore Settings"
              className={`p-1 rounded-md border transition-colors ${
                settingsOpen
                  ? 'bg-epcot-violet/25 border-epcot-lavender/50 text-white'
                  : 'bg-slate-900/40 border-epcot-ice/15 text-epcot-muted hover:text-white hover:border-epcot-cyan/45'
              }`}
            >
              <svg
                viewBox="0 0 24 24"
                className="w-3.5 h-3.5"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.9"
                strokeLinecap="round"
                strokeLinejoin="round"
                aria-hidden="true"
              >
                <circle cx="12" cy="12" r="3" />
                <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33h.01a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51h.01a1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v.01a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z" />
              </svg>
            </button>
          ) : null}
          <kbd className="keycap px-1.5 py-0.5 rounded-md font-mono text-[10px] text-epcot-text/90">
            Esc
          </kbd>
        </div>
      </div>
    );
  }
);
