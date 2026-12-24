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
  | 'contact'
  | 'spell'
  | 'terminal'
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

export interface ToolCheck {
  id: string;
  name: string;
  purpose: string;
  installed: boolean;
  resolvedPath?: string;
  aptPackage: string;
}

export interface DiagnosticEvent {
  timestamp: string;
  source: string;
  level: string;
  message: string;
}

export interface SystemHealthReport {
  desktop: string;
  sessionType: string;
  isGnome: boolean;
  hotkeyBound: boolean;
  hotkeyBinding?: string;
  detectedTerminal?: string;
  tools: ToolCheck[];
  installHint?: string;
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

export interface FallbackSearch {
  id: string;
  name: string;
  urlTemplate: string;
}

export interface FilePreviewData {
  path: string;
  name: string;
  isDir: boolean;
  sizeBytes: number;
  sizeLabel: string;
  modifiedLabel: string;
  permissions: string;
  kind: 'image' | 'text' | 'dir' | 'binary';
  imageDataUri?: string;
  textSnippet?: string;
  truncated?: boolean;
  entryCount?: number;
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
  fileActions: string;
  quickPreview: string;
  stageFile: string;
  mergeClipboard: string;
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
  contentSearch: string;
  spell: string;
  contacts: string;
  terminal: string;
  settings: string;
}

export interface ClipboardPrefs {
  enabled: boolean;
  maxItems: number;
  ignoreSensitive: boolean;
  retentionDays: number;
}

export type ContactsSource = 'auto' | 'evolution' | 'thunderbird' | 'custom';

export type WeatherUnit = 'fahrenheit' | 'celsius';

export type ThemePreset =
  | 'beacon_of_magic'
  | 'epcot82'
  | 'monorail'
  | 'tron_grid'
  | 'haunted_mansion';

export type MonorailStripe = 'coral' | 'lime' | 'teal' | 'gold' | 'blue';

export type FlightProvider = 'airlabs' | 'flightaware';

export type PreferredTerminal =
  | 'auto'
  | 'ghostty'
  | 'gnome_terminal'
  | 'kgx'
  | 'kitty'
  | 'alacritty'
  | 'wezterm'
  | 'x_terminal_emulator';

export interface EnabledPlugins {
  spotify: boolean;
  weather: boolean;
  dictionary: boolean;
  gemini: boolean;
  todoist: boolean;
  bitwarden: boolean;
  flights: boolean;
  disney: boolean;
}

export interface AppConfig {
  aliases: CommandAlias[];
  webBangs: WebBang[];
  fallbackSearches: FallbackSearch[];
  hotkeys: AppHotkeys;
  prefixes: PrefixConfig;
  clipboard: ClipboardPrefs;
  notesPath: string;
  notesTimestamped: boolean;
  weatherCity: string;
  weatherUnit: WeatherUnit;
  theme: ThemePreset;
  monorailStripe: MonorailStripe;
  timeOfDayAtmosphere: boolean;
  showZeroQueryHome: boolean;
  calendarIcsPath: string;
  contactsSource: ContactsSource;
  contactsCustomPath: string;
  flightProvider: FlightProvider;
  geminiModel: string;
  preferredTerminal: PreferredTerminal;
  enabledPlugins: EnabledPlugins;
  onboardingCompleted: boolean;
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

export interface HomeSpotifySummary {
  title: string;
  artist: string;
  playing: boolean;
}

export interface HomeCalendarSummary {
  title: string;
  timeLabel: string;
  joinUrl?: string;
}

export interface HomeStripData {
  topItems: LauncherItem[];
  activeTimer: HomeTimerSummary | null;
  weather: HomeWeatherSummary | null;
  spotify: HomeSpotifySummary | null;
  nextEvent: HomeCalendarSummary | null;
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
  fallbackSearches: [
    { id: 'fallback:google', name: 'Search Google', urlTemplate: 'https://www.google.com/search?q={query}' },
    { id: 'fallback:ddg', name: 'Search DuckDuckGo', urlTemplate: 'https://duckduckgo.com/?q={query}' },
    { id: 'fallback:wiki', name: 'Search Wikipedia', urlTemplate: 'https://en.wikipedia.org/w/index.php?search={query}' },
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
    fileActions: 'Ctrl+K',
    quickPreview: 'Alt+P',
    stageFile: 'Alt+B',
    mergeClipboard: 'Ctrl+M',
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
    contentSearch: 'in',
    spell: 'spell',
    contacts: 'ct',
    terminal: '>',
    settings: ',',
  },
  clipboard: {
    enabled: true,
    maxItems: 100,
    ignoreSensitive: true,
    retentionDays: 0,
  },
  notesPath: '~/Notes/inbox.md',
  notesTimestamped: true,
  weatherCity: '',
  weatherUnit: 'fahrenheit',
  theme: 'beacon_of_magic',
  monorailStripe: 'coral',
  timeOfDayAtmosphere: false,
  showZeroQueryHome: true,
  calendarIcsPath: '',
  contactsSource: 'auto',
  contactsCustomPath: '',
  flightProvider: 'airlabs',
  geminiModel: 'gemini-flash-latest',
  preferredTerminal: 'auto',
  enabledPlugins: {
    spotify: true,
    weather: true,
    dictionary: true,
    gemini: false,
    todoist: false,
    bitwarden: false,
    flights: false,
    disney: false,
  },
  onboardingCompleted: false,
};
