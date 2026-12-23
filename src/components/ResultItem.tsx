import { type ReactNode, useEffect, useState } from 'react';
import type { LauncherCategory, LauncherItem } from '../types/commands';

interface ResultItemProps {
  item: LauncherItem;
  selected: boolean;
  onSelect: () => void;
  onExecute: () => void;
}

/**
 * Every result category belongs to one of five Future World "pavilion" color families,
 * so the list reads as a coherent map around the CommuniCore hub instead of 26 unrelated hues.
 *  - core        CommuniCore hub     (cyan)    launch, files, system, vault
 *  - land        The Land            (green)   calculations, conversions, weather
 *  - energy      Universe of Energy  (amber)   developer tools, time, notes, tasks
 *  - imagination Imagination         (violet)  AI, emoji, color, language, audio
 *  - horizons    Horizons            (pink)    travel, parks, the web
 */
type PavilionFamily = 'core' | 'land' | 'energy' | 'imagination' | 'horizons';

const FAMILY_STYLE: Record<PavilionFamily, { badge: string; icon: string }> = {
  core: {
    badge: 'text-epcot-cyan bg-epcot-cyan/10 border-epcot-cyan/30',
    icon: 'text-epcot-cyan',
  },
  land: {
    badge: 'text-epcot-emerald bg-emerald-400/10 border-emerald-400/30',
    icon: 'text-epcot-emerald',
  },
  energy: {
    badge: 'text-amber-300 bg-amber-400/10 border-amber-400/30',
    icon: 'text-amber-300',
  },
  imagination: {
    badge: 'text-epcot-lavender bg-epcot-violet/15 border-epcot-lavender/35',
    icon: 'text-epcot-lavender',
  },
  horizons: {
    badge: 'text-epcot-pink bg-epcot-pink/12 border-epcot-pink/35',
    icon: 'text-epcot-pink',
  },
};

const CATEGORY_META: Record<LauncherCategory, { label: string; family: PavilionFamily }> = {
  app: { label: 'App', family: 'core' },
  file: { label: 'File', family: 'core' },
  settings: { label: 'Settings', family: 'core' },
  system: { label: 'System', family: 'core' },
  clipboard: { label: 'Clip', family: 'core' },
  bookmark: { label: 'Bookmark', family: 'core' },
  bitwarden: { label: 'Vault', family: 'core' },
  contact: { label: 'Contact', family: 'core' },

  math: { label: 'Math', family: 'land' },
  currency: { label: 'FX', family: 'land' },
  convert: { label: 'Convert', family: 'land' },
  weather: { label: 'Weather', family: 'land' },

  devtool: { label: 'Dev', family: 'energy' },
  terminal: { label: 'Shell', family: 'energy' },
  timer: { label: 'Timer', family: 'energy' },
  note: { label: 'Note', family: 'energy' },
  calendar: { label: 'Calendar', family: 'energy' },
  todoist: { label: 'Todoist', family: 'energy' },

  ai: { label: 'Gemini', family: 'imagination' },
  emoji: { label: 'Emoji', family: 'imagination' },
  color: { label: 'Color', family: 'imagination' },
  dictionary: { label: 'Dict', family: 'imagination' },
  spell: { label: 'Spell', family: 'imagination' },
  audio: { label: 'Audio', family: 'imagination' },
  spotify: { label: 'Spotify', family: 'imagination' },

  flight: { label: 'Flight', family: 'horizons' },
  disney: { label: 'Parks', family: 'horizons' },
  bang: { label: 'Web', family: 'horizons' },
};

const GEAR_ICON = (
  <>
    <circle cx="12" cy="12" r="3" />
    <path d="M12 3v3M12 18v3M3 12h3M18 12h3M5.6 5.6l2.1 2.1M16.3 16.3l2.1 2.1M18.4 5.6l-2.1 2.1M7.7 16.3l-2.1 2.1" />
  </>
);

const CALCULATOR_ICON = (
  <>
    <rect x="4" y="3" width="16" height="18" rx="3" />
    <path d="M8 9h8M8 14h3M13 14h3M8 17h3M13 17h3" />
  </>
);

const GLOBE_ICON = (
  <>
    <circle cx="12" cy="12" r="9" />
    <path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18" />
  </>
);

