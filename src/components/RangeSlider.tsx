import React, { useEffect, useRef } from 'react';
import { clamp } from '../audio/dsp';

interface RangeSliderProps
  extends Omit<React.InputHTMLAttributes<HTMLInputElement>, 'type' | 'onChange' | 'value'> {
  min: number;
  max: number;
  step?: number;
  value: number;
  resetValue?: number;
  wheelStep?: number;
  onValueChange: (nextValue: number) => void;
}

function roundToStep(val: number, min: number, step: number): number {
  if (!(step > 0)) return val;
  const decimals = (step.toString().split('.')[1] || '').length;
  const snapped = min + Math.round((val - min) / step) * step;
  return Number(snapped.toFixed(Math.min(decimals + 2, 6)));
}

/**
 * Range slider with non-passive mouse wheel support and double-click reset.
 */
export const RangeSlider: React.FC<RangeSliderProps> = ({
  min,
  max,
  step = 1,
  value,
  resetValue,
  wheelStep,
  disabled,
  title,
  onValueChange,
  onDoubleClick,
  style,
  ...rest
}) => {
  const inputRef = useRef<HTMLInputElement | null>(null);
  const latestRef = useRef({ min, max, step, value, wheelStep, disabled, onValueChange });
  latestRef.current = { min, max, step, value, wheelStep, disabled, onValueChange };

  useEffect(() => {
    const el = inputRef.current;
    if (!el) return;

    const handleWheel = (e: WheelEvent) => {
      const {
        min: lo,
        max: hi,
        step: st,
        value: cur,
        wheelStep: customStep,
        disabled: isDisabled,
        onValueChange: emit,
      } = latestRef.current;
      if (isDisabled) return;

      e.preventDefault();
      e.stopPropagation();

      if (e.deltaY === 0) return;
      const dir = e.deltaY < 0 ? 1 : -1;
      const span = hi - lo;
      // Pick a responsive default wheel increment when step is very fine (e.g., 0.001 log sliders)
      const baseStep =
        customStep ??
        (st > 0 && span / st <= 150 ? st : span / 60);
      const delta = dir * baseStep * (e.shiftKey ? 5 : 1);
      const nextRaw = clamp(cur + delta, lo, hi);
      const next = clamp(roundToStep(nextRaw, lo, st), lo, hi);
      if (next !== cur) {
        emit(next);
      }
    };

    el.addEventListener('wheel', handleWheel, { passive: false });
    return () => el.removeEventListener('wheel', handleWheel);
  }, []);

  const handleDoubleClick = (e: React.MouseEvent<HTMLInputElement>) => {
    if (!disabled && resetValue !== undefined) {
      onValueChange(clamp(resetValue, min, max));
    }
    onDoubleClick?.(e);
  };

  const pct = max > min ? clamp(((value - min) / (max - min)) * 100, 0, 100) : 0;
  const mergedStyle = {
    ...style,
    '--range-pct': `${pct}%`,
  } as React.CSSProperties;

  return (
    <input
      ref={inputRef}
      type="range"
      min={min}
      max={max}
      step={step}
      value={value}
      disabled={disabled}
      style={mergedStyle}
      title={title ?? (resetValue !== undefined ? 'Scroll to adjust · double-click to reset' : 'Scroll to adjust')}
      onChange={(e) => onValueChange(parseFloat(e.target.value))}
      onDoubleClick={handleDoubleClick}
      {...rest}
    />
  );
};
