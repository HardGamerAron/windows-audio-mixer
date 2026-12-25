/**
 * Built-in DSP plugins with stateful in-place parameter updates, NaN protection, and live telemetry.
 */
import { Biquad, clamp, SAMPLE_RATE, sanitizeSample, timeCoef, toDb, toLinear } from './dsp';

export interface HostControl {
  name: string;
  value: number;
  min: number;
  max: number;
  display: string;
}

export interface NodeMeterState {
  inPeakL: number;
  inPeakR: number;
  outPeakL: number;
  outPeakR: number;
  grDb: number;
  detectDb: number;
  voicePct: number;
  noiseRemovedDb: number;
  active: boolean;
  onsetLevel: number;
  fastEnv: number;
  slowEnv: number;
}

export function emptyNodeMeter(): NodeMeterState {
  return {
    inPeakL: 0,
    inPeakR: 0,
    outPeakL: 0,
    outPeakR: 0,
    grDb: 0,
    detectDb: -60,
    voicePct: 0,
    noiseRemovedDb: 0,
    active: false,
    onsetLevel: 0,
    fastEnv: 0,
    slowEnv: 0,
  };
}

export function resetNodeMeter(m: NodeMeterState): void {
  m.inPeakL = 0;
  m.inPeakR = 0;
  m.outPeakL = 0;
  m.outPeakR = 0;
  m.grDb = 0;
  m.detectDb = -60;
  m.voicePct = 0;
  m.noiseRemovedDb = 0;
  m.active = false;
  m.onsetLevel = 0;
  m.fastEnv = 0;
  m.slowEnv = 0;
}

export function copyNodeMeter(dst: NodeMeterState, src: NodeMeterState): void {
  dst.inPeakL = src.inPeakL;
  dst.inPeakR = src.inPeakR;
  dst.outPeakL = src.outPeakL;
  dst.outPeakR = src.outPeakR;
  dst.grDb = src.grDb;
  dst.detectDb = src.detectDb;
  dst.voicePct = src.voicePct;
  dst.noiseRemovedDb = src.noiseRemovedDb;
  dst.active = src.active;
  dst.onsetLevel = src.onsetLevel;
  dst.fastEnv = src.fastEnv;
  dst.slowEnv = src.slowEnv;
}

export interface AudioPlugin {
  name: string;
  processInPlace(buffer: Float32Array, sampleRate?: number): void;
  parameters(): HostControl[];
}

export interface StereoNodeProcessor {
  name: string;
  latencyMs: number;
  processStereo(left: Float32Array, right: Float32Array, sr: number, meter: NodeMeterState): void;
}

function makeControl(name: string, value: number, min: number, max: number): HostControl {
  return { name, value, min, max, display: value.toFixed(1) };
}

/** 1. Noise Suppressor (gate/expander with wet/dry mix and voice activity metering). */
export class NoiseSuppressor implements AudioPlugin, StereoNodeProcessor {
  name = 'Noise Suppression';
  latencyMs = 0;
  private env = 0;
  private gain = 1;
  private smoothedVoice = 0;
  private smoothedRemovedDb = 0;

  constructor(
    public mixPct: number,
    public thresholdDb: number,
    public strength: number,
    public attackMs: number,
    public releaseMs: number,
  ) {}

  updateParams(
    mixPct: number,
    thresholdDb: number,
    strength: number,
    attackMs: number,
    releaseMs: number,
  ): void {
    this.mixPct = mixPct;
    this.thresholdDb = thresholdDb;
    this.strength = strength;
    this.attackMs = attackMs;
    this.releaseMs = releaseMs;
  }

  processInPlace(buffer: Float32Array, sr: number = SAMPLE_RATE): void {
    const dummy = emptyNodeMeter();
    this.processStereo(buffer, buffer, sr, dummy);
  }

  processStereo(left: Float32Array, right: Float32Array, sr: number, meter: NodeMeterState): void {
    const thr = toLinear(this.thresholdDb);
    const floor = toLinear(-clamp(this.strength * 12, 0, 60));
    const mix = clamp(this.mixPct / 100, 0, 1);
    const ca = timeCoef(this.attackMs, sr);
    const cr = timeCoef(this.releaseMs, sr);
    const ce = timeCoef(5, sr);

    let maxInL = 0;
    let maxInR = 0;
    let maxOutL = 0;
    let maxOutR = 0;
    let minGain = 1;
    let voiceHits = 0;

    for (let i = 0; i < left.length; i++) {
      const l = sanitizeSample(left[i]);
      const r = sanitizeSample(right[i]);
      const al = Math.abs(l);
      const ar = Math.abs(r);
      if (al > maxInL) maxInL = al;
      if (ar > maxInR) maxInR = ar;
      const det = al > ar ? al : ar;

      this.env = ce * this.env + (1 - ce) * det;
      const isVoice = this.env >= thr;
      if (isVoice) voiceHits++;

      const target = isVoice ? 1 : floor;
      const c = target > this.gain ? ca : cr;
      this.gain = c * this.gain + (1 - c) * target;

      const applied = 1 - mix + mix * this.gain;
      if (applied < minGain) minGain = applied;

      const ol = l * applied;
      const or = r * applied;
      left[i] = ol;
      right[i] = or;
      const aol = Math.abs(ol);
      const aor = Math.abs(or);
      if (aol > maxOutL) maxOutL = aol;
      if (aor > maxOutR) maxOutR = aor;
    }

    const instantVoice = left.length > 0 ? (voiceHits / left.length) * 100 : 0;
    this.smoothedVoice = this.smoothedVoice * 0.75 + instantVoice * 0.25;
    const removedDb = Math.min(0, toDb(minGain));
    this.smoothedRemovedDb = this.smoothedRemovedDb * 0.6 + removedDb * 0.4;

    meter.inPeakL = maxInL;
    meter.inPeakR = maxInR;
    meter.outPeakL = maxOutL;
    meter.outPeakR = maxOutR;
    meter.detectDb = toDb(this.env);
    meter.voicePct = Math.round(this.smoothedVoice);
    meter.noiseRemovedDb = this.smoothedRemovedDb;
    meter.grDb = Math.max(0, -this.smoothedRemovedDb);
    meter.active = this.env >= thr;
  }

