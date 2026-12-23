import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import type {
  AppConfig,
  EnabledPlugins,
  PreferredTerminal,
  SystemHealthReport,
  ThemePreset,
} from '../types/commands';

interface OnboardingWizardProps {
  config: AppConfig;
  onSaveConfig: (next: AppConfig) => Promise<void>;
  onFinish: () => void;
  onCopyText: (text: string, label: string) => void;
}

const TERMINAL_OPTIONS: { id: PreferredTerminal; label: string }[] = [
  { id: 'auto', label: 'Auto' },
  { id: 'ghostty', label: 'Ghostty' },
  { id: 'gnome_terminal', label: 'GNOME Term' },
  { id: 'kgx', label: 'Console' },
  { id: 'kitty', label: 'Kitty' },
  { id: 'alacritty', label: 'Alacritty' },
  { id: 'wezterm', label: 'WezTerm' },
];

const THEME_OPTIONS: { id: ThemePreset; label: string }[] = [
  { id: 'beacon_of_magic', label: 'Beacon of Magic' },
  { id: 'epcot82', label: 'EPCOT 82' },
  { id: 'monorail', label: 'Monorail' },
  { id: 'tron_grid', label: 'TRON Grid' },
  { id: 'haunted_mansion', label: 'Haunted Mansion' },
];

const PLUGIN_TOGGLES: {
  key: keyof EnabledPlugins;
  label: string;
  desc: string;
  prefixHint: string;
}[] = [
  { key: 'spotify', label: 'Spotify / MPRIS', desc: 'Zero-auth playback controls', prefixHint: 'sp' },
  { key: 'weather', label: 'Weather', desc: 'Zero-key Open-Meteo forecasts', prefixHint: 'wx' },
  { key: 'dictionary', label: 'Dictionary', desc: 'Zero-key word definitions', prefixHint: 'def' },
  { key: 'gemini', label: 'Gemini AI', desc: 'Streaming Q&A + intent routing (API key)', prefixHint: '?' },
  { key: 'todoist', label: 'Todoist', desc: 'Quick-add & today tasks (API token)', prefixHint: 't / td' },
  { key: 'bitwarden', label: 'Bitwarden', desc: 'Local vault via rbw/bw CLI', prefixHint: 'bw' },
  { key: 'flights', label: 'Flight Tracker', desc: 'Live US domestic flight status', prefixHint: 'fl' },
  { key: 'disney', label: 'Disney Parks', desc: 'Live wait times & park hours', prefixHint: 'wdw' },
];

