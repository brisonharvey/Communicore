import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type {
  AppConfig,
  AppHotkeys,
  CommandAlias,
  ContactsSource,
  FallbackSearch,
  FlightProvider,
  MonorailStripe,
  PrefixConfig,
  SecretStatuses,
  ThemePreset,
  WeatherUnit,
  WebBang,
} from '../types/commands';
import { formatKeycapLabel, recordHotkeyFromEvent } from '../utils/hotkeys';
import { DiagnosticsTab } from './settings/DiagnosticsTab';

type SettingsTab = 'aliases' | 'hotkeys' | 'integrations' | 'system';

interface SettingsPaneProps {
  config: AppConfig;
  secretStatuses: SecretStatuses;
  onSaveConfig: (next: AppConfig) => Promise<AppConfig>;
  onResetConfig: () => Promise<AppConfig>;
  onExportConfig: () => Promise<void>;
  onImportConfig: (rawJson: string) => Promise<AppConfig>;
  onSaveSecret: (service: keyof SecretStatuses, value: string) => Promise<void>;
  onDeleteSecret: (service: keyof SecretStatuses) => Promise<void>;
  onOpenWizard?: () => void;
  onOpenHelp?: () => void;
  onCopyText?: (text: string, label: string) => void;
  initialTab?: SettingsTab;
  highlightSecret?: keyof SecretStatuses | null;
  onClose: () => void;
}

const HOTKEY_FIELDS: Array<{ key: keyof AppHotkeys; label: string; hint: string }> = [
  { key: 'openSettings', label: 'Open Settings', hint: 'Toggle this panel' },
  { key: 'askGemini', label: 'Ask Gemini', hint: 'Send query to Gemini' },
  { key: 'copyResponse', label: 'Copy Response', hint: 'Copy Gemini output' },
  { key: 'secondaryAction', label: 'Secondary Action', hint: 'Reveal file / username / FlightAware' },
  { key: 'openInGhostty', label: 'Open in Terminal', hint: 'Open folder/file dir in preferred terminal' },
  { key: 'totpAction', label: 'Copy 2FA TOTP', hint: 'Bitwarden 2FA code' },
  { key: 'clearQuery', label: 'Clear Input', hint: 'Reset search bar' },
  { key: 'pinItem', label: 'Pin Item', hint: 'Pin clipboard entry' },
  { key: 'deleteItem', label: 'Delete Item', hint: 'Remove clipboard/flight entry' },
  { key: 'fileActions', label: 'File Actions', hint: 'Open Universal File Actions' },
  { key: 'quickPreview', label: 'Quick Preview', hint: 'Preview selected file' },
  { key: 'stageFile', label: 'Stage File', hint: 'Toggle file in batch buffer' },
  { key: 'mergeClipboard', label: 'Merge Clipboard', hint: 'Append entry to latest clip' },
];

const PREFIX_FIELDS: Array<{ key: keyof PrefixConfig; label: string }> = [
  { key: 'gemini', label: 'Gemini AI' },
  { key: 'todoistAdd', label: 'Todoist Add' },
  { key: 'todoistToday', label: 'Todoist Today' },
  { key: 'spotify', label: 'Spotify / MPRIS' },
  { key: 'emoji', label: 'Emoji Picker' },
  { key: 'clipboard', label: 'Clipboard History' },
  { key: 'bitwarden', label: 'Bitwarden Vault' },
  { key: 'flights', label: 'Flight Tracker' },
  { key: 'disney', label: 'Disney Parks' },
  { key: 'notes', label: 'Quick Notes' },
  { key: 'timers', label: 'Timers & Pomodoro' },
  { key: 'audio', label: 'Audio Output' },
  { key: 'mic', label: 'Microphone Input' },
  { key: 'weather', label: 'Weather Forecast' },
  { key: 'dictionary', label: 'Dictionary' },
  { key: 'bookmarks', label: 'Browser Bookmarks' },
  { key: 'calendar', label: 'Calendar (.ics)' },
  { key: 'contentSearch', label: 'File Content Search' },
  { key: 'spell', label: 'Offline Spell Check' },
  { key: 'contacts', label: 'Local Contacts' },
  { key: 'terminal', label: 'Terminal Command' },
  { key: 'settings', label: 'Open Settings' },
];

const SECRET_FIELDS: Array<{
  service: keyof SecretStatuses;
  label: string;
  placeholder: string;
  note: string;
}> = [
  {
    service: 'gemini',
    label: 'Gemini API Key',
    placeholder: 'AIza...',
    note: 'Used for ? prompts and intent routing',
  },
  {
    service: 'todoist',
    label: 'Todoist API Token',
    placeholder: 'Paste Todoist token...',
    note: 'Used for t <task> and td commands',
  },
  {
    service: 'airlabs',
    label: 'AirLabs API Key',
    placeholder: 'Paste AirLabs key...',
    note: 'No-card US domestic flight status (~1k/mo)',
  },
  {
    service: 'flightaware',
    label: 'FlightAware AeroAPI Key',
    placeholder: 'Paste AeroAPI key...',
    note: 'FAA-grade US domestic flight tracking',
  },
  {
    service: 'calendarIcs',
    label: 'Private Calendar .ics URL',
    placeholder: 'https://calendar.google.com/calendar/ical/.../basic.ics',
    note: 'Read-only Google / iCloud / Fastmail iCal link (for `cal`)',
  },
];

const GEMINI_PRESETS = ['gemini-helium', 'gemini-flash-latest', 'gemini-flash-lite-latest'];

const THEME_PRESETS: Array<{
  id: ThemePreset;
  name: string;
  swatch: string;
}> = [
  {
    id: 'beacon_of_magic',
    name: 'Beacon of Magic',
    swatch: 'linear-gradient(135deg, #7dd3fc, #c084fc, #f472b6)',
  },
  {
    id: 'epcot82',
    name: "EPCOT '82 Retro",
    swatch: 'linear-gradient(135deg, #14b8a6, #f59e0b, #f97316, #ec4899)',
  },
  {
    id: 'monorail',
    name: 'Monorail Silver',
    swatch: 'linear-gradient(135deg, #e2e8f0, #64748b, #fb7185)',
  },
  {
    id: 'tron_grid',
    name: 'TRON Grid',
    swatch: 'linear-gradient(135deg, #061422, #22d3ee, #e0f2fe)',
  },
  {
    id: 'haunted_mansion',
    name: 'Haunted Mansion',
    swatch: 'linear-gradient(135deg, #261438, #a855f7, #34d399)',
  },
];

const MONORAIL_STRIPES: Array<{ id: MonorailStripe; label: string; color: string }> = [
  { id: 'coral', label: 'Coral', color: '#fb7185' },
  { id: 'lime', label: 'Lime', color: '#a3e635' },
  { id: 'teal', label: 'Teal', color: '#2dd4bf' },
  { id: 'gold', label: 'Gold', color: '#facc15' },
  { id: 'blue', label: 'Blue', color: '#38bdf8' },
];