  parameters(): HostControl[] {
    return [
      makeControl('Mix (%)', this.mixPct, 0, 100),
      makeControl('Threshold (dB)', this.thresholdDb, -70, -10),
      makeControl('Strength', this.strength, 0, 5),
      makeControl('Attack (ms)', this.attackMs, 0.1, 50),
      makeControl('Release (ms)', this.releaseMs, 10, 500),
    ];
  }
}

/** 2. Gain Plugin (dB gain, stereo balance/pan, phase invert). */
export class GainPlugin implements AudioPlugin, StereoNodeProcessor {
  name = 'Gain';
  latencyMs = 0;
  private gainLin: number;
  bypass = false;

  constructor(
    gainDb: number,
    public pan: number = 0,
    public phaseInvert: boolean = false,
  ) {
    this.gainLin = toLinear(gainDb);
  }

  updateParams(gainDb: number, pan: number, phaseInvert: boolean): void {
    this.gainLin = toLinear(gainDb);
    this.pan = pan;
    this.phaseInvert = phaseInvert;
  }

  setGainDb(gainDb: number): void {
    this.gainLin = toLinear(gainDb);
  }

  getGainDb(): number {
    return toDb(this.gainLin);
  }

  processInPlace(buffer: Float32Array): void {
    if (this.bypass) return;
    const sign = this.phaseInvert ? -1 : 1;
    const g = this.gainLin * sign;
    for (let i = 0; i < buffer.length; i++) {
      buffer[i] = sanitizeSample(buffer[i]) * g;
    }
  }

  processStereo(left: Float32Array, right: Float32Array, _sr: number, meter: NodeMeterState): void {
    const sign = this.phaseInvert ? -1 : 1;
    const p = clamp(this.pan, -1, 1);
    const gl = this.gainLin * sign * (p > 0 ? 1 - p : 1);
    const gr = this.gainLin * sign * (p < 0 ? 1 + p : 1);
    let inL = 0;
    let inR = 0;
    let outL = 0;
    let outR = 0;
    for (let i = 0; i < left.length; i++) {
      const l = sanitizeSample(left[i]);
      const r = sanitizeSample(right[i]);
      const al = Math.abs(l);
      const ar = Math.abs(r);
      if (al > inL) inL = al;
      if (ar > inR) inR = ar;
      const ol = l * gl;
      const or = r * gr;
      left[i] = ol;
      right[i] = or;
      const aol = Math.abs(ol);
      const aor = Math.abs(or);
      if (aol > outL) outL = aol;
      if (aor > outR) outR = aor;
    }
    meter.inPeakL = inL;
    meter.inPeakR = inR;
    meter.outPeakL = outL;
    meter.outPeakR = outR;
    meter.active = outL > 0.001 || outR > 0.001;
  }

  parameters(): HostControl[] {
    return [
      makeControl('Gain (dB)', this.getGainDb(), -24, 24),
      makeControl('Pan', this.pan, -1, 1),
    ];
  }
}

/** 3. De-Esser (Split-band / Wide-band sibilance suppressor with Listen & Delta modes). */
export class DeEsser implements AudioPlugin, StereoNodeProcessor {
  name = 'De-Esser';
  latencyMs = 0;
  private bandL: Biquad;
  private bandR: Biquad;
  private envDb = 0;
  private lastSr = SAMPLE_RATE;

  constructor(
    public thresholdDb: number,
    public rangeDb: number,
    public centerFreq: number,
    public bandwidth: number,
    public splitBand: boolean,
    public ratio: number,
    public attackMs: number,
    public releaseMs: number,
    public listen: boolean = false,
    public delta: boolean = false,
    sr: number = SAMPLE_RATE,
  ) {
    this.lastSr = sr;
    const q = clamp(1.5 / Math.max(bandwidth, 0.25), 0.35, 8);
    this.bandL = Biquad.bandpass(centerFreq, q, sr);
    this.bandR = Biquad.bandpass(centerFreq, q, sr);
  }

  updateParams(
    thresholdDb: number,
    rangeDb: number,
    centerFreq: number,
    bandwidth: number,
    splitBand: boolean,
    ratio: number,
    attackMs: number,
    releaseMs: number,
    listen: boolean,
    delta: boolean,
    sr: number,
  ): void {
    const filterChanged =
      this.centerFreq !== centerFreq || this.bandwidth !== bandwidth || this.lastSr !== sr;
    this.thresholdDb = thresholdDb;
    this.rangeDb = rangeDb;
    this.centerFreq = centerFreq;
    this.bandwidth = bandwidth;
    this.splitBand = splitBand;
    this.ratio = ratio;
    this.attackMs = attackMs;
    this.releaseMs = releaseMs;
    this.listen = listen;
    this.delta = delta;
    this.lastSr = sr;

    if (filterChanged) {
      const q = clamp(1.5 / Math.max(bandwidth, 0.25), 0.35, 8);
      const next = Biquad.bandpass(centerFreq, q, sr);
      this.bandL.copyCoefficientsFrom(next);
      this.bandR.copyCoefficientsFrom(next);
    }
  }

  processInPlace(buffer: Float32Array, sr: number = SAMPLE_RATE): void {
    this.processStereo(buffer, new Float32Array(buffer.length), sr, emptyNodeMeter());
  }

