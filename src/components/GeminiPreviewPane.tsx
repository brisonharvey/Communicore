import { Fragment, type ReactNode, useEffect, useRef, useState } from 'react';
import type { GeminiActionNotice } from '../types/commands';
import { BreadcrumbBar } from './BreadcrumbBar';

interface GeminiPreviewPaneProps {
  prompt: string;
  model: string;
  markdown: string;
  isStreaming: boolean;
  actions: GeminiActionNotice[];
  error: string | null;
  missingKey: boolean;
  hasKey: boolean | null;
  copiedNotice: string | null;
  onSaveApiKey: (apiKey: string) => Promise<void>;
  onDeleteApiKey: () => Promise<void>;
  onCopyText: (text: string, label?: string) => Promise<boolean>;
  onOpenUrl: (url: string) => void;
  onStop: () => void;
  onClose: () => void;
}

function ClipboardIcon({ copied }: { copied: boolean }) {
  if (copied) {
    return (
      <svg
        viewBox="0 0 24 24"
        className="w-3.5 h-3.5 text-epcot-emerald"
        fill="none"
        stroke="currentColor"
        strokeWidth="2.2"
        strokeLinecap="round"
        strokeLinejoin="round"
        aria-hidden="true"
      >
        <path d="M5 13l4 4L19 7" />
      </svg>
    );
  }
  return (
    <svg
      viewBox="0 0 24 24"
      className="w-3.5 h-3.5"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.9"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <rect x="9" y="9" width="13" height="13" rx="2.5" />
      <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" />
    </svg>
  );
}