export function SettingsPane({
  config,
  secretStatuses,
  onSaveConfig,
  onResetConfig,
  onExportConfig,
  onImportConfig,
  onSaveSecret,
  onDeleteSecret,
  onOpenWizard,
  onOpenHelp,
  onCopyText,
  initialTab,
  highlightSecret = null,
  onClose,
}: SettingsPaneProps) {
  const [tab, setTab] = useState<SettingsTab>(initialTab ?? 'aliases');
  const [draft, setDraft] = useState<AppConfig>(config);
  const [maxItemsInput, setMaxItemsInput] = useState(String(config.clipboard.maxItems));
  const [saving, setSaving] = useState(false);
  const [feedback, setFeedback] = useState<string | null>(null);
  const feedbackTimerRef = useRef<number | null>(null);
  const configRef = useRef<AppConfig>(config);
  configRef.current = config;

  // Alias form state
  const [newAlias, setNewAlias] = useState('');
  const [newTarget, setNewTarget] = useState('');
  const [newDesc, setNewDesc] = useState('');

  // Web Bang form state
  const [newBangTrigger, setNewBangTrigger] = useState('');
  const [newBangName, setNewBangName] = useState('');
  const [newBangUrl, setNewBangUrl] = useState('');

  // Fallback search form state
  const [newFallbackName, setNewFallbackName] = useState('');
  const [newFallbackUrl, setNewFallbackUrl] = useState('');

  // Hotkey recording state
  const [recordingKey, setRecordingKey] = useState<keyof AppHotkeys | null>(null);

  // Keyring secret inputs (ephemeral, cleared immediately after save)
  const [secretInputs, setSecretInputs] = useState<Record<string, string>>({});
  const [secretBusy, setSecretBusy] = useState<string | null>(null);

  // Config JSON import/export UI state
  const [showImportBox, setShowImportBox] = useState(false);
  const [importText, setImportText] = useState('');

  useEffect(() => {
    return () => {
      if (feedbackTimerRef.current !== null) {
        window.clearTimeout(feedbackTimerRef.current);
      }
    };
  }, []);

  const showFeedback = useCallback((msg: string) => {
    setFeedback(msg);
    if (feedbackTimerRef.current !== null) {
      window.clearTimeout(feedbackTimerRef.current);
    }
    feedbackTimerRef.current = window.setTimeout(() => {
      setFeedback((curr) => (curr === msg ? null : curr));
      feedbackTimerRef.current = null;
    }, 2200);
  }, []);

  const persistPatch = useCallback(
    async (patch: Partial<AppConfig>, msg: string) => {
      setSaving(true);
      try {
        const merged: AppConfig = { ...configRef.current, ...patch };
        const saved = await onSaveConfig(merged);
        configRef.current = saved;
        setDraft((prev) => ({ ...prev, ...patch }));
        if (patch.clipboard) {
          setMaxItemsInput(String(saved.clipboard.maxItems));
        }
        showFeedback(msg);
      } catch (err) {
        showFeedback(err instanceof Error ? err.message : String(err));
      } finally {
        setSaving(false);
      }
    },
    [onSaveConfig, showFeedback]
  );

  // Capture live key chord when recording a Communicore hotkey
  useEffect(() => {
    if (!recordingKey) return;

    const onKeyDown = (event: KeyboardEvent) => {
      event.preventDefault();
      event.stopPropagation();

      if (event.key === 'Escape') {
        setRecordingKey(null);
        return;
      }

      const chord = recordHotkeyFromEvent(event);
      if (!chord) return;

      const updatedHotkeys: AppHotkeys = {
        ...configRef.current.hotkeys,
        [recordingKey]: chord,
      };
      setRecordingKey(null);
      void persistPatch({ hotkeys: updatedHotkeys }, `Bound ${recordingKey} to ${chord}`);
    };

    window.addEventListener('keydown', onKeyDown, true);
    return () => window.removeEventListener('keydown', onKeyDown, true);
  }, [persistPatch, recordingKey]);

  const duplicateHotkeys = useMemo(() => {
    const counts = new Map<string, number>();
    for (const val of Object.values(draft.hotkeys)) {
      const norm = val.trim().toLowerCase();
      counts.set(norm, (counts.get(norm) ?? 0) + 1);
    }
    const dupes = new Set<string>();
    for (const [k, count] of counts.entries()) {
      if (count > 1) dupes.add(k);
    }
    return dupes;
  }, [draft.hotkeys]);

  const duplicatePrefixes = useMemo(() => {
    const counts = new Map<string, number>();
    for (const val of Object.values(draft.prefixes)) {
      const norm = val.trim().toLowerCase();
      if (!norm) continue;
      counts.set(norm, (counts.get(norm) ?? 0) + 1);
    }
    const dupes = new Set<string>();
    for (const [k, count] of counts.entries()) {
      if (count > 1) dupes.add(k);
    }
    return dupes;
  }, [draft.prefixes]);

  const handleAddAlias = async () => {
    const alias = newAlias.trim();
    const target = newTarget.trim();
    if (!alias || !target) return;

    const nextItem: CommandAlias = {
      id: `alias:${Date.now()}:${alias.toLowerCase()}`,
      alias,
      target,
      description: newDesc.trim() || undefined,
    };

    const filtered = configRef.current.aliases.filter(
      (a) => a.alias.toLowerCase() !== alias.toLowerCase()
    );
    const aliases = [...filtered, nextItem];
    setNewAlias('');
    setNewTarget('');
    setNewDesc('');
    await persistPatch({ aliases }, `Saved alias "${alias}" → "${target}"`);
  };

  const handleRemoveAlias = async (id: string) => {
    const aliases = configRef.current.aliases.filter((a) => a.id !== id);
    await persistPatch({ aliases }, 'Removed alias');
  };

  const handleAddBang = async () => {
    const trigger = newBangTrigger.trim().toLowerCase();
    const name = newBangName.trim();
    const urlTemplate = newBangUrl.trim();
    const hasWhitespace = /\s/.test(trigger) || /\s/.test(urlTemplate);
    const validScheme = urlTemplate.startsWith('https://') || urlTemplate.startsWith('http://');
    if (!trigger || !name || hasWhitespace || !validScheme || !urlTemplate.includes('{query}')) {
      showFeedback('Bang needs trigger (no spaces), name, and http(s):// URL with {query}');
      return;
    }
    const entry: WebBang = {
      id: `bang:${trigger}`,
      trigger,
      name,
      urlTemplate,
    };
    const webBangs = [...configRef.current.webBangs.filter((b) => b.trigger !== trigger), entry];
    setNewBangTrigger('');
    setNewBangName('');
    setNewBangUrl('');
    await persistPatch({ webBangs }, `Saved bang "${trigger}"`);
  };

  const handleRemoveBang = async (id: string) => {
    const webBangs = configRef.current.webBangs.filter((b) => b.id !== id);
    await persistPatch({ webBangs }, 'Removed web bang');
  };

  const handleAddFallback = async () => {
    const name = newFallbackName.trim();
    const urlTemplate = newFallbackUrl.trim();
    const validScheme = urlTemplate.startsWith('https://') || urlTemplate.startsWith('http://');
    if (!name || !validScheme || /\s/.test(urlTemplate) || !urlTemplate.includes('{query}')) {
      showFeedback('Fallback needs a name and http(s):// URL with {query}');
      return;
    }
    const entry: FallbackSearch = {
      id: `fallback:${Date.now()}`,
      name,
      urlTemplate,
    };
    const fallbackSearches = [...configRef.current.fallbackSearches, entry].slice(0, 5);
    setNewFallbackName('');
    setNewFallbackUrl('');
    await persistPatch({ fallbackSearches }, `Added fallback "${name}"`);
  };

  const handleRemoveFallback = async (id: string) => {
    const fallbackSearches = configRef.current.fallbackSearches.filter((f) => f.id !== id);
    await persistPatch({ fallbackSearches }, 'Removed fallback search');
  };

  const handleSaveSecretRow = async (service: keyof SecretStatuses) => {
    const value = (secretInputs[service] ?? '').trim();
    if (!value) return;
    setSecretBusy(service);
    try {
      await onSaveSecret(service, value);
      setSecretInputs((prev) => ({ ...prev, [service]: '' }));
      showFeedback(`Saved ${service} key in GNOME Keyring`);
    } catch (err) {
      showFeedback(err instanceof Error ? err.message : String(err));
    } finally {
      setSecretBusy(null);
    }
  };

  const handleDeleteSecretRow = async (service: keyof SecretStatuses) => {
    setSecretBusy(service);
    try {
      await onDeleteSecret(service);
      showFeedback(`Removed ${service} key from GNOME Keyring`);
    } catch (err) {
      showFeedback(err instanceof Error ? err.message : String(err));
    } finally {
      setSecretBusy(null);
    }
  };

  return (
    <section
      aria-label="Communicore settings"
      className="epcot-enter flex flex-col max-h-[440px]"
      onKeyDown={(event) => {
        if (recordingKey) return;
        // Let input fields handle normal editing keys without triggering outer launcher keys
        if (
          event.target instanceof HTMLInputElement ||
          event.target instanceof HTMLSelectElement
        ) {
          if (event.key !== 'Escape') {
            event.stopPropagation();
          }
        }
      }}
    >
      <div className="epcot-divider" />

      <header className="px-3 pt-2.5 pb-2">
        <div className="epcot-section-bar px-3 py-1.5 flex items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <span className="epcot-title text-[10.5px] text-epcot-bright">SETTINGS</span>
            <div className="flex items-center gap-1 ml-2">
              {(
                [
                  ['aliases', 'Aliases & Bangs'],
                  ['hotkeys', 'Hotkeys & Prefixes'],
                  ['integrations', 'Utilities & Keys'],
                  ['system', 'Plugins & Health'],
                ] as Array<[SettingsTab, string]>
              ).map(([id, label]) => (
                <button
                  key={id}
                  type="button"
                  onClick={() => {
                    setRecordingKey(null);
                    setTab(id);
                  }}
                  className={`px-2.5 py-0.5 rounded-md text-[11px] font-medium transition-colors border ${
                    tab === id
                      ? 'bg-epcot-violet/25 border-epcot-lavender/45 text-white'
                      : 'bg-transparent border-transparent text-epcot-muted hover:text-white hover:bg-white/[0.06]'
                  }`}
                >
                  {label}
                </button>
              ))}
            </div>
          </div>

          <button
            type="button"
            onClick={onClose}
            className="px-2 py-0.5 rounded-md text-[11px] bg-slate-900/45 border border-epcot-ice/20 text-epcot-muted hover:text-white"
          >
            Done
          </button>
        </div>
      </header>

      <div className="px-4 py-2 overflow-y-auto communicore-scroll flex-1 space-y-3 text-[12.5px]">
        {tab === 'aliases' ? (
          <>
            <p className="text-[11.5px] text-epcot-muted">
              Map short Communicore aliases to any app, system command, or prefix (e.g.{' '}
              <code className="text-epcot-cyan font-mono">dk</code> →{' '}
              <code className="text-epcot-text font-mono">dark mode</code>,{' '}
              <code className="text-epcot-cyan font-mono">w</code> →{' '}
              <code className="text-epcot-text font-mono">wifi</code>).
            </p>

            <div className="grid grid-cols-[96px_1fr_1fr_auto] gap-2 items-center">
              <input
                type="text"
                value={newAlias}
                onChange={(e) => setNewAlias(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === 'Enter') {
                    e.preventDefault();
                    void handleAddAlias();
                  }
                }}
                placeholder="Alias (g)"
                className="px-2.5 py-1.5 rounded-lg bg-black/40 border border-epcot-ice/20 text-white placeholder:text-epcot-muted/65 font-mono text-[12px] outline-none focus:border-epcot-cyan/60"
              />
              <input
                type="text"
                value={newTarget}
                onChange={(e) => setNewTarget(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === 'Enter') {
                    e.preventDefault();
                    void handleAddAlias();
                  }
                }}
                placeholder="Expands to (ghostty)"
                className="px-2.5 py-1.5 rounded-lg bg-black/40 border border-epcot-ice/20 text-white placeholder:text-epcot-muted/65 text-[12px] outline-none focus:border-epcot-cyan/60"
              />
              <input
                type="text"
                value={newDesc}
                onChange={(e) => setNewDesc(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === 'Enter') {
                    e.preventDefault();
                    void handleAddAlias();
                  }
                }}
                placeholder="Note (optional)"
                className="px-2.5 py-1.5 rounded-lg bg-black/40 border border-epcot-ice/20 text-white placeholder:text-epcot-muted/65 text-[12px] outline-none focus:border-epcot-cyan/60"
              />
              <button
                type="button"
                disabled={saving || !newAlias.trim() || !newTarget.trim()}
                onClick={() => void handleAddAlias()}
                className="px-3 py-1.5 rounded-lg text-[12px] font-medium bg-epcot-cyan/20 border border-epcot-cyan/45 text-epcot-cyan hover:bg-epcot-cyan/30 disabled:opacity-40"
              >
                Add
              </button>
            </div>

            {draft.aliases.length === 0 ? (
              <div className="px-3.5 py-4 rounded-xl border border-white/10 bg-black/25 text-center text-[12px] text-epcot-muted">
                No aliases configured yet. Add one above to expand shortcuts inside Communicore.
              </div>
            ) : (
              <div className="space-y-1.5">
                {draft.aliases.map((item) => (
                  <div
                    key={item.id}
                    className="px-3 py-2 rounded-xl border border-epcot-ice/15 bg-slate-900/45 flex items-center justify-between gap-3"
                  >
                    <div className="flex items-center gap-2.5 min-w-0">
                      <span className="px-2 py-0.5 rounded-md font-mono text-[11.5px] bg-epcot-cyan/12 border border-epcot-cyan/30 text-epcot-cyan shrink-0">
                        {item.alias}
                      </span>
                      <span className="text-epcot-muted text-[11px]">→</span>
                      <span className="text-epcot-bright font-mono text-[12px] truncate">
                        {item.target}
                      </span>
                      {item.description ? (
                        <span className="text-[11px] text-epcot-muted truncate">
                          · {item.description}
                        </span>
                      ) : null}
                    </div>
                    <button
                      type="button"
                      onClick={() => void handleRemoveAlias(item.id)}
                      className="px-2 py-0.5 rounded-md text-[11px] text-rose-300 bg-rose-500/10 border border-rose-400/25 hover:bg-rose-500/20 shrink-0"
                    >
                      Remove
                    </button>
                  </div>
                ))}
              </div>
            )}

            <div className="pt-2 border-t border-epcot-ice/12 space-y-2">
              <div className="epcot-title text-[10px] text-epcot-cyan">
                WEB SEARCH BANGS
              </div>
              <p className="text-[11px] text-epcot-muted">
                Type <code className="text-epcot-cyan font-mono">g rust</code> or{' '}
                <code className="text-epcot-cyan font-mono">yt lofi</code> to open search results directly. Use{' '}
                <code className="text-epcot-text font-mono">{'{query}'}</code> in the URL template.
              </p>

              <div className="grid grid-cols-[72px_112px_1fr_auto] gap-1.5 items-center">
                <input
                  type="text"
                  value={newBangTrigger}
                  onChange={(e) => setNewBangTrigger(e.target.value)}
                  placeholder="mdn"
                  className="px-2 py-1.5 rounded-lg bg-black/40 border border-epcot-ice/20 text-white placeholder:text-epcot-muted/65 font-mono text-[11.5px] outline-none focus:border-epcot-cyan/60"
                />
                <input
                  type="text"
                  value={newBangName}
                  onChange={(e) => setNewBangName(e.target.value)}
                  placeholder="MDN Docs"
                  className="px-2 py-1.5 rounded-lg bg-black/40 border border-epcot-ice/20 text-white placeholder:text-epcot-muted/65 text-[11.5px] outline-none focus:border-epcot-cyan/60"
                />
                <input
                  type="text"
                  value={newBangUrl}
                  onChange={(e) => setNewBangUrl(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') {
                      e.preventDefault();
                      void handleAddBang();
                    }
                  }}
                  placeholder="https://developer.mozilla.org/en-US/search?q={query}"
                  className="px-2 py-1.5 rounded-lg bg-black/40 border border-epcot-ice/20 text-white placeholder:text-epcot-muted/65 font-mono text-[11px] outline-none focus:border-epcot-cyan/60"
                />
                <button
                  type="button"
                  disabled={saving || !newBangTrigger.trim() || !newBangName.trim() || !newBangUrl.trim()}
                  onClick={() => void handleAddBang()}
                  className="px-2.5 py-1.5 rounded-lg text-[11.5px] font-medium bg-epcot-cyan/20 border border-epcot-cyan/45 text-epcot-cyan hover:bg-epcot-cyan/30 disabled:opacity-40"
                >
                  Add
                </button>
              </div>

              <div className="space-y-1">
                {draft.webBangs.map((bang) => (
                  <div
                    key={bang.id}
                    className="px-3 py-1.5 rounded-xl border border-epcot-ice/15 bg-slate-900/45 flex items-center justify-between gap-2"
                  >
                    <div className="flex items-center gap-2 min-w-0">
                      <span className="px-1.5 py-0.5 rounded-md font-mono text-[11px] bg-sky-500/15 border border-sky-400/35 text-sky-300 shrink-0">
                        {bang.trigger}
                      </span>
                      <span className="text-epcot-bright text-[11.5px] font-medium shrink-0">
                        {bang.name}
                      </span>
                      <span className="text-epcot-muted font-mono text-[10.5px] truncate">
                        {bang.urlTemplate}
                      </span>
                    </div>
                    <button
                      type="button"
                      onClick={() => void handleRemoveBang(bang.id)}
                      className="px-2 py-0.5 rounded-md text-[10.5px] text-rose-300 bg-rose-500/10 border border-rose-400/25 hover:bg-rose-500/20 shrink-0"
                    >
                      Remove
                    </button>
                  </div>
                ))}
              </div>
            </div>

            <div className="pt-2 border-t border-epcot-ice/12 space-y-2">
              <div className="epcot-title text-[10px] text-epcot-lavender">
                FALLBACK WEB SEARCHES (WHEN NO LOCAL MATCH)
              </div>
              <div className="grid grid-cols-[136px_1fr_auto] gap-1.5 items-center">
                <input
                  type="text"
                  value={newFallbackName}
                  onChange={(e) => setNewFallbackName(e.target.value)}
                  placeholder="Search GitHub"
                  className="px-2 py-1.5 rounded-lg bg-black/40 border border-epcot-ice/20 text-white placeholder:text-epcot-muted/65 text-[11.5px] outline-none focus:border-epcot-cyan/60"
                />
                <input
                  type="text"
                  value={newFallbackUrl}
                  onChange={(e) => setNewFallbackUrl(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') {
                      e.preventDefault();
                      void handleAddFallback();
                    }
                  }}
                  placeholder="https://github.com/search?q={query}"
                  className="px-2 py-1.5 rounded-lg bg-black/40 border border-epcot-ice/20 text-white placeholder:text-epcot-muted/65 font-mono text-[11px] outline-none focus:border-epcot-cyan/60"
                />
                <button
                  type="button"
                  disabled={saving || !newFallbackName.trim() || !newFallbackUrl.trim()}
                  onClick={() => void handleAddFallback()}
                  className="px-2.5 py-1.5 rounded-lg text-[11.5px] font-medium bg-epcot-cyan/20 border border-epcot-cyan/45 text-epcot-cyan hover:bg-epcot-cyan/30 disabled:opacity-40"
                >
                  Add
                </button>
              </div>
              <div className="space-y-1">
                {draft.fallbackSearches.map((fb) => (
                  <div
                    key={fb.id}
                    className="px-3 py-1.5 rounded-xl border border-epcot-ice/15 bg-slate-900/45 flex items-center justify-between gap-2"
                  >
                    <div className="flex items-center gap-2 min-w-0">
                      <span className="text-epcot-bright text-[11.5px] font-medium shrink-0">
                        {fb.name}
                      </span>
                      <span className="text-epcot-muted font-mono text-[10.5px] truncate">
                        {fb.urlTemplate}
                      </span>
                    </div>
                    <button
                      type="button"
                      onClick={() => void handleRemoveFallback(fb.id)}
                      className="px-2 py-0.5 rounded-md text-[10.5px] text-rose-300 bg-rose-500/10 border border-rose-400/25 hover:bg-rose-500/20 shrink-0"
                    >
                      Remove
                    </button>
                  </div>
                ))}
              </div>
            </div>
          </>
        ) : null}

        {tab === 'hotkeys' ? (
          <>
            <div className="flex items-center justify-between">
              <span className="epcot-title text-[10px] text-epcot-cyan">
                IN-APP HOTKEYS
              </span>
              <button
                type="button"
                disabled={saving}
                onClick={() => {
                  void onResetConfig().then((reset) => {
                    configRef.current = reset;
                    setDraft(reset);
                    setMaxItemsInput(String(reset.clipboard.maxItems));
                    showFeedback('Restored default settings');
                  });
                }}
                className="px-2 py-0.5 rounded-md text-[11px] bg-white/[0.06] border border-white/15 text-epcot-muted hover:text-white"
              >
                Reset Defaults
              </button>
            </div>

            <div className="grid grid-cols-2 gap-1.5">
              {HOTKEY_FIELDS.map(({ key, label, hint }) => {
                const value = draft.hotkeys[key];
                const isRecording = recordingKey === key;
                const isDupe = duplicateHotkeys.has(value.trim().toLowerCase());
                return (
                  <div
                    key={key}
                    className={`px-3 py-2 rounded-xl border flex items-center justify-between gap-2 ${
                      isRecording
                        ? 'border-epcot-pink/60 bg-epcot-pink/10'
                        : isDupe
                          ? 'border-amber-400/45 bg-amber-500/10'
                          : 'border-epcot-ice/15 bg-slate-900/45'
                    }`}
                  >
                    <div className="min-w-0">
                      <div className="text-[12px] font-medium text-epcot-bright truncate">
                        {label}
                      </div>
                      <div className="text-[10.5px] text-epcot-muted truncate">
                        {isDupe ? 'Duplicate binding' : hint}
                      </div>
                    </div>
                    <button
                      type="button"
                      onClick={() => setRecordingKey(isRecording ? null : key)}
                      className={`px-2 py-1 rounded-md font-mono text-[10.5px] border shrink-0 transition-colors ${
                        isRecording
                          ? 'bg-epcot-pink/25 border-epcot-pink/60 text-white animate-pulse'
                          : 'keycap text-epcot-bright hover:border-epcot-cyan/55'
                      }`}
                    >
                      {isRecording ? 'Press keys…' : formatKeycapLabel(value)}
                    </button>
                  </div>
                );
              })}
            </div>

            <div className="pt-1 flex items-center justify-between">
              <span className="epcot-title text-[10px] text-epcot-lavender">
                MODE PREFIXES
              </span>
              <button
                type="button"
                disabled={saving}
                onClick={() => {
                  if (duplicatePrefixes.size > 0) {
                    showFeedback('Fix duplicate mode prefixes before saving');
                    return;
                  }
                  const hasEmpty = Object.values(draft.prefixes).some((v) => !v.trim());
                  if (hasEmpty) {
                    showFeedback('Mode prefixes cannot be empty');
                    return;
                  }
                  void persistPatch({ prefixes: draft.prefixes }, 'Saved mode prefixes');
                }}
                className="px-2.5 py-0.5 rounded-md text-[11px] font-medium bg-epcot-cyan/20 border border-epcot-cyan/40 text-epcot-cyan hover:bg-epcot-cyan/30"
              >
                Save Prefixes
              </button>
            </div>

            <div className="grid grid-cols-2 gap-1.5 pb-1">
              {PREFIX_FIELDS.map(({ key, label }) => {
                const rawVal = draft.prefixes[key];
                const isBad =
                  !rawVal.trim() || duplicatePrefixes.has(rawVal.trim().toLowerCase());
                return (
                  <label
                    key={key}
                    className={`px-3 py-1.5 rounded-xl border flex items-center justify-between gap-2 ${
                      isBad
                        ? 'border-amber-400/50 bg-amber-500/10'
                        : 'border-epcot-ice/15 bg-slate-900/45'
                    }`}
                  >
                    <span className="text-[11.5px] text-epcot-text">{label}</span>
                    <input
                      type="text"
                      maxLength={12}
                      value={rawVal}
                      onChange={(e) =>
                        setDraft((prev) => ({
                          ...prev,
                          prefixes: { ...prev.prefixes, [key]: e.target.value },
                        }))
                      }
                      className="w-16 px-2 py-0.5 rounded-md bg-black/45 border border-epcot-ice/20 text-center font-mono text-[11.5px] text-epcot-cyan outline-none focus:border-epcot-cyan/60"
                    />
                  </label>
                );
              })}
            </div>
          </>
        ) : null}

        {tab === 'integrations' ? (
          <>
            <div className="px-3 py-2.5 rounded-xl border border-epcot-ice/15 bg-slate-900/45 space-y-2">
              <div className="epcot-title text-[9.5px] text-epcot-pink">
                APPEARANCE &amp; PARK THEMES
              </div>
              <div className="grid grid-cols-5 gap-1.5">
                {THEME_PRESETS.map((preset) => {
                  const active = draft.theme === preset.id;
                  return (
                    <button
                      key={preset.id}
                      type="button"
                      onClick={() => {
                        void persistPatch({ theme: preset.id }, `Theme: ${preset.name}`);
                      }}
                      className={`px-2 py-1.5 rounded-lg border text-left transition-all flex flex-col gap-1.5 ${
                        active
                          ? 'bg-white/[0.11] border-epcot-cyan/60 text-white'
                          : 'bg-black/30 border-white/10 text-epcot-muted hover:text-white hover:border-white/25'
                      }`}
                    >
                      <span
                        className="w-full h-2.5 rounded-sm border border-white/20"
                        style={{ background: preset.swatch }}
                        aria-hidden="true"
                      />
                      <span className="text-[10.5px] font-medium leading-tight truncate">
                        {preset.name}
                      </span>
                    </button>
                  );
                })}
              </div>

              {draft.theme === 'monorail' ? (
                <div className="flex items-center justify-between gap-2 pt-1 border-t border-white/10">
                  <span className="text-[11px] text-epcot-muted">Monorail Stripe</span>
                  <div className="flex items-center gap-1.5">
                    {MONORAIL_STRIPES.map((s) => (
                      <button
                        key={s.id}
                        type="button"
                        onClick={() => {
                          void persistPatch({ monorailStripe: s.id }, `Monorail ${s.label}`);
                        }}
                        className={`px-2 py-0.5 rounded-md text-[10.5px] border flex items-center gap-1.5 ${
                          draft.monorailStripe === s.id
                            ? 'bg-white/12 border-white/45 text-white'
                            : 'bg-black/30 border-white/10 text-epcot-muted hover:text-white'
                        }`}
                      >
                        <span
                          className="w-2.5 h-2.5 rounded-full"
                          style={{ backgroundColor: s.color }}
                          aria-hidden="true"
                        />
                        {s.label}
                      </button>
                    ))}
                  </div>
                </div>
              ) : null}

              <div className="pt-2 border-t border-white/10 flex items-center justify-between gap-2">
                <div>
                  <div className="text-[11.5px] font-medium text-epcot-text">
                    Time-of-Day Atmosphere (Opt-In)
                  </div>
                  <div className="text-[10.5px] text-epcot-muted">
                    Subtle daylight glass (06:30–18:30) vs. evening indigo/warm gold glow
                  </div>
                </div>
                <button
                  type="button"
                  role="switch"
                  aria-checked={draft.timeOfDayAtmosphere}
                  disabled={saving}
                  onClick={() =>
                    void persistPatch(
                      { timeOfDayAtmosphere: !draft.timeOfDayAtmosphere },
                      draft.timeOfDayAtmosphere
                        ? 'Disabled time-of-day atmosphere'
                        : 'Enabled time-of-day atmosphere',
                    )
                  }
                  className={`px-2.5 py-1 rounded-md text-[10.5px] font-semibold uppercase border transition-colors ${
                    draft.timeOfDayAtmosphere
                      ? 'bg-epcot-cyan/20 border-epcot-cyan/50 text-epcot-bright'
                      : 'bg-white/5 border-epcot-ice/20 text-epcot-muted hover:text-white'
                  }`}
                >
                  {draft.timeOfDayAtmosphere ? 'On' : 'Off'}
                </button>
              </div>
            </div>

            <div className="grid grid-cols-2 gap-2">
              <div className="px-3 py-2.5 rounded-xl border border-epcot-ice/15 bg-slate-900/45 space-y-1.5">
                <div className="epcot-title text-[9.5px] text-epcot-cyan">GEMINI MODEL</div>
                <div className="flex items-center gap-1.5">
                  <input
                    type="text"
                    value={draft.geminiModel}
                    onChange={(e) =>
                      setDraft((prev) => ({ ...prev, geminiModel: e.target.value }))
                    }
                    className="flex-1 min-w-0 px-2 py-1 rounded-md bg-black/45 border border-epcot-ice/20 font-mono text-[11.5px] text-white outline-none focus:border-epcot-cyan/60"
                  />
                  <button
                    type="button"
                    disabled={saving}
                    onClick={() => {
                      const trimmed = draft.geminiModel.trim();
                      if (!/^[A-Za-z0-9._-]+$/.test(trimmed)) {
                        showFeedback('Model ID may only contain letters, numbers, ., _, -');
                        return;
                      }
                      void persistPatch(
                        { geminiModel: trimmed },
                        `Gemini model set to ${trimmed}`
                      );
                    }}
                    className="px-2 py-1 rounded-md text-[11px] bg-epcot-cyan/20 border border-epcot-cyan/40 text-epcot-cyan hover:bg-epcot-cyan/30"
                  >
                    Save
                  </button>
                </div>
                <div className="flex flex-wrap gap-1">
                  {GEMINI_PRESETS.map((preset) => (
                    <button
                      key={preset}
                      type="button"
                      onClick={() => {
                        void persistPatch(
                          { geminiModel: preset },
                          `Gemini model set to ${preset}`
                        );
                      }}
                      className={`px-1.5 py-0.5 rounded text-[10px] font-mono border ${
                        draft.geminiModel === preset
                          ? 'bg-epcot-violet/25 border-epcot-lavender/50 text-white'
                          : 'bg-black/30 border-white/10 text-epcot-muted hover:text-white'
                      }`}
                    >
                      {preset}
                    </button>
                  ))}
                </div>
              </div>

              <div className="px-3 py-2.5 rounded-xl border border-epcot-ice/15 bg-slate-900/45 space-y-2">
                <div className="epcot-title text-[9.5px] text-epcot-lavender">
                  FLIGHTS & CLIPBOARD
                </div>
                <div className="flex items-center justify-between gap-2">
                  <span className="text-[11.5px] text-epcot-text">Flight API</span>
                  <div
                    role="radiogroup"
                    aria-label="Flight API provider"
                    className="inline-flex rounded-md bg-black/45 border border-epcot-ice/20 p-0.5 gap-0.5"
                  >
                    {(
                      [
                        ['airlabs', 'AirLabs'],
                        ['flightaware', 'FlightAware'],
                      ] as Array<[FlightProvider, string]>
                    ).map(([id, label]) => {
                      const active = draft.flightProvider === id;
                      return (
                        <button
                          key={id}
                          type="button"
                          role="radio"
                          aria-checked={active}
                          disabled={saving}
                          onClick={() => {
                            if (active) return;
                            void persistPatch({ flightProvider: id }, `Flight provider: ${label}`);
                          }}
                          className={`px-2 py-0.5 rounded text-[11px] font-medium transition-colors ${
                            active
                              ? 'bg-epcot-violet/30 text-white border border-epcot-lavender/45'
                              : 'text-epcot-muted hover:text-white border border-transparent'
                          }`}
                        >
                          {label}
                        </button>
                      );
                    })}
                  </div>
                </div>
                <div className="flex items-center justify-between gap-2 text-[11.5px]">
                  <label className="flex items-center gap-1.5 cursor-pointer text-epcot-text">
                    <input
                      type="checkbox"
                      checked={draft.showZeroQueryHome}
                      onChange={(e) => {
                        void persistPatch(
                          { showZeroQueryHome: e.target.checked },
                          'Updated Quick Home Strip'
                        );
                      }}
                    />
                    Zero-Query Home Strip
                  </label>
                </div>
                <div className="flex items-center justify-between gap-2 text-[11.5px]">
                  <label className="flex items-center gap-1.5 cursor-pointer text-epcot-text">
                    <input
                      type="checkbox"
                      checked={draft.clipboard.enabled}
                      onChange={(e) => {
                        void persistPatch(
                          {
                            clipboard: {
                              ...configRef.current.clipboard,
                              enabled: e.target.checked,
                            },
                          },
                          'Updated clipboard preference'
                        );
                      }}
                    />
                    Clipboard History
                  </label>
                  <label className="flex items-center gap-1 text-epcot-muted">
                    Max
                    <input
                      type="number"
                      min={10}
                      max={500}
                      value={maxItemsInput}
                      onChange={(e) => setMaxItemsInput(e.target.value)}
                      onBlur={() => {
                        const parsed = Number.parseInt(maxItemsInput, 10);
                        const nextMax = Number.isFinite(parsed)
                          ? Math.min(500, Math.max(10, parsed))
                          : configRef.current.clipboard.maxItems;
                        setMaxItemsInput(String(nextMax));
                        if (nextMax === configRef.current.clipboard.maxItems) return;
                        void persistPatch(
                          { clipboard: { ...configRef.current.clipboard, maxItems: nextMax } },
                          `Saved clipboard limit (${nextMax})`
                        );
                      }}
                      className="w-14 px-1.5 py-0.5 rounded bg-black/45 border border-epcot-ice/20 text-white text-center font-mono text-[11px]"
                    />
                  </label>
                </div>
                <div className="flex items-center justify-between gap-2 text-[11px]">
                  <span className="text-epcot-muted">Retention</span>
                  <div
                    role="radiogroup"
                    aria-label="Clipboard retention"
                    className="inline-flex rounded-md bg-black/45 border border-epcot-ice/20 p-0.5 gap-0.5"
                  >
                    {(
                      [
                        [0, '∞'],
                        [1, '1d'],
                        [7, '7d'],
                        [30, '30d'],
                      ] as Array<[number, string]>
                    ).map(([days, label]) => {
                      const active = draft.clipboard.retentionDays === days;
                      return (
                        <button
                          key={days}
                          type="button"
                          role="radio"
                          aria-checked={active}
                          disabled={saving}
                          onClick={() => {
                            if (active) return;
                            void persistPatch(
                              {
                                clipboard: {
                                  ...configRef.current.clipboard,
                                  retentionDays: days,
                                },
                              },
                              days === 0 ? 'Clipboard retention: Forever' : `Clipboard retention: ${label}`
                            );
                          }}
                          className={`px-1.5 py-0.5 rounded text-[10.5px] font-mono transition-colors ${
                            active
                              ? 'bg-epcot-cyan/25 text-white border border-epcot-cyan/45'
                              : 'text-epcot-muted hover:text-white border border-transparent'
                          }`}
                        >
                          {label}
                        </button>
                      );
                    })}
                  </div>
                </div>
                <p className="text-[10px] leading-snug text-epcot-muted/85">
                  Wayland note: external password-manager MIME hints aren&apos;t exposed; disable history while copying secrets outside Communicore.
                </p>
              </div>
            </div>

            <div className="grid grid-cols-2 gap-2">
              <div className="px-3 py-2.5 rounded-xl border border-epcot-ice/15 bg-slate-900/45 space-y-2">
                <div className="epcot-title text-[9.5px] text-amber-200">
                  QUICK NOTES (`n`)
                </div>
                <div className="flex items-center gap-1.5">
                  <input
                    type="text"
                    value={draft.notesPath}
                    onChange={(e) =>
                      setDraft((prev) => ({ ...prev, notesPath: e.target.value }))
                    }
                    placeholder="~/Notes/inbox.md"
                    className="flex-1 min-w-0 px-2 py-1 rounded-md bg-black/45 border border-epcot-ice/20 font-mono text-[11px] text-white outline-none focus:border-epcot-cyan/60"
                  />
                  <button
                    type="button"
                    disabled={saving}
                    onClick={() =>
                      void persistPatch(
                        { notesPath: draft.notesPath },
                        `Notes path: ${draft.notesPath}`
                      )
                    }
                    className="px-2 py-1 rounded-md text-[11px] bg-epcot-cyan/20 border border-epcot-cyan/40 text-epcot-cyan hover:bg-epcot-cyan/30"
                  >
                    Save
                  </button>
                </div>
                <label className="flex items-center gap-1.5 cursor-pointer text-[11px] text-epcot-text">
                  <input
                    type="checkbox"
                    checked={draft.notesTimestamped}
                    onChange={(e) => {
                      void persistPatch(
                        { notesTimestamped: e.target.checked },
                        'Updated note format'
                      );
                    }}
                  />
                  Include timestamp on each note
                </label>
              </div>

              <div className="px-3 py-2.5 rounded-xl border border-epcot-ice/15 bg-slate-900/45 space-y-2">
                <div className="epcot-title text-[9.5px] text-sky-300">
                  WEATHER (`wx` · OPEN-METEO)
                </div>
                <div className="flex items-center gap-1.5">
                  <input
                    type="text"
                    value={draft.weatherCity}
                    onChange={(e) =>
                      setDraft((prev) => ({ ...prev, weatherCity: e.target.value }))
                    }
                    placeholder="Auto (machine location)"
                    className="flex-1 min-w-0 px-2 py-1 rounded-md bg-black/45 border border-epcot-ice/20 text-[11px] text-white placeholder:text-epcot-muted/65 outline-none focus:border-epcot-cyan/60"
                  />
                  <button
                    type="button"
                    disabled={saving}
                    onClick={() =>
                      void persistPatch(
                        { weatherCity: draft.weatherCity },
                        draft.weatherCity.trim()
                          ? `Default weather city: ${draft.weatherCity.trim()}`
                          : 'Weather set to automatic machine location'
                      )
                    }
                    className="px-2 py-1 rounded-md text-[11px] bg-epcot-cyan/20 border border-epcot-cyan/40 text-epcot-cyan hover:bg-epcot-cyan/30"
                  >
                    Save
                  </button>
                </div>
                <div className="flex items-center justify-between gap-2 text-[11px]">
                  <span className="text-epcot-text">Temperature Unit</span>
                  <div
                    role="radiogroup"
                    aria-label="Temperature unit"
                    className="inline-flex rounded-md bg-black/45 border border-epcot-ice/20 p-0.5 gap-0.5"
                  >
                    {(
                      [
                        ['fahrenheit', '°F'],
                        ['celsius', '°C'],
                      ] as Array<[WeatherUnit, string]>
                    ).map(([id, label]) => {
                      const active = draft.weatherUnit === id;
                      return (
                        <button
                          key={id}
                          type="button"
                          role="radio"
                          aria-checked={active}
                          disabled={saving}
                          onClick={() => {
                            if (active) return;
                            void persistPatch({ weatherUnit: id }, `Weather unit: ${label}`);
                          }}
                          className={`px-2.5 py-0.5 rounded text-[11px] font-mono font-medium transition-colors ${
                            active
                              ? 'bg-epcot-cyan/25 text-white border border-epcot-cyan/45'
                              : 'text-epcot-muted hover:text-white border border-transparent'
                          }`}
                        >
                          {label}
                        </button>
                      );
                    })}
                  </div>
                </div>
              </div>
            </div>

            <div className="px-3 py-2.5 rounded-xl border border-epcot-ice/15 bg-slate-900/45 space-y-2">
              <div className="flex items-center justify-between gap-2">
                <span className="epcot-title text-[9.5px] text-epcot-emerald">
                  LOCAL CONTACTS (`ct`)
                </span>
                <div
                  role="radiogroup"
                  aria-label="Contacts source"
                  className="inline-flex rounded-md bg-black/45 border border-epcot-ice/20 p-0.5 gap-0.5"
                >
                  {(
                    [
                      ['auto', 'Auto'],
                      ['evolution', 'Evolution'],
                      ['thunderbird', 'Thunderbird'],
                      ['custom', 'Other (.vcf)'],
                    ] as Array<[ContactsSource, string]>
                  ).map(([src, label]) => {
                    const active = draft.contactsSource === src;
                    return (
                      <button
                        key={src}
                        type="button"
                        role="radio"
                        aria-checked={active}
                        disabled={saving}
                        onClick={() => {
                          if (active) return;
                          void persistPatch({ contactsSource: src }, `Contacts source: ${label}`);
                        }}
                        className={`px-2 py-0.5 rounded text-[10.5px] font-medium transition-colors ${
                          active
                            ? 'bg-epcot-emerald/20 text-white border border-epcot-emerald/45'
                            : 'text-epcot-muted hover:text-white border border-transparent'
                        }`}
                      >
                        {label}
                      </button>
                    );
                  })}
                </div>
              </div>
              {draft.contactsSource === 'custom' || draft.contactsSource === 'auto' ? (
                <div className="flex items-center gap-1.5">
                  <input
                    type="text"
                    value={draft.contactsCustomPath}
                    onChange={(e) =>
                      setDraft((prev) => ({ ...prev, contactsCustomPath: e.target.value }))
                    }
                    placeholder="Optional .vcf file or folder (e.g. ~/Contacts/contacts.vcf)"
                    className="flex-1 min-w-0 px-2 py-1 rounded-md bg-black/45 border border-epcot-ice/20 font-mono text-[11px] text-white placeholder:text-epcot-muted/65 outline-none focus:border-epcot-cyan/60"
                  />
                  <button
                    type="button"
                    disabled={saving}
                    onClick={() =>
                      void persistPatch(
                        { contactsCustomPath: draft.contactsCustomPath },
                        'Saved contacts .vcf path'
                      )
                    }
                    className="px-2 py-1 rounded-md text-[11px] bg-epcot-cyan/20 border border-epcot-cyan/40 text-epcot-cyan hover:bg-epcot-cyan/30"
                  >
                    Save
                  </button>
                </div>
              ) : null}
            </div>

            <div className="px-3 py-2.5 rounded-xl border border-epcot-ice/15 bg-slate-900/45 space-y-2">
              <div className="flex items-center justify-between gap-2">
                <span className="epcot-title text-[9.5px] text-epcot-cyan">
                  LOCAL CALENDAR FILE &amp; CONFIG BACKUP
                </span>
                <div className="flex items-center gap-1.5">
                  <button
                    type="button"
                    disabled={saving}
                    onClick={() => {
                      void onExportConfig()
                        .then(() => showFeedback('Copied Communicore config JSON to clipboard'))
                        .catch((err) =>
                          showFeedback(err instanceof Error ? err.message : String(err))
                        );
                    }}
                    className="px-2 py-0.5 rounded-md text-[10.5px] bg-epcot-cyan/15 border border-epcot-cyan/40 text-epcot-cyan hover:bg-epcot-cyan/25"
                  >
                    Export JSON
                  </button>
                  <button
                    type="button"
                    onClick={() => setShowImportBox((v) => !v)}
                    className="px-2 py-0.5 rounded-md text-[10.5px] bg-white/[0.06] border border-white/15 text-epcot-text hover:text-white"
                  >
                    {showImportBox ? 'Hide Import' : 'Import JSON'}
                  </button>
                </div>
              </div>

              <div className="flex items-center gap-1.5">
                <input
                  type="text"
                  value={draft.calendarIcsPath}
                  onChange={(e) =>
                    setDraft((prev) => ({ ...prev, calendarIcsPath: e.target.value }))
                  }
                  placeholder="Optional local .ics file (e.g. ~/Calendar/personal.ics)"
                  className="flex-1 min-w-0 px-2 py-1 rounded-md bg-black/45 border border-epcot-ice/20 font-mono text-[11px] text-white placeholder:text-epcot-muted/65 outline-none focus:border-epcot-cyan/60"
                />
                <button
                  type="button"
                  disabled={saving}
                  onClick={() =>
                    void persistPatch(
                      { calendarIcsPath: draft.calendarIcsPath },
                      'Saved local .ics path'
                    )
                  }
                  className="px-2 py-1 rounded-md text-[11px] bg-epcot-cyan/20 border border-epcot-cyan/40 text-epcot-cyan hover:bg-epcot-cyan/30"
                >
                  Save
                </button>
              </div>

              {showImportBox ? (
                <div className="space-y-1.5 pt-1 border-t border-white/10">
                  <textarea
                    rows={3}
                    value={importText}
                    onChange={(e) => setImportText(e.target.value)}
                    placeholder="Paste exported Communicore config JSON (secrets are never exported or imported)…"
                    className="w-full px-2.5 py-1.5 rounded-lg bg-black/50 border border-epcot-ice/20 font-mono text-[10.5px] text-white placeholder:text-epcot-muted/65 outline-none focus:border-epcot-cyan/60 resize-none"
                  />
                  <div className="flex justify-end">
                    <button
                      type="button"
                      disabled={saving || !importText.trim()}
                      onClick={() => {
                        void onImportConfig(importText)
                          .then((imported) => {
                            configRef.current = imported;
                            setDraft(imported);
                            setMaxItemsInput(String(imported.clipboard.maxItems));
                            setImportText('');
                            setShowImportBox(false);
                            showFeedback('Imported Communicore config JSON');
                          })
                          .catch((err) =>
                            showFeedback(err instanceof Error ? err.message : String(err))
                          );
                      }}
                      className="px-2.5 py-1 rounded-md text-[11px] font-medium bg-epcot-cyan/20 border border-epcot-cyan/45 text-epcot-cyan hover:bg-epcot-cyan/30 disabled:opacity-40"
                    >
                      Apply Imported Config
                    </button>
                  </div>
                </div>
              ) : null}
            </div>

            <div className="epcot-title text-[10px] text-epcot-pink pt-0.5">
              GNOME KEYRING SECRETS
            </div>

            <div className="space-y-1.5 pb-1">
              {SECRET_FIELDS.map(({ service, label, placeholder, note }) => {
                const isStored = secretStatuses[service];
                const inputVal = secretInputs[service] ?? '';
                const isBusy = secretBusy === service;
                return (
                  <div
                    key={service}
                    className={`px-3 py-2 rounded-xl border flex flex-col gap-1.5 ${
                      highlightSecret === service
                        ? 'border-epcot-cyan/70 bg-epcot-cyan/10 ring-1 ring-epcot-cyan/40'
                        : 'border-epcot-ice/15 bg-slate-900/45'
                    }`}
                  >
                    <div className="flex items-center justify-between gap-2">
                      <div>
                        <span className="text-[12px] font-medium text-epcot-bright">{label}</span>
                        <span className="text-[10.5px] text-epcot-muted ml-2">{note}</span>
                      </div>
                      <span
                        className={`px-2 py-0.5 rounded-md text-[10px] font-medium border ${
                          isStored
                            ? 'bg-emerald-500/15 border-epcot-emerald/40 text-epcot-emerald'
                            : 'bg-white/[0.04] border-white/10 text-epcot-muted'
                        }`}
                      >
                        {isStored ? 'Stored' : 'Not set'}
                      </span>
                    </div>
                    <div className="flex items-center gap-1.5">
                      <input
                        type="password"
                        value={inputVal}
                        autoComplete="off"
                        onChange={(e) =>
                          setSecretInputs((prev) => ({ ...prev, [service]: e.target.value }))
                        }
                        onKeyDown={(e) => {
                          if (e.key === 'Enter') {
                            e.preventDefault();
                            void handleSaveSecretRow(service);
                          }
                        }}
                        placeholder={placeholder}
                        className="flex-1 min-w-0 px-2.5 py-1 rounded-md bg-black/45 border border-epcot-ice/20 text-[11.5px] text-white placeholder:text-epcot-muted/65 outline-none focus:border-epcot-cyan/60"
                      />
                      <button
                        type="button"
                        disabled={isBusy || !inputVal.trim()}
                        onClick={() => void handleSaveSecretRow(service)}
                        className="px-2.5 py-1 rounded-md text-[11px] font-medium bg-epcot-cyan/20 border border-epcot-cyan/40 text-epcot-cyan hover:bg-epcot-cyan/30 disabled:opacity-40"
                      >
                        Save
                      </button>
                      {isStored ? (
                        <button
                          type="button"
                          disabled={isBusy}
                          onClick={() => void handleDeleteSecretRow(service)}
                          className="px-2 py-1 rounded-md text-[11px] bg-rose-500/15 border border-rose-400/30 text-rose-200 hover:bg-rose-500/25 disabled:opacity-40"
                        >
                          Remove
                        </button>
                      ) : null}
                    </div>
                  </div>
                );
              })}
            </div>
          </>
        ) : tab === 'system' ? (
          <DiagnosticsTab
            draft={draft}
            saving={saving}
            onPersistPatch={persistPatch}
            onOpenWizard={() => onOpenWizard?.()}
            onOpenHelp={() => onOpenHelp?.()}
            onCopyText={(text, label) => onCopyText?.(text, label)}
          />
        ) : null}
      </div>

      <footer className="epcot-footer h-[34px] shrink-0 border-t border-epcot-ice/15 px-4 flex items-center justify-between text-[11px] text-epcot-muted">
        <span className="flex items-center gap-2 min-w-0 truncate">
          <span className="epcot-status-dot w-2 h-2 rounded-full shrink-0" aria-hidden="true" />
          {feedback ? (
            <span className="text-epcot-cyan font-medium truncate">{feedback}</span>
          ) : (
            'Saved to ~/.config/communicore/config.json · Secrets in GNOME Keyring'
          )}
        </span>
        <span className="flex items-center gap-1 shrink-0">
          <kbd className="keycap px-1 py-0.5 rounded font-mono text-[10px] text-epcot-text/90">
            Esc
          </kbd>
          Close
        </span>
      </footer>
    </section>
  );
}
