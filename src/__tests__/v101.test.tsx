import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import '@testing-library/jest-dom/vitest';
import { BreadcrumbBar } from '../components/BreadcrumbBar';
import { detectPavilionRing } from '../components/SearchBar';
import { ZeroQueryHome } from '../components/ZeroQueryHome';
import { getTimeOfDayPhase } from '../utils/atmosphere';
import { DEFAULT_APP_CONFIG, type HomeStripData } from '../types/commands';

afterEach(() => {
  cleanup();
});

describe('v1.0.1 wayfinding & atmosphere', () => {
  it('maps pavilion prefixes to distinct SearchBar accent rings', () => {
    expect(detectPavilionRing('sp next', DEFAULT_APP_CONFIG.prefixes)).toContain('emerald');
    expect(detectPavilionRing('wx Orlando', DEFAULT_APP_CONFIG.prefixes)).toContain('sky');
    expect(detectPavilionRing('td', DEFAULT_APP_CONFIG.prefixes)).toContain('epcot-pink');
    expect(detectPavilionRing('fl DL123', DEFAULT_APP_CONFIG.prefixes)).toContain('epcot-cyan');
    expect(detectPavilionRing('wdw epcot', DEFAULT_APP_CONFIG.prefixes)).toContain('amber');
    expect(detectPavilionRing('? hello', DEFAULT_APP_CONFIG.prefixes)).toContain('epcot-violet');
    expect(detectPavilionRing('firefox', DEFAULT_APP_CONFIG.prefixes)).toBe('');
  });

  it('computes daylight vs evening atmosphere phase deterministically', () => {
    expect(getTimeOfDayPhase(new Date(2026, 5, 1, 10, 0))).toBe('daylight');
    expect(getTimeOfDayPhase(new Date(2026, 5, 1, 21, 30))).toBe('evening');
    expect(getTimeOfDayPhase(new Date(2026, 5, 1, 5, 0))).toBe('evening');
  });

  it('renders BreadcrumbBar segments and invokes onBack', () => {
    const onBack = vi.fn();
    render(<BreadcrumbBar segments={['Home', 'Files', 'Actions · notes.md']} onBack={onBack} />);
    expect(screen.getByText('Home')).toBeInTheDocument();
    expect(screen.getByText('Actions · notes.md')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: /back to results/i }));
    expect(onBack).toHaveBeenCalledTimes(1);
  });

  it('renders 4-tile ZeroQueryHome and degrades gracefully when sources are offline', () => {
    const data: HomeStripData = {
      topItems: [
        {
          id: 'app:ghostty',
          category: 'app',
          title: 'Ghostty',
          score: 900,
          action: { type: 'execute', payload: 'app:ghostty' },
        },
      ],
      activeTimer: null,
      weather: { location: 'Orlando', icon: '☀️', temperature: 78, tempUnit: '°F', condition: 'Clear' },
      spotify: null,
      nextEvent: null,
    };

    render(
      <ZeroQueryHome
        data={data}
        onExecuteItem={vi.fn()}
        onOpenWeather={vi.fn()}
        onOpenTimers={vi.fn()}
      />,
    );

    expect(screen.getByText('QUICK LAUNCH')).toBeInTheDocument();
    expect(screen.getByText('Orlando')).toBeInTheDocument();
    expect(screen.getByText(/Spotify idle/i)).toBeInTheDocument();
    expect(screen.getByText(/No upcoming events/i)).toBeInTheDocument();
  });
});
