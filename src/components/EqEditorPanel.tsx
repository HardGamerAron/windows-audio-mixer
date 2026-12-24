import React, { useEffect, useMemo, useRef } from 'react';
import { clamp, SAMPLE_RATE } from '../audio/dsp';
import {
  cloneEq,
  createBandFilter,
  defaultEq,
  EQ_KINDS,
  EqBand,
  EqConfig,
  EqKind,
} from '../audio/eq';
import { useI18n } from '../i18n';
import { RangeSlider } from './RangeSlider';

const GRID_FREQS = [50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000];
const GRID_DBS = [-12, -6, 0, 6, 12];

const VIEW_W = 860;
const VIEW_H = 240;
const LN_1000 = Math.log(1000);

function getBandColorVar(index: number): string {
  return `var(--eq-band-${index % 8})`;
}

function freqToX(freq: number): number {
  return (Math.log(Math.max(freq, 20) / 20) / LN_1000) * VIEW_W;
}

function dbToY(db: number): number {
  return VIEW_H / 2 - (db / 18) * (VIEW_H / 2);
}

function formatFreq(freq: number): string {
  if (freq >= 1000) {
    return `${(freq / 1000).toFixed(freq >= 10000 ? 0 : 1)}k`;
  }
  return `${Math.round(freq)}Hz`;
}

function formatFreqTick(f: number): string {
  return f >= 1000 ? `${f / 1000}k` : `${f}`;
}

interface EqEditorPanelProps {
  eq: EqConfig;
  onChange: (next: EqConfig) => void;
  sampleRate?: number;
  compact?: boolean;
  copiedEq?: EqConfig | null;
  onCopyEq?: (eq: EqConfig) => void;
  onPasteEq?: () => EqConfig | null;
}

