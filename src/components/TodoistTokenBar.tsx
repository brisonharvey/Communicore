import { useState } from 'react';

interface TodoistTokenBarProps {
  hasToken: boolean | null;
  onSave: (token: string) => Promise<void>;
  onDelete: () => Promise<void>;
  onCancel: () => void;
}

export function TodoistTokenBar({
  hasToken,
  onSave,
  onDelete,
  onCancel,
}: TodoistTokenBarProps) {
  const [tokenInput, setTokenInput] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const handleSave = async () => {
    const trimmed = tokenInput.trim();
    if (!trimmed) return;
    setBusy(true);
    setError(null);
    try {
      await onSave(trimmed);
      setTokenInput('');
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleDelete = async () => {
    setBusy(true);
    setError(null);
    try {
      await onDelete();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="epcot-enter flex flex-col">
      <div className="epcot-divider" />
      <div className="px-4 py-3.5 flex flex-col gap-2.5">
        <div className="epcot-section-bar px-3 py-1.5 flex items-center justify-between text-[11px]">
          <span className="epcot-title text-[10px] text-epcot-bright">TODOIST KEYRING</span>
          <span className="text-epcot-muted">
            {hasToken ? 'Token stored securely' : 'Not configured'}
          </span>
        </div>

      <div className="flex items-center gap-2">
        <input
          type="password"
          value={tokenInput}
          autoFocus
          autoComplete="off"
          onChange={(event) => setTokenInput(event.target.value)}
          onKeyDown={(event) => {
            event.stopPropagation();
            if (event.key === 'Enter') {
              event.preventDefault();
              void handleSave();
            } else if (event.key === 'Escape') {
              event.preventDefault();
              onCancel();
            }
          }}
          placeholder="Paste Todoist API token (stored in GNOME Keyring)..."
          className="flex-1 min-w-0 px-3 py-1.5 rounded-lg bg-black/45 border border-white/15 text-[12.5px] text-white placeholder:text-epcot-muted/70 outline-none focus:border-rose-400/60"
        />

        <button
          type="button"
          disabled={busy || tokenInput.trim().length === 0}
          onClick={() => void handleSave()}
          className="px-3 py-1.5 rounded-lg text-[12px] font-medium bg-rose-500/20 border border-rose-400/40 text-rose-200 hover:bg-rose-500/30 disabled:opacity-40"
        >
          Save
        </button>

        {hasToken ? (
          <button
            type="button"
            disabled={busy}
            onClick={() => void handleDelete()}
            className="px-2.5 py-1.5 rounded-lg text-[12px] bg-white/[0.06] border border-white/15 text-epcot-muted hover:text-white disabled:opacity-40"
          >
            Remove
          </button>
        ) : null}

        <button
          type="button"
          onClick={onCancel}
          className="px-2.5 py-1.5 rounded-lg text-[12px] bg-white/[0.06] border border-white/15 text-epcot-muted hover:text-white"
        >
          Cancel
        </button>
      </div>

        {error ? <p className="text-[11.5px] text-rose-300">{error}</p> : null}
      </div>
    </div>
  );
}
