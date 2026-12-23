import { useCallback, useRef } from 'react';
import { LogicalSize } from '@tauri-apps/api/dpi';
import { getCurrentWindow } from '@tauri-apps/api/window';

const WINDOW_WIDTH = 680;
const MIN_WINDOW_HEIGHT = 76;
const MAX_WINDOW_HEIGHT = 520;

export function useWindowHeight(shellRef: React.RefObject<HTMLDivElement | null>) {
  const lastHeightRef = useRef<number>(0);

  return useCallback(() => {
    const el = shellRef.current;
    if (!el) return;
    const measured = Math.ceil(el.scrollHeight + 8);
    const clamped = Math.max(MIN_WINDOW_HEIGHT, Math.min(MAX_WINDOW_HEIGHT, measured));
    if (Math.abs(clamped - lastHeightRef.current) < 2) return;
    lastHeightRef.current = clamped;
    try {
      void getCurrentWindow().setSize(new LogicalSize(WINDOW_WIDTH, clamped));
    } catch {
      // Running outside Tauri webview (e.g. unit tests / Vite preview)
    }
  }, [shellRef]);
}
