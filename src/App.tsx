import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { LogicalSize } from '@tauri-apps/api/dpi';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { ActionBar } from './components/ActionBar';
import { ConfirmDialog } from './components/ConfirmDialog';
import { EMOJI_GRID_COLUMNS, EmojiGrid } from './components/EmojiGrid';
import { EpcotBackdrop } from './components/EpcotBackdrop';
import { FileActionsPane, type FilePaneState } from './components/FileActionsPane';
import { GeminiPreviewPane } from './components/GeminiPreviewPane';
import { HelpPane } from './components/HelpPane';
import { OnboardingWizard } from './components/OnboardingWizard';
import { ResultList } from './components/ResultList';
import { SearchBar } from './components/SearchBar';
import { SettingsPane } from './components/SettingsPane';
import { TodoistTokenBar } from './components/TodoistTokenBar';
import { TrackerDetailPane, type TrackerPaneData } from './components/TrackerDetailPane';
import { ZeroQueryHome } from './components/ZeroQueryHome';
import { useStatusToast } from './hooks/useStatusToast';
import {
  DEFAULT_APP_CONFIG,
  type AppConfig,
  type DictionaryDetail,
  type DisneyParkDetail,
  type ExecuteOutcome,
  type FilePreviewData,
  type FlightDetail,
  type GeminiActionNotice,
  type GeminiStreamEvent,
  type HomeStripData,
  type LauncherItem,
  type SearchResponse,
  type SecretStatuses,
  type WeatherDetail,
} from './types/commands';
import { matchesHotkey } from './utils/hotkeys';

const WINDOW_WIDTH = 680;
const MIN_WINDOW_HEIGHT = 72;
const MAX_WINDOW_HEIGHT = 520;
const BLUR_GRACE_MS = 150;
const FILE_SEARCH_DEBOUNCE_MS = 140;
const PLUGIN_SEARCH_DEBOUNCE_MS = 80;
const SHOWN_EVENT = 'communicore://shown';
const GEMINI_EVENT = 'communicore://gemini-event';
const COLOR_PICKED_EVENT = 'communicore://color-picked';

interface GeminiPaneState {
  open: boolean;
  requestId: number | null;
  prompt: string;
  model: string;
  markdown: string;
  isStreaming: boolean;
  actions: GeminiActionNotice[];
  error: string | null;
  missingKey: boolean;
}

const INITIAL_GEMINI_STATE: GeminiPaneState = {
  open: false,
  requestId: null,
  prompt: '',
  model: 'gemini-helium',
  markdown: '',
  isStreaming: false,
  actions: [],
  error: null,
  missingKey: false,
};