  processStereo(left: Float32Array, right: Float32Array, sr: number, meter: NodeMeterState): void {
    const ca = timeCoef(this.attackMs, sr);
    const cr = timeCoef(this.releaseMs, sr);
    const slope = 1 - 1 / Math.max(this.ratio, 1);
    const maxRange = Math.max(this.rangeDb, 0);
    let maxInL = 0;
    let maxInR = 0;
    let maxDetect = 0;
    let maxGr = 0;
    let maxOutL = 0;
    let maxOutR = 0;

    for (let i = 0; i < left.length; i++) {
      const l = sanitizeSample(left[i]);
      const r = sanitizeSample(right[i]);
      const al = Math.abs(l);
      const ar = Math.abs(r);
      if (al > maxInL) maxInL = al;
      if (ar > maxInR) maxInR = ar;

      const bl = this.bandL.process(l);
      const br = this.bandR.process(r);
      const det = Math.max(Math.abs(bl), Math.abs(br));
      if (det > maxDetect) maxDetect = det;

      const over = toDb(det) - this.thresholdDb;
      const target = over <= 0 ? 0 : Math.min(maxRange, slope * over);
      const c = target > this.envDb ? ca : cr;
      this.envDb = c * this.envDb + (1 - c) * target;
      if (this.envDb > maxGr) maxGr = this.envDb;

      const redLin = toLinear(-this.envDb);
      if (this.listen) {
        left[i] = bl;
        right[i] = br;
      } else if (this.delta) {
        left[i] = this.splitBand ? bl * (1 - redLin) : l * (1 - redLin);
        right[i] = this.splitBand ? br * (1 - redLin) : r * (1 - redLin);
      } else if (this.splitBand) {
        left[i] = l - bl * (1 - redLin);
        right[i] = r - br * (1 - redLin);
      } else {
        left[i] = l * redLin;
        right[i] = r * redLin;
      }

      const aol = Math.abs(left[i]);
      const aor = Math.abs(right[i]);
      if (aol > maxOutL) maxOutL = aol;
      if (aor > maxOutR) maxOutR = aor;
    }

    meter.inPeakL = maxInL;
    meter.inPeakR = maxInR;
    meter.detectDb = toDb(maxDetect);
    meter.grDb = maxGr;
    meter.outPeakL = maxOutL;
    meter.outPeakR = maxOutR;
    meter.active = maxGr > 0.2;
  }

  parameters(): HostControl[] {
    return [
      makeControl('Threshold (dB)', this.thresholdDb, -60, 0),
      makeControl('Range (dB)', this.rangeDb, 0, 24),
      makeControl('Frequency (Hz)', this.centerFreq, 2000, 12000),
      makeControl('Bandwidth', this.bandwidth, 0.5, 4),
      makeControl('Ratio', this.ratio, 1, 20),
      makeControl('Attack (ms)', this.attackMs, 0.1, 10),
      makeControl('Release (ms)', this.releaseMs, 20, 200),
    ];
  }
}

/** 4. Compressor with soft knee, makeup gain, sidechain HP/LP filters, and Listen mode. */
export class CompressorPlugin implements AudioPlugin, StereoNodeProcessor {
  name = 'Compressor';
  latencyMs = 0;
  private envDb = 0;
  private scHpL: Biquad;
  private scHpR: Biquad;
  private scLpL: Biquad;
  private scLpR: Biquad;
  private lastSr = SAMPLE_RATE;

  constructor(
    public thresholdDb: number,
    public ratio: number,
    public attackMs: number,
    public releaseMs: number,
    public kneeDb: number,
    public makeupGainDb: number = 0,
    public sidechainHpHz: number = 20,
    public sidechainLpHz: number = 20000,
    public listen: boolean = false,
    sr: number = SAMPLE_RATE,
  ) {
    this.lastSr = sr;
    this.scHpL = Biquad.highPass(sidechainHpHz, 0.707, sr);
    this.scHpR = Biquad.highPass(sidechainHpHz, 0.707, sr);
    this.scLpL = Biquad.lowPass(sidechainLpHz, 0.707, sr);
    this.scLpR = Biquad.lowPass(sidechainLpHz, 0.707, sr);
  }

  updateParams(
    thresholdDb: number,
    ratio: number,
    attackMs: number,
    releaseMs: number,
    kneeDb: number,
    makeupGainDb: number,
    sidechainHpHz: number,
    sidechainLpHz: number,
    listen: boolean,
    sr: number,
  ): void {
    const hpChanged = this.sidechainHpHz !== sidechainHpHz || this.lastSr !== sr;
    const lpChanged = this.sidechainLpHz !== sidechainLpHz || this.lastSr !== sr;
    this.thresholdDb = thresholdDb;
    this.ratio = ratio;
    this.attackMs = attackMs;
    this.releaseMs = releaseMs;
    this.kneeDb = kneeDb;
    this.makeupGainDb = makeupGainDb;
    this.sidechainHpHz = sidechainHpHz;
    this.sidechainLpHz = sidechainLpHz;
    this.listen = listen;
    this.lastSr = sr;

    if (hpChanged) {
      const nextHp = Biquad.highPass(sidechainHpHz, 0.707, sr);
      this.scHpL.copyCoefficientsFrom(nextHp);
      this.scHpR.copyCoefficientsFrom(nextHp);
    }
    if (lpChanged) {
      const nextLp = Biquad.lowPass(sidechainLpHz, 0.707, sr);
      this.scLpL.copyCoefficientsFrom(nextLp);
      this.scLpR.copyCoefficientsFrom(nextLp);
    }
  }

  private gainReductionDb(levelDb: number): number {
    const slope = 1 - 1 / Math.max(this.ratio, 1);
    const over = levelDb - this.thresholdDb;
    const knee = Math.max(this.kneeDb, 0);
    if (2 * over < -knee) return 0;
    if (2 * Math.abs(over) <= knee) {
      return (slope * Math.pow(over + knee * 0.5, 2)) / (2 * Math.max(knee, 1e-6));
    }
    return slope * over;
  }

  processInPlace(buffer: Float32Array, sr: number = SAMPLE_RATE): void {
    this.processStereo(buffer, new Float32Array(buffer.length), sr, emptyNodeMeter());
  }

