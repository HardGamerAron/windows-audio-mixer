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
