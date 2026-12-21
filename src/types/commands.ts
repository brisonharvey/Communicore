export type LauncherCategory =
  | 'app'
  | 'file'
  | 'math'
  | 'currency'
  | 'convert'
  | 'devtool'
  | 'bang'
  | 'emoji'
  | 'clipboard'
  | 'bookmark'
  | 'calendar'
  | 'note'
  | 'timer'
  | 'audio'
  | 'color'
  | 'system'
  | 'todoist'
  | 'spotify'
  | 'bitwarden'
  | 'flight'
  | 'disney'
  | 'weather'
  | 'dictionary'
  | 'settings'
  | 'ai';

export type LauncherActionType =
  | 'execute'
  | 'copy'
  | 'copy_sensitive'
  | 'open_path'
  | 'reveal_path'
  | 'open_in_terminal'
  | 'open_url'
  | 'pick_color'
  | 'take_screenshot'
  | 'open_settings'
  | 'ai_ask'
  | 'plugin';

export interface LauncherAction {
  type: LauncherActionType;
  payload: string;
}

export interface LauncherItem {
  id: string;
  category: LauncherCategory;
  title: string;
  subtitle?: string;
  icon?: string;
  score: number;
  requiresConfirm?: boolean;
  action: LauncherAction;
}

export interface SearchResponse {
  query: string;
  route: 'empty' | 'math' | 'prefix' | 'general';
  items: LauncherItem[];
  fileSearchActive: boolean;
  pluginSearchActive: boolean;
}

export interface ExecuteOutcome {
  message?: string;
  keepOpen: boolean;
  refreshQuery: boolean;
  missingSecret?: string;
}

export interface PlatformInfo {
  sessionType: string;
  desktop: string;
  socketPath: string;
}

export type GeminiStreamEvent =
  | { kind: 'start'; requestId: number; prompt: string; model: string }
  | { kind: 'chunk'; requestId: number; text: string }
  | { kind: 'action_executed'; requestId: number; title: string; message: string }
  | { kind: 'confirm_required'; requestId: number; item: LauncherItem }
  | {
      kind: 'plugin_intent';
      requestId: number;
      plugin: string;
      command: string;
      message: string;
    }
  | { kind: 'done'; requestId: number }
  | { kind: 'error'; requestId: number; message: string; missingKey: boolean };

export interface GeminiActionNotice {
  id: string;
  kind: 'system' | 'plugin';
  title: string;
  message: string;
}

export interface CommandAlias {
  id: string;
  alias: string;
  target: string;
  description?: string;
}

export interface WebBang {
  id: string;
  trigger: string;
  name: string;
  urlTemplate: string;
}

export interface AppHotkeys {
  openSettings: string;
  askGemini: string;
  copyResponse: string;
  secondaryAction: string;
  openInGhostty: string;
  totpAction: string;
  clearQuery: string;
  pinItem: string;
  deleteItem: string;
}

export interface PrefixConfig {
  gemini: string;
  todoistAdd: string;
  todoistToday: string;
  spotify: string;
  emoji: string;
  clipboard: string;
  bitwarden: string;
  flights: string;
  disney: string;
  notes: string;
  timers: string;
  audio: string;
  mic: string;
  weather: string;
  dictionary: string;
  bookmarks: string;
  calendar: string;
  settings: string;
}

export interface ClipboardPrefs {
  enabled: boolean;
  maxItems: number;
  ignoreSensitive: boolean;
}

export type WeatherUnit = 'fahrenheit' | 'celsius';

export type ThemePreset =
  | 'beacon_of_magic'
  | 'epcot82'
  | 'monorail'
  | 'tron_grid'
  | 'haunted_mansion';

export type MonorailStripe = 'coral' | 'lime' | 'teal' | 'gold' | 'blue';

export type FlightProvider = 'airlabs' | 'flightaware';

export interface AppConfig {
  aliases: CommandAlias[];
  webBangs: WebBang[];
  hotkeys: AppHotkeys;
  prefixes: PrefixConfig;
  clipboard: ClipboardPrefs;
  notesPath: string;
  notesTimestamped: boolean;
  weatherCity: string;
  weatherUnit: WeatherUnit;
  theme: ThemePreset;
  monorailStripe: MonorailStripe;
  showZeroQueryHome: boolean;
  calendarIcsPath: string;
  flightProvider: FlightProvider;
  geminiModel: string;
}

export interface SecretStatuses {
  gemini: boolean;
  todoist: boolean;
  airlabs: boolean;
  flightaware: boolean;
  calendarIcs: boolean;
}