  processStereo(left: Float32Array, right: Float32Array, sr: number, meter: NodeMeterState): void {
    const ca = timeCoef(this.attackMs, sr);
    const cr = timeCoef(this.releaseMs, sr);
    const makeupLin = toLinear(this.makeupGainDb);
    const useHp = this.sidechainHpHz > 25;
    const useLp = this.sidechainLpHz < 19500;

    let maxInL = 0;
    let maxInR = 0;
    let maxOutL = 0;
    let maxOutR = 0;
    let maxGr = 0;
    let maxDet = 0;

    for (let i = 0; i < left.length; i++) {
      const l = sanitizeSample(left[i]);
      const r = sanitizeSample(right[i]);
      const al = Math.abs(l);
      const ar = Math.abs(r);
      if (al > maxInL) maxInL = al;
      if (ar > maxInR) maxInR = ar;

      let sl = l;
      let srSample = r;
      if (useHp) {
        sl = this.scHpL.process(sl);
        srSample = this.scHpR.process(srSample);
      }
      if (useLp) {
        sl = this.scLpL.process(sl);
        srSample = this.scLpR.process(srSample);
      }

      const det = Math.max(Math.abs(sl), Math.abs(srSample));
      if (det > maxDet) maxDet = det;

      const target = this.gainReductionDb(toDb(det));
      const c = target > this.envDb ? ca : cr;
      this.envDb = c * this.envDb + (1 - c) * target;
      if (this.envDb > maxGr) maxGr = this.envDb;

      if (this.listen) {
        left[i] = sl;
        right[i] = srSample;
      } else {
        const g = toLinear(-this.envDb) * makeupLin;
        left[i] = l * g;
        right[i] = r * g;
      }

      const aol = Math.abs(left[i]);
      const aor = Math.abs(right[i]);
      if (aol > maxOutL) maxOutL = aol;
      if (aor > maxOutR) maxOutR = aor;
    }

    meter.inPeakL = maxInL;
    meter.inPeakR = maxInR;
    meter.outPeakL = maxOutL;
    meter.outPeakR = maxOutR;
    meter.detectDb = toDb(maxDet);
    meter.grDb = maxGr;
    meter.active = maxGr > 0.2;
  }

  parameters(): HostControl[] {
    return [
      makeControl('Threshold', this.thresholdDb, -60, 0),
      makeControl('Ratio', this.ratio, 1, 20),
      makeControl('Attack (ms)', this.attackMs, 0.1, 50),
      makeControl('Release (ms)', this.releaseMs, 10, 1000),
      makeControl('Knee (dB)', this.kneeDb, 0, 12),
      makeControl('Makeup (dB)', this.makeupGainDb, 0, 24),
    ];
  }
}

/** 5. Peak Limiter with Attack & Release controls. */
export class Limiter implements AudioPlugin, StereoNodeProcessor {
  name = 'Limiter';
  latencyMs = 0;
  private gain = 1;

  constructor(
    public ceilingDb: number,
    public releaseMs: number,
    public attackMs: number = 0.5,
  ) {}

  updateParams(ceilingDb: number, releaseMs: number, attackMs: number): void {
    this.ceilingDb = ceilingDb;
    this.releaseMs = releaseMs;
    this.attackMs = attackMs;
  }

  processInPlace(buffer: Float32Array, sr: number = SAMPLE_RATE): void {
    this.processStereo(buffer, new Float32Array(buffer.length), sr, emptyNodeMeter());
  }

  processStereo(left: Float32Array, right: Float32Array, sr: number, meter: NodeMeterState): void {
    const ceil = toLinear(this.ceilingDb);
    const atk = this.attackMs <= 0.1 ? 0 : timeCoef(this.attackMs, sr);
    const rel = timeCoef(this.releaseMs, sr);

    let maxInL = 0;
    let maxInR = 0;
    let maxOutL = 0;
    let maxOutR = 0;
    let minGain = 1;

    for (let i = 0; i < left.length; i++) {
      const l = sanitizeSample(left[i]);
      const r = sanitizeSample(right[i]);
      const al = Math.abs(l);
      const ar = Math.abs(r);
      const a = al > ar ? al : ar;
      if (al > maxInL) maxInL = al;
      if (ar > maxInR) maxInR = ar;

      const target = a > ceil ? ceil / a : 1;
      if (target < this.gain) {
        this.gain = atk === 0 ? target : Math.min(target, atk * this.gain + (1 - atk) * target);
      } else {
        this.gain = rel * this.gain + (1 - rel) * target;
      }
      if (this.gain < minGain) minGain = this.gain;

      const ol = clamp(l * this.gain, -ceil, ceil);
      const or = clamp(r * this.gain, -ceil, ceil);
      left[i] = ol;
      right[i] = or;
      const aol = Math.abs(ol);
      const aor = Math.abs(or);
      if (aol > maxOutL) maxOutL = aol;
      if (aor > maxOutR) maxOutR = aor;
    }

    meter.inPeakL = maxInL;
    meter.inPeakR = maxInR;
    meter.outPeakL = maxOutL;
    meter.outPeakR = maxOutR;
    meter.grDb = Math.max(0, -toDb(minGain));
    meter.active = meter.grDb > 0.1;
  }

  parameters(): HostControl[] {
    return [
      makeControl('Ceiling (dB)', this.ceilingDb, -20, 0),
      makeControl('Release (ms)', this.releaseMs, 1, 100),
      makeControl('Attack (ms)', this.attackMs, 0.1, 10),
    ];
  }
}

/** 6. Transient Shaper (Attack %, Sustain %, Mix %, Sensitivity dB). */
export class Transient implements AudioPlugin, StereoNodeProcessor {
  name = 'Transient';
  latencyMs = 0;
  private fast = 0;
  private slow = 0;

  constructor(
    public attackPct: number,
    public sustainPct: number,
    public mixPct: number,
    public sensitivityDb: number,
  ) {}

  updateParams(attackPct: number, sustainPct: number, mixPct: number, sensitivityDb: number): void {
    this.attackPct = attackPct;
    this.sustainPct = sustainPct;
    this.mixPct = mixPct;
    this.sensitivityDb = sensitivityDb;
  }

  processInPlace(buffer: Float32Array, sr: number = SAMPLE_RATE): void {
    this.processStereo(buffer, new Float32Array(buffer.length), sr, emptyNodeMeter());
  }

