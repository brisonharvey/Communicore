import { useEffect, useRef } from 'react';
import type { LauncherItem } from '../types/commands';

export const EMOJI_GRID_COLUMNS = 8;

interface EmojiGridProps {
  items: LauncherItem[];
  selectedIndex: number;
  onSelectIndex: (index: number) => void;
  onExecuteItem: (item: LauncherItem) => void;
}

export function EmojiGrid({
  items,
  selectedIndex,
  onSelectIndex,
  onExecuteItem,
}: EmojiGridProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const selectedItem = items[selectedIndex] ?? null;

  useEffect(() => {
    const container = containerRef.current;
    if (!container) return;
    const selectedEl = container.querySelector<HTMLElement>('[aria-selected="true"]');
    if (selectedEl) {
      selectedEl.scrollIntoView({ block: 'nearest' });
    }
  }, [selectedIndex, items.length]);

  return (
    <div>
      <div className="epcot-divider" />
      <div
        ref={containerRef}
        role="listbox"
        aria-label="Emoji picker"
        className="px-3 py-2.5 max-h-[346px] overflow-y-auto communicore-scroll grid grid-cols-8 gap-1.5"
      >
        {items.map((item, idx) => {
          const selected = idx === selectedIndex;
          return (
            <button
              key={item.id}
              type="button"
              role="option"
              aria-selected={selected}
              title={item.subtitle ?? item.title}
              onMouseEnter={() => onSelectIndex(idx)}
              onClick={() => onExecuteItem(item)}
              className={`h-12 rounded-xl flex items-center justify-center text-[25px] leading-none transition-all border ${
                selected
                  ? 'epcot-row-selected border-epcot-lavender/50 scale-[1.06]'
                  : 'bg-slate-900/35 border-white/[0.06] hover:bg-white/[0.07]'
              }`}
            >
              {item.title}
            </button>
          );
        })}
      </div>

      {selectedItem ? (
        <div className="px-4 py-1.5 border-t border-white/[0.06] bg-black/20 flex items-center justify-between text-[12px]">
          <span className="flex items-center gap-2 min-w-0 truncate">
            <span className="text-[18px] leading-none">{selectedItem.title}</span>
            <span className="text-epcot-bright font-medium truncate">
              {selectedItem.subtitle ?? selectedItem.title}
            </span>
          </span>
          <span className="text-[10.5px] text-epcot-muted shrink-0">←↑↓→ Browse · ↵ Copy</span>
        </div>
      ) : null}
    </div>
  );
}
