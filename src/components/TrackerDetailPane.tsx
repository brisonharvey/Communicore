import type {
  DictionaryDetail,
  DisneyParkDetail,
  FlightDetail,
  WeatherDetail,
} from '../types/commands';
import { BreadcrumbBar } from './BreadcrumbBar';

export type TrackerPaneData =
  | { kind: 'loading'; title: string }
  | { kind: 'flight'; detail: FlightDetail }
  | { kind: 'disney'; detail: DisneyParkDetail }
  | { kind: 'weather'; detail: WeatherDetail }
  | { kind: 'dictionary'; detail: DictionaryDetail }
  | { kind: 'error'; title: string; message: string };

interface TrackerDetailPaneProps {
  data: TrackerPaneData;
  onOpenUrl: (url: string) => void;
  onCopyText: (text: string, label: string) => void;
  onLookupWord: (word: string) => void;
  onOpenSettings: () => void;
  onClose: () => void;
}

export function TrackerDetailPane({
  data,
  onOpenUrl,
  onCopyText,
  onLookupWord,
  onOpenSettings,
  onClose,
}: TrackerDetailPaneProps) {
  return (
    <section
      aria-label="Live tracker details"
      className="epcot-enter flex flex-col max-h-[440px]"
    >
      <div className="epcot-divider" />

      <BreadcrumbBar
        segments={[
          'Home',
          data.kind === 'weather'
            ? 'Weather'
            : data.kind === 'dictionary'
              ? 'Dictionary'
              : data.kind === 'disney'
                ? 'Disney Parks'
                : data.kind === 'flight'
                  ? 'Flights'
                  : 'Details',
          data.kind === 'loading' || data.kind === 'error'
            ? data.title
            : data.kind === 'disney'
              ? data.detail.parkName
              : data.kind === 'weather'
                ? data.detail.location
                : data.kind === 'dictionary'
                  ? data.detail.word
                  : data.detail.flightCode,
        ]}
        onBack={onClose}
      />
      <header className="px-3 pt-2.5 pb-2">
        <div className="epcot-section-bar px-3 py-1.5 flex items-center justify-between gap-2">
          <div className="flex items-center gap-2 min-w-0">
            <span
              className={`w-2 h-2 rounded-full shrink-0 ${
                data.kind === 'loading'
                  ? 'bg-epcot-pink animate-pulse'
                  : data.kind === 'error'
                    ? 'bg-epcot-rose'
                    : 'epcot-status-dot'
              }`}
            />
            <span className="epcot-title text-[10.5px] text-epcot-bright shrink-0">
              {data.kind === 'weather'
                ? 'WEATHER'
                : data.kind === 'dictionary'
                  ? 'DICTIONARY'
                  : data.kind === 'disney'
                    ? 'DISNEY PARKS'
                    : 'FLIGHT STATUS'}
            </span>
            <span className="text-[12px] text-epcot-muted truncate">
              {data.kind === 'loading'
                ? data.title
                : data.kind === 'error'
                  ? data.title
                  : data.kind === 'disney'
                    ? `${data.detail.parkName} · ${data.detail.regularHours}`
                    : data.kind === 'weather'
                      ? `${data.detail.location}${data.detail.autoDetected ? ' · Auto' : ''}`
                      : data.kind === 'dictionary'
                        ? `${data.detail.word}${data.detail.phonetic ? ` ${data.detail.phonetic}` : ''}`
                        : `${data.detail.flightCode} · ${data.detail.airline}`}
            </span>
          </div>

          <button
            type="button"
            onClick={onClose}
            className="px-2 py-0.5 rounded-md text-[11px] bg-slate-900/45 border border-epcot-ice/20 text-epcot-muted hover:text-white shrink-0"
          >
            Back
          </button>
        </div>
      </header>

      <div className="px-4 py-2.5 overflow-y-auto communicore-scroll space-y-3 text-[13px]">
        {data.kind === 'loading' ? (
          <div className="py-6 flex items-center justify-center gap-2.5 text-epcot-muted">
            <span className="w-4 h-4 rounded-full border-2 border-epcot-cyan/30 border-t-epcot-cyan animate-spin" />
            Fetching live telemetry…
          </div>
        ) : null}

        {data.kind === 'error' ? (
          <div className="px-3.5 py-3 rounded-xl border border-rose-400/35 bg-rose-500/10 text-rose-200 text-[12.5px]">
            {data.message}
          </div>
        ) : null}

        {data.kind === 'flight' ? (
          <>
            <div className="px-4 py-3.5 rounded-xl border border-epcot-ice/20 bg-slate-900/55 space-y-3">
              <div className="flex items-center justify-between gap-2">
                <div>
                  <div className="text-[15px] font-semibold text-white">
                    {data.detail.airline}{' '}
                    <span className="font-mono text-epcot-cyan">{data.detail.flightCode}</span>
                  </div>
                </div>
                <div className="flex items-center gap-1.5">
                  {data.detail.delayMinutes ? (
                    <span className="px-2 py-0.5 rounded-md text-[10.5px] font-semibold border border-amber-400/40 bg-amber-500/15 text-amber-200">
                      +{data.detail.delayMinutes}m delay
                    </span>
                  ) : null}
                  <span className="px-2 py-0.5 rounded-md text-[10.5px] font-semibold border border-epcot-cyan/40 bg-epcot-cyan/15 text-epcot-cyan">
                    {data.detail.status}
                  </span>
                </div>
              </div>

              <div className="grid grid-cols-[1fr_auto_1fr] items-center gap-4 pt-1">
                <div>
                  <div className="text-[26px] font-display font-bold tracking-wider text-white leading-none">
                    {data.detail.origin}
                  </div>
                  <div className="text-[11.5px] font-mono text-epcot-text/90 mt-1">
                    {data.detail.depTime}
                  </div>
                  {data.detail.depGate ? (
                    <div className="text-[11px] text-epcot-cyan mt-0.5">{data.detail.depGate}</div>
                  ) : null}
                </div>

                <div className="flex flex-col items-center gap-1 px-2 text-epcot-lavender">
                  <span className="text-[18px]" aria-hidden="true">
                    ✈
                  </span>
                  {data.detail.progressPercent !== null &&
                  data.detail.progressPercent !== undefined ? (
                    <span className="text-[10.5px] font-mono text-epcot-muted">
                      {data.detail.progressPercent}%
                    </span>
                  ) : null}
                </div>

                <div className="text-right">
                  <div className="text-[26px] font-display font-bold tracking-wider text-white leading-none">
                    {data.detail.destination}
                  </div>
                  <div className="text-[11.5px] font-mono text-epcot-text/90 mt-1">
                    {data.detail.arrTime}
                  </div>
                  {data.detail.arrGate ? (
                    <div className="text-[11px] text-epcot-pink mt-0.5">{data.detail.arrGate}</div>
                  ) : null}
                </div>
              </div>

              {data.detail.progressPercent !== null && data.detail.progressPercent !== undefined ? (
                <div className="w-full h-1.5 rounded-full bg-white/10 overflow-hidden">
                  <div
                    className="h-full rounded-full bg-gradient-to-r from-epcot-cyan via-epcot-violet to-epcot-pink"
                    style={{ width: `${data.detail.progressPercent}%` }}
                  />
                </div>
              ) : null}

              {data.detail.note ? (
                <p className="text-[11.5px] text-epcot-muted leading-relaxed">{data.detail.note}</p>
              ) : null}
            </div>

            <div className="pt-1 flex items-center justify-between gap-2">
              <button
                type="button"
                onClick={() => onOpenUrl(data.detail.flightawareUrl)}
                className="px-3 py-1.5 rounded-lg text-[12px] font-medium epcot-section-bar text-epcot-bright hover:border-epcot-cyan/55"
              >
                Open on FlightAware
              </button>
              {data.detail.liveSource.includes('Fallback') ? (
                <button
                  type="button"
                  onClick={onOpenSettings}
                  className="text-[11px] text-epcot-cyan hover:underline"
                >
                  Configure AirLabs / FlightAware Key →
                </button>
              ) : null}
            </div>
          </>
        ) : null}

        {data.kind === 'disney' ? (
          <>
            <div className="px-4 py-3 rounded-xl border border-epcot-ice/20 bg-slate-900/55 space-y-2.5">
              <div className="flex items-start justify-between gap-3">
                <div>
                  <div className="text-[15px] font-semibold text-white">
                    {data.detail.parkName}
                  </div>
                  <div className="text-[11.5px] text-epcot-muted">
                    {data.detail.resort} · {data.detail.localDate}
                  </div>
                </div>
                <div className="text-right">
                  <div className="text-[12.5px] font-mono text-epcot-cyan font-semibold">
                    {data.detail.regularHours}
                  </div>
                  <div className="text-[10.5px] text-epcot-muted">
                    <span className="text-epcot-emerald">{data.detail.operatingCount} open</span>
                    {data.detail.downCount > 0 ? (
                      <span className="text-rose-300"> · {data.detail.downCount} down</span>
                    ) : null}
                  </div>
                </div>
              </div>

              {data.detail.extraHours.length > 0 ? (
                <div className="flex flex-wrap gap-1.5">
                  {data.detail.extraHours.map((eh, idx) => (
                    <span
                      key={idx}
                      className="px-2 py-0.5 rounded-md text-[10.5px] bg-epcot-violet/15 border border-epcot-lavender/35 text-epcot-bright"
                    >
                      {eh}
                    </span>
                  ))}
                </div>
              ) : null}

              {data.detail.lightningLanePrices.length > 0 ? (
                <div className="flex flex-wrap gap-1.5 pt-0.5">
                  {data.detail.lightningLanePrices.map((p, idx) => (
                    <span
                      key={idx}
                      className="px-2 py-0.5 rounded-md text-[10.5px] font-mono bg-amber-500/12 border border-amber-400/30 text-amber-200"
                    >
                      ⚡ {p}
                    </span>
                  ))}
                </div>
              ) : null}
            </div>

            {data.detail.attractions.length > 0 ? (
              <div className="space-y-1">
                <div className="flex items-center justify-between px-1">
                  <span className="epcot-title text-[9.5px] text-epcot-cyan">
                    ATTRACTION WAIT TIMES
                  </span>
                  {data.detail.attractions.length > 18 ? (
                    <span className="text-[10px] font-mono text-epcot-muted">
                      Showing top 18 of {data.detail.attractions.length}
                    </span>
                  ) : null}
                </div>
                {data.detail.attractions.slice(0, 18).map((ride, idx) => {
                  const isDown = ride.status === 'Down';
                  const isClosed = ride.status === 'Closed' || ride.status === 'Refurbishment';
                  const waitTone = isDown
                    ? 'border-rose-400/40 bg-rose-500/15 text-rose-200'
                    : isClosed
                      ? 'border-white/15 bg-white/[0.05] text-epcot-muted'
                      : (ride.waitMinutes ?? 0) >= 60
                        ? 'border-epcot-pink/45 bg-epcot-pink/15 text-epcot-pink'
                        : (ride.waitMinutes ?? 0) >= 30
                          ? 'border-amber-400/40 bg-amber-500/15 text-amber-200'
                          : 'border-epcot-emerald/40 bg-emerald-500/12 text-epcot-emerald';
                  return (
                    <div
                      key={`${ride.name}-${idx}`}
                      className="px-3 py-1.5 rounded-xl border border-white/[0.08] bg-black/25 flex items-center justify-between gap-2 text-[12px]"
                    >
                      <div className="min-w-0">
                        <div className="text-epcot-bright font-medium truncate">{ride.name}</div>
                        {ride.lightningLane || ride.singleRiderMinutes !== undefined ? (
                          <div className="text-[10.5px] text-epcot-muted font-mono">
                            {[
                              ride.lightningLane,
                              ride.singleRiderMinutes !== undefined
                                ? `Single Rider ${ride.singleRiderMinutes}m`
                                : null,
                            ]
                              .filter(Boolean)
                              .join(' · ')}
                          </div>
                        ) : null}
                      </div>
                      <span
                        className={`px-2 py-0.5 rounded-md text-[11px] font-mono font-semibold border shrink-0 tabular-nums ${waitTone}`}
                      >
                        {isDown
                          ? 'DOWN'
                          : isClosed
                            ? ride.status
                            : ride.waitMinutes !== undefined && ride.waitMinutes !== null
                              ? `${ride.waitMinutes} min`
                              : 'Open'}
                      </span>
                    </div>
                  );
                })}
              </div>
            ) : null}

            {data.detail.shows.length > 0 ? (
              <div className="space-y-1">
                <div className="flex items-center justify-between px-1">
                  <span className="epcot-title text-[9.5px] text-epcot-pink">
                    TODAY&apos;S SHOWTIMES
                  </span>
                  {data.detail.shows.length > 8 ? (
                    <span className="text-[10px] font-mono text-epcot-muted">
                      Showing 8 of {data.detail.shows.length}
                    </span>
                  ) : null}
                </div>
                {data.detail.shows.slice(0, 8).map((show, idx) => (
                  <div
                    key={`${show.name}-${idx}`}
                    className="px-3 py-1.5 rounded-xl border border-white/[0.08] bg-black/25 flex items-center justify-between gap-2 text-[11.5px]"
                  >
                    <span className="text-epcot-bright font-medium truncate">{show.name}</span>
                    <span className="text-[10.5px] font-mono text-epcot-cyan shrink-0">
                      {show.times.slice(0, 4).join(' · ')}
                    </span>
                  </div>
                ))}
              </div>
            ) : null}
          </>
        ) : null}

        {data.kind === 'weather' ? (
          <>
            <div className="px-4 py-3.5 rounded-xl border border-epcot-ice/20 bg-slate-900/55 space-y-3">
              <div className="flex items-center justify-between gap-3">
                <div className="flex items-center gap-3">
                  <span className="text-[36px] leading-none" aria-hidden="true">
                    {data.detail.icon}
                  </span>
                  <div>
                    <div className="text-[28px] font-display font-bold text-white leading-none tabular-nums">
                      {data.detail.temperature}
                      {data.detail.tempUnit}
                    </div>
                    <div className="text-[12.5px] text-epcot-cyan font-medium mt-1">
                      {data.detail.condition}
                    </div>
                  </div>
                </div>
                <div className="text-right space-y-0.5 text-[11.5px] text-epcot-muted font-mono tabular-nums">
                  <div>
                    Feels like{' '}
                    <span className="text-epcot-bright">
                      {data.detail.feelsLike}
                      {data.detail.tempUnit}
                    </span>
                  </div>
                  <div>
                    Humidity <span className="text-epcot-bright">{data.detail.humidity}%</span>
                  </div>
                  <div>
                    Wind{' '}
                    <span className="text-epcot-bright">
                      {data.detail.windSpeed} {data.detail.windUnit}
                    </span>
                  </div>
                </div>
              </div>

              {data.detail.days.length > 0 ? (
                <div className="grid grid-cols-5 gap-1.5 pt-2 border-t border-white/10">
                  {data.detail.days.map((day) => (
                    <div
                      key={day.date}
                      className="px-2 py-2 rounded-lg bg-black/30 border border-white/[0.08] flex flex-col items-center gap-1 text-center"
                    >
                      <span className="text-[10.5px] font-semibold text-epcot-muted uppercase">
                        {day.dayName}
                      </span>
                      <span className="text-[18px] leading-none" aria-hidden="true">
                        {day.icon}
                      </span>
                      <span className="text-[11.5px] font-mono tabular-nums text-white">
                        {day.high}°{' '}
                        <span className="text-epcot-muted">{day.low}°</span>
                      </span>
                      {day.precipChance !== null && day.precipChance !== undefined ? (
                        <span className="text-[10px] font-mono text-sky-300">
                          {day.precipChance}%
                        </span>
                      ) : null}
                    </div>
                  ))}
                </div>
              ) : null}
            </div>

            <div className="pt-0.5 flex items-center justify-between text-[11px] text-epcot-muted">
              <span>
                {data.detail.autoDetected
                  ? 'Detected automatically from machine location'
                  : 'Custom city forecast'}
              </span>
              <button
                type="button"
                onClick={onOpenSettings}
                className="text-epcot-cyan hover:underline"
              >
                Unit & City Settings →
              </button>
            </div>
          </>
        ) : null}

        {data.kind === 'dictionary' ? (
          <>
            <div className="space-y-2.5">
              {data.detail.meanings.map((meaning, mIdx) => (
                <div
                  key={`${meaning.partOfSpeech}-${mIdx}`}
                  className="px-3.5 py-2.5 rounded-xl border border-epcot-ice/15 bg-slate-900/50 space-y-1.5"
                >
                  <span className="inline-block px-2 py-0.5 rounded-md text-[10px] font-semibold uppercase tracking-wider border border-epcot-lavender/35 bg-epcot-violet/15 text-epcot-lavender">
                    {meaning.partOfSpeech}
                  </span>
                  <ol className="space-y-1.5 list-decimal list-inside text-[12.5px] text-epcot-text">
                    {meaning.definitions.map((def, dIdx) => (
                      <li key={dIdx} className="leading-relaxed">
                        <button
                          type="button"
                          onClick={() =>
                            onCopyText(
                              `${data.detail.word} (${meaning.partOfSpeech}): ${def.definition}`,
                              'Copied definition'
                            )
                          }
                          title="Click to copy definition"
                          className="text-left hover:text-white transition-colors"
                        >
                          {def.definition}
                        </button>
                        {def.example ? (
                          <div className="pl-4 mt-0.5 text-[11.5px] italic text-epcot-muted">
                            “{def.example}”
                          </div>
                        ) : null}
                      </li>
                    ))}
                  </ol>
                </div>
              ))}

              {data.detail.synonyms.length > 0 ? (
                <div className="px-3.5 py-2.5 rounded-xl border border-white/10 bg-black/25 space-y-1.5">
                  <div className="epcot-title text-[9.5px] text-epcot-cyan">SYNONYMS</div>
                  <div className="flex flex-wrap gap-1.5">
                    {data.detail.synonyms.map((syn) => (
                      <button
                        key={syn}
                        type="button"
                        onClick={() => onLookupWord(syn)}
                        className="px-2 py-0.5 rounded-md text-[11.5px] bg-epcot-cyan/12 border border-epcot-cyan/30 text-epcot-bright hover:bg-epcot-cyan/25 transition-colors"
                      >
                        {syn}
                      </button>
                    ))}
                  </div>
                </div>
              ) : null}
            </div>
          </>
        ) : null}
      </div>

      <footer className="epcot-footer h-[34px] shrink-0 border-t border-epcot-ice/15 px-4 flex items-center justify-between text-[11px] text-epcot-muted">
        <span className="flex items-center gap-2">
          <span className="epcot-status-dot w-2 h-2 rounded-full shrink-0" aria-hidden="true" />
          {data.kind === 'flight'
            ? data.detail.liveSource
            : data.kind === 'disney'
              ? 'Powered by ThemeParks.wiki (Live · Zero Key)'
              : data.kind === 'weather'
                ? 'Open-Meteo (Free · Zero Key)'
                : data.kind === 'dictionary'
                  ? 'Free Dictionary API (Click definition to copy)'
                  : 'Communicore Utility'}
        </span>
        <span className="flex items-center gap-1">
          <kbd className="keycap px-1 py-0.5 rounded font-mono text-[10px] text-epcot-text/90">
            Esc
          </kbd>
          Back
        </span>
      </footer>
    </section>
  );
}