  processStereo(left: Float32Array, right: Float32Array, sr: number, meter: NodeMeterState): void {
    const cf = timeCoef(1, sr);
    const cs = timeCoef(30, sr);
    const attackDb = (this.attackPct / 100) * 18;
    const sustainDb = (this.sustainPct / 100) * 18;
    const mix = clamp(this.mixPct / 100, 0, 1);
    const sensScale = clamp(this.sensitivityDb / 6, 0.15, 2.5);
    const gate = toLinear(-60);

    let maxInL = 0;
    let maxInR = 0;
    let maxOutL = 0;
    let maxOutR = 0;
    let avgOnset = 0;

    for (let i = 0; i < left.length; i++) {
      const l = sanitizeSample(left[i]);
      const r = sanitizeSample(right[i]);
      const al = Math.abs(l);
      const ar = Math.abs(r);
      const a = al > ar ? al : ar;
      if (al > maxInL) maxInL = al;
      if (ar > maxInR) maxInR = ar;

      this.fast = cf * this.fast + (1 - cf) * a;
      this.slow = cs * this.slow + (1 - cs) * a;

      if (this.slow >= gate) {
        const diff = clamp(((this.fast - this.slow) / (this.slow + 1e-9)) * sensScale, -1, 1);
        if (diff > 0) avgOnset += diff;
        const gainDb = diff > 0 ? attackDb * diff : sustainDb * -diff;
        const wetLin = toLinear(gainDb);
        const applied = 1 - mix + mix * wetLin;
        left[i] = l * applied;
        right[i] = r * applied;
      } else {
        left[i] = l;
        right[i] = r;
      }

      const aol = Math.abs(left[i]);
      const aor = Math.abs(right[i]);
      if (aol > maxOutL) maxOutL = aol;
      if (aor > maxOutR) maxOutR = aor;
    }

    meter.inPeakL = maxInL;
    meter.inPeakR = maxInR;
    meter.outPeakL = maxOutL;
    meter.outPeakR = maxOutR;
    meter.onsetLevel = left.length > 0 ? avgOnset / left.length : 0;
    meter.fastEnv = this.fast;
    meter.slowEnv = this.slow;
    meter.active = meter.onsetLevel > 0.05;
  }

  parameters(): HostControl[] {
    return [
      makeControl('Attack (%)', this.attackPct, -100, 100),
      makeControl('Sustain (%)', this.sustainPct, -100, 100),
      makeControl('Mix (%)', this.mixPct, 0, 100),
      makeControl('Sensitivity (dB)', this.sensitivityDb, 0, 12),
    ];
  }
}

/** 7. Delay (ring buffer feedback delay line). */
export class DelayPlugin implements AudioPlugin {
  name = 'Delay';
  private buf: Float32Array;
  private pos = 0;
  private lp = 0;

  constructor(
    public delayTimeMs: number,
    public feedback: number,
    public mix: number,
    public smooth: boolean = false,
    sr: number = SAMPLE_RATE,
  ) {
    this.buf = new Float32Array(Math.floor(sr * 2) + 1);
  }

  processInPlace(buffer: Float32Array, sr: number = SAMPLE_RATE): void {
    const n = this.buf.length;
    const d = clamp(Math.floor((this.delayTimeMs * sr) / 1000), 1, n - 1);
    const fb = clamp(this.feedback, 0, 0.95);
    for (let i = 0; i < buffer.length; i++) {
      const x = sanitizeSample(buffer[i]);
      let delayed = this.buf[(this.pos + n - d) % n];
      if (this.smooth) {
        this.lp += 0.5 * (delayed - this.lp);
        delayed = this.lp;
      }
      this.buf[this.pos] = x + delayed * fb;
      this.pos = (this.pos + 1) % n;
      buffer[i] = x + delayed * this.mix;
    }
  }

  parameters(): HostControl[] {
    return [
      makeControl('Delay (ms)', this.delayTimeMs, 0.1, 500),
      makeControl('Feedback', this.feedback, 0, 0.95),
      makeControl('Mix', this.mix, 0, 1),
    ];
  }
}

/** 8. Reverb (Freeverb-style: 8 comb + 4 allpass). */
export class ReverbPlugin implements AudioPlugin {
  name = 'Reverb';
  private combs: Array<{ buf: Float32Array; idx: number; store: number; feedback: number; damp: number }>;
  private allpass: Array<{ buf: Float32Array; idx: number }>;

  constructor(
    public decayTime: number,
    public mix: number,
    public size: number,
    public dampening: number,
    sr: number = SAMPLE_RATE,
  ) {
    const scale = (sr / 44_100) * (0.5 + clamp(size, 0.1, 10) * 0.5);
    this.combs = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617].map((l) => {
      const len = Math.max(Math.floor(l * scale), 8);
      const feedback = Math.min(Math.pow(10, (-3 * len) / (sr * Math.max(decayTime, 0.05))), 0.98);
      return { buf: new Float32Array(len), idx: 0, store: 0, feedback, damp: clamp(dampening, 0, 0.95) };
    });
    this.allpass = [556, 441, 341, 225].map((l) => ({
      buf: new Float32Array(Math.max(Math.floor(l * scale), 8)),
      idx: 0,
    }));
  }

  processInPlace(buffer: Float32Array): void {
    const mix = clamp(this.mix, 0, 1);
    for (let i = 0; i < buffer.length; i++) {
      const x = sanitizeSample(buffer[i]);
      const inp = x * 0.015;
      let wet = 0;
      for (let c = 0; c < this.combs.length; c++) {
        const comb = this.combs[c];
        const out = comb.buf[comb.idx];
        comb.store = out * (1 - comb.damp) + comb.store * comb.damp;
        comb.buf[comb.idx] = inp + comb.store * comb.feedback;
        comb.idx = (comb.idx + 1) % comb.buf.length;
        wet += out;
      }
      for (let a = 0; a < this.allpass.length; a++) {
        const ap = this.allpass[a];
        const b = ap.buf[ap.idx];
        ap.buf[ap.idx] = wet + b * 0.5;
        ap.idx = (ap.idx + 1) % ap.buf.length;
        wet = b - wet;
      }
      buffer[i] = x * (1 - mix) + wet * 3 * mix;
    }
  }

  parameters(): HostControl[] {
    return [
      makeControl('Decay (s)', this.decayTime, 0.1, 10),
      makeControl('Mix', this.mix, 0, 1),
      makeControl('Size', this.size, 1, 10),
      makeControl('Dampening', this.dampening, 0.1, 1),
    ];
  }
}

/** 9. Saturation (tanh waveshaper + tone lowpass). */
export class SaturationPlugin implements AudioPlugin {
  name = 'Saturation';
  private lp = 0;

  constructor(
    public amount: number,
    public tone: number,
    public mix: number,
  ) {}