function renderInline(text: string, onOpenUrl: (url: string) => void): ReactNode[] {
  const nodes: ReactNode[] = [];
  const tokenRegex = /(`[^`]+`|\*\*[^*]+\*\*|\*[^*]+\*|\[[^\]]+\]\(https?:\/\/[^)\s]+\))/g;
  let lastIndex = 0;
  let match: RegExpExecArray | null;
  let keyCounter = 0;

  while ((match = tokenRegex.exec(text)) !== null) {
    if (match.index > lastIndex) {
      nodes.push(text.slice(lastIndex, match.index));
    }

    const token = match[0];
    const key = `tok-${keyCounter++}`;

    if (token.startsWith('`') && token.endsWith('`')) {
      nodes.push(
        <code
          key={key}
          className="px-1.5 py-0.5 rounded bg-white/10 border border-white/10 font-mono text-[12px] text-epcot-cyan"
        >
          {token.slice(1, -1)}
        </code>
      );
    } else if (token.startsWith('**') && token.endsWith('**')) {
      nodes.push(
        <strong key={key} className="font-semibold text-white">
          {token.slice(2, -2)}
        </strong>
      );
    } else if (token.startsWith('*') && token.endsWith('*')) {
      nodes.push(
        <em key={key} className="italic text-epcot-text/95">
          {token.slice(1, -1)}
        </em>
      );
    } else if (token.startsWith('[')) {
      const linkMatch = /^\[([^\]]+)\]\((https?:\/\/[^)\s]+)\)$/.exec(token);
      if (linkMatch && linkMatch[2]) {
        const href = linkMatch[2];
        nodes.push(
          <a
            key={key}
            href={href}
            onClick={(event) => {
              event.preventDefault();
              onOpenUrl(href);
            }}
            className="text-epcot-cyan underline decoration-epcot-cyan/50 hover:text-white cursor-pointer"
          >
            {linkMatch[1]}
          </a>
        );
      } else {
        nodes.push(token);
      }
    }

    lastIndex = match.index + token.length;
  }

  if (lastIndex < text.length) {
    nodes.push(text.slice(lastIndex));
  }

  return nodes;
}

function renderMarkdown(
  markdown: string,
  onOpenUrl: (url: string) => void,
  copiedCodeKey: string | null,
  onCopyCode: (codeKey: string, code: string) => void
): ReactNode {
  const blocks: ReactNode[] = [];
  const lines = markdown.replace(/\r\n/g, '\n').split('\n');
  let i = 0;
  let blockKey = 0;

  while (i < lines.length) {
    const line = lines[i] ?? '';

    // Fenced code block with per-block copy button
    if (line.trimStart().startsWith('```')) {
      const lang = line.trimStart().slice(3).trim();
      const codeLines: string[] = [];
      i += 1;
      while (i < lines.length && !(lines[i] ?? '').trimStart().startsWith('```')) {
        codeLines.push(lines[i] ?? '');
        i += 1;
      }
      if (i < lines.length) {
        i += 1; // skip closing fence
      }
      const codeText = codeLines.join('\n');
      const key = `code-${blockKey++}`;
      const isCodeCopied = copiedCodeKey === key;

      blocks.push(
        <div
          key={key}
          className="my-2 rounded-xl overflow-hidden border border-epcot-ice/15 bg-black/45"
        >
          <div className="px-3 py-1 border-b border-white/[0.08] flex items-center justify-between gap-2">
            <span className="text-[10px] uppercase tracking-[0.12em] text-epcot-muted font-mono">
              {lang || 'code'}
            </span>
            <button
              type="button"
              onClick={() => onCopyCode(key, codeText)}
              className={`inline-flex items-center gap-1 px-2 py-0.5 rounded-md text-[10.5px] border transition-colors ${
                isCodeCopied
                  ? 'bg-emerald-500/15 border-epcot-emerald/45 text-epcot-emerald'
                  : 'bg-slate-900/50 border-epcot-ice/20 text-epcot-muted hover:text-white hover:border-epcot-cyan/45'
              }`}
            >
              <ClipboardIcon copied={isCodeCopied} />
              {isCodeCopied ? 'Copied' : 'Copy'}
            </button>
          </div>
          <pre className="p-3 overflow-x-auto text-[12px] leading-relaxed font-mono text-epcot-text/95">
            <code>{codeText}</code>
          </pre>
        </div>
      );
      continue;
    }

    // Blank line
    if (!line.trim()) {
      i += 1;
      continue;
    }

    // Headings
    const headingMatch = /^(#{1,3})\s+(.+)$/.exec(line.trim());
    if (headingMatch) {
      const level = headingMatch[1]?.length ?? 1;
      const content = headingMatch[2] ?? '';
      const headingClass =
        level === 1
          ? 'text-[15.5px] font-semibold text-white mt-2 mb-1'
          : level === 2
            ? 'text-[14.5px] font-semibold text-white mt-2 mb-1'
            : 'text-[13.5px] font-semibold text-epcot-cyan mt-1.5 mb-1';
      blocks.push(
        <div key={`b-${blockKey++}`} className={headingClass}>
          {renderInline(content, onOpenUrl)}
        </div>
      );
      i += 1;
      continue;
    }

    // Bullet list
    if (/^\s*[-*]\s+/.test(line)) {
      const listItems: string[] = [];
      while (i < lines.length && /^\s*[-*]\s+/.test(lines[i] ?? '')) {
        listItems.push((lines[i] ?? '').replace(/^\s*[-*]\s+/, ''));
        i += 1;
      }
      blocks.push(
        <ul key={`b-${blockKey++}`} className="my-1.5 pl-4 space-y-1 list-disc text-epcot-text/95">
          {listItems.map((itemText, idx) => (
            <li key={idx} className="leading-relaxed">
              {renderInline(itemText, onOpenUrl)}
            </li>
          ))}
        </ul>
      );
      continue;
    }

    // Ordered list
    if (/^\s*\d+\.\s+/.test(line)) {
      const listItems: string[] = [];
      while (i < lines.length && /^\s*\d+\.\s+/.test(lines[i] ?? '')) {
        listItems.push((lines[i] ?? '').replace(/^\s*\d+\.\s+/, ''));
        i += 1;
      }
      blocks.push(
        <ol key={`b-${blockKey++}`} className="my-1.5 pl-4 space-y-1 list-decimal text-epcot-text/95">
          {listItems.map((itemText, idx) => (
            <li key={idx} className="leading-relaxed">
              {renderInline(itemText, onOpenUrl)}
            </li>
          ))}
        </ol>
      );
      continue;
    }

    // Paragraph (coalesce adjacent plain lines)
    const paraLines: string[] = [];
    while (
      i < lines.length &&
      (lines[i] ?? '').trim().length > 0 &&
      !(lines[i] ?? '').trimStart().startsWith('```') &&
      !/^#{1,3}\s+/.test((lines[i] ?? '').trim()) &&
      !/^\s*[-*]\s+/.test(lines[i] ?? '') &&
      !/^\s*\d+\.\s+/.test(lines[i] ?? '')
    ) {
      paraLines.push(lines[i] ?? '');
      i += 1;
    }

    blocks.push(
      <p key={`b-${blockKey++}`} className="my-1.5 leading-relaxed text-epcot-text/95">
        {paraLines.map((pl, idx) => (
          <Fragment key={idx}>
            {idx > 0 ? <br /> : null}
            {renderInline(pl, onOpenUrl)}
          </Fragment>
        ))}
      </p>
    );
  }

  return blocks;
}