const ICON_PATHS: Record<LauncherCategory, ReactNode> = {
  app: (
    <>
      <rect x="4" y="4" width="7" height="7" rx="1.5" />
      <rect x="13" y="4" width="7" height="7" rx="1.5" />
      <rect x="4" y="13" width="7" height="7" rx="1.5" />
      <rect x="13" y="13" width="7" height="7" rx="1.5" />
    </>
  ),
  file: (
    <>
      <path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z" />
      <path d="M14 3v5h5" />
    </>
  ),
  math: CALCULATOR_ICON,
  currency: CALCULATOR_ICON,
  convert: CALCULATOR_ICON,
  devtool: <path d="M8 9l-4 3 4 3M16 9l4 3-4 3M13.5 6l-3 12" />,
  bang: GLOBE_ICON,
  emoji: (
    <>
      <circle cx="12" cy="12" r="9" />
      <path d="M8.5 14.5c1 1.3 2.2 2 3.5 2s2.5-.7 3.5-2" />
      <circle cx="9" cy="10" r="0.8" fill="currentColor" />
      <circle cx="15" cy="10" r="0.8" fill="currentColor" />
    </>
  ),
  clipboard: (
    <>
      <rect x="8" y="3" width="8" height="4" rx="1" />
      <path d="M16 5h2a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2h2" />
    </>
  ),
  bookmark: <path d="M19 21l-7-5-7 5V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2z" />,
  calendar: (
    <>
      <rect x="3" y="4" width="18" height="18" rx="2" />
      <path d="M16 2v4M8 2v4M3 10h18" />
    </>
  ),
  note: (
    <>
      <path d="M4 6a2 2 0 0 1 2-2h9l5 5v9a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2z" />
      <path d="M8 12h8M8 16h5" />
    </>
  ),
  timer: (
    <>
      <circle cx="12" cy="13" r="8" />
      <path d="M12 9v4l2.5 2.5M9 2h6" />
    </>
  ),
  audio: (
    <>
      <path d="M11 5L6 9H3v6h3l5 4V5z" />
      <path d="M15.5 8.5a5 5 0 0 1 0 7M18.5 5.5a9 9 0 0 1 0 13" />
    </>
  ),
  color: (
    <path d="M12 3a9 9 0 1 0 0 18c1.1 0 2-.9 2-2 0-.5-.2-1-.5-1.3-.3-.4-.5-.8-.5-1.3a2 2 0 0 1 2-2h2.3A3.7 3.7 0 0 0 21 10.7C21 6.4 17 3 12 3z" />
  ),
  system: GEAR_ICON,
  settings: GEAR_ICON,
  todoist: <path d="M5 12l4 4L19 6" />,
  spotify: (
    <>
      <circle cx="12" cy="12" r="9" />
      <path d="M8 10.5c2.8-1 5.8-.8 8.3.6M8.7 13.7c2.1-.7 4.4-.5 6.3.6" />
    </>
  ),
  bitwarden: (
    <>
      <path d="M12 3l7 3v6c0 4.5-3 7.8-7 9-4-1.2-7-4.5-7-9V6l7-3z" />
      <path d="M12 3v18" />
    </>
  ),
  flight: (
    <path d="M17.8 19.2L16 11l3.5-3.5C21 6 21.5 4 21 3c-1-.5-3 0-4.5 1.5L13 8 4.8 6.2c-.5-.1-.9.1-1.1.5l-.3.5c-.2.5-.1 1 .3 1.3L9 12l-2 3H4l-1 1 3 2 2 3 1-1v-3l3-2 3.5 5.3c.3.4.8.5 1.3.3l.5-.2c.4-.3.6-.7.5-1.2z" />
  ),
  disney: (
    <>
      <circle cx="12" cy="12" r="8.5" />
      <path d="M3.5 12h17M12 3.5c2.6 2.3 4 5.2 4 8.5s-1.4 6.2-4 8.5c-2.6-2.3-4-5.2-4-8.5s1.4-6.2 4-8.5z" />
    </>
  ),
  weather: <path d="M17.5 19H9a5 5 0 1 1 1.4-9.8A6 6 0 0 1 21 12.5 4.5 4.5 0 0 1 17.5 19z" />,
  dictionary: (
    <>
      <path d="M4 19.5A2.5 2.5 0 0 1 6.5 17H20" />
      <path d="M6.5 2H20v20H6.5A2.5 2.5 0 0 1 4 19.5v-15A2.5 2.5 0 0 1 6.5 2z" />
    </>
  ),
  contact: (
    <>
      <circle cx="12" cy="8" r="4" />
      <path d="M4 20c1.6-3.6 4.6-5.5 8-5.5s6.4 1.9 8 5.5" />
    </>
  ),
  spell: (
    <>
      <path d="M5 17l4-10 4 10M6.4 13.5h5.2" />
      <path d="M14.5 15.5l2 2 4-4.5" />
    </>
  ),
  terminal: (
    <>
      <path d="M4 17l6-5-6-5M12 19h8" />
    </>
  ),
  ai: <path d="M12 3l2.2 5.8L20 11l-5.8 2.2L12 19l-2.2-5.8L4 11l5.8-2.2z" />,
};

