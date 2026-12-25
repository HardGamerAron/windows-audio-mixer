import React, { useMemo, useRef } from 'react';
import { clamp, toDb } from '../audio/dsp';
import { FxNode } from '../audio/fx';
import { emptyNodeMeter, NodeMeterState } from '../audio/plugins';
import { useI18n } from '../i18n';
import { RangeSlider } from './RangeSlider';

const METER_TICKS = [0, -3, -6, -12, -20, -30, -40, -60];

function dbToMeterPct(db: number): number {
  const c = clamp(db, -60, 0);
  // Piecewise-like power curve emphasizing the 0 to -12 dB vocal headroom region
  return Math.pow((c + 60) / 60, 1.55) * 100;
}

function peakColor(db: number): string {
  if (db >= -1) return 'var(--meter-red)';
  if (db >= -6) return 'var(--meter-gold)';
  return 'var(--meter-green)';
}

interface NoiseVizProps {
  node: FxNode;
  meter?: NodeMeterState;
  blockLatencyMs: number;
}

export const NoiseSuppressionViz: React.FC<NoiseVizProps> = React.memo(
  ({ node, meter, blockLatencyMs }) => {
    const { t } = useI18n();
    const m = meter ?? emptyNodeMeter();
    const voicePct = clamp(m.voicePct, 0, 100);
    const removedDb = Math.min(0, m.noiseRemovedDb);
    const mix = node.params.mix ?? 86;
    const radius = 56;
    const circ = 2 * Math.PI * radius;
    const dashOffset = circ * (1 - voicePct / 100);
    const removedRatio = clamp(-removedDb / 36, 0, 1);

    return (
      <div className="viz-pane">
        <div className="radial-wrap">
          <svg viewBox="0 0 140 140" className="radial-svg">
            <circle cx="70" cy="70" r={radius} fill="none" stroke="var(--chart-grid)" strokeWidth="9" />
            <circle
              cx="70"
              cy="70"
              r={radius}
              fill="none"
              stroke="var(--accent)"
              strokeWidth="9"
              strokeLinecap="round"
              strokeDasharray={circ}
              strokeDashoffset={dashOffset}
              transform="rotate(-90 70 70)"
            />
            <text
              x="70"
              y="75"
              textAnchor="middle"
              fill="var(--text-strong)"
              fontSize="16"
              fontWeight="700"
              fontFamily="ui-monospace, monospace"
            >
              {voicePct}%
            </text>
          </svg>
          <div className="viz-sublabel">{t.fxViz.voice}</div>
        </div>

        <div className="noise-removed-box">
          <div className="noise-removed-head">
            <span className="amber-label">{t.fxViz.noiseRemoved}</span>
            <span className="mono-amber">{removedDb.toFixed(1)} dB</span>
          </div>
          <div className="noise-bar-track">
            <div className="noise-bar-fill" style={{ transform: `scaleX(${removedRatio})` }} />
          </div>
          <div className="viz-latency-note">
            {t.fxViz.noiseLatencyLine(mix.toFixed(0), blockLatencyMs.toFixed(1))}
          </div>
        </div>
      </div>
    );
  },
);
NoiseSuppressionViz.displayName = 'NoiseSuppressionViz';

interface GainVizProps {
  node: FxNode;
  meter?: NodeMeterState;
  onChangeParam: (key: string, val: number) => void;
}

export const GainViz: React.FC<GainVizProps> = React.memo(({ node, meter, onChangeParam }) => {
  const m = meter ?? emptyNodeMeter();
  const gainDb = node.params.gain ?? 0;
  const pan = node.params.pan ?? 0;
  const phaseInvert = (node.params.phaseInvert ?? 0) > 0.5;
  const lDb = m.outPeakL > 0.0001 ? toDb(m.outPeakL) : -60;
  const rDb = m.outPeakR > 0.0001 ? toDb(m.outPeakR) : -60;

  return (
    <div className="viz-pane">
      <div className="viz-big-readout">
        {gainDb >= 0 ? `+${gainDb.toFixed(1)}` : gainDb.toFixed(1)} dB
      </div>

      <div className="stereo-meter-area">
        <div className="meter-scale">
          {METER_TICKS.map((t) => (
            <span
              key={t}
              className="meter-tick-txt"
              style={{ bottom: `${dbToMeterPct(t)}%` }}
            >
              {t}
            </span>
          ))}
        </div>
        <div className="meter-col">
          <div className="meter-bar-bg">
            <div
              className="meter-bar-fill"
              style={{
                transform: `scaleY(${dbToMeterPct(lDb) / 100})`,
                background: peakColor(lDb),
              }}
            />
          </div>
          <span className="meter-ch-label">L</span>
        </div>
        <div className="meter-col">
          <div className="meter-bar-bg">
            <div
              className="meter-bar-fill"
              style={{
                transform: `scaleY(${dbToMeterPct(rDb) / 100})`,
                background: peakColor(rDb),
              }}
            />
          </div>
          <span className="meter-ch-label">R</span>
        </div>
      </div>

      <div className="viz-pan-wrap">
        <RangeSlider
          className="emerald-pan-slider"
          min={-1}
          max={1}
          step={0.01}
          wheelStep={0.05}
          value={pan}
          resetValue={0}
          onValueChange={(v) => onChangeParam('pan', v)}
        />
        <div className="viz-pan-labels">
          <span>L</span>
          <span>R</span>
        </div>
      </div>

      <button
        type="button"
        className={`studio-pill-btn${phaseInvert ? ' active' : ''}`}
        onClick={() => onChangeParam('phaseInvert', phaseInvert ? 0 : 1)}
      >
        ø INV
      </button>
    </div>
  );
});
GainViz.displayName = 'GainViz';

