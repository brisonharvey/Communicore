import { useMemo, useState } from 'react';
import type { AppConfig } from '../types/commands';

interface HelpPaneProps {
  config: AppConfig;
  onClose: () => void;
  onTryExample: (query: string) => void;
}

interface HelpEntry {
  group: string;
  trigger: string;
  description: string;
  example?: string;
}

export function HelpPane({ config, onClose, onTryExample }: HelpPaneProps) {
  const [filter, setFilter] = useState('');

  const entries = useMemo<HelpEntry[]>(() => {
    const p = config.prefixes;
    const ep = config.enabledPlugins;
    const list: HelpEntry[] = [
      { group: 'Core Search', trigger: 'Apps & Files', description: 'Type any app name, file name, or system command', example: 'firefox' },
      { group: 'Core Search', trigger: '= / Math', description: 'Instant arithmetic, functions, percentages', example: '15% of 240' },
      { group: 'Core Search', trigger: 'Units & Currency', description: 'Inline unit, timezone, epoch, and FX conversions', example: '72 F to C' },
      { group: 'Files & Navigation', trigger: '/ or ~/', description: 'Interactive directory browser (Tab drill-in, Backspace up)', example: '~/' },
      { group: 'Files & Navigation', trigger: `${p.contentSearch} <text>`, description: 'Full-text search inside files (ripgrep / grep)', example: `${p.contentSearch} TODO` },
      { group: 'Files & Navigation', trigger: `${config.hotkeys.fileActions}`, description: 'Universal File Actions menu (Rename, Move, Copy, Trash)' },
      { group: 'Files & Navigation', trigger: `${config.hotkeys.quickPreview}`, description: 'Inline Quick Preview for selected file' },
      { group: 'Files & Navigation', trigger: `${config.hotkeys.stageFile}`, description: 'Stage/unstage file in Multi-File Buffer' },
      { group: 'Utilities', trigger: `${p.clipboard}`, description: `Clipboard history (${config.hotkeys.mergeClipboard} merges text)`, example: p.clipboard },
      { group: 'Utilities', trigger: `${p.emoji}`, description: 'Emoji picker & grid', example: `${p.emoji}rocket` },
      { group: 'Utilities', trigger: `${p.notes} <text>`, description: 'Append quick note to Markdown inbox', example: `${p.notes} Check v1.0 release` },
      { group: 'Utilities', trigger: `${p.timers} 25m`, description: 'Background Pomodoro & countdown timers', example: `${p.timers} 15m focus` },
      { group: 'Utilities', trigger: `${p.audio} / ${p.mic}`, description: 'Switch PipeWire audio outputs & microphones', example: p.audio },
      { group: 'Utilities', trigger: `${p.bookmarks}`, description: 'Search local browser bookmarks', example: p.bookmarks },
      { group: 'Utilities', trigger: `${p.contacts}`, description: 'Search local contacts (Evolution / Thunderbird / .vcf)', example: p.contacts },
      { group: 'Utilities', trigger: `${p.spell} <word>`, description: 'Offline Aspell spell checker', example: `${p.spell} recieve` },
      { group: 'Utilities', trigger: `${p.terminal} <cmd>`, description: 'Run command directly in preferred terminal', example: `${p.terminal} htop` },
      { group: 'Utilities', trigger: 'uuid / pass / b64 / jwt', description: 'Offline developer micro-tools & color converter', example: 'uuid' },
      { group: 'System', trigger: 'trash / eject / quit', description: 'Open/Empty Trash, eject USB drives, quit/force-quit apps', example: 'quit' },
      { group: 'System', trigger: `${p.settings} or ${config.hotkeys.openSettings}`, description: 'Open Communicore Settings' },
    ];

    if (ep.spotify) {
      list.push({ group: 'Plugins', trigger: `${p.spotify}`, description: 'Spotify / MPRIS playback controls', example: `${p.spotify} next` });
    }
    if (ep.weather) {
      list.push({ group: 'Plugins', trigger: `${p.weather}`, description: 'Weather forecast via Open-Meteo', example: p.weather });
    }
    if (ep.dictionary) {
      list.push({ group: 'Plugins', trigger: `${p.dictionary} <word>`, description: 'Dictionary definitions & synonyms', example: `${p.dictionary} ephemeral` });
    }
    if (ep.gemini) {
      list.push({ group: 'Plugins', trigger: `${p.gemini} <prompt>`, description: `Ask Gemini (${config.hotkeys.askGemini} fallback)`, example: `${p.gemini} Explain Wayland IPC` });
    }
    if (ep.todoist) {
      list.push({ group: 'Plugins', trigger: `${p.todoistAdd} / ${p.todoistToday}`, description: 'Todoist quick-add & today tasks', example: p.todoistToday });
    }
    if (ep.bitwarden) {
      list.push({ group: 'Plugins', trigger: `${p.bitwarden} <query>`, description: 'Bitwarden vault lookup (rbw / bw)', example: p.bitwarden });
    }
    if (ep.flights) {
      list.push({ group: 'Plugins', trigger: `${p.flights} <code >`, description: 'Live US domestic flight tracker', example: `${p.flights} DL123` });
    }
    if (ep.disney) {
      list.push({ group: 'Plugins', trigger: `${p.disney}`, description: 'Disney Parks wait times & hours', example: p.disney });
    }

    return list;
  }, [config]);

  const filtered = useMemo(() => {
    const q = filter.trim().toLowerCase();
    if (!q) return entries;
    return entries.filter(
      (e) =>
        e.group.toLowerCase().includes(q) ||
        e.trigger.toLowerCase().includes(q) ||
        e.description.toLowerCase().includes(q),
    );
  }, [entries, filter]);

  return (
    <div
      className="flex flex-col px-4 py-3 text-epcot-text"
      role="dialog"
      aria-label="Communicore Command Cheatsheet"
    >
      <div className="flex items-center justify-between gap-3 border-b border-epcot-border/70 pb-2.5">
        <div>
          <span className="epcot-title text-[10px] tracking-[0.2em] text-epcot-bright">
            COMMAND CHEATSHEET
          </span>
          <span className="ml-2 text-[11px] text-epcot-muted">
            Click any example to try it · Esc to close
          </span>
        </div>
        <button
          type="button"
          onClick={onClose}
          className="rounded-md border border-epcot-border/70 px-2 py-0.5 text-[11px] text-epcot-muted hover:text-epcot-text"
        >
          Close
        </button>
      </div>

      <input
        type="text"
        value={filter}
        onChange={(e) => setFilter(e.target.value)}
        placeholder="Filter commands, prefixes, or shortcuts..."
        autoFocus
        className="mt-2.5 rounded-lg border border-epcot-border/70 bg-black/25 px-3 py-1.5 text-[12px] text-epcot-text placeholder:text-epcot-muted/70 focus:border-epcot-bright/70 focus:outline-none"
      />

      <div className="mt-2.5 max-h-[340px] space-y-1.5 overflow-y-auto pr-1">
        {filtered.map((item) => (
          <div
            key={`${item.group}:${item.trigger}`}
            className="flex items-center justify-between gap-2 rounded-lg border border-epcot-border/50 bg-white/[0.03] px-2.5 py-1.5"
          >
            <div className="min-w-0">
              <div className="flex items-center gap-2">
                <span className="rounded bg-epcot-bright/15 px-1.5 py-0.5 font-mono text-[10.5px] font-medium text-epcot-bright">
                  {item.trigger}
                </span>
                <span className="text-[10px] uppercase tracking-wider text-epcot-muted/80">
                  {item.group}
                </span>
              </div>
              <p className="mt-0.5 truncate text-[11.5px] text-epcot-muted">{item.description}</p>
            </div>
            {item.example && (
              <button
                type="button"
                onClick={() => onTryExample(item.example!)}
                className="shrink-0 rounded border border-epcot-border/70 px-2 py-0.5 font-mono text-[10.5px] text-epcot-text transition-colors hover:border-epcot-bright/60 hover:bg-epcot-bright/15"
              >
                Try
              </button>
            )}
          </div>
        ))}
        {filtered.length === 0 && (
          <p className="py-6 text-center text-[12px] text-epcot-muted">
            No matching commands for &ldquo;{filter}&rdquo;.
          </p>
        )}
      </div>
    </div>
  );
}