export const EqEditorPanel: React.FC<EqEditorPanelProps> = React.memo(
  ({
    eq,
    onChange,
    sampleRate = SAMPLE_RATE,
    compact = false,
    copiedEq,
    onCopyEq,
    onPasteEq,
  }) => {
    const { t } = useI18n();
    const svgRef = useRef<SVGSVGElement | null>(null);
    const draggingBandRef = useRef<number | null>(null);
    const eqRef = useRef(eq);
    eqRef.current = eq;
    const onChangeRef = useRef(onChange);
    onChangeRef.current = onChange;

    const curvePoints = useMemo(() => {
      const filters = eq.bypass ? [] : eq.bands.map((b) => createBandFilter(b, sampleRate));
      const pts: string[] = [];
      for (let i = 0; i <= 320; i++) {
        const f = 20 * Math.pow(1000, i / 320);
        let db = 0;
        for (let j = 0; j < filters.length; j++) {
          db += filters[j].responseDb(f, sampleRate);
        }
        pts.push(`${freqToX(f).toFixed(2)},${dbToY(db).toFixed(2)}`);
      }
      return pts.join(' ');
    }, [eq, sampleRate]);

    const areaPoints = `0,${VIEW_H} ${curvePoints} ${VIEW_W},${VIEW_H}`;

    const updateBand = (index: number, patch: Partial<EqBand>) => {
      const bands = eq.bands.map((b, i) => (i === index ? { ...b, ...patch } : b));
      onChange({ ...eq, bands });
    };

    const removeBand = (index: number) => {
      onChange({ ...eq, bands: eq.bands.filter((_, i) => i !== index) });
    };

    const addBand = () => {
      if (eq.bands.length >= 24) return;
      onChange({
        ...eq,
        bands: [...eq.bands, { kind: EqKind.Peak, freq: 1000, gain: 0, q: 1 }],
      });
    };

    // Non-passive wheel on EQ dots for Q adjustment without scrolling the container
    useEffect(() => {
      const svg = svgRef.current;
      if (!svg) return;
      const handleWheel = (e: WheelEvent) => {
        const target = e.target as Element | null;
        const idxAttr = target?.getAttribute('data-band-index');
        if (idxAttr === null || idxAttr === undefined) return;
        const index = Number(idxAttr);
        const curEq = eqRef.current;
        const band = curEq.bands[index];
        if (!band) return;

        e.preventDefault();
        e.stopPropagation();
        const nextQ = clamp(band.q * Math.exp(-e.deltaY * 0.003), 0.1, 12);
        const bands = curEq.bands.map((b, i) => (i === index ? { ...b, q: nextQ } : b));
        onChangeRef.current({ ...curEq, bands });
      };
      svg.addEventListener('wheel', handleWheel, { passive: false });
      return () => svg.removeEventListener('wheel', handleWheel);
    }, []);

    const handleDotDown = (e: React.PointerEvent<SVGCircleElement>, index: number) => {
      e.stopPropagation();
      draggingBandRef.current = index;
      e.currentTarget.setPointerCapture(e.pointerId);
    };

    const handleDotMove = (e: React.PointerEvent<SVGCircleElement>, index: number) => {
      if (draggingBandRef.current !== index || !svgRef.current) return;
      const rect = svgRef.current.getBoundingClientRect();
      if (rect.width <= 0 || rect.height <= 0) return;
      const nx = (e.clientX - rect.left) / rect.width;
      const ny = (e.clientY - rect.top) / rect.height;
      const freq = clamp(20 * Math.pow(1000, nx), 20, 20000);
      const gain = clamp((0.5 - ny) * 2 * 18, -15, 15);
      updateBand(index, { freq, gain });
    };

    const handleDotUp = () => {
      draggingBandRef.current = null;
    };

    const toLogRatio = (freq: number) => Math.log(clamp(freq, 20, 20000) / 20) / LN_1000;
    const fromLogRatio = (r: number) => clamp(20 * Math.pow(1000, r), 20, 20000);

    return (
      <div className="eq-panel">
        <div className="eq-toolbar">
          <div className="row">
            <button
              type="button"
              className={`studio-pill-btn${eq.bypass ? ' active' : ''}`}
              onClick={() => onChange({ ...eq, bypass: !eq.bypass })}
            >
              {t.eq.bypass}
            </button>
            <button type="button" className="studio-pill-btn" onClick={() => onChange(defaultEq())}>
              {t.eq.reset}
            </button>
            {onCopyEq && (
              <button
                type="button"
                className="studio-pill-btn"
                onClick={() => onCopyEq(cloneEq(eq))}
                title={t.eq.copyEqTip}
              >
                {t.eq.copyEq}
              </button>
            )}
            {onPasteEq && (
              <button
                type="button"
                className={`studio-pill-btn${copiedEq ? ' active' : ''}`}
                disabled={!copiedEq}
                onClick={() => {
                  const pasted = onPasteEq();
                  if (pasted) onChange(cloneEq(pasted));
                }}
                title={copiedEq ? t.eq.pasteEqTip : t.eq.pasteEqDisabledTip}
              >
                {t.eq.pasteEq}
              </button>
            )}
          </div>
          <span className="weak-mono">{t.eq.hint}</span>
        </div>

        <div className="eq-curve-box" style={{ height: compact ? 200 : 240 }}>
          <svg ref={svgRef} viewBox={`0 0 ${VIEW_W} ${VIEW_H}`} preserveAspectRatio="none">
            <defs>
              <linearGradient id="eqCurveGrad" x1="0%" y1="0%" x2="100%" y2="0%">
                <stop offset="0%" stopColor="var(--chart-curve-start)" />
                <stop offset="100%" stopColor="var(--chart-curve-end)" />
              </linearGradient>
              <linearGradient id="eqFillGrad" x1="0%" y1="0%" x2="0%" y2="100%">
                <stop offset="0%" stopColor="var(--chart-fill-top)" />
                <stop offset="100%" stopColor="var(--chart-fill-bot)" />
              </linearGradient>
            </defs>

            {GRID_FREQS.map((f) => {
              const x = freqToX(f);
              return (
                <g key={f}>
                  <line x1={x} y1={0} x2={x} y2={VIEW_H} stroke="var(--chart-grid)" strokeWidth={1} />
                  <text
                    x={Math.min(x, VIEW_W - 14)}
                    y={VIEW_H - 5}
                    textAnchor="middle"
                    fill="var(--chart-axis)"
                    fontSize="10"
                    fontFamily="ui-monospace, monospace"
                  >
                    {formatFreqTick(f)}
                  </text>
                </g>
              );
            })}
            {GRID_DBS.map((db) => {
              const y = dbToY(db);
              return (
                <g key={db}>
                  <line
                    x1={0}
                    y1={y}
                    x2={VIEW_W}
                    y2={y}
                    stroke={db === 0 ? 'var(--chart-zero)' : 'var(--chart-grid)'}
                    strokeWidth={1}
                  />
                  <text
                    x={6}
                    y={y - 4}
                    fill="var(--chart-axis)"
                    fontSize="10"
                    fontFamily="ui-monospace, monospace"
                  >
                    {db > 0 ? `+${db}` : db}
                  </text>
                </g>
              );
            })}

            {!eq.bypass && <polygon points={areaPoints} fill="url(#eqFillGrad)" />}
            <polyline
              fill="none"
              stroke={eq.bypass ? 'var(--text-weak)' : 'url(#eqCurveGrad)'}
              strokeWidth={2.2}
              points={curvePoints}
            />
            {eq.bands.map((band, i) => {
              const color = getBandColorVar(i);
              const gainLocked =
                band.kind === EqKind.LowPass ||
                band.kind === EqKind.HighPass ||
                band.kind === EqKind.Notch;
              return (
                <g key={i}>
                  <circle
                    cx={freqToX(band.freq)}
                    cy={dbToY(gainLocked ? 0 : band.gain)}
                    r={11}
                    fill={color}
                    opacity={0.22}
                  />
                  <circle
                    data-band-index={i}
                    cx={freqToX(band.freq)}
                    cy={dbToY(gainLocked ? 0 : band.gain)}
                    r={6.5}
                    fill={color}
                    stroke="var(--dot-stroke)"
                    strokeWidth={1.5}
                    style={{ cursor: 'grab' }}
                    onPointerDown={(e) => handleDotDown(e, i)}
                    onPointerMove={(e) => handleDotMove(e, i)}
                    onPointerUp={handleDotUp}
                    onPointerCancel={handleDotUp}
                    onDoubleClick={() => !gainLocked && updateBand(i, { gain: 0 })}
                  />
                </g>
              );
            })}
          </svg>
        </div>

        <div className="eq-bands-scroll">
          <div className="eq-bands-row">
            {eq.bands.map((band, i) => {
              const color = getBandColorVar(i);
              const gainLocked =
                band.kind === EqKind.LowPass ||
                band.kind === EqKind.HighPass ||
                band.kind === EqKind.Notch;
              return (
                <div
                  key={i}
                  className="eq-band-card-studio"
                  style={{ borderTopColor: color }}
                >
                  <div className="eq-card-top">
                    <div className="row" style={{ gap: 6 }}>
                      <span className="eq-dot" style={{ background: color }} />
                      <span className="eq-band-title">{t.eq.bandTitle(i + 1)}</span>
                    </div>
                    <button
                      type="button"
                      className="win-icon-btn small"
                      onClick={() => removeBand(i)}
                      title={t.eq.removeBandTip}
                    >
                      ×
                    </button>
                  </div>

                  <div className="eq-band-cols">
                    <div className="eq-band-col">
                      <span className="eq-col-label">{t.eq.freq}</span>
                      <RangeSlider
                        className="studio-v-slider"
                        min={0}
                        max={1}
                        step={0.001}
                        wheelStep={0.02}
                        value={toLogRatio(band.freq)}
                        resetValue={toLogRatio(1000)}
                        onValueChange={(r) => updateBand(i, { freq: fromLogRatio(r) })}
                      />
                      <span className="eq-readout">{formatFreq(band.freq)}</span>
                    </div>

                    <div className="eq-band-col">
                      <span className="eq-col-label" style={{ opacity: gainLocked ? 0.4 : 1 }}>
                        {t.eq.gain}
                      </span>
                      <RangeSlider
                        className="studio-v-slider"
                        min={-15}
                        max={15}
                        step={0.1}
                        wheelStep={0.5}
                        disabled={gainLocked}
                        value={band.gain}
                        resetValue={0}
                        onValueChange={(g) => updateBand(i, { gain: g })}
                      />
                      <span className="eq-readout" style={{ opacity: gainLocked ? 0.4 : 1 }}>
                        {band.gain > 0 ? `+${band.gain.toFixed(1)}` : band.gain.toFixed(1)}
                      </span>
                    </div>

                    <div className="eq-band-col">
                      <span className="eq-col-label">{t.eq.q}</span>
                      <RangeSlider
                        className="studio-v-slider"
                        min={0.1}
                        max={12}
                        step={0.05}
                        wheelStep={0.2}
                        value={band.q}
                        resetValue={0.7}
                        onValueChange={(q) => updateBand(i, { q })}
                      />
                      <span className="eq-readout">{band.q.toFixed(2)}</span>
                    </div>
                  </div>

                  <select
                    className="eq-kind-pill"
                    style={{ background: color }}
                    value={band.kind}
                    onChange={(e) => updateBand(i, { kind: Number(e.target.value) as EqKind })}
                  >
                    {EQ_KINDS.map((kind) => (
                      <option key={kind} value={kind}>
                        {t.eq.kinds[kind]}
                      </option>
                    ))}
                  </select>
                </div>
              );
            })}

            {eq.bands.length < 24 && (
              <button type="button" className="eq-add-band-card" onClick={addBand}>
                {t.eq.addBand}
              </button>
            )}
          </div>
        </div>

        <div className="eq-desc-footer">
          <strong>{t.eq.tipPrefix}</strong> {t.eq.tipBody}
        </div>
      </div>
    );
  },
);
EqEditorPanel.displayName = 'EqEditorPanel';