interface DeEsserVizProps {
  node: FxNode;
  meter?: NodeMeterState;
  onChangeParam: (key: string, val: number) => void;
}

export const DeEsserViz: React.FC<DeEsserVizProps> = React.memo(({ node, meter, onChangeParam }) => {
  const { t } = useI18n();
  const m = meter ?? emptyNodeMeter();
  const freq = node.params.frequency ?? 6500;
  const bw = node.params.bandwidth ?? 1.5;
  const thr = node.params.threshold ?? -28;
  const range = node.params.range ?? 9;
  const listen = (node.params.listen ?? 0) > 0.5;
  const delta = (node.params.delta ?? 0) > 0.5;

  const minF = 2000;
  const maxF = 15000;
  const freqNorm = (f: number) => (Math.log(clamp(f, minF, maxF) / minF) / Math.log(maxF / minF)) * 100;
  const centerPct = freqNorm(freq);
  const halfWidthPct = clamp(bw * 6.5, 4, 24);
  const bandLeft = clamp(centerPct - halfWidthPct, 0, 96);
  const bandWidth = clamp(centerPct + halfWidthPct, 4, 100) - bandLeft;
  const grRatio = clamp(m.grDb / 24, 0, 1);
  const rangeLineTop = clamp((range / 24) * 100, 0, 100);

  return (
    <div className="viz-pane">
      <div className="deesser-band-box">
        <div
          className="deesser-band-shade"
          style={{ left: `${bandLeft}%`, width: `${bandWidth}%` }}
        />
        <div className="deesser-band-line" style={{ left: `${centerPct}%` }} />
        <div className="deesser-freq-ticks">
          <span>2k</span>
          <span>3k</span>
          <span>5k</span>
          <span>7k</span>
          <span>10k</span>
          <span>15k</span>
        </div>
      </div>
      <div className="mono-accent" style={{ fontSize: 12, marginTop: -4 }}>
        {(freq / 1000).toFixed(1)}k
      </div>

      <div className="stereo-meter-area compact">
        <div className="meter-scale">
          {METER_TICKS.map((tk) => (
            <span key={tk} className="meter-tick-txt" style={{ bottom: `${dbToMeterPct(tk)}%` }}>
              {tk}
            </span>
          ))}
        </div>
        <div className="meter-col wide">
          <div className="meter-bar-bg">
            <div className="meter-clip-cap" />
            <div
              className="meter-bar-fill"
              style={{
                transform: `scaleY(${dbToMeterPct(m.detectDb) / 100})`,
                background: m.detectDb >= thr ? 'var(--amber)' : 'var(--meter-green)',
              }}
            />
            <div className="meter-thr-line" style={{ bottom: `${dbToMeterPct(thr)}%` }} />
          </div>
          <span className="meter-ch-label">{t.fxViz.detect}</span>
        </div>
        <div className="meter-col wide">
          <div className="meter-bar-bg">
            <div className="meter-gr-fill" style={{ transform: `scaleY(${grRatio})` }} />
            <div className="meter-range-line" style={{ top: `${rangeLineTop}%` }} />
            <span className="meter-tag amber" style={{ top: `${rangeLineTop}%` }}>
              {t.fxViz.range}
            </span>
            <span className="meter-tag accent" style={{ bottom: `${dbToMeterPct(thr)}%` }}>
              {t.fxViz.thr}
            </span>
          </div>
          <span className="meter-ch-label">{t.fxViz.gr}</span>
        </div>
      </div>

      <div className="viz-status-row">
        <span className={`status-dot${m.active ? ' amber' : ''}`} />
        <span>{m.active ? t.fxViz.deessing : t.fxViz.quiet}</span>
      </div>

      <div className="row" style={{ gap: 6 }}>
        <button
          type="button"
          className={`studio-pill-btn${listen ? ' active' : ''}`}
          onClick={() => onChangeParam('listen', listen ? 0 : 1)}
        >
          {t.fxViz.listen}
        </button>
        <button
          type="button"
          className={`studio-pill-btn${delta ? ' active' : ''}`}
          onClick={() => onChangeParam('delta', delta ? 0 : 1)}
        >
          {t.fxViz.delta}
        </button>
      </div>
    </div>
  );
});
DeEsserViz.displayName = 'DeEsserViz';

interface CompVizProps {
  node: FxNode;
  meter?: NodeMeterState;
  onChangeParam: (key: string, val: number) => void;
}