  processInPlace(buffer: Float32Array, sr: number = SAMPLE_RATE): void {
    const drive = 1 + Math.abs(this.amount);
    const norm = 1 / Math.tanh(drive);
    const k = 1 - Math.exp((-2 * Math.PI * clamp(this.tone, 20, 20000)) / sr);
    const mix = clamp(this.mix, 0, 1);
    for (let i = 0; i < buffer.length; i++) {
      const x = sanitizeSample(buffer[i]);
      const wet = Math.tanh(x * drive) * norm;
      this.lp += k * (wet - this.lp);
      buffer[i] = x * (1 - mix) + this.lp * mix;
    }
  }

  parameters(): HostControl[] {
    return [
      makeControl('Amount', this.amount, 0, 10),
      makeControl('Tone', this.tone, 20, 20000),
      makeControl('Mix', this.mix, 0, 1),
    ];
  }
}

/** 10. Single-band Parametric EQ Plugin. */
export class EqPlugin implements AudioPlugin {
  name = 'EQ';
  private filter: Biquad;

  constructor(
    public centerFreq: number,
    public gainDb: number,
    public q: number,
    sr: number = SAMPLE_RATE,
  ) {
    this.filter = Biquad.peaking(centerFreq, gainDb, q, sr);
  }

  processInPlace(buffer: Float32Array): void {
    for (let i = 0; i < buffer.length; i++) {
      buffer[i] = this.filter.process(buffer[i]);
    }
  }

  parameters(): HostControl[] {
    return [
      makeControl('Freq (Hz)', this.centerFreq, 20, 20000),
      makeControl('Gain (dB)', this.gainDb, -20, 20),
      makeControl('Q', this.q, 0.1, 10),
    ];
  }
}

/** Helper: linear-interpolated circular delay buffer for smooth modulation without zippering. */
function readDelayLinear(buf: Float32Array, writePos: number, delaySamples: number): number {
  const n = buf.length;
  const clamped = clamp(delaySamples, 1, n - 2);
  let idx = writePos - clamped;
  while (idx < 0) idx += n;
  const i0 = Math.floor(idx) % n;
  const i1 = (i0 + 1) % n;
  const frac = idx - Math.floor(idx);
  return buf[i0] * (1 - frac) + buf[i1] * frac;
}

/** 11. Stereo Chorus (dual-phase modulated delay line). */
export class ChorusPlugin implements StereoNodeProcessor {
  name = 'Chorus';
  latencyMs = 0;
  private bufL: Float32Array;
  private bufR: Float32Array;
  private pos = 0;
  private phase = 0;

  constructor(
    public rateHz: number = 0.85,
    public depthMs: number = 4.5,
    public delayMs: number = 14,
    public feedbackPct: number = 15,
    public spreadPct: number = 100,
    public mixPct: number = 35,
    sr: number = SAMPLE_RATE,
  ) {
    const cap = Math.max(256, Math.ceil(sr * 0.12));
    this.bufL = new Float32Array(cap);
    this.bufR = new Float32Array(cap);
  }

  updateParams(
    rateHz: number,
    depthMs: number,
    delayMs: number,
    feedbackPct: number,
    spreadPct: number,
    mixPct: number,
  ): void {
    this.rateHz = rateHz;
    this.depthMs = depthMs;
    this.delayMs = delayMs;
    this.feedbackPct = feedbackPct;
    this.spreadPct = spreadPct;
    this.mixPct = mixPct;
  }

  processStereo(left: Float32Array, right: Float32Array, sr: number, meter: NodeMeterState): void {
    const n = this.bufL.length;
    const rate = clamp(this.rateHz, 0.05, 8);
    const depthSamples = (clamp(this.depthMs, 0.2, 20) * sr) / 1000;
    const baseSamples = (clamp(this.delayMs, 4, 45) * sr) / 1000;
    const fb = clamp(this.feedbackPct / 100, -0.7, 0.7);
    const phaseOffset = (clamp(this.spreadPct, 0, 100) / 100) * Math.PI * 0.5;
    const mix = clamp(this.mixPct / 100, 0, 1);
    const phaseInc = (2 * Math.PI * rate) / sr;

    let inL = 0;
    let inR = 0;
    let outL = 0;
    let outR = 0;

    for (let i = 0; i < left.length; i++) {
      const l = sanitizeSample(left[i]);
      const r = sanitizeSample(right[i]);
      if (Math.abs(l) > inL) inL = Math.abs(l);
      if (Math.abs(r) > inR) inR = Math.abs(r);

      const modL = Math.sin(this.phase);
      const modR = Math.sin(this.phase + phaseOffset);
      this.phase += phaseInc;
      if (this.phase >= Math.PI * 2) this.phase -= Math.PI * 2;

      const wetL = readDelayLinear(this.bufL, this.pos, baseSamples + modL * depthSamples);
      const wetR = readDelayLinear(this.bufR, this.pos, baseSamples + modR * depthSamples);

      this.bufL[this.pos] = sanitizeSample(l + wetL * fb);
      this.bufR[this.pos] = sanitizeSample(r + wetR * fb);
      this.pos = (this.pos + 1) % n;

      const ol = l * (1 - mix) + wetL * mix;
      const or = r * (1 - mix) + wetR * mix;
      left[i] = ol;
      right[i] = or;
      if (Math.abs(ol) > outL) outL = Math.abs(ol);
      if (Math.abs(or) > outR) outR = Math.abs(or);
    }

    meter.inPeakL = inL;
    meter.inPeakR = inR;
    meter.outPeakL = outL;
    meter.outPeakR = outR;
    meter.active = outL > 0.001 || outR > 0.001;
  }
}

/** 12. Stereo Flanger (ultra-short comb-swept delay with feedback). */
export class FlangerPlugin implements StereoNodeProcessor {
  name = 'Flanger';
  latencyMs = 0;
  private bufL: Float32Array;
  private bufR: Float32Array;
  private pos = 0;
  private phase = 0;

  constructor(
    public rateHz: number = 0.35,
    public depthMs: number = 2.4,
    public delayMs: number = 2.8,
    public feedbackPct: number = 45,
    public spreadPct: number = 65,
    public mixPct: number = 45,
    sr: number = SAMPLE_RATE,
  ) {
    const cap = Math.max(256, Math.ceil(sr * 0.05));
    this.bufL = new Float32Array(cap);
    this.bufR = new Float32Array(cap);
  }

