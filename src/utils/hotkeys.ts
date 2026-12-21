const MODIFIER_KEYS = new Set(['Control', 'Alt', 'Shift', 'Meta']);

interface ParsedChord {
  ctrl: boolean;
  alt: boolean;
  shift: boolean;
  meta: boolean;
  key: string;
}

function normalizeKeyToken(raw: string): string {
  const lower = raw.trim().toLowerCase();
  switch (lower) {
    case 'return':
    case 'enter':
    case '↵':
      return 'enter';
    case 'esc':
    case 'escape':
      return 'escape';
    case 'space':
    case ' ':
      return ' ';
    case 'backspace':
    case '⌫':
      return 'backspace';
    case 'delete':
    case 'del':
      return 'delete';
    case 'tab':
      return 'tab';
    default:
      return lower;
  }
}

function parseChord(binding: string): ParsedChord | null {
  const trimmed = binding.trim();
  if (!trimmed) return null;

  // Handle literal "+" key (e.g. "Ctrl++") gracefully
  const parts = trimmed.endsWith('++')
    ? [...trimmed.slice(0, -2).split('+').filter(Boolean), '+']
    : trimmed.split('+').filter(Boolean);

  if (parts.length === 0) return null;

  let ctrl = false;
  let alt = false;
  let shift = false;
  let meta = false;
  let key = '';

  for (let i = 0; i < parts.length; i += 1) {
    const part = parts[i] ?? '';
    const lower = part.trim().toLowerCase();
    const isLast = i === parts.length - 1;

    if (!isLast && (lower === 'ctrl' || lower === 'control')) {
      ctrl = true;
    } else if (!isLast && lower === 'alt') {
      alt = true;
    } else if (!isLast && lower === 'shift') {
      shift = true;
    } else if (!isLast && (lower === 'meta' || lower === 'super' || lower === 'cmd')) {
      meta = true;
    } else {
      key = normalizeKeyToken(part);
    }
  }

  if (!key) return null;
  return { ctrl, alt, shift, meta, key };
}

export function matchesHotkey(event: KeyboardEvent, binding: string): boolean {
  const parsed = parseChord(binding);
  if (!parsed) return false;

  if (
    event.ctrlKey !== parsed.ctrl ||
    event.altKey !== parsed.alt ||
    event.shiftKey !== parsed.shift ||
    event.metaKey !== parsed.meta
  ) {
    return false;
  }

  return normalizeKeyToken(event.key) === parsed.key;
}

/**
 * Converts a live KeyboardEvent into a canonical Communicore hotkey string
 * such as `"Ctrl+,"`, `"Alt+Enter"`, or `"Ctrl+Shift+C"`.
 * Returns `null` for bare modifier keys or reserved `Escape`.
 */
export function recordHotkeyFromEvent(event: KeyboardEvent): string | null {
  if (MODIFIER_KEYS.has(event.key) || event.key === 'Escape') {
    return null;
  }

  const parts: string[] = [];
  if (event.ctrlKey) parts.push('Ctrl');
  if (event.altKey) parts.push('Alt');
  if (event.shiftKey) parts.push('Shift');
  if (event.metaKey) parts.push('Super');

  let keyLabel = event.key;
  if (keyLabel === ' ') {
    keyLabel = 'Space';
  } else if (keyLabel.length === 1) {
    keyLabel = keyLabel.toUpperCase();
  }

  parts.push(keyLabel);
  return parts.join('+');
}

export function formatKeycapLabel(binding: string): string {
  return binding
    .replace(/\bEnter\b/gi, '↵')
    .replace(/\bBackspace\b/gi, '⌫');
}