export const CompressorViz: React.FC<CompVizProps> = React.memo(({ node, meter, onChangeParam }) => {
  const { t } = useI18n();
  const m = meter ?? emptyNodeMeter();
  const thr = node.params.threshold ?? -18;
  const ratio = node.params.ratio ?? 3;
  const knee = node.params.knee ?? 6;
  const scHp = node.params.scHp ?? 20;
  const scLp = node.params.scLp ?? 20000;
  const listen = (node.params.listen ?? 0) > 0.5;

  const lDb = m.outPeakL > 0.0001 ? toDb(m.outPeakL) : -60;
  const rDb = m.outPeakR > 0.0001 ? toDb(m.outPeakR) : -60;
  const inDb = Math.max(m.inPeakL, m.inPeakR) > 0.0001 ? toDb(Math.max(m.inPeakL, m.inPeakR)) : -60;
  const grRatio = clamp(m.grDb / 24, 0, 1);

  const calcOutDb = (x: number) => {
    const slope = 1 - 1 / Math.max(ratio, 1);
    const over = x - thr;
    if (2 * over < -knee) return x;
    if (2 * Math.abs(over) <= knee) {
      return x - (slope * Math.pow(over + knee * 0.5, 2)) / (2 * Math.max(knee, 1e-6));
    }
    return x - slope * over;
  };

  const curvePts = useMemo(() => {
    const pts: string[] = [];
    const slope = 1 - 1 / Math.max(ratio, 1);
    for (let i = 0; i <= 60; i++) {
      const xDb = -60 + i;
      const over = xDb - thr;
      let yDb = xDb;
      if (2 * over >= -knee) {
        if (2 * Math.abs(over) <= knee) {
          yDb = xDb - (slope * Math.pow(over + knee * 0.5, 2)) / (2 * Math.max(knee, 1e-6));
        } else {
          yDb = xDb - slope * over;
        }
      }
      const x = ((xDb + 60) / 60) * 100;
      const y = 100 - ((yDb + 60) / 60) * 100;
      pts.push(`${x.toFixed(1)},${clamp(y, 0, 100).toFixed(1)}`);
    }
    return pts.join(' ');
  }, [thr, ratio, knee]);

  const scNorm = (f: number) => (Math.log(clamp(f, 20, 20000) / 20) / Math.log(1000)) * 100;
  const hpPct = scNorm(scHp);
  const lpPct = scNorm(scLp);

  return (
    <div className="viz-pane">
      <div className="viz-status-row">
        <span className={`status-dot${m.active ? ' accent' : ''}`} />
        <span>{m.active ? t.fxViz.compressing : t.fxViz.passing}</span>
      </div>

      <div className="stereo-meter-area compact">
        <div className="meter-scale">
          {METER_TICKS.map((tk) => (
            <span key={tk} className="meter-tick-txt" style={{ bottom: `${dbToMeterPct(tk)}%` }}>
              {tk}
            </span>
          ))}
        </div>
        <div className="meter-col">
          <div className="meter-bar-bg">
            <div className="meter-clip-cap" />
            <div
              className="meter-bar-fill"
              style={{
                transform: `scaleY(${dbToMeterPct(lDb) / 100})`,
                background: peakColor(lDb),
              }}
            />
          </div>
          <span className="meter-ch-label">L</span>
        </div>
        <div className="meter-col">
          <div className="meter-bar-bg">
            <div className="meter-clip-cap" />
            <div
              className="meter-bar-fill"
              style={{
                transform: `scaleY(${dbToMeterPct(rDb) / 100})`,
                background: peakColor(rDb),
              }}
            />
          </div>
          <span className="meter-ch-label">R</span>
        </div>
        <div className="meter-col narrow-gr">
          <span className="gr-top-val">{m.grDb.toFixed(1)}</span>
          <div className="meter-bar-bg">
            <div className="meter-gr-fill" style={{ transform: `scaleY(${grRatio})` }} />
          </div>
          <span className="meter-ch-label">{t.fxViz.gr}</span>
        </div>
        <div className="meter-thr-marker" style={{ bottom: `${dbToMeterPct(thr)}%` }}>
          {t.fxViz.thr}
        </div>
      </div>

      <div className="comp-curve-box">
        <svg viewBox="0 0 100 100" className="comp-curve-svg">
          <line x1="0" y1="100" x2="100" y2="0" stroke="var(--chart-grid)" strokeDasharray="3 3" />
          <polyline fill="none" stroke="var(--accent)" strokeWidth="2.2" points={curvePts} />
          <circle
            cx={((clamp(thr, -60, 0) + 60) / 60) * 100}
            cy={100 - ((clamp(thr, -60, 0) + 60) / 60) * 100}
            r="3"
            fill="var(--text-strong)"
          />
          <circle
            cx={((clamp(inDb, -60, 0) + 60) / 60) * 100}
            cy={100 - ((clamp(calcOutDb(inDb), -60, 0) + 60) / 60) * 100}
            r="3"
            fill="var(--amber)"
          />
        </svg>
        <div className="comp-badge">{thr.toFixed(1)} dB</div>
      </div>

      <div className="det-band-wrap">
        <div className="viz-sublabel left">{t.fxViz.detectionBand}</div>
        <div className="det-band-track">
          <div
            className="det-band-fill"
            style={{ left: `${hpPct}%`, width: `${Math.max(lpPct - hpPct, 2)}%` }}
          />
        </div>
        <div className="det-band-ticks">
          <span>100</span>
          <span>1k</span>
          <span>10k</span>
        </div>
      </div>

      <button
        type="button"
        className={`studio-pill-btn${listen ? ' active' : ''}`}
        onClick={() => onChangeParam('listen', listen ? 0 : 1)}
      >
        {t.fxViz.listen}
      </button>
    </div>
  );
});
CompressorViz.displayName = 'CompressorViz';

