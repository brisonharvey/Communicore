import { useEffect, useState } from 'react';
import type { HomeStripData, LauncherItem } from '../types/commands';

interface ZeroQueryHomeProps {
  data: HomeStripData | null;
  onExecuteItem: (item: LauncherItem) => void;
  onOpenWeather: () => void;
  onOpenTimers: () => void;
  onOpenSpotify?: () => void;
  onOpenCalendar?: () => void;
}

function formatCountdown(totalSecs: number): string {
  const clamped = Math.max(0, totalSecs);
  const h = Math.floor(clamped / 3600);
  const m = Math.floor((clamped % 3600) / 60);
  const s = clamped % 60;
  const pad = (n: number) => String(n).padStart(2, '0');
  return h > 0 ? `${pad(h)}:${pad(m)}:${pad(s)}` : `${pad(m)}:${pad(s)}`;
}

export function ZeroQueryHome({
  data,
  onExecuteItem,
  onOpenWeather,
  onOpenTimers,
  onOpenSpotify,
  onOpenCalendar,
}: ZeroQueryHomeProps) {
  const [timerOffset, setTimerOffset] = useState(0);

  useEffect(() => {
    setTimerOffset(0);
    if (!data?.activeTimer) return;
    const id = window.setInterval(() => {
      setTimerOffset((n) => n + 1);
    }, 1000);
    return () => window.clearInterval(id);
  }, [data?.activeTimer?.id, data?.activeTimer?.remainingSecs]);

  if (!data) return null;
  const hasTop = data.topItems.length > 0;
  const remaining = data.activeTimer
    ? Math.max(0, data.activeTimer.remainingSecs - timerOffset)
    : 0;
  const hasTimer = Boolean(data.activeTimer && remaining > 0);
  const hasWeather = Boolean(data.weather);
  const hasSpotify = Boolean(data.spotify);
  const hasEvent = Boolean(data.nextEvent);

  if (!hasTop && !hasTimer && !hasWeather && !hasSpotify && !hasEvent) return null;

  return (
    <section aria-label="Communicore Hub Tiles" className="epcot-enter">
      <div className="epcot-divider" />
      <div className="p-3.5 grid grid-cols-2 gap-2.5">
        {/* Tile 1: Recent / Frequent Apps & Files */}
        <div className="rounded-xl border border-epcot-ice/15 bg-slate-900/45 p-2.5 flex flex-col gap-2 min-w-0">
          <div className="flex items-center justify-between gap-2">
            <span className="epcot-title text-[9.5px] tracking-[0.18em] text-epcot-cyan">
              QUICK LAUNCH
            </span>
            {hasTimer && data.activeTimer ? (
              <button
                type="button"
                onClick={onOpenTimers}
                title={`Active timer: ${data.activeTimer.label}`}
                className="px-1.5 py-0.5 rounded-md bg-epcot-pink/15 border border-epcot-pink/40 text-epcot-pink hover:bg-epcot-pink/25 transition-colors flex items-center gap-1 text-[10px] font-mono tabular-nums"
              >
                <span className="w-1.5 h-1.5 rounded-full bg-epcot-pink animate-pulse" />
                <span>{formatCountdown(remaining)}</span>
              </button>
            ) : (
              <span className="text-[9.5px] font-mono text-epcot-muted/75">Alt+1–4</span>
            )}
          </div>
          <div className="grid grid-cols-2 gap-1.5">
            {data.topItems.slice(0, 4).map((item, idx) => (
              <button
                key={item.id}
                type="button"
                onClick={() => onExecuteItem(item)}
                title={`${item.title} (Alt+${idx + 1})`}
                className="group px-2 py-1.5 rounded-lg bg-white/[0.04] border border-epcot-ice/10 hover:border-epcot-cyan/45 hover:bg-white/[0.09] transition-colors flex items-center gap-1.5 min-w-0"
              >
                {item.icon?.startsWith('data:image/') ? (
                  <img
                    src={item.icon}
                    alt=""
                    draggable={false}
                    className="w-3.5 h-3.5 object-contain rounded-[3px] shrink-0"
                  />
                ) : (
                  <span className="text-[9.5px] font-mono text-epcot-muted group-hover:text-epcot-cyan shrink-0">
                    {idx + 1}
                  </span>
                )}
                <span className="text-[11px] font-medium text-epcot-text group-hover:text-white truncate">
                  {item.title}
                </span>
              </button>
            ))}
          </div>
        </div>

        {/* Tile 2: Weather */}
        <button
          type="button"
          onClick={onOpenWeather}
          className="text-left rounded-xl border border-epcot-ice/15 bg-slate-900/45 hover:border-sky-400/45 hover:bg-white/[0.06] transition-colors p-2.5 flex flex-col justify-between min-w-0"
        >
          <div className="flex items-center justify-between gap-2">
            <span className="epcot-title text-[9.5px] tracking-[0.18em] text-sky-300">
              WEATHER
            </span>
            <span className="text-[10px] font-mono text-epcot-muted">wx</span>
          </div>
          {hasWeather && data.weather ? (
            <div className="mt-1.5 flex items-baseline justify-between gap-2">
              <div className="min-w-0">
                <div className="text-[13px] font-semibold text-epcot-bright truncate">
                  {data.weather.location}
                </div>
                <div className="text-[11px] text-epcot-muted truncate">
                  {data.weather.condition}
                </div>
              </div>
              <div className="shrink-0 flex items-center gap-1 text-[16px] font-mono font-semibold text-white tabular-nums">
                <span aria-hidden="true">{data.weather.icon}</span>
                <span>
                  {data.weather.temperature}
                  {data.weather.tempUnit}
                </span>
              </div>
            </div>
          ) : (
            <div className="mt-1.5 text-[11px] text-epcot-muted">
              Click or type <code className="font-mono text-epcot-text">wx</code> for local forecast
            </div>
          )}
        </button>

        {/* Tile 3: Spotify / MPRIS Now Playing */}
        <button
          type="button"
          onClick={() => onOpenSpotify?.()}
          className="text-left rounded-xl border border-epcot-ice/15 bg-slate-900/45 hover:border-emerald-400/45 hover:bg-white/[0.06] transition-colors p-2.5 flex flex-col justify-between min-w-0"
        >
          <div className="flex items-center justify-between gap-2">
            <span className="epcot-title text-[9.5px] tracking-[0.18em] text-emerald-300">
              NOW PLAYING
            </span>
            <span className="text-[10px] font-mono text-epcot-muted">
              {hasSpotify && data.spotify ? (data.spotify.playing ? '● Playing' : '❚❚ Paused') : 'sp'}
            </span>
          </div>
          {hasSpotify && data.spotify ? (
            <div className="mt-1.5 min-w-0">
              <div className="text-[12.5px] font-medium text-epcot-bright truncate">
                {data.spotify.title}
              </div>
              <div className="text-[11px] text-epcot-muted truncate">{data.spotify.artist}</div>
            </div>
          ) : (
            <div className="mt-1.5 text-[11px] text-epcot-muted">
              Spotify idle · click or type <code className="font-mono text-epcot-text">sp</code> to launch
            </div>
          )}
        </button>

        {/* Tile 4: Next ICS Calendar Event */}
        <button
          type="button"
          onClick={() => onOpenCalendar?.()}
          className="text-left rounded-xl border border-epcot-ice/15 bg-slate-900/45 hover:border-epcot-violet/50 hover:bg-white/[0.06] transition-colors p-2.5 flex flex-col justify-between min-w-0"
        >
          <div className="flex items-center justify-between gap-2">
            <span className="epcot-title text-[9.5px] tracking-[0.18em] text-epcot-lavender">
              UP NEXT
            </span>
            <span className="text-[10px] font-mono text-epcot-muted">
              {hasEvent && data.nextEvent ? data.nextEvent.timeLabel : 'cal'}
            </span>
          </div>
          {hasEvent && data.nextEvent ? (
            <div className="mt-1.5 min-w-0">
              <div className="text-[12.5px] font-medium text-epcot-bright truncate">
                {data.nextEvent.title}
              </div>
              <div className="text-[11px] text-epcot-muted truncate">
                {data.nextEvent.joinUrl ? 'Has meeting join link' : 'Upcoming calendar event'}
              </div>
            </div>
          ) : (
            <div className="mt-1.5 text-[11px] text-epcot-muted">
              No upcoming events · type <code className="font-mono text-epcot-text">cal</code> to check
            </div>
          )}
        </button>
      </div>
    </section>
  );
}