export function OnboardingWizard({
  config,
  onSaveConfig,
  onFinish,
  onCopyText,
}: OnboardingWizardProps) {
  const [step, setStep] = useState<1 | 2 | 3>(1);
  const [draft, setDraft] = useState<AppConfig>(config);
  const [health, setHealth] = useState<SystemHealthReport | null>(null);
  const [bindingStatus, setBindingStatus] = useState<string | null>(null);
  const [bindingBusy, setBindingBusy] = useState(false);

  const refreshHealth = () => {
    invoke<SystemHealthReport>('get_system_health')
      .then((report) => setHealth(report))
      .catch(() => setHealth(null));
  };

  useEffect(() => {
    refreshHealth();
  }, []);

  const handleBindHotkey = async (shortcut: 'Super+Space' | 'Alt+Space') => {
    setBindingBusy(true);
    setBindingStatus(null);
    try {
      const msg = await invoke<string>('bind_gnome_hotkey', { shortcut });
      setBindingStatus(msg);
      refreshHealth();
    } catch (err) {
      setBindingStatus(typeof err === 'string' ? err : 'Could not set GNOME shortcut.');
    } finally {
      setBindingBusy(false);
    }
  };

  const handleComplete = async () => {
    await onSaveConfig({ ...draft, onboardingCompleted: true });
    onFinish();
  };

  const togglePlugin = (key: keyof EnabledPlugins) => {
    setDraft((prev) => ({
      ...prev,
      enabledPlugins: {
        ...prev.enabledPlugins,
        [key]: !prev.enabledPlugins[key],
      },
    }));
  };

  return (
    <div
      className="flex flex-col px-5 py-4 text-epcot-text"
      role="dialog"
      aria-label="Communicore Setup Wizard"
    >
      <div className="flex items-center justify-between border-b border-epcot-border/70 pb-3">
        <div>
          <p className="epcot-title text-[10px] tracking-[0.22em] text-epcot-bright">
            WELCOME TO COMMUNICORE · STEP {step} OF 3
          </p>
          <h2 className="mt-0.5 text-[15px] font-semibold text-epcot-text">
            {step === 1 && 'Bind Your Wayland Global Hotkey'}
            {step === 2 && 'Personalize Theme, Terminal & Plugins'}
            {step === 3 && 'System Dependency Health Check'}
          </h2>
        </div>
        <button
          type="button"
          onClick={handleComplete}
          className="rounded-md border border-epcot-border/70 px-2.5 py-1 text-[11px] text-epcot-muted transition-colors hover:border-epcot-bright/60 hover:text-epcot-text"
        >
          Skip
        </button>
      </div>

      <div className="mt-3.5 max-h-[340px] overflow-y-auto pr-1">
        {step === 1 && (
          <div className="space-y-3 text-[12.5px]">
            <p className="leading-relaxed text-epcot-muted">
              On GNOME Wayland, global hotkeys are registered through the compositor so{' '}
              <code className="rounded bg-white/10 px-1.5 py-0.5 font-mono text-[11px] text-epcot-text">
                communicore --toggle
              </code>{' '}
              wakes the resident daemon instantly.
            </p>

            {health?.hotkeyBound && (
              <div className="rounded-lg border border-emerald-400/35 bg-emerald-500/10 px-3 py-2 text-[12px] text-emerald-200">
                Active GNOME shortcut detected:{' '}
                <strong className="font-mono">{health.hotkeyBinding}</strong>
              </div>
            )}

            {health?.isGnome !== false ? (
              <div className="flex flex-wrap gap-2">
                <button
                  type="button"
                  disabled={bindingBusy}
                  onClick={() => handleBindHotkey('Super+Space')}
                  className="rounded-lg border border-epcot-bright/60 bg-epcot-bright/20 px-3.5 py-2 text-[12px] font-medium text-epcot-text transition-colors hover:bg-epcot-bright/30 disabled:opacity-50"
                >
                  Bind Super+Space (Recommended)
                </button>
                <button
                  type="button"
                  disabled={bindingBusy}
                  onClick={() => handleBindHotkey('Alt+Space')}
                  className="rounded-lg border border-epcot-border bg-white/5 px-3.5 py-2 text-[12px] text-epcot-text transition-colors hover:border-epcot-bright/50 disabled:opacity-50"
                >
                  Bind Alt+Space
                </button>
              </div>
            ) : (
              <div className="rounded-lg border border-epcot-border/70 bg-white/5 p-3 text-[12px] text-epcot-muted">
                Non-GNOME desktop detected ({health?.desktop}). Bind your compositor shortcut to:
                <div className="mt-2 flex items-center justify-between gap-2 rounded bg-black/30 px-2.5 py-1.5 font-mono text-[11px] text-epcot-text">
                  <span>/usr/bin/communicore --toggle</span>
                  <button
                    type="button"
                    onClick={() => onCopyText('/usr/bin/communicore --toggle', 'Toggle command')}
                    className="text-epcot-bright hover:underline"
                  >
                    Copy
                  </button>
                </div>
              </div>
            )}

            {bindingStatus && (
              <p className="text-[11.5px] text-epcot-bright">{bindingStatus}</p>
            )}
          </div>
        )}

        {step === 2 && (
          <div className="space-y-3.5 text-[12px]">
            <div>
              <p className="mb-1.5 text-[11px] font-medium uppercase tracking-wider text-epcot-muted">
                Preferred Terminal{' '}
                {health?.detectedTerminal ? `(Detected: ${health.detectedTerminal})` : ''}
              </p>
              <div className="flex flex-wrap gap-1.5" role="radiogroup" aria-label="Preferred terminal">
                {TERMINAL_OPTIONS.map((opt) => {
                  const active = draft.preferredTerminal === opt.id;
                  return (
                    <button
                      key={opt.id}
                      type="button"
                      role="radio"
                      aria-checked={active}
                      onClick={() => setDraft((p) => ({ ...p, preferredTerminal: opt.id }))}
                      className={`rounded-md border px-2.5 py-1 text-[11px] transition-colors ${
                        active
                          ? 'border-epcot-bright bg-epcot-bright/20 text-epcot-text'
                          : 'border-epcot-border/70 bg-white/5 text-epcot-muted hover:text-epcot-text'
                      }`}
                    >
                      {opt.label}
                    </button>
                  );
                })}
              </div>
            </div>

            <div>
              <p className="mb-1.5 text-[11px] font-medium uppercase tracking-wider text-epcot-muted">
                Theme Preset
              </p>
              <div className="flex flex-wrap gap-1.5" role="radiogroup" aria-label="Theme preset">
                {THEME_OPTIONS.map((opt) => {
                  const active = draft.theme === opt.id;
                  return (
                    <button
                      key={opt.id}
                      type="button"
                      role="radio"
                      aria-checked={active}
                      onClick={() => setDraft((p) => ({ ...p, theme: opt.id }))}
                      className={`rounded-md border px-2.5 py-1 text-[11px] transition-colors ${
                        active
                          ? 'border-epcot-bright bg-epcot-bright/20 text-epcot-text'
                          : 'border-epcot-border/70 bg-white/5 text-epcot-muted hover:text-epcot-text'
                      }`}
                    >
                      {opt.label}
                    </button>
                  );
                })}
              </div>
            </div>

            <div>
              <p className="mb-1.5 text-[11px] font-medium uppercase tracking-wider text-epcot-muted">
                Optional Plugins (Toggle Anytime in Settings)
              </p>
              <div className="grid grid-cols-2 gap-1.5">
                {PLUGIN_TOGGLES.map((pl) => {
                  const enabled = draft.enabledPlugins[pl.key];
                  return (
                    <button
                      key={pl.key}
                      type="button"
                      role="switch"
                      aria-checked={enabled}
                      onClick={() => togglePlugin(pl.key)}
                      className={`flex items-center justify-between rounded-lg border px-2.5 py-1.5 text-left transition-colors ${
                        enabled
                          ? 'border-epcot-bright/60 bg-epcot-bright/15 text-epcot-text'
                          : 'border-epcot-border/60 bg-white/[0.03] text-epcot-muted hover:text-epcot-text'
                      }`}
                    >
                      <div className="min-w-0 pr-2">
                        <div className="truncate text-[11.5px] font-medium">
                          {pl.label}{' '}
                          <span className="font-mono text-[10px] opacity-70">{pl.prefixHint}</span>
                        </div>
                        <div className="truncate text-[10px] opacity-75">{pl.desc}</div>
                      </div>
                      <span
                        className={`shrink-0 rounded px-1.5 py-0.5 text-[9.5px] font-semibold uppercase ${
                          enabled
                            ? 'bg-emerald-500/25 text-emerald-200'
                            : 'bg-white/10 text-epcot-muted'
                        }`}
                      >
                        {enabled ? 'On' : 'Off'}
                      </span>
                    </button>
                  );
                })}
              </div>
            </div>
          </div>
        )}

        {step === 3 && (
          <div className="space-y-2.5 text-[12px]">
            <p className="text-epcot-muted">
              Communicore uses native Linux CLI tools when installed (zero background daemons):
            </p>
            <div className="grid grid-cols-2 gap-1.5">
              {(health?.tools ?? []).map((tool) => (
                <div
                  key={tool.id}
                  className="flex items-center justify-between rounded-lg border border-epcot-border/60 bg-white/[0.03] px-2.5 py-1.5"
                >
                  <div className="min-w-0 pr-2">
                    <div className="truncate text-[11.5px] font-medium text-epcot-text">
                      {tool.name}
                    </div>
                    <div className="truncate text-[10px] text-epcot-muted">{tool.purpose}</div>
                  </div>
                  <span
                    className={`shrink-0 rounded px-1.5 py-0.5 text-[9.5px] font-semibold uppercase ${
                      tool.installed
                        ? 'bg-emerald-500/20 text-emerald-300'
                        : 'bg-amber-500/20 text-amber-200'
                    }`}
                  >
                    {tool.installed ? 'OK' : 'Missing'}
                  </span>
                </div>
              ))}
            </div>

            {health?.installHint ? (
              <div className="rounded-lg border border-amber-400/35 bg-amber-500/10 p-2.5 text-[11.5px]">
                <div className="flex items-center justify-between gap-2">
                  <span className="text-amber-100">Install recommended packages:</span>
                  <button
                    type="button"
                    onClick={() => onCopyText(health.installHint!, 'Install command')}
                    className="rounded border border-amber-300/40 px-2 py-0.5 text-[10.5px] text-amber-100 hover:bg-amber-400/20"
                  >
                    Copy Command
                  </button>
                </div>
                <code className="mt-1.5 block overflow-x-auto rounded bg-black/30 px-2 py-1 font-mono text-[10.5px] text-epcot-text">
                  {health.installHint}
                </code>
              </div>
            ) : (
              <div className="rounded-lg border border-emerald-400/35 bg-emerald-500/10 px-3 py-2 text-[11.5px] text-emerald-200">
                All recommended system utilities are installed and ready.
              </div>
            )}
          </div>
        )}
      </div>

      <div className="mt-4 flex items-center justify-between border-t border-epcot-border/70 pt-3">
        <div className="flex gap-1.5">
          {[1, 2, 3].map((dot) => (
            <span
              key={dot}
              className={`h-1.5 rounded-full transition-all ${
                dot === step ? 'w-5 bg-epcot-bright' : 'w-1.5 bg-epcot-border'
              }`}
            />
          ))}
        </div>
        <div className="flex items-center gap-2">
          {step > 1 && (
            <button
              type="button"
              onClick={() => setStep((s) => (s === 3 ? 2 : 1))}
              className="rounded-md border border-epcot-border px-3 py-1.5 text-[12px] text-epcot-muted hover:text-epcot-text"
            >
              Back
            </button>
          )}
          {step < 3 ? (
            <button
              type="button"
              onClick={() => setStep((s) => (s === 1 ? 2 : 3))}
              className="rounded-md border border-epcot-bright/70 bg-epcot-bright/25 px-3.5 py-1.5 text-[12px] font-medium text-epcot-text hover:bg-epcot-bright/35"
            >
              Next
            </button>
          ) : (
            <button
              type="button"
              onClick={handleComplete}
              className="rounded-md border border-epcot-bright/70 bg-epcot-bright/30 px-4 py-1.5 text-[12px] font-semibold text-epcot-text hover:bg-epcot-bright/40"
            >
              Start Using Communicore
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