interface LimiterVizProps {
  node: FxNode;
  meter?: NodeMeterState;
}

export const LimiterViz: React.FC<LimiterVizProps> = React.memo(({ node, meter }) => {
  const { t } = useI18n();
  const m = meter ?? emptyNodeMeter();
  const ceil = node.params.ceiling ?? -2.5;
  const lDb = m.outPeakL > 0.0001 ? toDb(m.outPeakL) : -60;
  const rDb = m.outPeakR > 0.0001 ? toDb(m.outPeakR) : -60;
  const grRatio = clamp(m.grDb / 18, 0, 1);

  return (
    <div className="viz-pane">
      <div className="viz-status-row">
        <span className={`status-dot${m.active ? ' red' : ''}`} />
        <span>{m.active ? t.fxViz.limiting : t.fxViz.clear}</span>
      </div>

      <div className="stereo-meter-area">
        <div className="meter-scale">
          {METER_TICKS.map((tk) => (
            <span key={tk} className="meter-tick-txt" style={{ bottom: `${dbToMeterPct(tk)}%` }}>
              {tk}
            </span>
          ))}
        </div>
        <div className="meter-col">
          <div className="meter-bar-bg">
            <div className="meter-clip-cap" />
            <div
              className="meter-bar-fill"
              style={{
                transform: `scaleY(${dbToMeterPct(lDb) / 100})`,
                background: peakColor(lDb),
              }}
            />
            <div className="meter-thr-line" style={{ bottom: `${dbToMeterPct(ceil)}%` }} />
          </div>
          <span className="meter-ch-label">L</span>
        </div>
        <div className="meter-col">
          <div className="meter-bar-bg">
            <div className="meter-clip-cap" />
            <div
              className="meter-bar-fill"
              style={{
                transform: `scaleY(${dbToMeterPct(rDb) / 100})`,
                background: peakColor(rDb),
              }}
            />
            <div className="meter-thr-line" style={{ bottom: `${dbToMeterPct(ceil)}%` }} />
          </div>
          <span className="meter-ch-label">R</span>
        </div>
        <div className="meter-col narrow-gr">
          <span className="gr-top-val">{m.grDb.toFixed(1)}</span>
          <div className="meter-bar-bg">
            <div className="meter-gr-fill red" style={{ transform: `scaleY(${grRatio})` }} />
          </div>
          <span className="meter-ch-label">{t.fxViz.gr}</span>
        </div>
        <div className="meter-thr-marker" style={{ bottom: `${dbToMeterPct(ceil)}%` }}>
          {t.fxViz.ceil}
        </div>
      </div>
    </div>
  );
});
LimiterViz.displayName = 'LimiterViz';

interface TransientVizProps {
  node: FxNode;
  meter?: NodeMeterState;
}

const HISTORY_LEN = 56;
const IDLE_ENV_PATH =
  'M 0,104 L 22,104 L 30,36 L 85,26 L 155,34 L 185,48 L 195,28 L 250,24 L 315,32 L 365,42 L 378,24 L 445,28 L 520,38 L 600,48';
const IDLE_MASK_FILL =
  'M 0,152 L 0,118 L 28,118 L 32,108 L 78,130 L 92,152 L 188,152 L 192,116 L 235,134 L 252,152 L 368,152 L 372,108 L 418,128 L 435,152 L 600,152 Z';