function CategoryIcon({ category }: { category: LauncherCategory }) {
  const family = CATEGORY_META[category].family;
  return (
    <svg
      viewBox="0 0 24 24"
      className={`w-4 h-4 ${FAMILY_STYLE[family].icon}`}
      fill="none"
      stroke="currentColor"
      strokeWidth="1.9"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {ICON_PATHS[category]}
    </svg>
  );
}

export function ResultItem({ item, selected, onSelect, onExecute }: ResultItemProps) {
  const meta = CATEGORY_META[item.category];
  const isMath = item.category === 'math';
  const [iconFailed, setIconFailed] = useState(false);

  useEffect(() => {
    setIconFailed(false);
  }, [item.icon]);

  const hasImageIcon =
    !iconFailed &&
    (item.category === 'app' || item.category === 'clipboard') &&
    typeof item.icon === 'string' &&
    item.icon.startsWith('data:image/');
  const isFolder = item.category === 'file' && item.icon === 'dir';

  return (
    <button
      type="button"
      role="option"
      aria-selected={selected}
      onMouseEnter={onSelect}
      onClick={onExecute}
      className={`group relative w-full text-left flex items-center gap-3 px-3.5 rounded-xl transition-all duration-100 ${
        isMath ? 'py-3' : 'py-2'
      } ${
        selected
          ? 'epcot-row-selected text-white'
          : 'bg-transparent text-epcot-text/90 hover:bg-white/[0.045]'
      }`}
    >
      {selected ? (
        <span
          className="epcot-selection-rail absolute left-0.5 top-2 bottom-2 w-[3px] rounded-full"
          aria-hidden="true"
        />
      ) : null}

      <div
        className={`w-8 h-8 shrink-0 rounded-lg flex items-center justify-center border ${
          selected
            ? 'bg-slate-900/65 border-epcot-lavender/35 shadow-[inset_0_1px_0_rgba(240,249,255,0.12)]'
            : 'bg-slate-900/40 border-slate-400/15'
        }`}
      >
        {item.category === 'color' && item.icon && /^#[0-9a-fA-F]{6}$/.test(item.icon) ? (
          <span
            className="w-5 h-5 rounded-md border border-white/30 shadow-inner"
            style={{ backgroundColor: item.icon }}
            aria-hidden="true"
          />
        ) : hasImageIcon && item.icon ? (
          <img
            src={item.icon}
            alt=""
            draggable={false}
            onError={() => setIconFailed(true)}
            className="w-5 h-5 object-contain rounded-[4px]"
          />
        ) : isFolder ? (
          <svg
            viewBox="0 0 24 24"
            className="w-4 h-4 text-epcot-cyan"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.9"
            strokeLinecap="round"
            strokeLinejoin="round"
            aria-hidden="true"
          >
            <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
          </svg>
        ) : (
          <CategoryIcon category={item.category} />
        )}
      </div>

      <div className="flex-1 min-w-0">
        <div
          className={`truncate ${
            isMath
              ? 'text-[19px] font-semibold font-mono tabular-nums tracking-tight text-emerald-200'
              : 'text-[14px] font-medium text-epcot-text'
          }`}
        >
          {item.title}
        </div>
        {item.subtitle ? (
          <div className="truncate text-[11.5px] text-epcot-muted mt-0.5 font-mono">
            {item.subtitle}
          </div>
        ) : null}
      </div>

      <div className="shrink-0 flex items-center gap-1.5">
        {item.requiresConfirm ? (
          <span className="px-1.5 py-0.5 rounded-md border border-rose-400/30 bg-rose-500/10 text-rose-300 text-[9.5px] font-medium uppercase tracking-[0.08em]">
            Confirm
          </span>
        ) : null}
        <span
          className={`px-2 py-0.5 rounded-[7px] border font-display text-[9.5px] font-bold uppercase tracking-[0.14em] ${FAMILY_STYLE[meta.family].badge}`}
        >
          {meta.label}
        </span>
      </div>
    </button>
  );
}
