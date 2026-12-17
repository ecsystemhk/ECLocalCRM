import React, { useCallback, useEffect, useRef, useState } from 'react';

interface ResizableSplitPaneProps {
  storageKey: string;
  defaultLeftPct?: number;
  minLeftPct?: number;
  maxLeftPct?: number;
  left: React.ReactNode;
  right: React.ReactNode;
  stickyRight?: boolean;
  testId?: string;
}

export function ResizableSplitPane({
  storageKey,
  defaultLeftPct = 50,
  minLeftPct = 25,
  maxLeftPct = 75,
  left,
  right,
  stickyRight = true,
  testId = 'resizable-split-pane',
}: ResizableSplitPaneProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const [isDragging, setIsDragging] = useState(false);
  const [leftPct, setLeftPct] = useState<number>(() => {
    try {
      const saved = window.localStorage.getItem(`ec_split_${storageKey}`);
      if (saved) {
        const parsed = parseFloat(saved);
        if (!Number.isNaN(parsed) && parsed >= minLeftPct && parsed <= maxLeftPct) {
          return parsed;
        }
      }
    } catch {
      // ignore storage errors
    }
    return defaultLeftPct;
  });

  const updatePctFromClientX = useCallback(
    (clientX: number) => {
      const el = containerRef.current;
      if (!el) return;
      const rect = el.getBoundingClientRect();
      if (rect.width <= 0) return;
      const rawPct = ((clientX - rect.left) / rect.width) * 100;
      const clamped = Math.max(minLeftPct, Math.min(maxLeftPct, Math.round(rawPct * 10) / 10));
      setLeftPct(clamped);
      try {
        window.localStorage.setItem(`ec_split_${storageKey}`, String(clamped));
      } catch {
        // ignore storage errors
      }
    },
    [maxLeftPct, minLeftPct, storageKey],
  );

  useEffect(() => {
    if (!isDragging) return;

    function onMouseMove(e: MouseEvent) {
      e.preventDefault();
      updatePctFromClientX(e.clientX);
    }

    function onMouseUp() {
      setIsDragging(false);
    }

    document.body.style.cursor = 'col-resize';
    document.body.style.userSelect = 'none';
    window.addEventListener('mousemove', onMouseMove);
    window.addEventListener('mouseup', onMouseUp);

    return () => {
      document.body.style.cursor = '';
      document.body.style.userSelect = '';
      window.removeEventListener('mousemove', onMouseMove);
      window.removeEventListener('mouseup', onMouseUp);
    };
  }, [isDragging, updatePctFromClientX]);

  function handleReset() {
    setLeftPct(defaultLeftPct);
    try {
      window.localStorage.removeItem(`ec_split_${storageKey}`);
    } catch {
      // ignore
    }
  }

  return (
    <div
      ref={containerRef}
      data-testid={testId}
      className="flex flex-col gap-4 lg:flex-row lg:items-start lg:gap-0"
    >
      {/* Left Pane */}
      <div
        className="w-full min-w-0 lg:w-[var(--split-left-pct)] lg:shrink-0"
        style={{ '--split-left-pct': `${leftPct}%` } as React.CSSProperties}
      >
        {left}
      </div>

      {/* Draggable Vertical Splitter Handle (Desktop lg+) */}
      <div
        role="separator"
        aria-orientation="vertical"
        aria-valuenow={Math.round(leftPct)}
        aria-valuemin={minLeftPct}
        aria-valuemax={maxLeftPct}
        data-testid={`${testId}-splitter`}
        onMouseDown={(e) => {
          e.preventDefault();
          setIsDragging(true);
        }}
        onDoubleClick={handleReset}
        className="group relative hidden w-4 shrink-0 cursor-col-resize select-none items-center justify-center self-stretch lg:flex"
      >
        <div
          className={`h-full w-[2px] rounded-full transition-colors ${
            isDragging ? 'bg-blue-600' : 'bg-slate-200/80 group-hover:bg-blue-400'
          }`}
        />
        <div
          className={`absolute top-24 flex h-9 w-2.5 flex-col items-center justify-center gap-0.5 rounded-full border shadow-sm transition-colors ${
            isDragging
              ? 'border-blue-600 bg-blue-600 text-white'
              : 'border-slate-300 bg-white text-slate-400 group-hover:border-blue-400 group-hover:bg-blue-50'
          }`}
        >
          <span className="h-0.5 w-0.5 rounded-full bg-current" />
          <span className="h-0.5 w-0.5 rounded-full bg-current" />
          <span className="h-0.5 w-0.5 rounded-full bg-current" />
        </div>
      </div>

      {/* Right Pane */}
      <div
        className={`w-full min-w-0 lg:flex-1 ${
          stickyRight ? 'lg:sticky lg:top-4' : ''
        }`}
      >
        {right}
      </div>
    </div>
  );
}