export const TransientViz: React.FC<TransientVizProps> = React.memo(({ node, meter }) => {
  const { t } = useI18n();
  const m = meter ?? emptyNodeMeter();
  const attackPct = node.params.attack ?? 0;
  const sustainPct = node.params.sustain ?? 0;
  const mixPct = node.params.mix ?? 100;
  const sensDb = node.params.sensitivity ?? 6;

  // Rolling real-time envelope & onset history for live visual feedback when running
  const historyRef = useRef<Array<{ env: number; onset: number }>>(
    Array.from({ length: HISTORY_LEN }, () => ({ env: 0, onset: 0 })),
  );
  const envVal = clamp(Math.max(m.fastEnv, m.slowEnv), 0, 1);
  const hasLiveSignal = envVal > 0.002 || m.onsetLevel > 0.002;

  historyRef.current.push({ env: envVal, onset: clamp(m.onsetLevel, 0, 1) });
  if (historyRef.current.length > HISTORY_LEN) {
    historyRef.current.shift();
  }

  const historyActive = historyRef.current.some((pt) => pt.env > 0.002 || pt.onset > 0.002);

  const attackDb = (attackPct / 100) * 18;
  const sustainDb = (sustainPct / 100) * 18;
  const startMs = Math.round(140 + sensDb * 31);
  const startRatio = clamp(Math.round(8 + sensDb * 1.5), 5, 45);
  const active = attackPct !== 0 || sustainPct !== 0;

  let envPath = IDLE_ENV_PATH;
  let maskFill = IDLE_MASK_FILL;
  let onsetCurve: string;

  const startY = clamp(92 - attackDb * 2.1, 18, 128);
  const bodyY = clamp(92 - sustainDb * 2.1, 18, 128);

  if (historyActive) {
    const pts = historyRef.current;
    const stepX = 600 / (pts.length - 1);
    const envCoords: string[] = [];
    const maskCoords: string[] = ['M 0,152'];
    const gainCoords: string[] = [];

    for (let i = 0; i < pts.length; i++) {
      const x = (i * stepX).toFixed(1);
      const dbNorm = clamp((toDb(Math.max(pts[i].env, 1e-4)) + 60) / 60, 0, 1);
      const ey = (120 - dbNorm * 98).toFixed(1);
      envCoords.push(`${i === 0 ? 'M' : 'L'} ${x},${ey}`);

      const my = (152 - pts[i].onset * 52).toFixed(1);
      maskCoords.push(`L ${x},${my}`);

      const gy = (92 - (attackDb * pts[i].onset - sustainDb * (1 - pts[i].onset) * 0.4) * 2.1).toFixed(1);
      gainCoords.push(`${i === 0 ? 'M' : 'L'} ${x},${clamp(Number(gy), 18, 134)}`);
    }
    maskCoords.push('L 600,152 Z');
    envPath = envCoords.join(' ');
    maskFill = maskCoords.join(' ');
    onsetCurve = gainCoords.join(' ');
  } else {
    // Preview curve visualizing attack vs sustain gain over a sample phrase
    onsetCurve = `M 0,${bodyY} L 28,${bodyY} L 34,${startY} L 82,${startY} L 105,${bodyY} L 188,${bodyY} L 195,${startY} L 240,${startY} L 265,${bodyY} L 368,${bodyY} L 375,${startY} L 420,${startY} L 445,${bodyY} L 600,${bodyY}`;
  }

  return (
    <div className="transient-display-card">
      <div className="transient-card-head">
        <div>
          <span className="strong">{t.fxViz.onsetSplit}</span>{' '}
          <span className="weak-mono">
            {hasLiveSignal ? t.fxViz.liveEnvelopeSub : t.fxViz.idleEnvelopeSub}
          </span>
        </div>
        <span className={`weak-mono${active ? ' mono-accent' : ''}`}>
          {active ? t.fxViz.active : t.fxViz.neutral}
        </span>
      </div>

      <div className="transient-chart-box">
        <svg viewBox="0 0 600 165" preserveAspectRatio="none" className="transient-svg">
          <line x1="0" y1="92" x2="600" y2="92" stroke="var(--chart-grid)" />
          <path d={envPath} fill="none" stroke="var(--chart-axis)" strokeWidth="1.4" opacity="0.65" />
          <path d={maskFill} fill="var(--accent-soft)" stroke="var(--accent-border)" strokeWidth="1.4" />
          <path d={onsetCurve} fill="none" stroke="var(--accent)" strokeWidth="2.2" />
        </svg>
        <div className="t-label-left top">{t.fxViz.loudest}</div>
        <div className="t-label-left mid">{t.fxViz.same}</div>
        <div className="t-label-left bot">{t.fxViz.allBody}</div>
        <div className="t-label-right top">{t.fxViz.setForStarts}</div>
        <div className="t-label-right mid">{t.fxViz.setForBody}</div>
        <div className="t-time-axis">
          <span>{t.fxViz.timeAxis0}</span>
          <span>300</span>
          <span>600</span>
          <span>900</span>
          <span>1.2s</span>
          <span>1.5s</span>
          <span>1.8s</span>
        </div>
      </div>

      <div className="transient-stats">
        <div>
          <div className="stat-big">{startMs} ms</div>
          <div className="stat-sub">{t.fxViz.countedAsStart}</div>
        </div>
        <div>
          <div className="stat-big">{attackDb >= 0 ? `+${attackDb.toFixed(1)}` : attackDb.toFixed(1)} dB</div>
          <div className="stat-sub">{t.fxViz.onTheStarts}</div>
        </div>
        <div>
          <div className="stat-big">{sustainDb >= 0 ? `+${sustainDb.toFixed(1)}` : sustainDb.toFixed(1)} dB</div>
          <div className="stat-sub">{t.fxViz.onTheBody}</div>
        </div>
        <div>
          <div className="stat-big">{startRatio}%</div>
          <div className="stat-sub">{t.fxViz.ofTheWord}</div>
        </div>
        <div className="transient-live-pill">
          <span className={`status-dot${m.active ? ' accent' : ''}`} />
          <span>{t.fxViz.onsetPct(Math.round(m.onsetLevel * 100))}</span>
        </div>
      </div>

      <div className="transient-summary-line">
        <span>
          {t.fxViz.sensitivityLabel} <strong>{sensDb.toFixed(1)} dB</strong>{' '}
          {sensDb < 4 ? t.fxViz.gentle : sensDb > 8 ? t.fxViz.sensitive : t.fxViz.middling}
        </span>
        <span>
          {t.fxViz.attackLabel} <strong>{attackPct}%</strong> {attackDb.toFixed(1)} dB
        </span>
        <span>
          {t.fxViz.sustainLabel} <strong>{sustainPct}%</strong> {sustainDb.toFixed(1)} dB
        </span>
        <span style={{ marginLeft: 'auto' }}>{t.fxViz.mixSuffix(mixPct)}</span>
      </div>
    </div>
  );
});
TransientViz.displayName = 'TransientViz';

