import { useEffect, useMemo, useState } from 'react';
import type { FilePreviewData } from '../types/commands';
import { BreadcrumbBar } from './BreadcrumbBar';

export type FilePaneState =
  | { mode: 'actions'; path: string; isDir: boolean }
  | { mode: 'preview'; path: string; loading: boolean; data?: FilePreviewData; error?: string }
  | { mode: 'batch'; paths: string[] };

interface FileActionsPaneProps {
  pane: FilePaneState;
  onOpen: (path: string) => void;
  onOpenGhostty: (path: string) => void;
  onReveal: (path: string) => void;
  onPreview: (path: string) => void;
  onCopyText: (text: string, label: string) => void;
  onRename: (path: string, newName: string) => Promise<void>;
  onMove: (path: string, destDir: string) => Promise<void>;
  onCopyTo: (path: string, destDir: string) => Promise<void>;
  onRequestTrash: (paths: string[]) => void;
  onClearBatch: () => void;
  onClose: () => void;
}

type PromptKind = 'rename' | 'move' | 'copy' | null;

interface ActionRow {
  id: string;
  label: string;
  hint: string;
  danger?: boolean;
  run: () => void;
}

function basename(path: string): string {
  const clean = path.replace(/\/+$/, '');
  const idx = clean.lastIndexOf('/');
  return idx >= 0 ? clean.slice(idx + 1) : clean;
}

function dirname(path: string): string {
  const clean = path.replace(/\/+$/, '');
  const idx = clean.lastIndexOf('/');
  return idx > 0 ? clean.slice(0, idx) : '/';
}

