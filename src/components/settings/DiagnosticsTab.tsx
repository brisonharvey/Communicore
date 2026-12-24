import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import type {
  AppConfig,
  DiagnosticEvent,
  EnabledPlugins,
  PreferredTerminal,
  SystemHealthReport,
} from '../../types/commands';

interface DiagnosticsTabProps {
  draft: AppConfig;
  saving: boolean;
  onPersistPatch: (patch: Partial<AppConfig>, message: string) => Promise<void>;
  onOpenWizard: () => void;
  onOpenHelp: () => void;
  onCopyText: (text: string, label: string) => void;
}

const TERMINAL_OPTIONS: Array<{ id: PreferredTerminal; label: string }> = [
  { id: 'auto', label: 'Auto' },
  { id: 'ghostty', label: 'Ghostty' },
  { id: 'gnome_terminal', label: 'GNOME' },
  { id: 'kgx', label: 'Console' },
  { id: 'kitty', label: 'Kitty' },
  { id: 'alacritty', label: 'Alacritty' },
  { id: 'wezterm', label: 'WezTerm' },
  { id: 'x_terminal_emulator', label: 'x-term' },
];

const PLUGIN_ITEMS: Array<{
  key: keyof EnabledPlugins;
  label: string;
  hint: string;
}> = [
  { key: 'spotify', label: 'Spotify / MPRIS', hint: 'sp' },
  { key: 'weather', label: 'Weather (Open-Meteo)', hint: 'wx' },
  { key: 'dictionary', label: 'Dictionary', hint: 'def' },
  { key: 'gemini', label: 'Gemini AI', hint: '?' },
  { key: 'todoist', label: 'Todoist', hint: 't / td' },
  { key: 'bitwarden', label: 'Bitwarden Vault', hint: 'bw' },
  { key: 'flights', label: 'Flight Tracker', hint: 'fl' },
  { key: 'disney', label: 'Disney Parks', hint: 'wdw' },
];