/* ─── Chorus Visualizer (dual-phase stereo LFO shimmer) ─── */
export const ChorusViz: React.FC<{ node: FxNode; meter?: NodeMeterState }> = React.memo(
  ({ node, meter }) => {
    const m = meter ?? emptyNodeMeter();
    const rate = node.params.rate ?? 0.85;
    const depth = node.params.depth ?? 4.5;
    const delay = node.params.delay ?? 14;
    const spread = node.params.spread ?? 100;
    const mix = node.params.mix ?? 35;
    const phaseRad = (spread / 100) * Math.PI * 0.5;
    const amp = clamp((depth / 15) * 44, 6, 46);
    const cycles = clamp(1.2 + rate * 0.6, 1.2, 4.2);

    const ptsL: string[] = [];
    const ptsR: string[] = [];
    for (let i = 0; i <= 60; i++) {
      const t = i / 60;
      const x = t * 280;
      const yL = 70 - Math.sin(t * Math.PI * 2 * cycles) * amp;
      const yR = 70 - Math.sin(t * Math.PI * 2 * cycles + phaseRad) * amp;
      ptsL.push(`${i === 0 ? 'M' : 'L'}${x.toFixed(1)},${yL.toFixed(1)}`);
      ptsR.push(`${i === 0 ? 'M' : 'L'}${x.toFixed(1)},${yR.toFixed(1)}`);
    }

    return (
      <div className="viz-card">
        <div className="viz-title">
          <span>CHORUS LFO</span>
          <span className="viz-badge">{mix.toFixed(0)}% WET</span>
        </div>
        <svg viewBox="0 0 280 140" className="viz-svg">
          <line x1="0" y1="70" x2="280" y2="70" stroke="var(--chart-zero)" strokeDasharray="3 3" />
          <line x1="0" y1="35" x2="280" y2="35" stroke="var(--chart-grid)" />
          <line x1="0" y1="105" x2="280" y2="105" stroke="var(--chart-grid)" />
          <path d={ptsR.join(' ')} fill="none" stroke="var(--amber)" strokeWidth="1.8" strokeOpacity="0.82" />
          <path d={ptsL.join(' ')} fill="none" stroke="var(--accent)" strokeWidth="2.2" />
        </svg>
        <div className="viz-metrics">
          <div className="viz-kv">
            <span>RATE</span>
            <strong>{rate.toFixed(2)} Hz</strong>
          </div>
          <div className="viz-kv">
            <span>DELAY</span>
            <strong>{delay.toFixed(1)} ms</strong>
          </div>
          <div className="viz-kv">
            <span>SPREAD</span>
            <strong>{Math.round(spread)}%</strong>
          </div>
          <div className="viz-kv">
            <span>OUT</span>
            <strong>{m.outPeakL > 0.0001 || m.outPeakR > 0.0001 ? `${toDb(Math.max(m.outPeakL, m.outPeakR)).toFixed(1)} dB` : '-∞'}</strong>
          </div>
        </div>
      </div>
    );
  },
);
ChorusViz.displayName = 'ChorusViz';

