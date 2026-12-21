import { useEffect, useRef } from 'react';
import type { LauncherItem } from '../types/commands';
import { ResultItem } from './ResultItem';

interface ResultListProps {
  items: LauncherItem[];
  selectedIndex: number;
  query: string;
  isSearchingFiles: boolean;
  onSelectIndex: (index: number) => void;
  onExecuteItem: (item: LauncherItem) => void;
}

export function ResultList({
  items,
  selectedIndex,
  query,
  isSearchingFiles,
  onSelectIndex,
  onExecuteItem,
}: ResultListProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    const container = containerRef.current;
    if (!container) return;
    const selectedEl = container.querySelector<HTMLElement>('[aria-selected="true"]');
    if (selectedEl) {
      selectedEl.scrollIntoView({ block: 'nearest' });
    }
  }, [selectedIndex, items.length]);

  if (items.length === 0) {
    return (
      <div>
        <div className="epcot-divider" />
        <div className="px-4 py-5 flex items-center justify-between text-[13px] text-epcot-muted">
          <span>
            {isSearchingFiles
              ? `Searching files for "${query}"...`
              : `No local matches for "${query}".`}
          </span>
          <span className="text-[11.5px] text-epcot-lavender flex items-center gap-1.5">
            <kbd className="keycap px-1.5 py-0.5 rounded font-mono text-[10px]">Tab</kbd>
            Ask Gemini
          </span>
        </div>
      </div>
    );
  }

  return (
    <div>
      <div className="epcot-divider" />
      <div
        ref={containerRef}
        role="listbox"
        aria-label="Search results"
        className="px-2.5 py-2 max-h-[396px] overflow-y-auto communicore-scroll flex flex-col gap-0.5"
      >
        {items.map((item, index) => (
          <ResultItem
            key={item.id}
            item={item}
            selected={index === selectedIndex}
            onSelect={() => onSelectIndex(index)}
            onExecute={() => onExecuteItem(item)}
          />
        ))}
      </div>
    </div>
  );
}