function App() {
  const [query, setQuery] = useState('');
  const [localItems, setLocalItems] = useState<LauncherItem[]>([]);
  const [fileItems, setFileItems] = useState<LauncherItem[]>([]);
  const [route, setRoute] = useState<SearchResponse['route']>('empty');
  const [selectedIndex, setSelectedIndex] = useState(0);
  const [isSearchingFiles, setIsSearchingFiles] = useState(false);
  const [isSearchingPlugin, setIsSearchingPlugin] = useState(false);
  const { statusMessage, showStatus } = useStatusToast();
  const [pendingConfirm, setPendingConfirm] = useState<LauncherItem | null>(null);
  const [gemini, setGemini] = useState<GeminiPaneState>(INITIAL_GEMINI_STATE);
  const [hasGeminiKey, setHasGeminiKey] = useState<boolean | null>(null);
  const [showTodoistTokenBar, setShowTodoistTokenBar] = useState(false);
  const [hasTodoistToken, setHasTodoistToken] = useState<boolean | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsFocusSecret, setSettingsFocusSecret] = useState<keyof SecretStatuses | null>(null);
  const [onboardingOpen, setOnboardingOpen] = useState(false);
  const [helpOpen, setHelpOpen] = useState(false);
  const [trackerPane, setTrackerPane] = useState<TrackerPaneData | null>(null);
  const [filePane, setFilePane] = useState<FilePaneState | null>(null);
  const [stagedFiles, setStagedFiles] = useState<string[]>([]);
  const [pendingBatchTrash, setPendingBatchTrash] = useState<string[] | null>(null);
  const [config, setConfig] = useState<AppConfig>(DEFAULT_APP_CONFIG);
  const [secretStatuses, setSecretStatuses] = useState<SecretStatuses>({
    gemini: false,
    todoist: false,
    airlabs: false,
    flightaware: false,
    calendarIcs: false,
  });
  const [homeStrip, setHomeStrip] = useState<HomeStripData | null>(null);
  const [refreshTick, setRefreshTick] = useState(0);

  const inputRef = useRef<HTMLInputElement | null>(null);
  const shellRef = useRef<HTMLDivElement | null>(null);
  const lastShownAtRef = useRef<number>(Date.now());
  const localReqIdRef = useRef(0);
  const fileReqIdRef = useRef(0);
  const pluginReqIdRef = useRef(0);
  const activeGeminiReqIdRef = useRef<number | null>(null);
  const geminiSessionActiveRef = useRef(false);
  const trackerReqIdRef = useRef(0);
  const previewReqIdRef = useRef(0);
  const queryHistoryRef = useRef<string[]>([]);
  const historyIdxRef = useRef(-1);
  const autoHideTimerRef = useRef<number | null>(null);
  const blurSuppressedRef = useRef(false);
  const lastHeightRef = useRef(MIN_WINDOW_HEIGHT);

  const clearAutoHideTimer = useCallback(() => {
    if (autoHideTimerRef.current !== null) {
      window.clearTimeout(autoHideTimerRef.current);
      autoHideTimerRef.current = null;
    }
  }, []);

  const items = useMemo(() => {
    const trimmed = query.trim();
    if (route !== 'general') {
      return localItems;
    }
    const merged = fileItems.length === 0 ? localItems : [...localItems, ...fileItems];
    if (fileItems.length > 0) {
      merged.sort((a, b) => b.score - a.score || a.title.localeCompare(b.title));
    }
    const sliced = merged.slice(0, 24);
    if (sliced.length === 0 && !isSearchingFiles && trimmed.length > 0 && config.fallbackSearches.length > 0) {
      const encoded = encodeURIComponent(trimmed);
      return config.fallbackSearches.map((fb, idx) => {
        const url = fb.urlTemplate.includes('{query}')
          ? fb.urlTemplate.replace('{query}', encoded)
          : `${fb.urlTemplate}${encoded}`;
        return {
          id: `${fb.id}:${trimmed}`,
          category: 'bang' as const,
          title: `${fb.name} for "${trimmed}"`,
          subtitle: `Fallback web search · ↵ Open in browser`,
          score: 500 - idx,
          action: { type: 'open_url' as const, payload: url },
        };
      });
    }
    return sliced;
  }, [config.fallbackSearches, fileItems, isSearchingFiles, localItems, query, route]);

  const selectedItem = items[selectedIndex] ?? null;
  const hasQuery = query.trim().length > 0;
  const isEmojiGrid =
    items.length > 0 && items.every((item) => item.category === 'emoji');

  const refreshSecretStatuses = useCallback(async () => {
    try {
      const statuses = await invoke<SecretStatuses>('get_secret_statuses');
      setSecretStatuses(statuses);
      setHasGeminiKey(statuses.gemini);
      setHasTodoistToken(statuses.todoist);
    } catch {
      // Ignore outside Tauri runtime
    }
  }, []);

  const refreshConfig = useCallback(async () => {
    try {
      const loaded = await invoke<AppConfig>('get_config');
      setConfig(loaded);
      if (!loaded.onboardingCompleted) {
        setOnboardingOpen(true);
      }
    } catch {
      // Ignore outside Tauri runtime
    }
  }, []);

  const refreshHomeStrip = useCallback(async () => {
    try {
      const data = await invoke<HomeStripData>('get_home_strip');
      setHomeStrip(data);
    } catch {
      // Ignore outside Tauri runtime
    }
  }, []);

  const refreshGeminiKeyStatus = useCallback(async () => {
    try {
      const present = await invoke<boolean>('has_gemini_api_key');
      setHasGeminiKey(present);
      setSecretStatuses((prev) => ({ ...prev, gemini: present }));
    } catch {
      setHasGeminiKey(null);
    }
  }, []);

  const refreshTodoistTokenStatus = useCallback(async () => {
    try {
      const present = await invoke<boolean>('has_todoist_token');
      setHasTodoistToken(present);
      setSecretStatuses((prev) => ({ ...prev, todoist: present }));
    } catch {
      setHasTodoistToken(null);
    }
  }, []);

  const cancelGeminiStream = useCallback(async () => {
    geminiSessionActiveRef.current = false;
    try {
      await invoke('cancel_gemini');
    } catch {
      // Ignore outside Tauri runtime
    }
    setGemini((prev) => ({ ...prev, isStreaming: false }));
  }, []);

  const closeTrackerPane = useCallback(() => {
    trackerReqIdRef.current += 1;
    setTrackerPane(null);
  }, []);

  const closeFilePane = useCallback(() => {
    previewReqIdRef.current += 1;
    setFilePane(null);
  }, []);

  const openFilePreview = useCallback((path: string) => {
    const reqId = ++previewReqIdRef.current;
    setFilePane({ mode: 'preview', path, loading: true });
    void invoke<FilePreviewData>('preview_file_path', { path })
      .then((data) => {
        if (reqId !== previewReqIdRef.current) return;
        setFilePane({ mode: 'preview', path, loading: false, data });
      })
      .catch((err) => {
        if (reqId !== previewReqIdRef.current) return;
        setFilePane({
          mode: 'preview',
          path,
          loading: false,
          error: err instanceof Error ? err.message : String(err),
        });
      });
  }, []);

  const hideWindow = useCallback(async () => {
    clearAutoHideTimer();
    setPendingConfirm(null);
    setPendingBatchTrash(null);
    setShowTodoistTokenBar(false);
    setSettingsOpen(false);
    setHelpOpen(false);
    closeTrackerPane();
    closeFilePane();
    void cancelGeminiStream();
    try {
      await invoke('hide_window');
    } catch {
      try {
        await getCurrentWindow().hide();
      } catch {
        // Ignore outside Tauri runtime
      }
    }
  }, [cancelGeminiStream, clearAutoHideTimer, closeFilePane, closeTrackerPane]);

  const focusInput = useCallback((selectAll = true) => {
    lastShownAtRef.current = Date.now();
    window.requestAnimationFrame(() => {
      const input = inputRef.current;
      if (input) {
        input.focus();
        if (selectAll) {
          input.select();
        } else {
          const end = input.value.length;
          input.setSelectionRange(end, end);
        }
      }
    });
  }, []);

  const syncWindowHeight = useCallback(async (desiredHeight: number) => {
    const clamped = Math.max(
      MIN_WINDOW_HEIGHT,
      Math.min(MAX_WINDOW_HEIGHT, Math.ceil(desiredHeight))
    );
    if (Math.abs(clamped - lastHeightRef.current) < 2) {
      return;
    }
    lastHeightRef.current = clamped;
    try {
      await getCurrentWindow().setSize(new LogicalSize(WINDOW_WIDTH, clamped));
    } catch {
      // Ignore outside Tauri runtime
    }
  }, []);

  const submitGemini = useCallback(
    async (rawPrompt: string) => {
      const prompt = rawPrompt.trim();
      if (!prompt) {
        setGemini({
          ...INITIAL_GEMINI_STATE,
          open: true,
          prompt: '',
        });
        void refreshGeminiKeyStatus();
        return;
      }

      setPendingConfirm(null);
      setSettingsOpen(false);
      closeTrackerPane();
      activeGeminiReqIdRef.current = null;
      geminiSessionActiveRef.current = true;
      setGemini({
        open: true,
        requestId: null,
        prompt,
        model: config.geminiModel || 'gemini-helium',
        markdown: '',
        isStreaming: true,
        actions: [],
        error: null,
        missingKey: false,
      });

      try {
        const requestId = await invoke<number>('ask_gemini', { prompt });
        if (
          activeGeminiReqIdRef.current === null ||
          requestId > activeGeminiReqIdRef.current
        ) {
          activeGeminiReqIdRef.current = requestId;
        }
        setGemini((prev) => ({ ...prev, requestId }));
      } catch (err) {
        const message = err instanceof Error ? err.message : String(err);
        setGemini((prev) => ({
          ...prev,
          isStreaming: false,
          error: message,
        }));
      }
    },
    [closeTrackerPane, config.geminiModel, refreshGeminiKeyStatus]
  );

  const captureSystemClipboard = useCallback(() => {
    if (!navigator.clipboard) return;
    if (typeof navigator.clipboard.readText === 'function') {
      void navigator.clipboard
        .readText()
        .then((text) => {
          if (!text || !text.trim()) return;
          return invoke<boolean>('capture_clipboard_text', { text }).then((recorded) => {
            if (recorded) {
              setRefreshTick((tick) => tick + 1);
            }
          });
        })
        .catch(() => {
          // Ignore clipboard permission denials or non-text clipboards
        });
    }
    // Best-effort image clipboard capture on Wayland (zero wl-paste polling)
    if (typeof navigator.clipboard.read === 'function') {
      void navigator.clipboard
        .read()
        .then(async (clipItems) => {
          for (const ci of clipItems) {
            if (ci.types.includes('image/png')) {
              const blob = await ci.getType('image/png');
              if (blob.size === 0 || blob.size > 1_400_000) return;
              const dataUri = await new Promise<string>((resolve, reject) => {
                const reader = new FileReader();
                reader.onload = () => resolve(String(reader.result ?? ''));
                reader.onerror = () => reject(new Error('read failed'));
                reader.readAsDataURL(blob);
              });
              if (dataUri.startsWith('data:image/png;base64,')) {
                const recorded = await invoke<boolean>('capture_clipboard_image', { dataUri });
                if (recorded) setRefreshTick((tick) => tick + 1);
              }
              return;
            }
          }
        })
        .catch(() => {
          // WebKitGTK may restrict clipboard.read(); stay text-only cleanly
        });
    }
  }, []);

  const copyText = useCallback(
    async (text: string, label: string): Promise<boolean> => {
      try {
        await navigator.clipboard.writeText(text);
        if (config.clipboard.enabled) {
          void invoke('capture_clipboard_text', { text }).catch(() => {});
        }
        showStatus(label, 1800);
        return true;
      } catch {
        try {
          await invoke('copy_to_clipboard', { text });
          showStatus(label, 1800);
          return true;
        } catch {
          try {
            const textarea = document.createElement('textarea');
            textarea.value = text;
            textarea.setAttribute('readonly', 'true');
            textarea.style.position = 'fixed';
            textarea.style.opacity = '0';
            document.body.appendChild(textarea);
            textarea.select();
            const ok = document.execCommand('copy');
            document.body.removeChild(textarea);
            if (ok) {
              if (config.clipboard.enabled) {
                void invoke('capture_clipboard_text', { text }).catch(() => {});
              }
              showStatus(label, 1800);
              return true;
            }
          } catch {
            // Fall through to error message
          }
        }
      }
      showStatus('Clipboard copy failed', 2400);
      return false;
    },
    [config.clipboard.enabled, showStatus]
  );

  const recordQueryHistory = useCallback((raw: string) => {
    const clean = raw.trim();
    if (!clean) return;
    const lower = clean.toLowerCase();
    // Skip Bitwarden / password-like queries from query history
    if (lower.startsWith('bw ') || lower === 'bw' || lower.startsWith('pass')) return;
    const list = queryHistoryRef.current.filter((q) => q !== clean);
    list.unshift(clean);
    queryHistoryRef.current = list.slice(0, 30);
    historyIdxRef.current = -1;
  }, []);

  const executeItem = useCallback(
    async (item: LauncherItem, forceReveal = false, confirmed = false) => {
      if (query.trim()) {
        recordQueryHistory(query);
      }
      const effectiveItem: LauncherItem =
        forceReveal && item.category === 'file'
          ? {
              ...item,
              action: { type: 'reveal_path', payload: item.action.payload },
            }
          : forceReveal &&
              item.category === 'system' &&
              item.action.payload.startsWith('system:quit:')
            ? {
                ...item,
                title: item.title.replace(/^Quit /, 'Force Quit '),
                subtitle: 'Send SIGKILL immediately (requires confirmation)',
                requiresConfirm: true,
                action: {
                  type: 'execute',
                  payload: item.action.payload.replace('system:quit:', 'system:forcequit:'),
                },
              }
            : item;

      if (effectiveItem.requiresConfirm && !confirmed) {
        setPendingConfirm(effectiveItem);
        return;
      }

      try {
        if (effectiveItem.action.type === 'copy') {
          if (
            effectiveItem.category === 'clipboard' &&
            effectiveItem.action.payload.startsWith('data:image/png;base64,')
          ) {
            await invoke('copy_image_to_clipboard', { dataUri: effectiveItem.action.payload });
            showStatus('Copied image to clipboard', 1800);
          } else {
            const payloadToCopy =
              forceReveal && effectiveItem.category === 'currency'
                ? effectiveItem.action.payload.replace(/[^0-9.-]/g, '')
                : effectiveItem.action.payload;
            await copyText(payloadToCopy, `Copied ${payloadToCopy}`);
            if (effectiveItem.category === 'emoji') {
              void invoke('record_emoji_use', { glyph: payloadToCopy });
            }
          }
          clearAutoHideTimer();
          autoHideTimerRef.current = window.setTimeout(() => {
            autoHideTimerRef.current = null;
            void hideWindow();
            setQuery('');
          }, 220);
          return;
        }

        if (effectiveItem.action.type === 'copy_sensitive') {
          await invoke('copy_sensitive_to_clipboard', {
            text: effectiveItem.action.payload,
          });
          showStatus('Copied securely (clears in 30s)', 1400);
          clearAutoHideTimer();
          autoHideTimerRef.current = window.setTimeout(() => {
            autoHideTimerRef.current = null;
            void hideWindow();
            setQuery('');
          }, 240);
          return;
        }

        if (effectiveItem.action.type === 'execute' && effectiveItem.action.payload === 'ui:open_help') {
          closeTrackerPane();
          closeFilePane();
          setSettingsOpen(false);
          setHelpOpen(true);
          setQuery('');
          return;
        }

        if (effectiveItem.action.type === 'open_settings') {
          closeTrackerPane();
          setSettingsOpen(true);
          void refreshSecretStatuses();
          setQuery('');
          return;
        }

        if (effectiveItem.action.type === 'ai_ask') {
          await submitGemini(effectiveItem.action.payload);
          return;
        }

        if (effectiveItem.action.type === 'pick_color') {
          void invoke<string>('pick_screen_color').catch((err) => {
            const msg = err instanceof Error ? err.message : String(err);
            showStatus(msg, 2400);
          });
          return;
        }

        if (effectiveItem.action.type === 'take_screenshot') {
          void invoke<string>('take_screenshot')
            .then((savedPath) => {
              showStatus(`Screenshot saved: ${savedPath}`, 2400);
            })
            .catch((err) => {
              const msg = err instanceof Error ? err.message : String(err);
              showStatus(msg, 2400);
            });
          return;
        }

        if (
          effectiveItem.action.type === 'plugin' &&
          !forceReveal &&
          effectiveItem.action.payload.startsWith('disney:park:')
        ) {
          const parkCode = effectiveItem.action.payload.slice('disney:park:'.length).trim();
          const reqId = ++trackerReqIdRef.current;
          setTrackerPane({ kind: 'loading', title: parkCode.toUpperCase() });
          try {
            const detail = await invoke<DisneyParkDetail>('fetch_disney_park_detail', {
              parkCode,
            });
            if (reqId !== trackerReqIdRef.current) return;
            setTrackerPane({ kind: 'disney', detail });
          } catch (err) {
            if (reqId !== trackerReqIdRef.current) return;
            setTrackerPane({
              kind: 'error',
              title: parkCode.toUpperCase(),
              message: err instanceof Error ? err.message : String(err),
            });
          }
          return;
        }

        if (
          effectiveItem.action.type === 'plugin' &&
          !forceReveal &&
          effectiveItem.action.payload.startsWith('weather:fetch:')
        ) {
          const city = effectiveItem.action.payload.slice('weather:fetch:'.length).trim();
          const reqId = ++trackerReqIdRef.current;
          setTrackerPane({ kind: 'loading', title: city || 'Current Location' });
          try {
            const detail = await invoke<WeatherDetail>('fetch_weather_detail', {
              city: city || null,
            });
            if (reqId !== trackerReqIdRef.current) return;
            setTrackerPane({ kind: 'weather', detail });
          } catch (err) {
            if (reqId !== trackerReqIdRef.current) return;
            setTrackerPane({
              kind: 'error',
              title: city || 'Weather',
              message: err instanceof Error ? err.message : String(err),
            });
          }
          return;
        }

        if (
          effectiveItem.action.type === 'plugin' &&
          !forceReveal &&
          effectiveItem.action.payload.startsWith('dictionary:lookup:')
        ) {
          const word = effectiveItem.action.payload.slice('dictionary:lookup:'.length).trim();
          const reqId = ++trackerReqIdRef.current;
          setTrackerPane({ kind: 'loading', title: word });
          try {
            const detail = await invoke<DictionaryDetail>('lookup_dictionary_word', { word });
            if (reqId !== trackerReqIdRef.current) return;
            setTrackerPane({ kind: 'dictionary', detail });
          } catch (err) {
            if (reqId !== trackerReqIdRef.current) return;
            setTrackerPane({
              kind: 'error',
              title: word,
              message: err instanceof Error ? err.message : String(err),
            });
          }
          return;
        }

        // Open rich Beacon-of-Magic tracker detail card for flights
        if (
          effectiveItem.action.type === 'plugin' &&
          !forceReveal &&
          effectiveItem.action.payload.startsWith('flights:track:')
        ) {
          const flightCode = effectiveItem.action.payload.slice('flights:track:'.length);
          const reqId = ++trackerReqIdRef.current;
          setTrackerPane({ kind: 'loading', title: flightCode });
          try {
            const detail = await invoke<FlightDetail>('track_flight_detail', { flightCode });
            if (reqId !== trackerReqIdRef.current) return;
            setTrackerPane({ kind: 'flight', detail });
            setRefreshTick((t) => t + 1);
          } catch (err) {
            if (reqId !== trackerReqIdRef.current) return;
            setTrackerPane({
              kind: 'error',
              title: flightCode,
              message: err instanceof Error ? err.message : String(err),
            });
          }
          return;
        }

        // Rewrite plugin payloads for secondary actions (Bitwarden username, FlightAware web)
        let dispatchedItem = effectiveItem;
        if (forceReveal && effectiveItem.action.type === 'plugin') {
          if (effectiveItem.action.payload.startsWith('bitwarden:password:')) {
            const id = effectiveItem.action.payload.slice('bitwarden:password:'.length);
            dispatchedItem = {
              ...effectiveItem,
              action: { type: 'plugin', payload: `bitwarden:username:${id}` },
            };
          } else if (effectiveItem.action.payload.startsWith('flights:track:')) {
            const code = effectiveItem.action.payload.slice('flights:track:'.length);
            dispatchedItem = {
              ...effectiveItem,
              action: { type: 'plugin', payload: `flights:open:${code}` },
            };
          }
        }

        const isPinentryUnlock =
          dispatchedItem.action.type === 'plugin' &&
          dispatchedItem.action.payload === 'bitwarden:unlock';
        let outcome: ExecuteOutcome;
        if (isPinentryUnlock) {
          // rbw unlock spawns a system pinentry prompt that steals Wayland focus;
          // suppress blur auto-hide so Communicore stays open for the unlock result.
          blurSuppressedRef.current = true;
        }
        try {
          outcome = await invoke<ExecuteOutcome>('execute_item', {
            item: dispatchedItem,
            confirmed,
            query: query.trim() || null,
          });
        } finally {
          if (isPinentryUnlock) {
            blurSuppressedRef.current = false;
            lastShownAtRef.current = Date.now();
          }
        }
        setPendingConfirm(null);

        if (outcome.missingSecret) {
          if (outcome.missingSecret === 'todoist') {
            setShowTodoistTokenBar(true);
            void refreshTodoistTokenStatus();
          } else if (
            outcome.missingSecret === 'gemini' ||
            outcome.missingSecret === 'airlabs' ||
            outcome.missingSecret === 'flightaware' ||
            outcome.missingSecret === 'calendarIcs'
          ) {
            setSettingsFocusSecret(outcome.missingSecret);
            setSettingsOpen(true);
            void refreshSecretStatuses();
          }
          if (outcome.message) {
            showStatus(outcome.message, 3200);
          }
          return;
        }

        if (outcome.refreshQuery) {
          setRefreshTick((tick) => tick + 1);
        }

        if (outcome.keepOpen) {
          if (outcome.message) {
            showStatus(outcome.message, 1800);
          }
          return;
        }

        if (outcome.message) {
          showStatus(outcome.message, 1200);
          clearAutoHideTimer();
          autoHideTimerRef.current = window.setTimeout(() => {
            autoHideTimerRef.current = null;
            void hideWindow();
            setQuery('');
          }, 260);
        } else {
          await hideWindow();
          setQuery('');
        }
      } catch (err) {
        setPendingConfirm(null);
        const message = err instanceof Error ? err.message : String(err);
        showStatus(`Action failed: ${message}`, 3200);
      }
    },
    [
      clearAutoHideTimer,
      closeTrackerPane,
      copyText,
      hideWindow,
      query,
      recordQueryHistory,
      refreshSecretStatuses,
      refreshTodoistTokenStatus,
      showStatus,
      submitGemini,
    ]
  );

  // Instant local search on every keystroke + debounced fd file or async plugin search
  useEffect(() => {
    const trimmed = query.trim();
    const localReqId = ++localReqIdRef.current;
    let fileTimer: number | null = null;
    let pluginTimer: number | null = null;

    if (!trimmed) {
      fileReqIdRef.current += 1;
      pluginReqIdRef.current += 1;
      setRoute('empty');
      setLocalItems([]);
      setFileItems([]);
      setIsSearchingFiles(false);
      setIsSearchingPlugin(false);
      setSelectedIndex(0);
      return;
    }

    const runLocalSearch = async () => {
      try {
        const response = await invoke<SearchResponse>('search_local', { query });
        if (localReqId !== localReqIdRef.current) return;

        setRoute(response.route);
        setLocalItems(response.items);
        setSelectedIndex(0);

        if (response.pluginSearchActive) {
          fileReqIdRef.current += 1;
          setFileItems([]);
          setIsSearchingFiles(false);

          const pluginReqId = ++pluginReqIdRef.current;
          setIsSearchingPlugin(true);

          pluginTimer = window.setTimeout(async () => {
            try {
              const pluginItems = await invoke<LauncherItem[]>('search_plugin', { query });
              if (pluginReqId !== pluginReqIdRef.current) return;
              setLocalItems(pluginItems);
            } catch (err) {
              if (pluginReqId !== pluginReqIdRef.current) return;
              const message = err instanceof Error ? err.message : String(err);
              showStatus(`Plugin error: ${message}`, 3000);
            } finally {
              if (pluginReqId === pluginReqIdRef.current) {
                setIsSearchingPlugin(false);
              }
            }
          }, PLUGIN_SEARCH_DEBOUNCE_MS);
          return;
        }

        pluginReqIdRef.current += 1;
        setIsSearchingPlugin(false);

        if (!response.fileSearchActive) {
          fileReqIdRef.current += 1;
          setFileItems([]);
          setIsSearchingFiles(false);
          return;
        }

        const fileReqId = ++fileReqIdRef.current;
        setIsSearchingFiles(true);

        fileTimer = window.setTimeout(async () => {
          try {
            const foundFiles = await invoke<LauncherItem[]>('search_files', { query: trimmed });
            if (fileReqId !== fileReqIdRef.current) return;
            if (response.route === 'prefix') {
              setLocalItems(foundFiles);
            } else {
              setFileItems(foundFiles);
            }
          } catch (err) {
            if (fileReqId !== fileReqIdRef.current) return;
            if (response.route === 'prefix') {
              const msg = err instanceof Error ? err.message : String(err);
              showStatus(msg, 2800);
            } else {
              setFileItems([]);
            }
          } finally {
            if (fileReqId === fileReqIdRef.current) {
              setIsSearchingFiles(false);
            }
          }
        }, FILE_SEARCH_DEBOUNCE_MS);
      } catch (err) {
        if (localReqId !== localReqIdRef.current) return;
        const message = err instanceof Error ? err.message : String(err);
        showStatus(`Search error: ${message}`, 2800);
      }
    };

    void runLocalSearch();

    return () => {
      fileReqIdRef.current += 1;
      pluginReqIdRef.current += 1;
      if (fileTimer !== null) {
        window.clearTimeout(fileTimer);
      }
      if (pluginTimer !== null) {
        window.clearTimeout(pluginTimer);
      }
    };
  }, [query, refreshTick, showStatus]);

  // Keep selectedIndex within bounds when debounced results arrive
  useEffect(() => {
    setSelectedIndex((prev) => {
      if (items.length === 0) return 0;
      return Math.min(prev, items.length - 1);
    });
  }, [items.length]);

  // Resize native Tauri window dynamically to fit results (capped at 520px)
  useEffect(() => {
    const el = shellRef.current;
    if (!el) return;

    const measure = () => {
      const rect = el.getBoundingClientRect();
      void syncWindowHeight(rect.height + 8);
    };

    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    return () => observer.disconnect();
  }, [
    syncWindowHeight,
    hasQuery,
    items.length,
    gemini.open,
    gemini.markdown.length,
    pendingConfirm,
    pendingBatchTrash,
    showTodoistTokenBar,
    settingsOpen,
    onboardingOpen,
    helpOpen,
    trackerPane,
    filePane,
    stagedFiles.length,
    homeStrip,
    config.showZeroQueryHome,
  ]);

  // Window show/focus/blur + Gemini streaming event listeners
  useEffect(() => {
    focusInput(true);
    void refreshConfig();
    void refreshSecretStatuses();
    void refreshHomeStrip();

    let active = true;
    const unlisteners: Array<() => void> = [];

    const setupListeners = async () => {
      try {
        const unlistenShown = await listen(SHOWN_EVENT, () => {
          if (active) {
            clearAutoHideTimer();
            focusInput(true);
            void refreshHomeStrip();
            window.setTimeout(() => {
              captureSystemClipboard();
            }, 80);
          }
        });
        if (!active) {
          unlistenShown();
          return;
        }
        unlisteners.push(unlistenShown);

        const unlistenGemini = await listen<GeminiStreamEvent>(GEMINI_EVENT, ({ payload }) => {
          if (!active || !geminiSessionActiveRef.current) return;

          if (
            activeGeminiReqIdRef.current !== null &&
            payload.requestId < activeGeminiReqIdRef.current
          ) {
            return;
          }
          activeGeminiReqIdRef.current = payload.requestId;

          switch (payload.kind) {
            case 'start':
              activeGeminiReqIdRef.current = payload.requestId;
              setGemini({
                open: true,
                requestId: payload.requestId,
                prompt: payload.prompt,
                model: payload.model,
                markdown: '',
                isStreaming: true,
                actions: [],
                error: null,
                missingKey: false,
              });
              break;
            case 'chunk':
              setGemini((prev) => ({
                ...prev,
                open: true,
                markdown: prev.markdown + payload.text,
              }));
              break;
            case 'action_executed':
              setGemini((prev) => ({
                ...prev,
                open: true,
                actions: [
                  ...prev.actions,
                  {
                    id: `sys-${payload.requestId}-${prev.actions.length}`,
                    kind: 'system',
                    title: payload.title,
                    message: payload.message,
                  },
                ],
              }));
              break;
            case 'plugin_intent':
              setGemini((prev) => ({
                ...prev,
                open: true,
                actions: [
                  ...prev.actions,
                  {
                    id: `plug-${payload.requestId}-${prev.actions.length}`,
                    kind: 'plugin',
                    title: payload.plugin,
                    message: payload.message,
                  },
                ],
              }));
              break;
            case 'confirm_required':
              setPendingConfirm(payload.item);
              break;
            case 'done':
              setGemini((prev) => ({ ...prev, isStreaming: false }));
              break;
            case 'error':
              if (payload.missingKey) {
                setHasGeminiKey(false);
              }
              setGemini((prev) => ({
                ...prev,
                open: true,
                isStreaming: false,
                error: payload.message,
                missingKey: payload.missingKey,
              }));
              break;
          }
        });
        if (!active) {
          unlistenGemini();
          return;
        }
        unlisteners.push(unlistenGemini);

        const unlistenColor = await listen<string>(COLOR_PICKED_EVENT, ({ payload: hex }) => {
          if (!active || !hex) return;
          clearAutoHideTimer();
          setSettingsOpen(false);
          closeTrackerPane();
          geminiSessionActiveRef.current = false;
          setGemini(INITIAL_GEMINI_STATE);
          setQuery(hex);
          showStatus(`Picked ${hex} (copied to clipboard)`, 2400);
          focusInput(false);
        });
        if (!active) {
          unlistenColor();
          return;
        }
        unlisteners.push(unlistenColor);

        const unlistenFocus = await getCurrentWindow().onFocusChanged(
          ({ payload: focused }) => {
            if (
              !focused &&
              !blurSuppressedRef.current &&
              Date.now() - lastShownAtRef.current > BLUR_GRACE_MS
            ) {
              void hideWindow();
            }
          }
        );
        if (!active) {
          unlistenFocus();
          return;
        }
        unlisteners.push(unlistenFocus);
      } catch {
        // Running outside Tauri WebView
      }
    };

    void setupListeners();

    return () => {
      active = false;
      for (const unlisten of unlisteners) {
        unlisten();
      }
    };
  }, [
    captureSystemClipboard,
    clearAutoHideTimer,
    closeTrackerPane,
    focusInput,
    hideWindow,
    refreshConfig,
    refreshHomeStrip,
    refreshSecretStatuses,
    showStatus,
  ]);

  useEffect(() => {
    return () => {
      clearAutoHideTimer();
    };
  }, [clearAutoHideTimer]);

  // Keyboard-first navigation driven by Communicore's configured hotkeys
  useEffect(() => {
    const geminiPrefix = config.prefixes.gemini || '?';
    const geminiPrefixSpace = `${geminiPrefix} `;

    const stripGeminiPrefix = (raw: string): string | null => {
      const start = raw.trimStart();
      if (start.toLowerCase().startsWith(geminiPrefixSpace.toLowerCase())) {
        return start.slice(geminiPrefixSpace.length).trim();
      }
      return null;
    };

    const handleKeyDown = (event: KeyboardEvent) => {
      if (pendingConfirm) {
        return;
      }

      if (matchesHotkey(event, config.hotkeys.openSettings)) {
        event.preventDefault();
        setSettingsOpen((prev) => {
          const next = !prev;
          if (next) {
            void refreshSecretStatuses();
          } else {
            focusInput(false);
          }
          return next;
        });
        return;
      }

      if (event.key === 'F1') {
        event.preventDefault();
        setHelpOpen((prev) => !prev);
        return;
      }

      if (event.key === 'Escape') {
        event.preventDefault();
        if (helpOpen) {
          setHelpOpen(false);
          focusInput(false);
          return;
        }
        if (onboardingOpen) {
          setOnboardingOpen(false);
          focusInput(false);
          return;
        }
        if (filePane) {
          closeFilePane();
          focusInput(false);
          return;
        }
        if (trackerPane) {
          closeTrackerPane();
          focusInput(false);
          return;
        }
        if (settingsOpen) {
          setSettingsOpen(false);
          focusInput(false);
          return;
        }
        if (showTodoistTokenBar) {
          setShowTodoistTokenBar(false);
          focusInput(false);
          return;
        }
        if (gemini.open) {
          if (gemini.isStreaming) {
            void cancelGeminiStream();
          } else {
            geminiSessionActiveRef.current = false;
            setGemini(INITIAL_GEMINI_STATE);
            focusInput(false);
          }
          return;
        }
        void hideWindow();
        return;
      }

      if (filePane || trackerPane || settingsOpen || onboardingOpen || helpOpen || showTodoistTokenBar) {
        return;
      }

      if (matchesHotkey(event, config.hotkeys.clearQuery)) {
        event.preventDefault();
        setQuery('');
        setGemini(INITIAL_GEMINI_STATE);
        focusInput(false);
        return;
      }

      if (gemini.open) {
        const isConfiguredCopy = matchesHotkey(event, config.hotkeys.copyResponse);
        const isForceCopy = event.ctrlKey && event.shiftKey && !event.altKey && event.key.toLowerCase() === 'c';
        if ((isConfiguredCopy || isForceCopy) && gemini.markdown.trim().length > 0) {
          const selection = window.getSelection()?.toString() ?? '';
          const input = inputRef.current;
          const hasInputSelection =
            event.target === input &&
            input !== null &&
            input.selectionStart !== null &&
            input.selectionEnd !== null &&
            input.selectionStart !== input.selectionEnd;

          if (isForceCopy || (!selection && !hasInputSelection)) {
            event.preventDefault();
            void copyText(gemini.markdown, 'Copied response to clipboard');
            return;
          }
        }

        if (
          event.key === 'Enter' &&
          event.target === inputRef.current &&
          query.trim().length > 0
        ) {
          const promptText = stripGeminiPrefix(query) ?? query.trim();
          if (promptText) {
            event.preventDefault();
            void submitGemini(promptText);
          }
        }
        return;
      }

      // Zero-Query Home Strip quick launch via Alt+1..4
      if (
        !query.trim() &&
        config.showZeroQueryHome &&
        event.altKey &&
        !event.ctrlKey &&
        !event.metaKey &&
        ['1', '2', '3', '4'].includes(event.key)
      ) {
        const idx = Number(event.key) - 1;
        const quickItem = homeStrip?.topItems[idx];
        if (quickItem) {
          event.preventDefault();
          void executeItem(quickItem, false, false);
          return;
        }
      }

      // Query history recall with ArrowUp / ArrowDown when search input is empty or cycling
      if (
        (event.key === 'ArrowUp' || event.key === 'ArrowDown') &&
        (!query.trim() || historyIdxRef.current >= 0) &&
        items.length === 0 &&
        queryHistoryRef.current.length > 0
      ) {
        event.preventDefault();
        const hist = queryHistoryRef.current;
        if (event.key === 'ArrowUp') {
          const next = Math.min(hist.length - 1, historyIdxRef.current + 1);
          historyIdxRef.current = next;
          setQuery(hist[next] ?? '');
          focusInput(false);
        } else {
          const next = historyIdxRef.current - 1;
          historyIdxRef.current = next;
          setQuery(next >= 0 ? (hist[next] ?? '') : '');
          focusInput(false);
        }
        return;
      }

      // Directory browser Backspace on trailing `/` pops up one folder
      if (
        event.key === 'Backspace' &&
        event.target === inputRef.current &&
        (query.startsWith('/') || query.startsWith('~/')) &&
        query.endsWith('/') &&
        query.length > 2
      ) {
        const input = inputRef.current;
        if (input && input.selectionStart === query.length && input.selectionEnd === query.length) {
          event.preventDefault();
          const withoutSlash = query.slice(0, -1);
          const lastSlash = withoutSlash.lastIndexOf('/');
          if (lastSlash >= 0) {
            setQuery(withoutSlash.slice(0, lastSlash + 1));
          } else {
            setQuery('');
          }
          return;
        }
      }

      if (event.key === 'ArrowDown') {
        if (items.length === 0) return;
        event.preventDefault();
        if (isEmojiGrid) {
          setSelectedIndex((prev) =>
            prev + EMOJI_GRID_COLUMNS < items.length
              ? prev + EMOJI_GRID_COLUMNS
              : prev % EMOJI_GRID_COLUMNS
          );
        } else {
          setSelectedIndex((prev) => (prev + 1) % items.length);
        }
        return;
      }

      if (event.key === 'ArrowUp') {
        if (items.length === 0) return;
        event.preventDefault();
        if (isEmojiGrid) {
          setSelectedIndex((prev) =>
            prev >= EMOJI_GRID_COLUMNS
              ? prev - EMOJI_GRID_COLUMNS
              : Math.min(items.length - 1, prev + Math.floor((items.length - 1) / EMOJI_GRID_COLUMNS) * EMOJI_GRID_COLUMNS)
          );
        } else {
          setSelectedIndex((prev) => (prev - 1 + items.length) % items.length);
        }
        return;
      }

      if (isEmojiGrid && event.key === 'ArrowRight') {
        const input = inputRef.current;
        const atEnd =
          !input || (input.selectionStart === input.value.length && input.selectionEnd === input.value.length);
        if (atEnd && items.length > 0) {
          event.preventDefault();
          setSelectedIndex((prev) => (prev + 1) % items.length);
          return;
        }
      }

      if (isEmojiGrid && event.key === 'ArrowLeft') {
        const input = inputRef.current;
        const atEnd =
          !input || (input.selectionStart === input.value.length && input.selectionEnd === input.value.length);
        if (atEnd && items.length > 0 && selectedIndex > 0) {
          event.preventDefault();
          setSelectedIndex((prev) => (prev - 1 + items.length) % items.length);
          return;
        }
      }

      if (
        selectedItem &&
        selectedItem.category === 'clipboard' &&
        selectedItem.id !== 'clipboard:clear'
      ) {
        if (matchesHotkey(event, config.hotkeys.pinItem)) {
          event.preventDefault();
          void invoke<boolean>('toggle_clipboard_pin', { id: selectedItem.id })
            .then((pinned) => {
              showStatus(pinned ? 'Pinned clipboard entry' : 'Unpinned clipboard entry', 1600);
              setRefreshTick((tick) => tick + 1);
            })
            .catch((err) => {
              showStatus(err instanceof Error ? err.message : String(err), 2400);
            });
          return;
        }
        if (matchesHotkey(event, config.hotkeys.mergeClipboard)) {
          event.preventDefault();
          void invoke<string>('merge_clipboard_item', { id: selectedItem.id })
            .then(() => {
              showStatus('Merged with latest clipboard entry & copied', 1800);
              setRefreshTick((tick) => tick + 1);
            })
            .catch((err) => {
              showStatus(err instanceof Error ? err.message : String(err), 2400);
            });
          return;
        }
        if (matchesHotkey(event, config.hotkeys.deleteItem)) {
          event.preventDefault();
          void invoke('delete_clipboard_item', { id: selectedItem.id })
            .then(() => {
              showStatus('Deleted clipboard entry', 1600);
              setRefreshTick((tick) => tick + 1);
            })
            .catch((err) => {
              showStatus(err instanceof Error ? err.message : String(err), 2400);
            });
          return;
        }
      }

      // File Browser: Tab on a folder drills into that folder instead of asking Gemini
      if (
        event.key === 'Tab' &&
        selectedItem &&
        selectedItem.category === 'file' &&
        selectedItem.icon === 'dir' &&
        selectedItem.action.type === 'open_path'
      ) {
        event.preventDefault();
        const nextPath = selectedItem.action.payload.endsWith('/')
          ? selectedItem.action.payload
          : `${selectedItem.action.payload}/`;
        setQuery(nextPath);
        focusInput(false);
        return;
      }

      if (matchesHotkey(event, config.hotkeys.askGemini)) {
        event.preventDefault();
        if (!config.enabledPlugins.gemini) {
          showStatus('Gemini plugin is disabled (enable in Settings → Plugins & Health)', 2600);
          return;
        }
        const trimmed = query.trim();
        if (!trimmed || trimmed.toLowerCase() === geminiPrefix.toLowerCase()) {
          setQuery(geminiPrefixSpace);
          focusInput(false);
          return;
        }
        const stripped = stripGeminiPrefix(query);
        const prompt = stripped ?? trimmed;
        if (stripped === null) {
          setQuery(`${geminiPrefixSpace}${prompt}`);
        }
        void submitGemini(prompt);
        return;
      }

      if (
        selectedItem &&
        selectedItem.category === 'bitwarden' &&
        selectedItem.action.payload.startsWith('bitwarden:password:') &&
        matchesHotkey(event, config.hotkeys.totpAction)
      ) {
        event.preventDefault();
        const id = selectedItem.action.payload.slice('bitwarden:password:'.length);
        void executeItem(
          {
            ...selectedItem,
            action: { type: 'plugin', payload: `bitwarden:totp:${id}` },
          },
          false,
          false
        );
        return;
      }

      if (
        selectedItem &&
        selectedItem.id.startsWith('timer:active:') &&
        matchesHotkey(event, config.hotkeys.deleteItem)
      ) {
        event.preventDefault();
        void executeItem(selectedItem, false, false);
        return;
      }

      if (
        selectedItem &&
        selectedItem.id.startsWith('flights:saved:') &&
        matchesHotkey(event, config.hotkeys.deleteItem)
      ) {
        event.preventDefault();
        const removePayload = `flights:remove:${selectedItem.id.slice('flights:saved:'.length)}`;
        void executeItem(
          {
            ...selectedItem,
            action: { type: 'plugin', payload: removePayload },
          },
          false,
          false
        );
        return;
      }

      if (
        selectedItem &&
        selectedItem.category === 'file' &&
        selectedItem.action.type === 'open_path'
      ) {
        if (matchesHotkey(event, config.hotkeys.fileActions)) {
          event.preventDefault();
          setFilePane({
            mode: 'actions',
            path: selectedItem.action.payload,
            isDir: selectedItem.icon === 'dir',
          });
          return;
        }
        if (matchesHotkey(event, config.hotkeys.quickPreview)) {
          event.preventDefault();
          openFilePreview(selectedItem.action.payload);
          return;
        }
        if (matchesHotkey(event, config.hotkeys.stageFile)) {
          event.preventDefault();
          const targetPath = selectedItem.action.payload;
          setStagedFiles((prev) => {
            if (prev.includes(targetPath)) {
              showStatus('Removed from File Buffer', 1400);
              return prev.filter((p) => p !== targetPath);
            }
            showStatus(`Staged in File Buffer (${prev.length + 1})`, 1400);
            return [...prev, targetPath];
          });
          return;
        }
      }

      if (
        selectedItem &&
        selectedItem.category === 'file' &&
        matchesHotkey(event, config.hotkeys.openInGhostty)
      ) {
        event.preventDefault();
        void invoke<string>('open_in_ghostty', { path: selectedItem.action.payload })
          .then((msg) => {
            showStatus(msg, 1600);
            void hideWindow();
          })
          .catch((err) => {
            showStatus(err instanceof Error ? err.message : String(err), 2600);
          });
        return;
      }

      if (selectedItem && matchesHotkey(event, config.hotkeys.secondaryAction)) {
        event.preventDefault();
        const secondary =
          selectedItem.category === 'file' ||
          selectedItem.category === 'currency' ||
          selectedItem.category === 'bitwarden' ||
          selectedItem.category === 'flight' ||
          (selectedItem.category === 'system' &&
            selectedItem.action.payload.startsWith('system:quit:'));
        void executeItem(selectedItem, secondary, false);
        return;
      }

      if (event.key === 'Enter' && selectedItem) {
        event.preventDefault();
        void executeItem(selectedItem, false, false);
      }
    };

    window.addEventListener('keydown', handleKeyDown);
    return () => {
      window.removeEventListener('keydown', handleKeyDown);
    };
  }, [
    cancelGeminiStream,
    closeFilePane,
    closeTrackerPane,
    config.hotkeys,
    config.enabledPlugins.gemini,
    config.prefixes.gemini,
    config.showZeroQueryHome,
    copyText,
    executeItem,
    filePane,
    focusInput,
    gemini.isStreaming,
    gemini.markdown,
    gemini.open,
    helpOpen,
    hideWindow,
    homeStrip,
    isEmojiGrid,
    items.length,
    onboardingOpen,
    openFilePreview,
    pendingConfirm,
    query,
    refreshSecretStatuses,
    selectedIndex,
    selectedItem,
    settingsOpen,
    showStatus,
    showTodoistTokenBar,
    submitGemini,
    trackerPane,
  ]);

  return (
    <main className="w-[680px] p-1 bg-transparent select-none">
      <div
        ref={shellRef}
        data-theme={config.theme}
        data-monorail-stripe={config.monorailStripe}
        data-engaged={
          hasQuery ||
          settingsOpen ||
          onboardingOpen ||
          helpOpen ||
          gemini.open ||
          trackerPane !== null ||
          filePane !== null ||
          pendingConfirm !== null ||
          showTodoistTokenBar
        }
        className="communicore-shell w-full rounded-2xl overflow-hidden flex flex-col max-h-[512px]"
      >
        <EpcotBackdrop timeOfDayAtmosphere={config.timeOfDayAtmosphere} />
        <div className="relative z-10 flex flex-col w-full">
          <SearchBar
            ref={inputRef}
            query={query}
            onChange={(val) => {
              clearAutoHideTimer();
              historyIdxRef.current = -1;
              setPendingConfirm(null);
              setPendingBatchTrash(null);
              setShowTodoistTokenBar(false);
              setSettingsOpen(false);
              setHelpOpen(false);
              setOnboardingOpen(false);
              closeTrackerPane();
              closeFilePane();
              const gp = config.prefixes.gemini || '?';
              if (gemini.open && !val.trimStart().toLowerCase().startsWith(gp.toLowerCase())) {
                void cancelGeminiStream();
                setGemini(INITIAL_GEMINI_STATE);
              }
              setQuery(val);
            }}
            isLoading={
              isSearchingFiles ||
              isSearchingPlugin ||
              gemini.isStreaming ||
              trackerPane?.kind === 'loading'
            }
            activeMode={
              onboardingOpen
                ? 'SETUP'
                : helpOpen
                  ? 'HELP'
                  : settingsOpen
                    ? 'SETTINGS'
                : filePane
                  ? filePane.mode === 'preview'
                    ? 'PREVIEW'
                    : 'ACTIONS'
                  : trackerPane
                    ? trackerPane.kind === 'weather'
                      ? 'WEATHER'
                      : trackerPane.kind === 'dictionary'
                        ? 'DICT'
                        : trackerPane.kind === 'disney'
                          ? 'PARKS'
                          : 'FLIGHTS'
                    : gemini.open
                      ? 'GEMINI'
                      : null
            }
            prefixes={config.prefixes}
            settingsOpen={settingsOpen}
            onToggleSettings={() => {
              setSettingsOpen((prev) => {
                const next = !prev;
                if (next) {
                  void refreshSecretStatuses();
                } else {
                  focusInput(false);
                }
                return next;
              });
            }}
          />

        {pendingConfirm ? (
          <ConfirmDialog
            item={pendingConfirm}
            onConfirm={() => {
              if (pendingBatchTrash && pendingBatchTrash.length > 0) {
                const targets = pendingBatchTrash;
                setPendingConfirm(null);
                setPendingBatchTrash(null);
                void Promise.allSettled(
                  targets.map((path) => invoke<string>('trash_file_path', { path, confirmed: true }))
                ).then((results) => {
                  const okCount = results.filter((r) => r.status === 'fulfilled').length;
                  setStagedFiles((prev) => prev.filter((p) => !targets.includes(p)));
                  closeFilePane();
                  showStatus(`Moved ${okCount}/${targets.length} item(s) to Trash`, 2200);
                  setRefreshTick((t) => t + 1);
                  focusInput(false);
                });
                return;
              }
              void executeItem(pendingConfirm, false, true);
            }}
            onCancel={() => {
              setPendingConfirm(null);
              setPendingBatchTrash(null);
              focusInput(false);
            }}
          />
        ) : filePane ? (
          <FileActionsPane
            pane={filePane}
            onOpen={(path) => {
              void executeItem(
                {
                  id: `file:${path}`,
                  category: 'file',
                  title: path,
                  score: 900,
                  action: { type: 'open_path', payload: path },
                },
                false,
                false
              );
            }}
            onOpenGhostty={(path) => {
              void invoke<string>('open_in_ghostty', { path })
                .then((msg) => {
                  showStatus(msg, 1600);
                  void hideWindow();
                })
                .catch((err) => showStatus(err instanceof Error ? err.message : String(err), 2400));
            }}
            onReveal={(path) => {
              void executeItem(
                {
                  id: `file:reveal:${path}`,
                  category: 'file',
                  title: path,
                  score: 900,
                  action: { type: 'reveal_path', payload: path },
                },
                false,
                false
              );
            }}
            onPreview={(path) => openFilePreview(path)}
            onCopyText={(text, label) => {
              void copyText(text, label);
            }}
            onRename={async (path, newName) => {
              const msg = await invoke<string>('rename_file_path', { path, newName });
              showStatus(msg, 1800);
              setRefreshTick((t) => t + 1);
            }}
            onMove={async (path, destDir) => {
              const msg = await invoke<string>('move_file_path', { path, destDir });
              showStatus(msg, 1800);
              setRefreshTick((t) => t + 1);
            }}
            onCopyTo={async (path, destDir) => {
              const msg = await invoke<string>('copy_file_path', { path, destDir });
              showStatus(msg, 1800);
              setRefreshTick((t) => t + 1);
            }}
            onRequestTrash={(paths) => {
              setPendingBatchTrash(paths);
              setPendingConfirm({
                id: `file:trash:${paths.join(',')}`,
                category: 'file',
                title: paths.length === 1 ? 'Move to Trash' : `Move ${paths.length} Items to Trash`,
                subtitle:
                  paths.length === 1
                    ? `${paths[0]} will be moved to GNOME Trash.`
                    : `${paths.length} staged files will be moved to GNOME Trash.`,
                score: 1000,
                requiresConfirm: true,
                action: { type: 'execute', payload: `file:trash:${paths[0] ?? ''}` },
              });
            }}
            onClearBatch={() => setStagedFiles([])}
            onClose={() => {
              closeFilePane();
              focusInput(false);
            }}
          />
        ) : onboardingOpen ? (
          <OnboardingWizard
            config={config}
            onSaveConfig={async (next) => {
              const saved = await invoke<AppConfig>('save_config', { config: next });
              setConfig(saved);
              setRefreshTick((tick) => tick + 1);
            }}
            onFinish={() => {
              setOnboardingOpen(false);
              focusInput(false);
            }}
            onCopyText={(text, label) => {
              void copyText(text, `Copied ${label}`);
            }}
          />
        ) : helpOpen ? (
          <HelpPane
            config={config}
            onClose={() => {
              setHelpOpen(false);
              focusInput(false);
            }}
            onTryExample={(exampleQuery) => {
              setHelpOpen(false);
              setQuery(exampleQuery);
              focusInput(false);
            }}
          />
        ) : settingsOpen ? (
          <SettingsPane
            config={config}
            secretStatuses={secretStatuses}
            initialTab={settingsFocusSecret ? 'integrations' : undefined}
            highlightSecret={settingsFocusSecret}
            onSaveConfig={async (next) => {
              const saved = await invoke<AppConfig>('save_config', { config: next });
              setConfig(saved);
              setRefreshTick((tick) => tick + 1);
              return saved;
            }}
            onResetConfig={async () => {
              const reset = await invoke<AppConfig>('reset_config');
              setConfig(reset);
              setRefreshTick((tick) => tick + 1);
              return reset;
            }}
            onExportConfig={async () => {
              const json = await invoke<string>('export_config_json');
              await copyText(json, 'Exported config JSON to clipboard');
            }}
            onImportConfig={async (rawJson) => {
              const imported = await invoke<AppConfig>('import_config_json', { rawJson });
              setConfig(imported);
              setRefreshTick((tick) => tick + 1);
              return imported;
            }}
            onSaveSecret={async (service, value) => {
              await invoke('set_integration_secret', { service, value });
              await refreshSecretStatuses();
            }}
            onDeleteSecret={async (service) => {
              await invoke('delete_integration_secret', { service });
              await refreshSecretStatuses();
            }}
            onOpenWizard={() => {
              setSettingsOpen(false);
              setOnboardingOpen(true);
            }}
            onOpenHelp={() => {
              setSettingsOpen(false);
              setHelpOpen(true);
            }}
            onCopyText={(text, label) => {
              void copyText(text, `Copied ${label}`);
            }}
            onClose={() => {
              setSettingsOpen(false);
              setSettingsFocusSecret(null);
              focusInput(false);
            }}
          />
        ) : trackerPane ? (
          <TrackerDetailPane
            data={trackerPane}
            onOpenUrl={(url) => {
              void invoke('open_url', { url }).catch((err) => {
                const msg = err instanceof Error ? err.message : String(err);
                showStatus(`Could not open link: ${msg}`, 2600);
              });
            }}
            onCopyText={(text, label) => {
              void copyText(text, label);
            }}
            onLookupWord={(word) => {
              const reqId = ++trackerReqIdRef.current;
              setTrackerPane({ kind: 'loading', title: word });
              void invoke<DictionaryDetail>('lookup_dictionary_word', { word })
                .then((detail) => {
                  if (reqId !== trackerReqIdRef.current) return;
                  setTrackerPane({ kind: 'dictionary', detail });
                })
                .catch((err) => {
                  if (reqId !== trackerReqIdRef.current) return;
                  setTrackerPane({
                    kind: 'error',
                    title: word,
                    message: err instanceof Error ? err.message : String(err),
                  });
                });
            }}
            onOpenSettings={() => {
              closeTrackerPane();
              setSettingsOpen(true);
              void refreshSecretStatuses();
            }}
            onClose={() => {
              closeTrackerPane();
              focusInput(false);
            }}
          />
        ) : showTodoistTokenBar ? (
          <TodoistTokenBar
            hasToken={hasTodoistToken}
            onSave={async (token) => {
              await invoke('set_todoist_token', { token });
              setHasTodoistToken(true);
              setShowTodoistTokenBar(false);
              showStatus('Todoist token saved to GNOME Keyring', 1800);
              setRefreshTick((tick) => tick + 1);
              focusInput(false);
            }}
            onDelete={async () => {
              await invoke('delete_todoist_token');
              setHasTodoistToken(false);
              showStatus('Todoist token removed', 1800);
            }}
            onCancel={() => {
              setShowTodoistTokenBar(false);
              focusInput(false);
            }}
          />
        ) : gemini.open ? (
          <GeminiPreviewPane
            prompt={gemini.prompt}
            model={gemini.model}
            markdown={gemini.markdown}
            isStreaming={gemini.isStreaming}
            actions={gemini.actions}
            error={gemini.error}
            missingKey={gemini.missingKey}
            hasKey={hasGeminiKey}
            copiedNotice={statusMessage}
            onSaveApiKey={async (apiKey) => {
              await invoke('set_gemini_api_key', { apiKey });
              setHasGeminiKey(true);
              if (gemini.prompt) {
                void submitGemini(gemini.prompt);
              }
            }}
            onDeleteApiKey={async () => {
              await invoke('delete_gemini_api_key');
              setHasGeminiKey(false);
            }}
            onCopyText={(text, label) => copyText(text, label ?? 'Copied to clipboard')}
            onOpenUrl={(url) => {
              void invoke('open_url', { url }).catch((err) => {
                const msg = err instanceof Error ? err.message : String(err);
                showStatus(`Could not open link: ${msg}`, 2600);
              });
            }}
            onStop={() => void cancelGeminiStream()}
            onClose={() => {
              void cancelGeminiStream();
              setGemini(INITIAL_GEMINI_STATE);
              focusInput(false);
            }}
          />
        ) : hasQuery ? (
          <>
            {isEmojiGrid ? (
              <EmojiGrid
                items={items}
                selectedIndex={selectedIndex}
                onSelectIndex={setSelectedIndex}
                onExecuteItem={(item) => void executeItem(item, false, false)}
              />
            ) : (
              <ResultList
                items={items}
                selectedIndex={selectedIndex}
                query={query.trim()}
                isSearchingFiles={isSearchingFiles}
                onSelectIndex={setSelectedIndex}
                onExecuteItem={(item) => void executeItem(item, false, false)}
              />
            )}
            {stagedFiles.length > 0 ? (
              <div className="px-4 py-1.5 border-t border-epcot-ice/15 bg-epcot-cyan/10 flex items-center justify-between gap-2 text-[11px]">
                <span className="text-epcot-cyan font-medium">
                  File Buffer: {stagedFiles.length} item{stagedFiles.length === 1 ? '' : 's'} staged
                </span>
                <div className="flex items-center gap-1.5">
                  <button
                    type="button"
                    onClick={() => setFilePane({ mode: 'batch', paths: stagedFiles })}
                    className="px-2 py-0.5 rounded-md bg-epcot-cyan/20 border border-epcot-cyan/45 text-epcot-bright hover:bg-epcot-cyan/30"
                  >
                    Batch Actions
                  </button>
                  <button
                    type="button"
                    onClick={() => setStagedFiles([])}
                    className="px-2 py-0.5 rounded-md bg-white/[0.06] border border-white/15 text-epcot-muted hover:text-white"
                  >
                    Clear
                  </button>
                </div>
              </div>
            ) : null}
            <ActionBar
              selectedItem={selectedItem}
              statusMessage={statusMessage}
              totalResults={items.length}
              hotkeys={config.hotkeys}
              geminiEnabled={config.enabledPlugins.gemini}
              onOpenInGhostty={
                selectedItem?.category === 'file'
                  ? () => {
                      void invoke<string>('open_in_ghostty', {
                        path: selectedItem.action.payload,
                      })
                        .then((msg) => {
                          showStatus(msg, 1600);
                          void hideWindow();
                        })
                        .catch((err) => {
                          showStatus(err instanceof Error ? err.message : String(err), 2600);
                        });
                    }
                  : undefined
              }
            />
          </>
        ) : config.showZeroQueryHome ? (
          <ZeroQueryHome
            data={homeStrip}
            onExecuteItem={(item) => void executeItem(item, false, false)}
            onOpenWeather={() => {
              const reqId = ++trackerReqIdRef.current;
              setTrackerPane({ kind: 'loading', title: 'Current Location' });
              void invoke<WeatherDetail>('fetch_weather_detail', { city: null })
                .then((detail) => {
                  if (reqId !== trackerReqIdRef.current) return;
                  setTrackerPane({ kind: 'weather', detail });
                })
                .catch((err) => {
                  if (reqId !== trackerReqIdRef.current) return;
                  setTrackerPane({
                    kind: 'error',
                    title: 'Weather',
                    message: err instanceof Error ? err.message : String(err),
                  });
                });
            }}
            onOpenTimers={() => {
              setQuery(`${config.prefixes.timers || 'tm'} `);
              focusInput(false);
            }}
            onOpenSpotify={() => {
              setQuery(`${config.prefixes.spotify || 'sp'} `);
              focusInput(false);
            }}
            onOpenCalendar={() => {
              setQuery(`${config.prefixes.calendar || 'cal'} `);
              focusInput(false);
            }}
          />
        ) : null}
        </div>
      </div>
    </main>
  );
}

export default App;