/* ─── Flanger Visualizer (swept comb-filter response) ─── */
export const FlangerViz: React.FC<{ node: FxNode; meter?: NodeMeterState }> = React.memo(
  ({ node, meter }) => {
    const m = meter ?? emptyNodeMeter();
    const rate = node.params.rate ?? 0.35;
    const depth = node.params.depth ?? 2.4;
    const delay = node.params.delay ?? 2.8;
    const feedback = node.params.feedback ?? 45;
    const mix = node.params.mix ?? 45;
    const notches = clamp(2.5 + delay * 0.9, 2.5, 9.5);
    const resAmp = clamp(16 + Math.abs(feedback) * 0.42, 16, 52);

    const path: string[] = [];
    for (let i = 0; i <= 80; i++) {
      const t = i / 80;
      const x = t * 280;
      const comb = Math.cos(t * Math.PI * 2 * notches);
      const y = 74 - comb * resAmp * clamp(depth / 3, 0.35, 1.15);
      path.push(`${i === 0 ? 'M' : 'L'}${x.toFixed(1)},${clamp(y, 12, 128).toFixed(1)}`);
    }

    return (
      <div className="viz-card">
        <div className="viz-title">
          <span>COMB SWEEP</span>
          <span className="viz-badge">{mix.toFixed(0)}% WET</span>
        </div>
        <svg viewBox="0 0 280 140" className="viz-svg">
          <line x1="0" y1="74" x2="280" y2="74" stroke="var(--chart-zero)" strokeDasharray="3 3" />
          <line x1="70" y1="0" x2="70" y2="140" stroke="var(--chart-grid)" />
          <line x1="140" y1="0" x2="140" y2="140" stroke="var(--chart-grid)" />
          <line x1="210" y1="0" x2="210" y2="140" stroke="var(--chart-grid)" />
          <path d={path.join(' ')} fill="none" stroke="var(--chart-curve-end)" strokeWidth="2.1" />
        </svg>
        <div className="viz-metrics">
          <div className="viz-kv">
            <span>RATE</span>
            <strong>{rate.toFixed(2)} Hz</strong>
          </div>
          <div className="viz-kv">
            <span>FEEDBACK</span>
            <strong>{Math.round(feedback)}%</strong>
          </div>
          <div className="viz-kv">
            <span>DEPTH</span>
            <strong>{depth.toFixed(1)} ms</strong>
          </div>
          <div className="viz-kv">
            <span>OUT</span>
            <strong>{m.outPeakL > 0.0001 || m.outPeakR > 0.0001 ? `${toDb(Math.max(m.outPeakL, m.outPeakR)).toFixed(1)} dB` : '-∞'}</strong>
          </div>
        </div>
      </div>
    );
  },
);
FlangerViz.displayName = 'FlangerViz';

/* ─── Phaser Visualizer (cascaded allpass notch sweep) ─── */
export const PhaserViz: React.FC<{ node: FxNode; meter?: NodeMeterState }> = React.memo(
  ({ node, meter }) => {
    const m = meter ?? emptyNodeMeter();
    const rate = node.params.rate ?? 0.5;
    const depth = node.params.depth ?? 70;
    const baseFreq = node.params.baseFreq ?? 650;
    const stages = Math.round(clamp(node.params.stages ?? 4, 2, 6));
    const mix = node.params.mix ?? 50;
    const notchCount = Math.max(1, Math.round(stages / 2));

    const path: string[] = [];
    for (let i = 0; i <= 80; i++) {
      const t = i / 80;
      const x = t * 280;
      let dip = 0;
      for (let n = 0; n < notchCount; n++) {
        const center = 0.22 + (n + 0.5) * (0.56 / notchCount) + (depth - 50) * 0.0018;
        const d = (t - center) / 0.055;
        dip += Math.exp(-d * d);
      }
      const y = 34 + dip * (22 + (mix / 100) * 58);
      path.push(`${i === 0 ? 'M' : 'L'}${x.toFixed(1)},${clamp(y, 16, 128).toFixed(1)}`);
    }

    return (
      <div className="viz-card">
        <div className="viz-title">
          <span>ALLPASS NOTCHES</span>
          <span className="viz-badge">{stages} STG</span>
        </div>
        <svg viewBox="0 0 280 140" className="viz-svg">
          <line x1="0" y1="34" x2="280" y2="34" stroke="var(--chart-zero)" strokeDasharray="3 3" />
          <line x1="0" y1="74" x2="280" y2="74" stroke="var(--chart-grid)" />
          <line x1="0" y1="114" x2="280" y2="114" stroke="var(--chart-grid)" />
          <path d={path.join(' ')} fill="none" stroke="var(--accent)" strokeWidth="2.2" />
        </svg>
        <div className="viz-metrics">
          <div className="viz-kv">
            <span>BASE</span>
            <strong>{Math.round(baseFreq)} Hz</strong>
          </div>
          <div className="viz-kv">
            <span>RATE</span>
            <strong>{rate.toFixed(2)} Hz</strong>
          </div>
          <div className="viz-kv">
            <span>DEPTH</span>
            <strong>{Math.round(depth)}%</strong>
          </div>
          <div className="viz-kv">
            <span>OUT</span>
            <strong>{m.outPeakL > 0.0001 || m.outPeakR > 0.0001 ? `${toDb(Math.max(m.outPeakL, m.outPeakR)).toFixed(1)} dB` : '-∞'}</strong>
          </div>
        </div>
      </div>
    );
  },
);
PhaserViz.displayName = 'PhaserViz';

