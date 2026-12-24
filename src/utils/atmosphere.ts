export type AtmospherePhase = 'daylight' | 'evening';

/**
 * Deterministically maps a local timestamp to daytime cool glass (06:30–18:30)
 * or evening indigo/warm gold illumination.
 */
export function getTimeOfDayPhase(now: Date = new Date()): AtmospherePhase {
  const minutes = now.getHours() * 60 + now.getMinutes();
  return minutes >= 6 * 60 + 30 && minutes < 18 * 60 + 30 ? 'daylight' : 'evening';
}
