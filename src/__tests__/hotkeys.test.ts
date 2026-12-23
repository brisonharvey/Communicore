import { describe, expect, it } from 'vitest';
import { formatKeycapLabel, matchesHotkey } from '../utils/hotkeys';

describe('hotkeys utilities', () => {
  it('matches modifier + key chords case-insensitively', () => {
    const evt = new KeyboardEvent('keydown', { key: 'k', ctrlKey: true });
    expect(matchesHotkey(evt, 'Ctrl+K')).toBe(true);
    expect(matchesHotkey(evt, 'Alt+K')).toBe(false);
  });

  it('matches special keys like Tab and Enter with modifiers', () => {
    const tabEvt = new KeyboardEvent('keydown', { key: 'Tab' });
    expect(matchesHotkey(tabEvt, 'Tab')).toBe(true);

    const ctrlEnter = new KeyboardEvent('keydown', { key: 'Enter', ctrlKey: true });
    expect(matchesHotkey(ctrlEnter, 'Ctrl+Enter')).toBe(true);
    expect(matchesHotkey(ctrlEnter, 'Enter')).toBe(false);
  });

  it('formats keycap labels concisely', () => {
    expect(formatKeycapLabel('Ctrl+Enter')).toContain('↵');
    expect(formatKeycapLabel('Alt+P')).toBe('Alt+P');
  });
});