export function FileActionsPane({
  pane,
  onOpen,
  onOpenGhostty,
  onReveal,
  onPreview,
  onCopyText,
  onRename,
  onMove,
  onCopyTo,
  onRequestTrash,
  onClearBatch,
  onClose,
}: FileActionsPaneProps) {
  const [selectedIdx, setSelectedIdx] = useState(0);
  const [promptKind, setPromptKind] = useState<PromptKind>(null);
  const [promptValue, setPromptValue] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setSelectedIdx(0);
    setPromptKind(null);
    setPromptValue('');
    setError(null);
  }, [pane.mode, pane.mode === 'batch' ? pane.paths.length : pane.path]);

  const actions = useMemo<ActionRow[]>(() => {
    if (pane.mode === 'actions') {
      const name = basename(pane.path);
      const parent = dirname(pane.path);
      const list: ActionRow[] = [
        { id: 'open', label: 'Open', hint: 'Default app', run: () => onOpen(pane.path) },
        {
          id: 'ghostty',
          label: 'Open in Terminal',
          hint: pane.isDir ? 'Open folder in terminal' : 'Open parent dir in terminal',
          run: () => onOpenGhostty(pane.path),
        },
        { id: 'reveal', label: 'Reveal in Nautilus', hint: 'Select in Files', run: () => onReveal(pane.path) },
        { id: 'preview', label: 'Quick Preview', hint: 'Metadata, image, or text', run: () => onPreview(pane.path) },
        { id: 'copy-path', label: 'Copy Full Path', hint: pane.path, run: () => onCopyText(pane.path, 'Copied file path') },
        { id: 'copy-name', label: 'Copy Filename', hint: name, run: () => onCopyText(name, `Copied ${name}`) },
        {
          id: 'rename',
          label: 'Rename…',
          hint: 'Rename in current directory',
          run: () => {
            setPromptKind('rename');
            setPromptValue(name);
            setError(null);
          },
        },
        {
          id: 'move',
          label: 'Move To…',
          hint: 'Move into destination folder',
          run: () => {
            setPromptKind('move');
            setPromptValue(parent);
            setError(null);
          },
        },
      ];
      if (!pane.isDir) {
        list.push({
          id: 'copy',
          label: 'Copy To…',
          hint: 'Copy file into destination folder',
          run: () => {
            setPromptKind('copy');
            setPromptValue(parent);
            setError(null);
          },
        });
      }
      list.push({
        id: 'trash',
        label: 'Move to Trash',
        hint: 'Requires confirmation (gio trash)',
        danger: true,
        run: () => onRequestTrash([pane.path]),
      });
      return list;
    }

    if (pane.mode === 'batch') {
      return [
        {
          id: 'batch-open',
          label: `Open All (${pane.paths.length})`,
          hint: 'Open every staged file',
          run: () => {
            for (const p of pane.paths) onOpen(p);
            onClose();
          },
        },
        {
          id: 'batch-copy',
          label: 'Copy All Paths',
          hint: 'Newline-separated list',
          run: () => {
            onCopyText(pane.paths.join('\n'), `Copied ${pane.paths.length} paths`);
            onClose();
          },
        },
        {
          id: 'batch-trash',
          label: `Move All to Trash (${pane.paths.length})`,
          hint: 'Requires confirmation (gio trash)',
          danger: true,
          run: () => onRequestTrash(pane.paths),
        },
        {
          id: 'batch-clear',
          label: 'Clear File Buffer',
          hint: 'Unstage all files',
          run: () => {
            onClearBatch();
            onClose();
          },
        },
      ];
    }

    return [];
  }, [
    onClearBatch,
    onClose,
    onCopyText,
    onOpen,
    onOpenGhostty,
    onPreview,
    onRequestTrash,
    onReveal,
    pane,
  ]);

  useEffect(() => {
    if (pane.mode === 'preview' || promptKind !== null) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'ArrowDown') {
        event.preventDefault();
        event.stopPropagation();
        setSelectedIdx((i) => (actions.length ? (i + 1) % actions.length : 0));
      } else if (event.key === 'ArrowUp') {
        event.preventDefault();
        event.stopPropagation();
        setSelectedIdx((i) => (actions.length ? (i - 1 + actions.length) % actions.length : 0));
      } else if (event.key === 'Enter' && actions[selectedIdx]) {
        event.preventDefault();
        event.stopPropagation();
        actions[selectedIdx].run();
      }
    };
    window.addEventListener('keydown', onKeyDown, true);
    return () => window.removeEventListener('keydown', onKeyDown, true);
  }, [actions, pane.mode, promptKind, selectedIdx]);

  const handleSubmitPrompt = async () => {
    if (pane.mode !== 'actions' || !promptKind || !promptValue.trim()) return;
    setBusy(true);
    setError(null);
    try {
      if (promptKind === 'rename') {
        await onRename(pane.path, promptValue.trim());
      } else if (promptKind === 'move') {
        await onMove(pane.path, promptValue.trim());
      } else if (promptKind === 'copy') {
        await onCopyTo(pane.path, promptValue.trim());
      }
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <section aria-label="File actions and preview" className="epcot-enter flex flex-col max-h-[440px]">
      <div className="epcot-divider" />
      <BreadcrumbBar
        segments={[
          'Home',
          'Files',
          pane.mode === 'preview'
            ? `Preview · ${basename(pane.path)}`
            : pane.mode === 'batch'
              ? `Buffer (${pane.paths.length})`
              : `Actions · ${basename(pane.path)}`,
        ]}
        onBack={onClose}
      />

      <header className="px-3 pt-2.5 pb-2">
        <div className="epcot-section-bar px-3 py-1.5 flex items-center justify-between gap-2">
          <div className="flex items-center gap-2 min-w-0">
            <span className="epcot-status-dot w-2 h-2 rounded-full shrink-0" aria-hidden="true" />
            <span className="epcot-title text-[10.5px] text-epcot-bright shrink-0">
              {pane.mode === 'preview'
                ? 'QUICK PREVIEW'
                : pane.mode === 'batch'
                  ? `FILE BUFFER (${pane.paths.length})`
                  : 'FILE ACTIONS'}
            </span>
            <span className="text-[12px] font-mono text-epcot-muted truncate">
              {pane.mode === 'batch' ? `${pane.paths.length} files staged` : basename(pane.path)}
            </span>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="px-2 py-0.5 rounded-md text-[11px] bg-slate-900/45 border border-epcot-ice/20 text-epcot-muted hover:text-white shrink-0"
          >
            Back
          </button>
        </div>
      </header>

      <div className="px-3.5 py-2 overflow-y-auto communicore-scroll flex-1 space-y-2">
        {pane.mode === 'preview' ? (
          pane.loading ? (
            <div className="py-6 flex items-center justify-center gap-2 text-[12.5px] text-epcot-muted">
              <span className="w-4 h-4 rounded-full border-2 border-epcot-cyan/30 border-t-epcot-cyan animate-spin" />
              Loading preview…
            </div>
          ) : pane.error ? (
            <div className="px-3 py-2.5 rounded-xl border border-rose-400/35 bg-rose-500/10 text-rose-200 text-[12.5px]">
              {pane.error}
            </div>
          ) : pane.data ? (
            <div className="space-y-2.5">
              <div className="px-3.5 py-2.5 rounded-xl border border-epcot-ice/15 bg-slate-900/50 flex items-center justify-between gap-3 text-[11.5px]">
                <div className="min-w-0">
                  <div className="text-epcot-bright font-medium truncate">{pane.data.name}</div>
                  <div className="text-epcot-muted font-mono text-[10.5px] truncate">{pane.data.path}</div>
                </div>
                <div className="text-right font-mono text-[10.5px] text-epcot-muted shrink-0">
                  <div className="text-epcot-cyan">{pane.data.sizeLabel}</div>
                  <div>
                    {pane.data.modifiedLabel} · {pane.data.permissions}
                  </div>
                </div>
              </div>

              {pane.data.kind === 'image' && pane.data.imageDataUri ? (
                <div className="p-3 rounded-xl border border-white/10 bg-black/40 flex items-center justify-center">
                  <img
                    src={pane.data.imageDataUri}
                    alt={pane.data.name}
                    className="max-h-[230px] max-w-full object-contain rounded-lg"
                  />
                </div>
              ) : pane.data.kind === 'text' && pane.data.textSnippet !== undefined ? (
                <div className="rounded-xl border border-white/10 bg-black/45 overflow-hidden">
                  <pre className="p-3 text-[11.5px] leading-relaxed font-mono text-epcot-text/95 overflow-x-auto max-h-[220px] communicore-scroll whitespace-pre-wrap break-words">
                    {pane.data.textSnippet || '(Empty file)'}
                  </pre>
                  {pane.data.truncated ? (
                    <div className="px-3 py-1 border-t border-white/10 text-[10px] text-epcot-muted">
                      Showing first 40 lines
                    </div>
                  ) : null}
                </div>
              ) : (
                <div className="px-3.5 py-4 rounded-xl border border-white/10 bg-black/30 text-[12px] text-epcot-muted text-center">
                  {pane.data.isDir
                    ? `Directory containing ${pane.data.entryCount ?? 0} entries`
                    : 'Binary file — press Open or Reveal in Nautilus to inspect'}
                </div>
              )}

              <div className="flex items-center gap-2 pt-0.5">
                <button
                  type="button"
                  onClick={() => onOpen(pane.data!.path)}
                  className="px-3 py-1 rounded-lg text-[11.5px] font-medium epcot-section-bar text-epcot-bright hover:border-epcot-cyan/50"
                >
                  Open
                </button>
                <button
                  type="button"
                  onClick={() => onOpenGhostty(pane.data!.path)}
                  className="px-3 py-1 rounded-lg text-[11.5px] bg-epcot-cyan/15 border border-epcot-cyan/35 text-epcot-cyan hover:bg-epcot-cyan/25"
                >
                  Terminal
                </button>
                <button
                  type="button"
                  onClick={() => onReveal(pane.data!.path)}
                  className="px-3 py-1 rounded-lg text-[11.5px] bg-white/[0.06] border border-white/15 text-epcot-text hover:text-white"
                >
                  Reveal
                </button>
              </div>
            </div>
          ) : null
        ) : promptKind ? (
          <div className="px-3 py-3 rounded-xl border border-epcot-cyan/35 bg-slate-900/60 space-y-2.5">
            <div className="text-[12px] font-medium text-epcot-bright">
              {promptKind === 'rename'
                ? 'New filename:'
                : promptKind === 'move'
                  ? 'Move into directory (supports ~/):'
                  : 'Copy into directory (supports ~/):'}
            </div>
            <div className="flex items-center gap-2">
              <input
                type="text"
                autoFocus
                value={promptValue}
                onChange={(e) => setPromptValue(e.target.value)}
                onKeyDown={(e) => {
                  e.stopPropagation();
                  if (e.key === 'Enter') {
                    e.preventDefault();
                    void handleSubmitPrompt();
                  } else if (e.key === 'Escape') {
                    e.preventDefault();
                    setPromptKind(null);
                  }
                }}
                className="flex-1 min-w-0 px-2.5 py-1.5 rounded-lg bg-black/50 border border-epcot-ice/25 font-mono text-[12px] text-white outline-none focus:border-epcot-cyan/60"
              />
              <button
                type="button"
                disabled={busy || !promptValue.trim()}
                onClick={() => void handleSubmitPrompt()}
                className="px-3 py-1.5 rounded-lg text-[12px] font-medium bg-epcot-cyan/20 border border-epcot-cyan/45 text-epcot-cyan hover:bg-epcot-cyan/30 disabled:opacity-40"
              >
                Apply
              </button>
              <button
                type="button"
                onClick={() => setPromptKind(null)}
                className="px-2.5 py-1.5 rounded-lg text-[12px] bg-white/[0.06] border border-white/15 text-epcot-muted hover:text-white"
              >
                Cancel
              </button>
            </div>
            {error ? <p className="text-[11.5px] text-rose-300">{error}</p> : null}
          </div>
        ) : (
          <div className="flex flex-col gap-0.5">
            {actions.map((act, idx) => {
              const selected = idx === selectedIdx;
              return (
                <button
                  key={act.id}
                  type="button"
                  onMouseEnter={() => setSelectedIdx(idx)}
                  onClick={act.run}
                  className={`relative w-full text-left px-3.5 py-2 rounded-xl flex items-center justify-between gap-3 transition-colors ${
                    selected
                      ? 'epcot-row-selected text-white'
                      : 'text-epcot-text/90 hover:bg-white/[0.05]'
                  }`}
                >
                  {selected ? (
                    <span
                      className="epcot-selection-rail absolute left-0.5 top-2 bottom-2 w-[3px] rounded-full"
                      aria-hidden="true"
                    />
                  ) : null}
                  <span className={`text-[13px] font-medium ${act.danger ? 'text-rose-300' : ''}`}>
                    {act.label}
                  </span>
                  <span className="text-[11px] font-mono text-epcot-muted truncate max-w-[300px]">
                    {act.hint}
                  </span>
                </button>
              );
            })}
          </div>
        )}
      </div>

      <footer className="epcot-footer h-[34px] shrink-0 border-t border-epcot-ice/15 px-4 flex items-center justify-between text-[11px] text-epcot-muted">
        <span>
          {pane.mode === 'preview' ? 'Quick Preview' : '↑↓ Choose · ↵ Run Action'}
        </span>
        <span className="flex items-center gap-1">
          <kbd className="keycap px-1 py-0.5 rounded font-mono text-[10px] text-epcot-text/90">Esc</kbd>
          Back
        </span>
      </footer>
    </section>
  );
}
