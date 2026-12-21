import { useEffect, useState } from 'react';
import type { LauncherItem } from '../types/commands';

interface ConfirmDialogProps {
  item: LauncherItem;
  onConfirm: () => void;
  onCancel: () => void;
}

export function ConfirmDialog({ item, onConfirm, onCancel }: ConfirmDialogProps) {
  // Default focus to "cancel" so accidental double-Enter cannot trigger destructive power actions.
  const [focusedButton, setFocusedButton] = useState<'cancel' | 'confirm'>('cancel');

  useEffect(() => {
    setFocusedButton('cancel');
  }, [item.id]);

  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        event.stopPropagation();
        onCancel();
        return;
      }

      if (event.key === 'ArrowLeft') {
        event.preventDefault();
        event.stopPropagation();
        setFocusedButton('cancel');
        return;
      }

      if (event.key === 'ArrowRight') {
        event.preventDefault();
        event.stopPropagation();
        setFocusedButton('confirm');
        return;
      }

      if (event.key === 'Tab') {
        event.preventDefault();
        event.stopPropagation();
        setFocusedButton((prev) => (prev === 'cancel' ? 'confirm' : 'cancel'));
        return;
      }

      if (event.key === 'Enter') {
        event.preventDefault();
        event.stopPropagation();
        if (focusedButton === 'confirm') {
          onConfirm();
        } else {
          onCancel();
        }
      }
    };

    window.addEventListener('keydown', handleKeyDown, true);
    return () => {
      window.removeEventListener('keydown', handleKeyDown, true);
    };
  }, [focusedButton, onCancel, onConfirm]);

  return (
    <div
      role="alertdialog"
      aria-modal="true"
      aria-labelledby="confirm-dialog-title"
      aria-describedby="confirm-dialog-desc"
      className="epcot-enter flex flex-col"
    >
      <div className="epcot-divider" />
      <div className="px-5 py-5 flex flex-col gap-4">
      <div className="flex items-start gap-3.5">
        <div
          className="w-9 h-9 shrink-0 rounded-xl bg-rose-500/15 border border-rose-400/35 flex items-center justify-center text-rose-300"
          aria-hidden="true"
        >
          <svg
            viewBox="0 0 24 24"
            className="w-5 h-5"
            fill="none"
            stroke="currentColor"
            strokeWidth="2"
            strokeLinecap="round"
            strokeLinejoin="round"
          >
            <path d="M10.3 3.9L1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0z" />
            <path d="M12 9v4M12 17h.01" />
          </svg>
        </div>

        <div className="min-w-0 flex-1">
          <h2 id="confirm-dialog-title" className="text-[15px] font-semibold text-white">
            Confirm {item.title}?
          </h2>
          <p id="confirm-dialog-desc" className="text-[12.5px] text-epcot-muted mt-1 leading-relaxed">
            {item.subtitle ?? 'This action will affect your current desktop session.'} Any unsaved
            work may be lost.
          </p>
        </div>
      </div>

      <div className="flex items-center justify-between pt-1">
        <span className="text-[11px] text-epcot-muted flex items-center gap-2">
          <span className="flex items-center gap-1">
            <kbd className="keycap px-1 py-0.5 rounded font-mono text-[10px]">←→</kbd>
            Choose
          </span>
          <span className="flex items-center gap-1">
            <kbd className="keycap px-1 py-0.5 rounded font-mono text-[10px]">Esc</kbd>
            Cancel
          </span>
        </span>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onMouseEnter={() => setFocusedButton('cancel')}
            onClick={onCancel}
            className={`px-3.5 py-1.5 rounded-lg text-[12.5px] font-medium border transition-colors ${
              focusedButton === 'cancel'
                ? 'bg-white/15 border-white/30 text-white ring-1 ring-epcot-cyan/60'
                : 'bg-white/[0.05] border-white/10 text-epcot-muted hover:text-white'
            }`}
          >
            Cancel
          </button>

          <button
            type="button"
            onMouseEnter={() => setFocusedButton('confirm')}
            onClick={onConfirm}
            className={`px-3.5 py-1.5 rounded-lg text-[12.5px] font-semibold border transition-colors ${
              focusedButton === 'confirm'
                ? 'bg-rose-500/90 border-rose-300/60 text-white ring-1 ring-rose-300/80 shadow-[0_0_16px_rgba(244,63,94,0.35)]'
                : 'bg-rose-500/20 border-rose-400/35 text-rose-200 hover:bg-rose-500/35'
            }`}
          >
            {item.title}
          </button>
        </div>
      </div>
      </div>
    </div>
  );
}
