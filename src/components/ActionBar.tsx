import { DEFAULT_APP_CONFIG, type AppHotkeys, type LauncherItem } from '../types/commands';
import { formatKeycapLabel } from '../utils/hotkeys';

interface ActionBarProps {
  selectedItem: LauncherItem | null;
  statusMessage: string | null;
  totalResults: number;
  hotkeys?: AppHotkeys;
  geminiEnabled?: boolean;
  onOpenInGhostty?: () => void;
}

function primaryActionLabel(item: LauncherItem | null): string {
  if (!item) return 'Run';
  if (item.requiresConfirm) return 'Confirm…';
  switch (item.action.type) {
    case 'copy':
    case 'copy_sensitive':
      return 'Copy';
    case 'open_path':
      return 'Open';
    case 'open_url':
      return 'Open';
    case 'open_in_terminal':
      return 'Terminal';
    case 'pick_color':
      return 'Pick';
    case 'take_screenshot':
      return 'Capture';
    case 'open_settings':
      return 'Open';
    case 'execute':
      return item.category === 'system' ? 'Apply' : 'Launch';
    case 'ai_ask':
      return 'Ask Gemini';
    case 'plugin':
      return 'Run';
    case 'reveal_path':
      return 'Reveal';
  }
}

export function ActionBar({
  selectedItem,
  statusMessage,
  totalResults,
  hotkeys = DEFAULT_APP_CONFIG.hotkeys,
  geminiEnabled = true,
  onOpenInGhostty,
}: ActionBarProps) {
  const canRevealFile =
    selectedItem?.category === 'file' && selectedItem.action.type === 'open_path';
  const isCurrency = selectedItem?.category === 'currency';
  const isBitwardenEntry =
    selectedItem?.category === 'bitwarden' &&
    selectedItem.action.payload.startsWith('bitwarden:password:');
  const isTrackerEntry =
    selectedItem?.category === 'flight' &&
    selectedItem.action.payload.startsWith('flights:track:');
  const isClipboardEntry =
    selectedItem?.category === 'clipboard' && selectedItem.id !== 'clipboard:clear';
  const isTextClipboardEntry =
    isClipboardEntry && !selectedItem?.action.payload.startsWith('data:image/');

  return (
    <footer className="epcot-footer h-[36px] shrink-0 border-t border-epcot-ice/15 px-4 flex items-center justify-between text-[11px] text-epcot-muted tabular-nums">
      <div className="flex items-center gap-2.5 min-w-0 truncate">
        <span className="epcot-status-dot w-2 h-2 rounded-full shrink-0" aria-hidden="true" />
        {statusMessage ? (
          <span className="text-epcot-cyan font-medium truncate">{statusMessage}</span>
        ) : (
          <>
            <span className="flex items-center gap-1.5">
              <kbd className="keycap px-1 py-0.5 rounded font-mono text-[10px] text-epcot-text/90">
                ↑↓
              </kbd>
              Navigate
            </span>
            <span className="text-epcot-muted/75">
              {totalResults} result{totalResults === 1 ? '' : 's'}
            </span>
          </>
        )}
      </div>

      <div className="flex items-center gap-3 shrink-0">
        {canRevealFile ? (
          <>
            {onOpenInGhostty ? (
              <button
                type="button"
                onClick={onOpenInGhostty}
                title="Open folder (or file's parent directory) in preferred terminal"
                className="flex items-center gap-1 px-1.5 py-0.5 rounded-md bg-epcot-cyan/12 border border-epcot-cyan/35 text-epcot-cyan hover:bg-epcot-cyan/22 transition-colors"
              >
                <kbd className="keycap px-1 py-0 rounded font-mono text-[9.5px] text-epcot-bright">
                  {formatKeycapLabel(hotkeys.openInGhostty)}
                </kbd>
                <span>Terminal</span>
              </button>
            ) : null}
            <span className="flex items-center gap-1">
              <kbd className="keycap px-1.5 py-0.5 rounded font-mono text-[10px]">
                {formatKeycapLabel(hotkeys.fileActions)}
              </kbd>
              Actions
            </span>
            <span className="flex items-center gap-1">
              <kbd className="keycap px-1.5 py-0.5 rounded font-mono text-[10px]">
                {formatKeycapLabel(hotkeys.quickPreview)}
              </kbd>
              Preview
            </span>
          </>
        ) : null}

        {isCurrency ? (
          <span className="flex items-center gap-1">
            <kbd className="keycap px-1.5 py-0.5 rounded font-mono text-[10px]">
              {formatKeycapLabel(hotkeys.secondaryAction)}
            </kbd>
            Number
          </span>
        ) : null}

        {isBitwardenEntry ? (
          <>
            <span className="flex items-center gap-1">
              <kbd className="keycap px-1.5 py-0.5 rounded font-mono text-[10px]">
                {formatKeycapLabel(hotkeys.secondaryAction)}
              </kbd>
              User
            </span>
            <span className="flex items-center gap-1">
              <kbd className="keycap px-1.5 py-0.5 rounded font-mono text-[10px]">
                {formatKeycapLabel(hotkeys.totpAction)}
              </kbd>
              2FA
            </span>
          </>
        ) : null}

        {isTrackerEntry ? (
          <span className="flex items-center gap-1">
            <kbd className="keycap px-1.5 py-0.5 rounded font-mono text-[10px]">
              {formatKeycapLabel(hotkeys.secondaryAction)}
            </kbd>
            Web
          </span>
        ) : null}

        {isClipboardEntry ? (
          <>
            <span className="flex items-center gap-1">
              <kbd className="keycap px-1.5 py-0.5 rounded font-mono text-[10px]">
                {formatKeycapLabel(hotkeys.pinItem)}
              </kbd>
              Pin
            </span>
            {isTextClipboardEntry ? (
              <>
                <span className="flex items-center gap-1">
                  <kbd className="keycap px-1.5 py-0.5 rounded font-mono text-[10px]">
                    Shift+↵
                  </kbd>
                  Plain
                </span>
                <span className="flex items-center gap-1">
                  <kbd className="keycap px-1.5 py-0.5 rounded font-mono text-[10px]">
                    {formatKeycapLabel(hotkeys.mergeClipboard)}
                  </kbd>
                  Merge
                </span>
              </>
            ) : null}
            <span className="flex items-center gap-1">
              <kbd className="keycap px-1.5 py-0.5 rounded font-mono text-[10px]">
                {formatKeycapLabel(hotkeys.deleteItem)}
              </kbd>
              Del
            </span>
          </>
        ) : null}

        {geminiEnabled ? (
          <span className="flex items-center gap-1">
            <kbd className="keycap px-1.5 py-0.5 rounded font-mono text-[10px]">
              {formatKeycapLabel(hotkeys.askGemini)}
            </kbd>
            Gemini
          </span>
        ) : null}

        <span className="flex items-center gap-1 text-epcot-text/90 font-medium">
          <kbd className="keycap px-1.5 py-0.5 rounded font-mono text-[10px]">↵</kbd>
          {primaryActionLabel(selectedItem)}
        </span>
      </div>
    </footer>
  );
}