  updateParams(
    rateHz: number,
    depthMs: number,
    delayMs: number,
    feedbackPct: number,
    spreadPct: number,
    mixPct: number,
  ): void {
    this.rateHz = rateHz;
    this.depthMs = depthMs;
    this.delayMs = delayMs;
    this.feedbackPct = feedbackPct;
    this.spreadPct = spreadPct;
    this.mixPct = mixPct;
  }

  processStereo(left: Float32Array, right: Float32Array, sr: number, meter: NodeMeterState): void {
    const n = this.bufL.length;
    const rate = clamp(this.rateHz, 0.05, 6);
    const depthSamples = (clamp(this.depthMs, 0.1, 8) * sr) / 1000;
    const baseSamples = (clamp(this.delayMs, 0.4, 12) * sr) / 1000;
    const fb = clamp(this.feedbackPct / 100, -0.88, 0.88);
    const phaseOffset = (clamp(this.spreadPct, 0, 100) / 100) * Math.PI * 0.5;
    const mix = clamp(this.mixPct / 100, 0, 1);
    const phaseInc = (2 * Math.PI * rate) / sr;

    let inL = 0;
    let inR = 0;
    let outL = 0;
    let outR = 0;

    for (let i = 0; i < left.length; i++) {
      const l = sanitizeSample(left[i]);
      const r = sanitizeSample(right[i]);
      if (Math.abs(l) > inL) inL = Math.abs(l);
      if (Math.abs(r) > inR) inR = Math.abs(r);

      const modL = Math.sin(this.phase);
      const modR = Math.sin(this.phase + phaseOffset);
      this.phase += phaseInc;
      if (this.phase >= Math.PI * 2) this.phase -= Math.PI * 2;

      const dL = Math.max(1.5, baseSamples + modL * depthSamples);
      const dR = Math.max(1.5, baseSamples + modR * depthSamples);
      const wetL = readDelayLinear(this.bufL, this.pos, dL);
      const wetR = readDelayLinear(this.bufR, this.pos, dR);

      this.bufL[this.pos] = clamp(sanitizeSample(l + wetL * fb), -2, 2);
      this.bufR[this.pos] = clamp(sanitizeSample(r + wetR * fb), -2, 2);
      this.pos = (this.pos + 1) % n;

      const ol = l * (1 - mix) + wetL * mix;
      const or = r * (1 - mix) + wetR * mix;
      left[i] = ol;
      right[i] = or;
      if (Math.abs(ol) > outL) outL = Math.abs(ol);
      if (Math.abs(or) > outR) outR = Math.abs(or);
    }

    meter.inPeakL = inL;
    meter.inPeakR = inR;
    meter.outPeakL = outL;
    meter.outPeakR = outR;
    meter.active = outL > 0.001 || outR > 0.001;
  }
}

/** 13. Stereo Phaser (4/6-stage first-order allpass notch sweep). */
export class PhaserPlugin implements StereoNodeProcessor {
  name = 'Phaser';
  latencyMs = 0;
  private apL = new Float32Array(6);
  private apR = new Float32Array(6);
  private lastL = 0;
  private lastR = 0;
  private phase = 0;

  constructor(
    public rateHz: number = 0.5,
    public depthPct: number = 70,
    public baseFreqHz: number = 650,
    public feedbackPct: number = 35,
    public stages: number = 4,
    public mixPct: number = 50,
  ) {}

  updateParams(
    rateHz: number,
    depthPct: number,
    baseFreqHz: number,
    feedbackPct: number,
    stages: number,
    mixPct: number,
  ): void {
    this.rateHz = rateHz;
    this.depthPct = depthPct;
    this.baseFreqHz = baseFreqHz;
    this.feedbackPct = feedbackPct;
    this.stages = stages;
    this.mixPct = mixPct;
  }

  processStereo(left: Float32Array, right: Float32Array, sr: number, meter: NodeMeterState): void {
    const rate = clamp(this.rateHz, 0.05, 8);
    const depth = clamp(this.depthPct / 100, 0, 1);
    const base = clamp(this.baseFreqHz, 120, 4000);
    const fb = clamp(this.feedbackPct / 100, -0.85, 0.85);
    const numStages = Math.round(clamp(this.stages, 2, 6));
    const mix = clamp(this.mixPct / 100, 0, 1);
    const phaseInc = (2 * Math.PI * rate) / sr;
    const minHz = Math.max(80, base * 0.25);
    const maxHz = Math.min(sr * 0.35, base * (1 + depth * 4.5));

    let inL = 0;
    let inR = 0;
    let outL = 0;
    let outR = 0;

    for (let i = 0; i < left.length; i++) {
      const l = sanitizeSample(left[i]);
      const r = sanitizeSample(right[i]);
      if (Math.abs(l) > inL) inL = Math.abs(l);
      if (Math.abs(r) > inR) inR = Math.abs(r);

      const sL = (Math.sin(this.phase) + 1) * 0.5;
      const sR = (Math.sin(this.phase + 0.55) + 1) * 0.5;
      this.phase += phaseInc;
      if (this.phase >= Math.PI * 2) this.phase -= Math.PI * 2;

      const fL = minHz + (maxHz - minHz) * sL;
      const fR = minHz + (maxHz - minHz) * sR;
      const tL = Math.tan((Math.PI * fL) / sr);
      const tR = Math.tan((Math.PI * fR) / sr);
      const aL = (1 - tL) / (1 + tL);
      const aR = (1 - tR) / (1 + tR);

      let yL = l + this.lastL * fb;
      let yR = r + this.lastR * fb;
      for (let st = 0; st < numStages; st++) {
        const wL = -aL * yL + this.apL[st];
        this.apL[st] = yL + aL * wL;
        yL = wL;

        const wR = -aR * yR + this.apR[st];
        this.apR[st] = yR + aR * wR;
        yR = wR;
      }
      this.lastL = clamp(sanitizeSample(yL), -2, 2);
      this.lastR = clamp(sanitizeSample(yR), -2, 2);

      const ol = l * (1 - mix) + yL * mix;
      const or = r * (1 - mix) + yR * mix;
      left[i] = ol;
      right[i] = or;
      if (Math.abs(ol) > outL) outL = Math.abs(ol);
      if (Math.abs(or) > outR) outR = Math.abs(or);
    }

    meter.inPeakL = inL;
    meter.inPeakR = inR;
    meter.outPeakL = outL;
    meter.outPeakR = outR;
    meter.active = outL > 0.001 || outR > 0.001;
  }
}

