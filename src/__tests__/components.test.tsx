import { describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import '@testing-library/jest-dom/vitest';
import { afterEach } from 'vitest';
import { ConfirmDialog } from '../components/ConfirmDialog';
import { HelpPane } from '../components/HelpPane';
import { DEFAULT_APP_CONFIG, type LauncherItem } from '../types/commands';

afterEach(() => {
  cleanup();
});

describe('ConfirmDialog', () => {
  const destructiveItem: LauncherItem = {
    id: 'system:power:reboot',
    category: 'system',
    title: 'Reboot',
    subtitle: 'Restart the computer via systemctl reboot',
    score: 900,
    requiresConfirm: true,
    action: { type: 'execute', payload: 'system:power:reboot' },
  };

  it('renders title and triggers confirm / cancel callbacks', () => {
    const onConfirm = vi.fn();
    const onCancel = vi.fn();
    render(
      <ConfirmDialog item={destructiveItem} onConfirm={onConfirm} onCancel={onCancel} />,
    );

    expect(screen.getByRole('heading', { name: /Confirm Reboot/i })).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: /cancel/i }));
    expect(onCancel).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByRole('button', { name: 'Reboot' }));
    expect(onConfirm).toHaveBeenCalledTimes(1);
  });
});

describe('HelpPane', () => {
  it('hides disabled opt-in plugins and shows enabled ones', () => {
    const onClose = vi.fn();
    const onTry = vi.fn();
    render(
      <HelpPane config={DEFAULT_APP_CONFIG} onClose={onClose} onTryExample={onTry} />,
    );

    expect(screen.getByText(/COMMAND CHEATSHEET/i)).toBeInTheDocument();
    expect(screen.getByText(/Spotify \/ MPRIS/i)).toBeInTheDocument();
    expect(screen.queryByText(/Disney Parks wait times/i)).not.toBeInTheDocument();

    const input = screen.getByPlaceholderText(/Filter commands/i);
    fireEvent.change(input, { target: { value: 'spell' } });
    expect(screen.getByText(/Offline Aspell spell checker/i)).toBeInTheDocument();
    expect(screen.queryByText(/Spotify \/ MPRIS/i)).not.toBeInTheDocument();
  });
});
