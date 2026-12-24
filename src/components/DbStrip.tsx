import React, { useEffect, useRef, useState } from 'react';
import { clamp, toDb } from '../audio/dsp';

/** Exact piecewise dB scale matching the mixer hardware fader taper. */
const SCALE: ReadonlyArray<readonly [number, number]> = [
  [-60, 0.0],
  [-40, 0.21],
  [-20, 0.42],
  [-6, 0.67],
  [0, 0.78],
  [6, 0.89],
  [12, 1.0],
];

function lerpTable(
  x: number,
  from: (p: readonly [number, number]) => number,
  to: (p: readonly [number, number]) => number,
): number {
  for (let i = 0; i < SCALE.length - 1; i++) {
    const a = SCALE[i];
    const b = SCALE[i + 1];
    if (x <= from(b)) {
      const denom = from(b) - from(a);
      const t = denom !== 0 ? Math.max(0, (x - from(a)) / denom) : 0;
      return to(a) + t * (to(b) - to(a));
    }
  }
  return to(SCALE[SCALE.length - 1]);
}

function dbToRatio(db: number): number {
  if (db <= SCALE[0][0]) return 0;
  return lerpTable(
    db,
    (p) => p[0],
    (p) => p[1],
  );
}

function ratioToDb(ratio: number): number {
  const clamped = Math.min(Math.max(ratio, 0), 1);
  return lerpTable(
    clamped,
    (p) => p[1],
    (p) => p[0],
  );
}

interface DbStripProps {
  peak: number;
  faderDb?: number;
  onChangeFader?: (db: number) => void;
  height: number;
  showPeakHold?: boolean;
}

export const DbStrip: React.FC<DbStripProps> = React.memo(
  ({ peak, faderDb, onChangeFader, height, showPeakHold = true }) => {
    const rootRef = useRef<HTMLDivElement | null>(null);
    const trackRef = useRef<HTMLDivElement | null>(null);
    const draggingRef = useRef(false);
    const peakHoldRef = useRef<{ ratio: number; heldUntil: number }>({ ratio: 0, heldUntil: 0 });
    const [holdRatio, setHoldRatio] = useState(0);

    const isInteractive = faderDb !== undefined && onChangeFader !== undefined;
    const trackHeight = Math.max(height - 16, 40);

    const latestRef = useRef({ isInteractive, faderDb, onChangeFader });
    latestRef.current = { isInteractive, faderDb, onChangeFader };

    const peakRatio = clamp(peak > 0.001 ? dbToRatio(toDb(peak)) : 0, 0, 1);
    const peakColor =
      peak >= 0.98
        ? 'var(--meter-red)'
        : peak > 0.5
          ? 'var(--meter-gold)'
          : 'var(--meter-green)';

    // Track decaying peak-hold marker cleanly without extra timers when idle
    useEffect(() => {
      if (!showPeakHold) {
        peakHoldRef.current.ratio = 0;
        setHoldRatio(0);
        return;
      }
      const now = performance.now();
      const state = peakHoldRef.current;
      if (peakRatio >= state.ratio) {
        state.ratio = peakRatio;
        state.heldUntil = now + 550;
        setHoldRatio(peakRatio);
      } else if (state.ratio > 0.002 && now > state.heldUntil) {
        const next = Math.max(peakRatio, state.ratio - 0.025);
        state.ratio = next < 0.005 ? 0 : next;
        setHoldRatio(state.ratio);
      }
    }, [peakRatio, showPeakHold]);

    // Non-passive wheel support for smooth fader scrolling
    useEffect(() => {
      const el = rootRef.current;
      if (!el) return;

      const handleWheel = (e: WheelEvent) => {
        const { isInteractive: active, faderDb: cur, onChangeFader: emit } = latestRef.current;
        if (!active || cur === undefined || !emit) return;
        e.preventDefault();
        e.stopPropagation();
        if (e.deltaY === 0) return;
        const step = e.shiftKey ? 2 : 0.5;
        const dir = e.deltaY < 0 ? 1 : -1;
        emit(clamp(Math.round((cur + dir * step) * 10) / 10, -60, 12));
      };

      el.addEventListener('wheel', handleWheel, { passive: false });
      return () => el.removeEventListener('wheel', handleWheel);
    }, []);

    const updateFromClientY = (clientY: number) => {
      if (!trackRef.current || !onChangeFader) return;
      const rect = trackRef.current.getBoundingClientRect();
      if (rect.height <= 0) return;
      const ratio = (rect.bottom - clientY) / rect.height;
      onChangeFader(ratioToDb(ratio));
    };

    const handlePointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
      if (!isInteractive) return;
      draggingRef.current = true;
      e.currentTarget.setPointerCapture(e.pointerId);
      updateFromClientY(e.clientY);
    };

    const handlePointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
      if (!draggingRef.current || !isInteractive) return;
      updateFromClientY(e.clientY);
    };

    const handlePointerUp = () => {
      draggingRef.current = false;
    };

    const handleDoubleClick = () => {
      if (isInteractive && onChangeFader) {
        onChangeFader(0);
      }
    };

    const handleKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
      if (!isInteractive || faderDb === undefined || !onChangeFader) return;
      const step = e.shiftKey ? 2 : 0.5;
      if (e.key === 'ArrowUp' || e.key === 'ArrowRight') {
        e.preventDefault();
        onChangeFader(clamp(faderDb + step, -60, 12));
      } else if (e.key === 'ArrowDown' || e.key === 'ArrowLeft') {
        e.preventDefault();
        onChangeFader(clamp(faderDb - step, -60, 12));
      } else if (e.key === '0' || e.key === 'Home') {
        e.preventDefault();
        onChangeFader(0);
      }
    };

    return (
      <div
        ref={rootRef}
        className={`db-strip${isInteractive ? ' interactive' : ''}`}
        style={{ height }}
        tabIndex={isInteractive ? 0 : undefined}
        role={isInteractive ? 'slider' : undefined}
        aria-label={isInteractive ? 'Channel gain fader' : undefined}
        aria-valuemin={isInteractive ? -60 : undefined}
        aria-valuemax={isInteractive ? 12 : undefined}
        aria-valuenow={isInteractive && faderDb !== undefined ? Number(faderDb.toFixed(1)) : undefined}
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={handlePointerUp}
        onPointerCancel={handlePointerUp}
        onDoubleClick={handleDoubleClick}
        onKeyDown={handleKeyDown}
        title={isInteractive ? 'Drag or scroll level (double-click to reset to 0 dB)' : undefined}
      >
        <div className="db-track" ref={trackRef}>
          {peakRatio > 0 && (
            <div
              className="db-fill"
              style={{
                transform: `scaleY(${peakRatio})`,
                background: peakColor,
              }}
            />
          )}
          {holdRatio > 0.01 && (
            <div
              className="db-peak-hold"
              style={{ bottom: `${holdRatio * 100}%` }}
            />
          )}
        </div>

        {SCALE.map(([db, pos]) => {
          const top = 8 + (1 - pos) * trackHeight;
          const label = db > 0 ? `+${db}` : `${db}`;
          return (
            <React.Fragment key={db}>
              <div className="db-tick" style={{ top }} />
              <div className="db-tick-label" style={{ top }}>
                {label}
              </div>
            </React.Fragment>
          );
        })}

        {faderDb !== undefined && (
          <div
            className="db-knob"
            style={{ top: 8 + (1 - dbToRatio(faderDb)) * trackHeight }}
          />
        )}
      </div>
    );
  },
);
DbStrip.displayName = 'DbStrip';
