import { useEffect, useState } from 'react';
import type { HomeStripData, LauncherItem } from '../types/commands';

interface ZeroQueryHomeProps {
  data: HomeStripData | null;
  onExecuteItem: (item: LauncherItem) => void;
  onOpenWeather: () => void;
  onOpenTimers: () => void;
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

  if (!hasTop && !hasTimer && !hasWeather) return null;

  return (
    <section aria-label="Quick Home Strip" className="epcot-enter">
      <div className="epcot-divider" />
      <div className="px-3.5 py-2 flex items-center justify-between gap-2.5">
        <div className="flex items-center gap-1.5 min-w-0 overflow-hidden">
          {data.topItems.map((item, idx) => (
            <button
              key={item.id}
              type="button"
              onClick={() => onExecuteItem(item)}
              title={`${item.title} (Alt+${idx + 1})`}
              className="group px-2.5 py-1 rounded-lg bg-slate-900/45 border border-epcot-ice/15 hover:border-epcot-cyan/45 hover:bg-white/[0.08] transition-colors flex items-center gap-1.5 max-w-[132px] shrink-0"
            >
              <span className="text-[9.5px] font-mono text-epcot-muted group-hover:text-epcot-cyan shrink-0">
                {idx + 1}
              </span>
              {item.icon?.startsWith('data:image/') ? (
                <img
                  src={item.icon}
                  alt=""
                  draggable={false}
                  className="w-3.5 h-3.5 object-contain rounded-[3px] shrink-0"
                />
              ) : null}
              <span className="text-[11.5px] font-medium text-epcot-text group-hover:text-white truncate">
                {item.title}
              </span>
            </button>
          ))}
        </div>

        <div className="flex items-center gap-1.5 shrink-0">
          {hasTimer && data.activeTimer ? (
            <button
              type="button"
              onClick={onOpenTimers}
              title={`Active timer: ${data.activeTimer.label}`}
              className="px-2 py-1 rounded-lg bg-epcot-pink/15 border border-epcot-pink/40 text-epcot-pink hover:bg-epcot-pink/25 transition-colors flex items-center gap-1.5 text-[11px] font-mono tabular-nums"
            >
              <span className="w-1.5 h-1.5 rounded-full bg-epcot-pink animate-pulse" />
              <span>{formatCountdown(remaining)}</span>
            </button>
          ) : null}

          {hasWeather && data.weather ? (
            <button
              type="button"
              onClick={onOpenWeather}
              title={`${data.weather.location} — ${data.weather.condition}`}
              className="px-2 py-1 rounded-lg bg-slate-900/45 border border-epcot-ice/20 text-epcot-bright hover:border-epcot-cyan/50 transition-colors flex items-center gap-1 text-[11.5px] font-mono tabular-nums"
            >
              <span aria-hidden="true">{data.weather.icon}</span>
              <span>
                {data.weather.temperature}
                {data.weather.tempUnit}
              </span>
            </button>
          ) : null}
        </div>
      </div>
    </section>
  );
}
