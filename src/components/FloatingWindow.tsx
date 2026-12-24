import React, { useEffect, useRef, useState } from 'react';

type ResizeDir = 'n' | 's' | 'e' | 'w' | 'ne' | 'nw' | 'se' | 'sw';

const RESIZE_CURSORS: Record<ResizeDir, string> = {
  n: 'ns-resize',
  s: 'ns-resize',
  e: 'ew-resize',
  w: 'ew-resize',
  ne: 'nesw-resize',
  sw: 'nesw-resize',
  nw: 'nwse-resize',
  se: 'nwse-resize',
};

interface FloatingWindowProps {
  title: string;
  initialWidth: number;
  initialHeight: number;
  minWidth?: number;
  minHeight?: number;
  headerLeft?: React.ReactNode;
  headerRight?: React.ReactNode;
  className?: string;
  onClose: () => void;
  children: React.ReactNode;
}

function getUiZoom(): number {
  const raw = getComputedStyle(document.documentElement).getPropertyValue('--ui-zoom').trim();
  const parsed = parseFloat(raw);
  return Number.isFinite(parsed) && parsed > 0 ? parsed : 1;
}

export const FloatingWindow: React.FC<FloatingWindowProps> = ({
  title,
  initialWidth,
  initialHeight,
  minWidth = 460,
  minHeight = 320,
  headerLeft,
  headerRight,
  className = '',
  onClose,
  children,
}) => {
  const clampRectToViewport = (r: { x: number; y: number; w: number; h: number }) => {
    const z = getUiZoom();
    const vw = window.innerWidth / z;
    const vh = window.innerHeight / z;
    const maxW = Math.max(minWidth, vw - 16);
    const maxH = Math.max(minHeight, vh - 16);
    const w = Math.min(r.w, maxW);
    const h = Math.min(r.h, maxH);
    const x = Math.max(8, Math.min(Math.max(8, vw - w - 8), r.x));
    const y = Math.max(8, Math.min(Math.max(8, vh - h - 8), r.y));
    return { x, y, w, h };
  };

  const getInitialRect = () => {
    const z = getUiZoom();
    const vw = window.innerWidth / z;
    const vh = window.innerHeight / z;
    const w = Math.min(initialWidth, Math.max(minWidth, vw - 28));
    const h = Math.min(initialHeight, Math.max(minHeight, vh - 28));
    return {
      x: Math.max(12, Math.round((vw - w) / 2)),
      y: Math.max(12, Math.round((vh - h) / 2)),
      w,
      h,
    };
  };

  const [rect, setRect] = useState(getInitialRect);
  const [maximized, setMaximized] = useState(false);
  const savedRectRef = useRef(rect);

  const actionRef = useRef<
    | {
        mode: 'drag';
        startX: number;
        startY: number;
        orig: { x: number; y: number; w: number; h: number };
      }
    | {
        mode: 'resize';
        dir: ResizeDir;
        startX: number;
        startY: number;
        orig: { x: number; y: number; w: number; h: number };
      }
    | null
  >(null);

  useEffect(() => {
    const onWindowResize = () => {
      setRect((r) => (maximized ? r : clampRectToViewport(r)));
    };
    window.addEventListener('resize', onWindowResize);
    return () => window.removeEventListener('resize', onWindowResize);
  }, [maximized, minWidth, minHeight]);

  useEffect(() => {
    const onMove = (e: PointerEvent) => {
      const action = actionRef.current;
      if (!action) return;
      const z = getUiZoom();
      const dx = (e.clientX - action.startX) / z;
      const dy = (e.clientY - action.startY) / z;
      const vw = window.innerWidth / z;
      const vh = window.innerHeight / z;

      if (action.mode === 'drag') {
        const nextX = Math.max(4, Math.min(vw - 120, action.orig.x + dx));
        const nextY = Math.max(4, Math.min(vh - 50, action.orig.y + dy));
        setRect({ ...action.orig, x: nextX, y: nextY });
        return;
      }

      let { x, y, w, h } = action.orig;
      const dir = action.dir;
      const effMinW = Math.min(minWidth, vw - 16);
      const effMinH = Math.min(minHeight, vh - 16);

      if (dir.includes('e')) {
        w = Math.max(effMinW, Math.min(vw - x - 4, action.orig.w + dx));
      }
      if (dir.includes('s')) {
        h = Math.max(effMinH, Math.min(vh - y - 4, action.orig.h + dy));
      }
      if (dir.includes('w')) {
        const maxLeftDelta = action.orig.w - effMinW;
        const clampedDx = Math.max(-action.orig.x + 4, Math.min(maxLeftDelta, dx));
        x = action.orig.x + clampedDx;
        w = action.orig.w - clampedDx;
      }
      if (dir.includes('n')) {
        const maxTopDelta = action.orig.h - effMinH;
        const clampedDy = Math.max(-action.orig.y + 4, Math.min(maxTopDelta, dy));
        y = action.orig.y + clampedDy;
        h = action.orig.h - clampedDy;
      }
      setRect({ x, y, w, h });
    };

    const onUp = () => {
      actionRef.current = null;
      document.body.style.cursor = '';
    };

    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
    window.addEventListener('pointercancel', onUp);
    return () => {
      document.body.style.cursor = '';
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      window.removeEventListener('pointercancel', onUp);
    };
  }, [minWidth, minHeight]);

  const startDrag = (e: React.PointerEvent<HTMLDivElement>) => {
    if (maximized) return;
    if ((e.target as HTMLElement).closest('button, select, input, label')) return;
    document.body.style.cursor = 'move';
    actionRef.current = {
      mode: 'drag',
      startX: e.clientX,
      startY: e.clientY,
      orig: { ...rect },
    };
  };

  const startResize = (dir: ResizeDir) => (e: React.PointerEvent<HTMLDivElement>) => {
    if (maximized) return;
    e.preventDefault();
    e.stopPropagation();
    document.body.style.cursor = RESIZE_CURSORS[dir];
    actionRef.current = {
      mode: 'resize',
      dir,
      startX: e.clientX,
      startY: e.clientY,
      orig: { ...rect },
    };
  };

  const toggleMaximize = () => {
    if (maximized) {
      setRect(clampRectToViewport(savedRectRef.current));
      setMaximized(false);
    } else {
      savedRectRef.current = rect;
      setMaximized(true);
    }
  };

  const style: React.CSSProperties = maximized
    ? {
        left: 6,
        top: 6,
        width: 'calc(100vw / var(--ui-zoom, 1) - 12px)',
        height: 'calc(100vh / var(--ui-zoom, 1) - 12px)',
      }
    : { left: rect.x, top: rect.y, width: rect.w, height: rect.h };

  const handles: ResizeDir[] = ['n', 's', 'e', 'w', 'ne', 'nw', 'se', 'sw'];

  return (
    <div className={`floating-window ${className}`} style={style}>
      <div className="window-header" onPointerDown={startDrag} onDoubleClick={toggleMaximize}>
        <div className="window-header-left">
          {headerLeft}
          <span className="window-title">{title}</span>
        </div>
        <div className="window-header-right">
          {headerRight}
          <button
            type="button"
            className="win-icon-btn"
            onClick={toggleMaximize}
            title={maximized ? 'Restore' : 'Maximize'}
            aria-label={maximized ? 'Restore' : 'Maximize'}
          >
            {maximized ? '❐' : '□'}
          </button>
          <button
            type="button"
            className="win-icon-btn close"
            onClick={onClose}
            title="Close"
            aria-label="Close"
          >
            ×
          </button>
        </div>
      </div>

      <div className="window-body">{children}</div>

      {!maximized &&
        handles.map((dir) => (
          <div
            key={dir}
            className={`resize-handle resize-${dir}`}
            onPointerDown={startResize(dir)}
          />
        ))}
    </div>
  );
};