export function DiagnosticsTab({
  draft,
  saving,
  onPersistPatch,
  onOpenWizard,
  onOpenHelp,
  onCopyText,
}: DiagnosticsTabProps) {
  const [health, setHealth] = useState<SystemHealthReport | null>(null);
  const [logs, setLogs] = useState<DiagnosticEvent[]>([]);
  const [bindMessage, setBindMessage] = useState<string | null>(null);

  const loadHealth = () => {
    invoke<SystemHealthReport>('get_system_health')
      .then((res) => setHealth(res))
      .catch(() => setHealth(null));
    invoke<DiagnosticEvent[]>('get_diagnostics_log')
      .then((res) => setLogs(res))
      .catch(() => setLogs([]));
  };

  const clearLogs = () => {
    void invoke('clear_diagnostics_log')
      .then(() => setLogs([]))
      .catch(() => {});
  };

  useEffect(() => {
    loadHealth();
  }, []);

  const handleTogglePlugin = (key: keyof EnabledPlugins) => {
    const nextEnabled: EnabledPlugins = {
      ...draft.enabledPlugins,
      [key]: !draft.enabledPlugins[key],
    };
    void onPersistPatch(
      { enabledPlugins: nextEnabled },
      `${nextEnabled[key] ? 'Enabled' : 'Disabled'} ${key} plugin`,
    );
  };

  const handleBindHotkey = async (shortcut: 'Super+Space' | 'Alt+Space') => {
    setBindMessage(null);
    try {
      const msg = await invoke<string>('bind_gnome_hotkey', { shortcut });
      setBindMessage(msg);
      loadHealth();
    } catch (err) {
      setBindMessage(typeof err === 'string' ? err : 'Failed to bind GNOME shortcut');
    }
  };

  return (
    <div className="space-y-4">
      <section className="rounded-xl border border-epcot-border/60 bg-white/[0.03] p-3">
        <div className="flex items-center justify-between gap-2">
          <div>
            <h3 className="text-[12px] font-semibold text-epcot-text">Quick Actions</h3>
            <p className="text-[11px] text-epcot-muted">
              Re-run onboarding or browse all active prefixes &amp; shortcuts (F1).
            </p>
          </div>
          <div className="flex items-center gap-1.5">
            <button
              type="button"
              onClick={onOpenWizard}
              className="rounded-md border border-epcot-bright/50 bg-epcot-bright/15 px-2.5 py-1 text-[11px] text-epcot-text hover:bg-epcot-bright/25"
            >
              Setup Wizard
            </button>
            <button
              type="button"
              onClick={onOpenHelp}
              className="rounded-md border border-epcot-border/70 bg-white/5 px-2.5 py-1 text-[11px] text-epcot-text hover:border-epcot-bright/50"
            >
              Cheatsheet
            </button>
          </div>
        </div>
      </section>

      <section className="rounded-xl border border-epcot-border/60 bg-white/[0.03] p-3">
        <h3 className="text-[12px] font-semibold text-epcot-text">Enabled Plugins</h3>
        <p className="mt-0.5 text-[11px] text-epcot-muted">
          Disabled plugins are skipped during search and hidden from the cheatsheet.
        </p>
        <div className="mt-2.5 grid grid-cols-2 gap-1.5">
          {PLUGIN_ITEMS.map((item) => {
            const on = draft.enabledPlugins[item.key];
            return (
              <button
                key={item.key}
                type="button"
                role="switch"
                aria-checked={on}
                disabled={saving}
                onClick={() => handleTogglePlugin(item.key)}
                className={`flex items-center justify-between rounded-lg border px-2.5 py-1.5 text-left text-[11.5px] transition-colors ${
                  on
                    ? 'border-epcot-bright/60 bg-epcot-bright/15 text-epcot-text'
                    : 'border-epcot-border/60 bg-white/[0.02] text-epcot-muted hover:text-epcot-text'
                }`}
              >
                <span className="truncate">
                  {item.label}{' '}
                  <span className="font-mono text-[10px] opacity-70">{item.hint}</span>
                </span>
                <span
                  className={`rounded px-1.5 py-0.5 text-[9.5px] font-semibold uppercase ${
                    on ? 'bg-emerald-500/25 text-emerald-200' : 'bg-white/10 text-epcot-muted'
                  }`}
                >
                  {on ? 'On' : 'Off'}
                </span>
              </button>
            );
          })}
        </div>
      </section>

      <section className="rounded-xl border border-epcot-border/60 bg-white/[0.03] p-3">
        <h3 className="text-[12px] font-semibold text-epcot-text">
          Preferred Terminal{' '}
          {health?.detectedTerminal && (
            <span className="ml-1 font-mono text-[10.5px] font-normal text-epcot-muted">
              (detected: {health.detectedTerminal})
            </span>
          )}
        </h3>
        <div
          className="mt-2 flex flex-wrap gap-1.5"
          role="radiogroup"
          aria-label="Preferred terminal emulator"
        >
          {TERMINAL_OPTIONS.map((opt) => {
            const active = draft.preferredTerminal === opt.id;
            return (
              <button
                key={opt.id}
                type="button"
                role="radio"
                aria-checked={active}
                disabled={saving}
                onClick={() =>
                  void onPersistPatch(
                    { preferredTerminal: opt.id },
                    `Preferred terminal set to ${opt.label}`,
                  )
                }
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
      </section>

      <section className="rounded-xl border border-epcot-border/60 bg-white/[0.03] p-3">
        <div className="flex items-center justify-between">
          <div>
            <h3 className="text-[12px] font-semibold text-epcot-text">System Health Check</h3>
            <p className="text-[11px] text-epcot-muted">
              {health
                ? `${health.desktop} · ${health.sessionType} · Hotkey: ${
                    health.hotkeyBound ? health.hotkeyBinding : 'not bound'
                  }`
                : 'Checking system environment...'}
            </p>
          </div>
          {health?.isGnome && (
            <div className="flex gap-1.5">
              <button
                type="button"
                onClick={() => void handleBindHotkey('Super+Space')}
                className="rounded border border-epcot-border/70 px-2 py-0.5 text-[10.5px] text-epcot-text hover:border-epcot-bright/60"
              >
                Bind Super+Space
              </button>
              <button
                type="button"
                onClick={() => void handleBindHotkey('Alt+Space')}
                className="rounded border border-epcot-border/70 px-2 py-0.5 text-[10.5px] text-epcot-text hover:border-epcot-bright/60"
              >
                Bind Alt+Space
              </button>
            </div>
          )}
        </div>
        {bindMessage && (
          <p className="mt-1.5 text-[11px] text-epcot-bright">{bindMessage}</p>
        )}
        <div className="mt-2.5 grid grid-cols-2 gap-1.5">
          {(health?.tools ?? []).map((tool) => (
            <div
              key={tool.id}
              className="flex items-center justify-between rounded-lg border border-epcot-border/50 bg-black/20 px-2.5 py-1.5 text-[11px]"
            >
              <span className="truncate text-epcot-text">{tool.name}</span>
              <span
                className={`rounded px-1.5 py-0.5 text-[9.5px] font-semibold uppercase ${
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
        {health?.installHint && (
          <div className="mt-2 flex items-center justify-between gap-2 rounded-lg border border-amber-400/30 bg-amber-500/10 px-2.5 py-1.5 text-[11px]">
            <code className="truncate font-mono text-[10.5px] text-amber-100">
              {health.installHint}
            </code>
            <button
              type="button"
              onClick={() => onCopyText(health.installHint!, 'Install command')}
              className="shrink-0 text-amber-200 hover:underline"
            >
              Copy
            </button>
          </div>
        )}
      </section>

      <section className="rounded-xl border border-epcot-border/60 bg-white/[0.03] p-3">
        <div className="flex items-center justify-between gap-2">
          <div>
            <h3 className="text-[12px] font-semibold text-epcot-text">
              Runtime Diagnostics Log
            </h3>
            <p className="text-[11px] text-epcot-muted">
              Recent IPC, search, and plugin events (secrets automatically redacted).
            </p>
          </div>
          <div className="flex gap-1.5">
            <button
              type="button"
              onClick={loadHealth}
              className="rounded border border-epcot-border/70 px-2 py-0.5 text-[10.5px] text-epcot-text hover:border-epcot-bright/60"
            >
              Refresh
            </button>
            <button
              type="button"
              onClick={clearLogs}
              className="rounded border border-epcot-border/70 px-2 py-0.5 text-[10.5px] text-epcot-muted hover:text-epcot-text"
            >
              Clear
            </button>
          </div>
        </div>
        <div className="mt-2 max-h-[120px] space-y-1 overflow-y-auto rounded-lg border border-epcot-border/50 bg-black/30 p-2 font-mono text-[10.5px]">
          {logs.length === 0 ? (
            <p className="text-epcot-muted">No diagnostic events recorded yet.</p>
          ) : (
            logs.map((ev, idx) => (
              <div key={`${ev.timestamp}-${idx}`} className="flex items-start gap-2">
                <span className="shrink-0 text-epcot-muted">{ev.timestamp}</span>
                <span
                  className={`shrink-0 uppercase ${
                    ev.level === 'error' ? 'text-rose-300' : 'text-epcot-cyan'
                  }`}
                >
                  [{ev.source}]
                </span>
                <span className="min-w-0 break-all text-epcot-text/90">{ev.message}</span>
              </div>
            ))
          )}
        </div>
      </section>
    </div>
  );
}