export interface HomeTimerSummary {
  id: number;
  label: string;
  remainingSecs: number;
  formatted: string;
}

export interface HomeWeatherSummary {
  location: string;
  icon: string;
  temperature: number;
  tempUnit: string;
  condition: string;
}

export interface HomeStripData {
  topItems: LauncherItem[];
  activeTimer: HomeTimerSummary | null;
  weather: HomeWeatherSummary | null;
}

export interface FlightDetail {
  flightCode: string;
  airline: string;
  status: string;
  origin: string;
  destination: string;
  depTime: string;
  arrTime: string;
  depGate?: string;
  arrGate?: string;
  delayMinutes?: number;
  progressPercent?: number;
  flightawareUrl: string;
  liveSource: string;
  note?: string;
}

export interface DailyForecast {
  date: string;
  dayName: string;
  condition: string;
  icon: string;
  high: number;
  low: number;
  precipChance?: number;
}

export interface WeatherDetail {
  location: string;
  autoDetected: boolean;
  condition: string;
  icon: string;
  temperature: number;
  feelsLike: number;
  humidity: number;
  windSpeed: number;
  tempUnit: string;
  windUnit: string;
  days: DailyForecast[];
}

export interface DictionaryDefinition {
  definition: string;
  example?: string;
}

export interface DictionaryMeaning {
  partOfSpeech: string;
  definitions: DictionaryDefinition[];
  synonyms: string[];
}

export interface DictionaryDetail {
  word: string;
  phonetic?: string;
  meanings: DictionaryMeaning[];
  synonyms: string[];
}

export interface DisneyAttraction {
  name: string;
  parkName: string;
  status: string;
  waitMinutes?: number;
  singleRiderMinutes?: number;
  lightningLane?: string;
}

export interface DisneyShow {
  name: string;
  status: string;
  times: string[];
}

export interface DisneyParkDetail {
  parkCode: string;
  parkName: string;
  resort: string;
  localDate: string;
  regularHours: string;
  extraHours: string[];
  lightningLanePrices: string[];
  operatingCount: number;
  downCount: number;
  attractions: DisneyAttraction[];
  shows: DisneyShow[];
}

export const DEFAULT_APP_CONFIG: AppConfig = {
  aliases: [],
  webBangs: [
    { id: 'bang:g', trigger: 'g', name: 'Google Search', urlTemplate: 'https://www.google.com/search?q={query}' },
    { id: 'bang:yt', trigger: 'yt', name: 'YouTube', urlTemplate: 'https://www.youtube.com/results?search_query={query}' },
    { id: 'bang:gh', trigger: 'gh', name: 'GitHub', urlTemplate: 'https://github.com/search?q={query}' },
    { id: 'bang:w', trigger: 'w', name: 'Wikipedia', urlTemplate: 'https://en.wikipedia.org/w/index.php?search={query}' },
    { id: 'bang:maps', trigger: 'maps', name: 'Google Maps', urlTemplate: 'https://www.google.com/maps/search/{query}' },
    { id: 'bang:reddit', trigger: 'reddit', name: 'Reddit', urlTemplate: 'https://www.reddit.com/search/?q={query}' },
  ],
  hotkeys: {
    openSettings: 'Ctrl+,',
    askGemini: 'Tab',
    copyResponse: 'Ctrl+C',
    secondaryAction: 'Ctrl+Enter',
    openInGhostty: 'Alt+G',
    totpAction: 'Alt+Enter',
    clearQuery: 'Ctrl+L',
    pinItem: 'Ctrl+P',
    deleteItem: 'Ctrl+Backspace',
  },
  prefixes: {
    gemini: '?',
    todoistAdd: 't',
    todoistToday: 'td',
    spotify: 'sp',
    emoji: ':',
    clipboard: 'cb',
    bitwarden: 'bw',
    flights: 'fl',
    disney: 'wdw',
    notes: 'n',
    timers: 'tm',
    audio: 'audio',
    mic: 'mic',
    weather: 'wx',
    dictionary: 'def',
    bookmarks: 'bm',
    calendar: 'cal',
    settings: ',',
  },
  clipboard: {
    enabled: true,
    maxItems: 100,
    ignoreSensitive: true,
  },
  notesPath: '~/Notes/inbox.md',
  notesTimestamped: true,
  weatherCity: '',
  weatherUnit: 'fahrenheit',
  theme: 'beacon_of_magic',
  monorailStripe: 'coral',
  showZeroQueryHome: true,
  calendarIcsPath: '',
  flightProvider: 'airlabs',
  geminiModel: 'gemini-helium',
};