/* ─── Stereo Imager Visualizer (Mid/Side vector field) ─── */
export const StereoImagerViz: React.FC<{ node: FxNode; meter?: NodeMeterState }> = React.memo(
  ({ node, meter }) => {
    const m = meter ?? emptyNodeMeter();
    const width = node.params.width ?? 125;
    const monoBass = node.params.monoBass ?? 120;
    const balance = node.params.balance ?? 0;
    const halfSpread = clamp((width / 200) * 108, 6, 110);
    const tilt = clamp(balance * 34, -34, 34);
    const midLevel = clamp(m.fastEnv, 0, 1);
    const sideLevel = clamp(m.slowEnv, 0, 1);

    return (
      <div className="viz-card">
        <div className="viz-title">
          <span>MID / SIDE FIELD</span>
          <span className="viz-badge">{Math.round(width)}%</span>
        </div>
        <svg viewBox="0 0 280 140" className="viz-svg">
          <line x1="140" y1="16" x2="140" y2="128" stroke="var(--chart-zero)" strokeDasharray="3 3" />
          <line x1="18" y1="128" x2="262" y2="128" stroke="var(--chart-grid)" />
          <polygon
            points={`140,128 ${140 - halfSpread + tilt},${28} ${140 + halfSpread + tilt},${28}`}
            fill="var(--accent-soft)"
            stroke="var(--accent)"
            strokeWidth="1.8"
          />
          <rect x="134" y={128 - midLevel * 92} width="12" height={midLevel * 92} rx="3" fill="var(--chart-curve-end)" opacity="0.72" />
          <line
            x1={140 - sideLevel * halfSpread + tilt}
            y1="78"
            x2={140 + sideLevel * halfSpread + tilt}
            y2="78"
            stroke="var(--amber)"
            strokeWidth="3"
            strokeLinecap="round"
          />
          <text x="16" y="24" fill="var(--chart-axis)" fontSize="10">L</text>
          <text x="136" y="13" fill="var(--chart-axis)" fontSize="10">M</text>
          <text x="256" y="24" fill="var(--chart-axis)" fontSize="10">R</text>
        </svg>
        <div className="viz-metrics">
          <div className="viz-kv">
            <span>WIDTH</span>
            <strong>{Math.round(width)}%</strong>
          </div>
          <div className="viz-kv">
            <span>MONO BASS</span>
            <strong>{Math.round(monoBass)} Hz</strong>
          </div>
          <div className="viz-kv">
            <span>MID</span>
            <strong>{midLevel > 0.0001 ? `${toDb(midLevel).toFixed(1)}` : '-∞'}</strong>
          </div>
          <div className="viz-kv">
            <span>SIDE</span>
            <strong>{sideLevel > 0.0001 ? `${toDb(sideLevel).toFixed(1)}` : '-∞'}</strong>
          </div>
        </div>
      </div>
    );
  },
);
StereoImagerViz.displayName = 'StereoImagerViz';

/* ─── Widener Visualizer (Haas stereo arc & mono safety) ─── */
export const WidenerViz: React.FC<{ node: FxNode; meter?: NodeMeterState }> = React.memo(
  ({ node, meter }) => {
    const m = meter ?? emptyNodeMeter();
    const amount = node.params.amount ?? 40;
    const haasMs = node.params.haasMs ?? 9;
    const mix = node.params.mix ?? 70;
    const arcSpread = clamp((amount / 150) * 112, 8, 114);
    const liveR = clamp(Math.max(m.outPeakL, m.outPeakR), 0, 1);

    return (
      <div className="viz-card">
        <div className="viz-title">
          <span>HAAS SPREAD</span>
          <span className="viz-badge">{Math.round(amount)}%</span>
        </div>
        <svg viewBox="0 0 280 140" className="viz-svg">
          <path
            d={`M ${140 - arcSpread} 118 A ${arcSpread} ${arcSpread * 0.72} 0 0 1 ${140 + arcSpread} 118`}
            fill="none"
            stroke="var(--chart-grid)"
            strokeWidth="6"
            strokeLinecap="round"
          />
          <path
            d={`M ${140 - arcSpread * (mix / 100)} 118 A ${arcSpread * (mix / 100)} ${arcSpread * 0.72 * (mix / 100)} 0 0 1 ${140 + arcSpread * (mix / 100)} 118`}
            fill="var(--accent-soft)"
            stroke="var(--accent)"
            strokeWidth="2.4"
            strokeLinecap="round"
          />
          <circle cx="140" cy="118" r={5 + liveR * 9} fill="var(--chart-curve-end)" opacity="0.85" />
          <text x="16" y="132" fill="var(--chart-axis)" fontSize="10">L (0ms)</text>
          <text x="206" y="132" fill="var(--chart-axis)" fontSize="10">R (+{haasMs.toFixed(1)}ms)</text>
        </svg>
        <div className="viz-metrics">
          <div className="viz-kv">
            <span>WIDTH</span>
            <strong>{Math.round(amount)}%</strong>
          </div>
          <div className="viz-kv">
            <span>HAAS</span>
            <strong>{haasMs.toFixed(1)} ms</strong>
          </div>
          <div className="viz-kv">
            <span>MIX</span>
            <strong>{Math.round(mix)}%</strong>
          </div>
          <div className="viz-kv">
            <span>OUT</span>
            <strong>{liveR > 0.0001 ? `${toDb(liveR).toFixed(1)} dB` : '-∞'}</strong>
          </div>
        </div>
      </div>
    );
  },
);
WidenerViz.displayName = 'WidenerViz';