export function GeminiPreviewPane({
  prompt,
  model,
  markdown,
  isStreaming,
  actions,
  error,
  missingKey,
  hasKey,
  copiedNotice,
  onSaveApiKey,
  onDeleteApiKey,
  onCopyText,
  onOpenUrl,
  onStop,
  onClose,
}: GeminiPreviewPaneProps) {
  const [showKeyForm, setShowKeyForm] = useState(missingKey);
  const [apiKeyInput, setApiKeyInput] = useState('');
  const [keyBusy, setKeyBusy] = useState(false);
  const [keyFeedback, setKeyFeedback] = useState<string | null>(null);
  const [copiedResponse, setCopiedResponse] = useState(false);
  const [copiedCodeKey, setCopiedCodeKey] = useState<string | null>(null);

  const bodyRef = useRef<HTMLDivElement | null>(null);
  const copiedTimerRef = useRef<number | null>(null);
  const codeTimerRef = useRef<number | null>(null);

  const hasResponse = markdown.trim().length > 0;

  useEffect(() => {
    if (missingKey) {
      setShowKeyForm(true);
    }
  }, [missingKey]);

  useEffect(() => {
    setCopiedResponse(false);
    setCopiedCodeKey(null);
  }, [prompt]);

  useEffect(() => {
    const el = bodyRef.current;
    if (el && isStreaming) {
      el.scrollTop = el.scrollHeight;
    }
  }, [markdown, actions.length, isStreaming]);

  useEffect(() => {
    return () => {
      if (copiedTimerRef.current !== null) window.clearTimeout(copiedTimerRef.current);
      if (codeTimerRef.current !== null) window.clearTimeout(codeTimerRef.current);
    };
  }, []);

  const handleCopyFullResponse = async () => {
    if (!hasResponse) return;
    const ok = await onCopyText(markdown, 'Copied response to clipboard');
    if (ok) {
      setCopiedResponse(true);
      if (copiedTimerRef.current !== null) window.clearTimeout(copiedTimerRef.current);
      copiedTimerRef.current = window.setTimeout(() => {
        setCopiedResponse(false);
        copiedTimerRef.current = null;
      }, 1800);
    }
  };

  const handleCopyCodeBlock = async (codeKey: string, code: string) => {
    const ok = await onCopyText(code, 'Copied code block');
    if (ok) {
      setCopiedCodeKey(codeKey);
      if (codeTimerRef.current !== null) window.clearTimeout(codeTimerRef.current);
      codeTimerRef.current = window.setTimeout(() => {
        setCopiedCodeKey(null);
        codeTimerRef.current = null;
      }, 1800);
    }
  };

  const handleSaveKey = async () => {
    const trimmed = apiKeyInput.trim();
    if (!trimmed) return;
    setKeyBusy(true);
    setKeyFeedback(null);
    try {
      await onSaveApiKey(trimmed);
      setApiKeyInput('');
      setShowKeyForm(false);
      setKeyFeedback('Saved to GNOME Keyring.');
    } catch (err) {
      setKeyFeedback(err instanceof Error ? err.message : String(err));
    } finally {
      setKeyBusy(false);
    }
  };

  const handleDeleteKey = async () => {
    setKeyBusy(true);
    setKeyFeedback(null);
    try {
      await onDeleteApiKey();
      setKeyFeedback('Removed key from GNOME Keyring.');
    } catch (err) {
      setKeyFeedback(err instanceof Error ? err.message : String(err));
    } finally {
      setKeyBusy(false);
    }
  };

  const isResponseCopied = copiedResponse || copiedNotice === 'Copied response to clipboard';

  return (
    <section
      aria-label="Gemini response preview"
      className="epcot-enter flex flex-col max-h-[440px]"
    >
      <div className="epcot-divider" />
      <BreadcrumbBar
        segments={['Home', 'Gemini', prompt.slice(0, 32) || 'Assistant']}
        onBack={onClose}
      />
      <header className="px-3 pt-2.5 pb-2">
        <div className="epcot-section-bar px-3 py-1.5 flex items-center justify-between gap-3">
          <div className="flex items-center gap-2 min-w-0">
            <span
              className={`w-2 h-2 rounded-full shrink-0 ${
                isStreaming
                  ? 'bg-epcot-pink animate-pulse shadow-[0_0_10px_rgba(244,114,182,0.95)]'
                  : error
                    ? 'bg-epcot-rose'
                    : 'epcot-status-dot'
              }`}
            />
            <span className="epcot-title text-[10.5px] text-epcot-bright shrink-0">
              GEMINI
            </span>
            <span className="text-[12px] text-epcot-muted truncate">{prompt}</span>
          </div>

          <div className="flex items-center gap-1.5 shrink-0">
            {isStreaming ? (
              <button
                type="button"
                onClick={onStop}
                className="px-2 py-0.5 rounded-md text-[11px] bg-rose-500/20 border border-epcot-rose/40 text-rose-200 hover:bg-rose-500/30"
              >
                Stop
              </button>
            ) : null}

            {hasResponse ? (
              <button
                type="button"
                onClick={() => void handleCopyFullResponse()}
                className={`inline-flex items-center gap-1 px-2 py-0.5 rounded-md text-[11px] border transition-colors ${
                  isResponseCopied
                    ? 'bg-emerald-500/15 border-epcot-emerald/45 text-epcot-emerald'
                    : 'bg-slate-900/45 border-epcot-ice/20 text-epcot-text/90 hover:border-epcot-cyan/45'
                }`}
              >
                <ClipboardIcon copied={isResponseCopied} />
                {isResponseCopied ? 'Copied' : 'Copy'}
              </button>
            ) : null}

            <button
              type="button"
              onClick={() => setShowKeyForm((prev) => !prev)}
              className={`px-2 py-0.5 rounded-md text-[11px] border ${
                hasKey === false
                  ? 'bg-epcot-pink/15 border-epcot-pink/40 text-epcot-pink'
                  : 'bg-slate-900/45 border-epcot-ice/20 text-epcot-muted hover:text-white'
              }`}
            >
              API Key
            </button>

            <button
              type="button"
              onClick={onClose}
              className="px-2 py-0.5 rounded-md text-[11px] bg-slate-900/45 border border-epcot-ice/20 text-epcot-muted hover:text-white"
            >
              Back
            </button>
          </div>
        </div>
      </header>

      {showKeyForm ? (
        <div className="px-4 py-3 border-b border-white/[0.08] bg-epcot-surface/80 flex flex-col gap-2">
          <div className="flex items-center justify-between text-[11.5px]">
            <span className="text-epcot-text font-medium">
              GNOME Keyring · Gemini API Key
            </span>
            <span className="text-epcot-muted">
              {hasKey ? 'Key stored securely' : 'No key stored'}
            </span>
          </div>
          <div className="flex items-center gap-2">
            <input
              type="password"
              value={apiKeyInput}
              onChange={(event) => setApiKeyInput(event.target.value)}
              onKeyDown={(event) => {
                event.stopPropagation();
                if (event.key === 'Enter') {
                  event.preventDefault();
                  void handleSaveKey();
                } else if (event.key === 'Escape') {
                  event.preventDefault();
                  setShowKeyForm(false);
                }
              }}
              placeholder="Paste Gemini API key (stored in GNOME Keyring)..."
              autoComplete="off"
              className="flex-1 min-w-0 px-3 py-1.5 rounded-lg bg-black/40 border border-white/15 text-[12.5px] text-white placeholder:text-epcot-muted/70 outline-none focus:border-epcot-cyan/60"
            />
            <button
              type="button"
              disabled={keyBusy || apiKeyInput.trim().length === 0}
              onClick={() => void handleSaveKey()}
              className="px-3 py-1.5 rounded-lg text-[12px] font-medium bg-epcot-cyan/20 border border-epcot-cyan/40 text-epcot-cyan hover:bg-epcot-cyan/30 disabled:opacity-40"
            >
              Save
            </button>
            {hasKey ? (
              <button
                type="button"
                disabled={keyBusy}
                onClick={() => void handleDeleteKey()}
                className="px-2.5 py-1.5 rounded-lg text-[12px] bg-rose-500/15 border border-rose-400/30 text-rose-200 hover:bg-rose-500/25 disabled:opacity-40"
              >
                Remove
              </button>
            ) : null}
          </div>
          {keyFeedback ? <p className="text-[11px] text-epcot-cyan">{keyFeedback}</p> : null}
        </div>
      ) : null}

      <div
        ref={bodyRef}
        className="px-4 py-3 overflow-y-auto communicore-scroll text-[13.5px] select-text space-y-2.5"
      >
        {actions.length > 0 ? (
          <div className="flex flex-col gap-1.5">
            {actions.map((action) => (
              <div
                key={action.id}
                className={`px-3 py-2 rounded-xl border text-[12.5px] flex items-center justify-between gap-2 ${
                  action.kind === 'system'
                    ? 'bg-emerald-500/10 border-emerald-400/30 text-emerald-200'
                    : 'bg-epcot-indigo/10 border-epcot-indigo/30 text-indigo-200'
                }`}
              >
                <span>{action.message}</span>
                <span className="text-[10px] uppercase tracking-[0.1em] opacity-80 font-mono shrink-0">
                  {action.title}
                </span>
              </div>
            ))}
          </div>
        ) : null}

        {error ? (
          <div className="px-3 py-2.5 rounded-xl border border-rose-400/30 bg-rose-500/10 text-rose-200 text-[12.5px]">
            {error}
          </div>
        ) : null}

        {hasResponse ? (
          <div className="text-epcot-text">
            {renderMarkdown(markdown, onOpenUrl, copiedCodeKey, (codeKey, code) => {
              void handleCopyCodeBlock(codeKey, code);
            })}
          </div>
        ) : isStreaming ? (
          <div className="flex items-center gap-2 text-epcot-muted text-[13px] py-2">
            <span className="w-3.5 h-3.5 rounded-full border-2 border-epcot-indigo/30 border-t-epcot-indigo animate-spin" />
            Thinking…
          </div>
        ) : actions.length === 0 && !error ? (
          <div className="text-epcot-muted text-[13px] py-2">
            Press <kbd className="keycap px-1 py-0.5 rounded font-mono text-[10px]">↵</kbd> to
            submit a prompt to Gemini.
          </div>
        ) : null}

        {isStreaming && hasResponse ? (
          <span
            className="inline-block w-2 h-4 align-middle bg-epcot-cyan/80 animate-pulse rounded-sm"
            aria-hidden="true"
          />
        ) : null}

        {!isStreaming && hasResponse ? (
          <div className="pt-2 mt-1 border-t border-epcot-ice/10 flex items-center justify-between gap-2 select-none">
            <button
              type="button"
              onClick={() => void handleCopyFullResponse()}
              className={`inline-flex items-center gap-2 px-3 py-1.5 rounded-lg text-[12px] font-medium border transition-all ${
                isResponseCopied
                  ? 'bg-emerald-500/15 border-epcot-emerald/45 text-epcot-emerald shadow-[0_0_12px_rgba(74,222,128,0.2)]'
                  : 'epcot-section-bar text-epcot-bright hover:border-epcot-cyan/50 hover:text-white'
              }`}
            >
              <ClipboardIcon copied={isResponseCopied} />
              {isResponseCopied ? 'Copied to clipboard' : 'Copy Response'}
            </button>
            <span className="text-[11px] text-epcot-muted flex items-center gap-1.5">
              <kbd className="keycap px-1.5 py-0.5 rounded font-mono text-[10px] text-epcot-text/90">
                Ctrl+C
              </kbd>
              Copy anytime
            </span>
          </div>
        ) : null}
      </div>

      <footer className="epcot-footer h-[34px] shrink-0 border-t border-epcot-ice/15 px-4 flex items-center justify-between text-[11px] text-epcot-muted">
        <span className="flex items-center gap-2 min-w-0 truncate">
          <span className="epcot-status-dot w-2 h-2 rounded-full shrink-0" aria-hidden="true" />
          {copiedNotice ? (
            <span className="text-epcot-emerald font-medium truncate">{copiedNotice}</span>
          ) : isStreaming ? (
            `Streaming from ${model}…`
          ) : (
            `${model} · GNOME Keyring`
          )}
        </span>
        <span className="flex items-center gap-3 shrink-0">
          {!isStreaming && hasResponse ? (
            <button
              type="button"
              onClick={() => void handleCopyFullResponse()}
              className="flex items-center gap-1 hover:text-white transition-colors"
            >
              <kbd className="keycap px-1 py-0.5 rounded font-mono text-[10px] text-epcot-text/90">
                Ctrl+C
              </kbd>
              {isResponseCopied ? 'Copied' : 'Copy'}
            </button>
          ) : null}
          <span className="flex items-center gap-1">
            <kbd className="keycap px-1 py-0.5 rounded font-mono text-[10px] text-epcot-text/90">
              Esc
            </kbd>
            {isStreaming ? 'Stop' : 'Back'}
          </span>
        </span>
      </footer>
    </section>
  );
}