/** 14. Stereo Imager (Mid/Side width, balance, and mono bass crossover). */
export class StereoImagerPlugin implements StereoNodeProcessor {
  name = 'Stereo Imager';
  latencyMs = 0;
  private lpL = 0;
  private lpR = 0;

  constructor(
    public widthPct: number = 125,
    public midGainDb: number = 0,
    public sideGainDb: number = 0,
    public balance: number = 0,
    public monoBassHz: number = 120,
  ) {}

  updateParams(
    widthPct: number,
    midGainDb: number,
    sideGainDb: number,
    balance: number,
    monoBassHz: number,
  ): void {
    this.widthPct = widthPct;
    this.midGainDb = midGainDb;
    this.sideGainDb = sideGainDb;
    this.balance = balance;
    this.monoBassHz = monoBassHz;
  }

  processStereo(left: Float32Array, right: Float32Array, sr: number, meter: NodeMeterState): void {
    const width = clamp(this.widthPct / 100, 0, 2);
    const midG = toLinear(this.midGainDb);
    const sideG = toLinear(this.sideGainDb) * width;
    const bal = clamp(this.balance, -1, 1);
    const balL = bal > 0 ? 1 - bal : 1;
    const balR = bal < 0 ? 1 + bal : 1;
    const useMonoBass = this.monoBassHz > 25;
    const lpK = useMonoBass ? 1 - Math.exp((-2 * Math.PI * clamp(this.monoBassHz, 20, 500)) / sr) : 0;

    let inL = 0;
    let inR = 0;
    let outL = 0;
    let outR = 0;
    let midPeak = 0;
    let sidePeak = 0;

    for (let i = 0; i < left.length; i++) {
      const l = sanitizeSample(left[i]);
      const r = sanitizeSample(right[i]);
      if (Math.abs(l) > inL) inL = Math.abs(l);
      if (Math.abs(r) > inR) inR = Math.abs(r);

      let ol: number;
      let or: number;
      if (useMonoBass) {
        this.lpL += lpK * (l - this.lpL);
        this.lpR += lpK * (r - this.lpR);
        const lowMono = (this.lpL + this.lpR) * 0.5 * midG;
        const hiL = l - this.lpL;
        const hiR = r - this.lpR;
        const m = (hiL + hiR) * 0.5 * midG;
        const s = (hiL - hiR) * 0.5 * sideG;
        if (Math.abs(m) > midPeak) midPeak = Math.abs(m);
        if (Math.abs(s) > sidePeak) sidePeak = Math.abs(s);
        ol = (lowMono + m + s) * balL;
        or = (lowMono + m - s) * balR;
      } else {
        const m = (l + r) * 0.5 * midG;
        const s = (l - r) * 0.5 * sideG;
        if (Math.abs(m) > midPeak) midPeak = Math.abs(m);
        if (Math.abs(s) > sidePeak) sidePeak = Math.abs(s);
        ol = (m + s) * balL;
        or = (m - s) * balR;
      }

      left[i] = ol;
      right[i] = or;
      if (Math.abs(ol) > outL) outL = Math.abs(ol);
      if (Math.abs(or) > outR) outR = Math.abs(or);
    }

    meter.inPeakL = inL;
    meter.inPeakR = inR;
    meter.outPeakL = outL;
    meter.outPeakR = outR;
    meter.fastEnv = midPeak;
    meter.slowEnv = sidePeak;
    meter.active = outL > 0.001 || outR > 0.001;
  }
}

/** 15. Stereo Widener (Haas micro-delay + M/S spread + mono-safe HP side). */
export class WidenerPlugin implements StereoNodeProcessor {
  name = 'Widener';
  latencyMs = 0;
  private delayBuf: Float32Array;
  private pos = 0;

  constructor(
    public amountPct: number = 40,
    public haasMs: number = 9,
    public sideGainDb: number = 0,
    public mixPct: number = 70,
    sr: number = SAMPLE_RATE,
  ) {
    const cap = Math.max(256, Math.ceil(sr * 0.06));
    this.delayBuf = new Float32Array(cap);
  }

  updateParams(amountPct: number, haasMs: number, sideGainDb: number, mixPct: number): void {
    this.amountPct = amountPct;
    this.haasMs = haasMs;
    this.sideGainDb = sideGainDb;
    this.mixPct = mixPct;
  }

  processStereo(left: Float32Array, right: Float32Array, sr: number, meter: NodeMeterState): void {
    const n = this.delayBuf.length;
    const dSamples = (clamp(this.haasMs, 0.5, 35) * sr) / 1000;
    const spread = clamp(this.amountPct / 100, 0, 1.5);
    const sideBoost = toLinear(this.sideGainDb);
    const mix = clamp(this.mixPct / 100, 0, 1);

    let inL = 0;
    let inR = 0;
    let outL = 0;
    let outR = 0;

    for (let i = 0; i < left.length; i++) {
      const l = sanitizeSample(left[i]);
      const r = sanitizeSample(right[i]);
      if (Math.abs(l) > inL) inL = Math.abs(l);
      if (Math.abs(r) > inR) inR = Math.abs(r);

      const delayedR = readDelayLinear(this.delayBuf, this.pos, dSamples);
      this.delayBuf[this.pos] = r;
      this.pos = (this.pos + 1) % n;

      const m = (l + delayedR) * 0.5;
      const s = (l - delayedR) * 0.5 * (1 + spread) * sideBoost;
      const wetL = m + s;
      const wetR = m - s;

      const ol = l * (1 - mix) + wetL * mix;
      const or = r * (1 - mix) + wetR * mix;
      left[i] = ol;
      right[i] = or;
      if (Math.abs(ol) > outL) outL = Math.abs(ol);
      if (Math.abs(or) > outR) outR = Math.abs(or);
    }

    meter.inPeakL = inL;
    meter.inPeakR = inR;
    meter.outPeakL = outL;
    meter.outPeakR = outR;
    meter.active = outL > 0.001 || outR > 0.001;
  }
}

