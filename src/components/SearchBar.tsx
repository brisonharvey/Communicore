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

/** Classic 5-ring EPCOT Center geometric emblem (matches Cairo draw_epcot_emblem) */
function EpcotFiveRingEmblem({ isLoading }: { isLoading: boolean }) {
  return (
    <div
      className="relative w-9 h-9 shrink-0 flex items-center justify-center"
      aria-hidden="true"
    >
      <svg
        viewBox="0 0 64 64"
        className={`w-9 h-9 ${isLoading ? 'animate-spin [animation-duration:3.5s]' : ''}`}
      >
        <defs>
          <linearGradient id="epcot-emblem-grad" x1="8" y1="8" x2="56" y2="56" gradientUnits="userSpaceOnUse">
            <stop offset="0%" stopColor="#7dd3fc" stopOpacity="0.96" />
            <stop offset="48%" stopColor="#c084fc" stopOpacity="0.96" />
            <stop offset="100%" stopColor="#f472b6" stopOpacity="0.96" />
          </linearGradient>
          <radialGradient id="epcot-emblem-glow" cx="50%" cy="50%" r="50%">
            <stop offset="0%" stopColor="#ec4899" stopOpacity="0.28" />
            <stop offset="100%" stopColor="#7dd3fc" stopOpacity="0" />
          </radialGradient>
        </defs>

        <circle cx="32" cy="32" r="30" fill="url(#epcot-emblem-glow)" />

        {/* 5 pentagon-arranged interlocking EPCOT rings */}
        <g fill="none" stroke="url(#epcot-emblem-grad)" strokeWidth="2.1">
          <circle cx="32.0" cy="19.5" r="12.2" />
          <circle cx="43.89" cy="28.14" r="12.2" />
          <circle cx="39.35" cy="42.11" r="12.2" />
          <circle cx="24.65" cy="42.11" r="12.2" />
          <circle cx="20.11" cy="28.14" r="12.2" />
        </g>

        {/* Central smoked slate globe + crosshairs */}
        <circle cx="32" cy="32" r="8.5" fill="rgba(15, 23, 42, 0.88)" />
        <circle cx="32" cy="32" r="8.5" fill="none" stroke="url(#epcot-emblem-grad)" strokeWidth="1.5" />
        <line x1="23.5" y1="32" x2="40.5" y2="32" stroke="url(#epcot-emblem-grad)" strokeWidth="0.95" />
        <line x1="32" y1="23.5" x2="32" y2="40.5" stroke="url(#epcot-emblem-grad)" strokeWidth="0.95" />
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

    return (
      <div className="h-[66px] shrink-0 flex items-center gap-3 px-4">
        <EpcotFiveRingEmblem isLoading={isLoading} />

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
          <span className="epcot-title text-[10px] bg-gradient-to-r from-epcot-cyan via-epcot-violet to-epcot-pink bg-clip-text text-transparent">
            CORE
          </span>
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
