interface BreadcrumbBarProps {
  segments: string[];
  onBack: () => void;
}

export function BreadcrumbBar({ segments, onBack }: BreadcrumbBarProps) {
  return (
    <nav
      aria-label="Breadcrumb"
      className="flex items-center justify-between gap-2 border-b border-epcot-ice/15 bg-black/20 px-4 py-1.5 text-[11px] text-epcot-muted"
    >
      <div className="flex items-center gap-1.5 min-w-0 truncate">
        <button
          type="button"
          onClick={onBack}
          className="text-epcot-cyan hover:text-white transition-colors shrink-0"
          aria-label="Back to results"
        >
          ← Back
        </button>
        <span className="opacity-40" aria-hidden="true">
          |
        </span>
        {segments.map((seg, idx) => {
          const isLast = idx === segments.length - 1;
          return (
            <span key={`${seg}-${idx}`} className="flex items-center gap-1.5 min-w-0">
              {idx > 0 && (
                <span className="opacity-40" aria-hidden="true">
                  ›
                </span>
              )}
              <span
                className={
                  isLast
                    ? 'truncate font-medium text-epcot-text'
                    : 'truncate text-epcot-muted'
                }
              >
                {seg}
              </span>
            </span>
          );
        })}
      </div>
      <span className="shrink-0 flex items-center gap-1 text-[10px]">
        <kbd className="keycap px-1 py-0.5 rounded font-mono text-[9.5px]">Esc</kbd>
        <span>Back</span>
      </span>
    </nav>
  );
}
