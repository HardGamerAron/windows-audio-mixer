/**
 * Real-time low-latency audio routing engine:
 * Runs core DSP on the dedicated native C++ Web Audio rendering thread
 * (GainNode, StereoPannerNode, BiquadFilterNode, DynamicsCompressorNode) plus a
 * lightweight AudioWorkletProcessor for Noise Suppression, Transient Shaping,
 * and lock-free peak metering — eliminating main-thread ScriptProcessor crackling.
 */
import { clamp, SAMPLE_RATE, toDb, toLinear } from './dsp';
import { EqConfig, EqKind, EqProcessor } from './eq';
import { FxChain, FxNode } from './fx';
import { emptyNodeMeter, NodeMeterState } from './plugins';

export interface AudioDevice {
  id: string;
  label: string;
}

export interface Route {
  id: string;
  inputId: string;
  inputLabel: string;
  outputId: string;
  outputLabel: string;
  gainDb: number;
  mute: boolean;
  useFx: boolean;
  fxNodes: FxNode[];
}

export interface Bus {
  id?: string;
  label?: string;
  deviceId?: string;
  gainDb: number;
  eq: EqConfig;
  mute?: boolean;
}

export interface MixerSetup {
  routes: Route[];
  buses: Record<string, Bus>;
}

export interface EngineStatus {
  inputs: Record<string, number>;
  outputs: Record<string, number>;
  nodeMeters: Record<string, Record<string, NodeMeterState>>;
  sampleRate: number;
  blockSize: number;
  blockLatencyMs: number;
  baseLatencyMs: number;
  outputLatencyMs: number;
  error: string | null;
}

export const BLOCK_SIZE = 128; // Native Web Audio / AudioWorklet quantum (samples)
export const TEST_SIGNAL_ID = '__test_signal__';
export const VIRTUAL_OUTPUT_ID = '__virtual__';
export const DEFAULT_INPUT_ID = 'default';
export const DEFAULT_OUTPUT_ID = 'default';
const MAX_EQ_BANDS = 10;

export function emptyStatus(): EngineStatus {
  return {
    inputs: {},
    outputs: {},
    nodeMeters: {},
    sampleRate: SAMPLE_RATE,
    blockSize: BLOCK_SIZE,
    blockLatencyMs: (BLOCK_SIZE / SAMPLE_RATE) * 1000,
    baseLatencyMs: 0,
    outputLatencyMs: 0,
    error: null,
  };
}

function gainFromDb(db: number): number {
  return db <= -60 ? 0 : toLinear(db);
}

function safeCloseContext(ctx: AudioContext | null | undefined): void {
  if (!ctx || ctx.state === 'closed') return;
  try {
    void ctx.close().catch(() => {
      // Ignore already-closed or interrupted close races
    });
  } catch {
    // Ignore synchronous InvalidStateError from browsers/WebViews
  }
}

function mapEqKindToBiquad(kind: EqKind): BiquadFilterType {
  switch (kind) {
    case EqKind.LowShelf:
      return 'lowshelf';
    case EqKind.HighShelf:
      return 'highshelf';
    case EqKind.LowPass:
      return 'lowpass';
    case EqKind.HighPass:
      return 'highpass';
    case EqKind.Notch:
      return 'notch';
    case EqKind.Peak:
    default:
      return 'peaking';
  }
}

export async function listAudioDevices(): Promise<{
  inputs: AudioDevice[];
  outputs: AudioDevice[];
}> {
  const inputs: AudioDevice[] = [];
  const outputs: AudioDevice[] = [];

  if (typeof navigator !== 'undefined' && navigator.mediaDevices?.enumerateDevices) {
    try {
      const devices = await navigator.mediaDevices.enumerateDevices();
      let micIdx = 1;
      let outIdx = 1;
      for (const d of devices) {
        if (d.kind === 'audioinput') {
          inputs.push({
            id: d.deviceId || DEFAULT_INPUT_ID,
            label: d.label || `Microphone ${micIdx++}`,
          });
        } else if (d.kind === 'audiooutput') {
          outputs.push({
            id: d.deviceId || DEFAULT_OUTPUT_ID,
            label: d.label || `Output ${outIdx++}`,
          });
        }
      }
    } catch {
      // Fallback labels below
    }
  }

  if (inputs.length === 0) {
    inputs.push({ id: DEFAULT_INPUT_ID, label: 'Default Microphone' });
  }
  inputs.push({ id: TEST_SIGNAL_ID, label: 'Test Signal (Voice Synth)' });

  if (outputs.length === 0) {
    outputs.push({ id: DEFAULT_OUTPUT_ID, label: 'Default Speaker' });
  }

  return { inputs, outputs };
}

/**
 * Inline AudioWorklet processor running on the dedicated real-time audio thread.
 * Handles smooth noise gating, transient shaping, and peak telemetry with zero main-thread stalls.
 */
const WORKLET_SOURCE = `
class WamStripProcessor extends AudioWorkletProcessor {
  constructor() {
    super();
    this.nsEnabled = false;
    this.nsMix = 1;
    this.nsThrLin = Math.pow(10, -45 / 20);
    this.nsFloorLin = Math.pow(10, -30 / 20);
    this.nsAtk = Math.exp(-1 / (0.004 * sampleRate));
    this.nsRel = Math.exp(-1 / (0.12 * sampleRate));
    this.nsEnvCoef = Math.exp(-1 / (0.005 * sampleRate));
    this.nsEnv = 0;
    this.nsGain = 1;
    this.nsVoiceSmooth = 0;
    this.nsRemovedSmooth = 0;

    this.trEnabled = false;
    this.trAttackDb = 0;
    this.trSustainDb = 0;
    this.trMix = 1;
    this.trSens = 1;
    this.trFastCoef = Math.exp(-1 / (0.001 * sampleRate));
    this.trSlowCoef = Math.exp(-1 / (0.03 * sampleRate));
    this.trFast = 0;
    this.trSlow = 0;

    this.inPeakL = 0;
    this.inPeakR = 0;
    this.outPeakL = 0;
    this.outPeakR = 0;
    this.onsetSum = 0;
    this.onsetCount = 0;
    this.samplesSinceEmit = 0;
    this.emitInterval = Math.max(256, Math.round(sampleRate * 0.033));

    this.port.onmessage = (e) => {
      const p = e.data;
      if (!p) return;
      if (typeof p.nsEnabled === 'boolean') this.nsEnabled = p.nsEnabled;
      if (typeof p.nsMix === 'number') this.nsMix = p.nsMix;
      if (typeof p.nsThrDb === 'number') this.nsThrLin = Math.pow(10, p.nsThrDb / 20);
      if (typeof p.nsFloorDb === 'number') this.nsFloorLin = Math.pow(10, p.nsFloorDb / 20);
      if (typeof p.nsAtkMs === 'number') this.nsAtk = Math.exp(-1 / (Math.max(0.1, p.nsAtkMs) * 0.001 * sampleRate));
      if (typeof p.nsRelMs === 'number') this.nsRel = Math.exp(-1 / (Math.max(5, p.nsRelMs) * 0.001 * sampleRate));
      if (typeof p.trEnabled === 'boolean') this.trEnabled = p.trEnabled;
      if (typeof p.trAttackDb === 'number') this.trAttackDb = p.trAttackDb;
      if (typeof p.trSustainDb === 'number') this.trSustainDb = p.trSustainDb;
      if (typeof p.trMix === 'number') this.trMix = p.trMix;
      if (typeof p.trSens === 'number') this.trSens = p.trSens;
    };
  }

  process(inputs, outputs) {
    const input = inputs[0];
    const output = outputs[0];
    if (!output || output.length === 0) return true;
    const outL = output[0];
    const outR = output.length > 1 ? output[1] : outL;
    if (!input || input.length === 0) {
      outL.fill(0);
      if (outR !== outL) outR.fill(0);
      return true;
    }

    const inL = input[0];
    const inR = input.length > 1 ? input[1] : inL;
    const len = outL.length;
    let voiceHits = 0;
    let minNsGain = 1;

    for (let i = 0; i < len; i++) {
      let l = inL[i];
      let r = inR[i];
      if (!Number.isFinite(l)) l = 0;
      if (!Number.isFinite(r)) r = 0;

      const al = l < 0 ? -l : l;
      const ar = r < 0 ? -r : r;
      if (al > this.inPeakL) this.inPeakL = al;
      if (ar > this.inPeakR) this.inPeakR = ar;
      const det = al > ar ? al : ar;

      if (this.nsEnabled) {
        this.nsEnv = this.nsEnvCoef * this.nsEnv + (1 - this.nsEnvCoef) * det;
        const isVoice = this.nsEnv >= this.nsThrLin;
        if (isVoice) voiceHits++;
        const target = isVoice ? 1 : this.nsFloorLin;
        const c = target > this.nsGain ? this.nsAtk : this.nsRel;
        this.nsGain = c * this.nsGain + (1 - c) * target;
        const applied = 1 - this.nsMix + this.nsMix * this.nsGain;
        if (applied < minNsGain) minNsGain = applied;
        l *= applied;
        r *= applied;
      }

      if (this.trEnabled) {
        const a = Math.max(l < 0 ? -l : l, r < 0 ? -r : r);
        this.trFast = this.trFastCoef * this.trFast + (1 - this.trFastCoef) * a;
        this.trSlow = this.trSlowCoef * this.trSlow + (1 - this.trSlowCoef) * a;
        if (this.trSlow >= 0.001) {
          let diff = ((this.trFast - this.trSlow) / (this.trSlow + 1e-9)) * this.trSens;
          if (diff > 1) diff = 1;
          else if (diff < -1) diff = -1;
          if (diff > 0) this.onsetSum += diff;
          this.onsetCount++;
          const gDb = diff > 0 ? this.trAttackDb * diff : this.trSustainDb * -diff;
          const wet = Math.pow(10, gDb / 20);
          const applied = 1 - this.trMix + this.trMix * wet;
          l *= applied;
          r *= applied;
        }
      }

      // Guard against NaN/Inf and hard digital spikes
      if (l > 1.5) l = 1.5; else if (l < -1.5) l = -1.5;
      if (r > 1.5) r = 1.5; else if (r < -1.5) r = -1.5;

      outL[i] = l;
      if (outR !== outL) outR[i] = r;

      const ol = l < 0 ? -l : l;
      const or = r < 0 ? -r : r;
      if (ol > this.outPeakL) this.outPeakL = ol;
      if (or > this.outPeakR) this.outPeakR = or;
    }

    if (this.nsEnabled && len > 0) {
      const iv = (voiceHits / len) * 100;
      this.nsVoiceSmooth = this.nsVoiceSmooth * 0.8 + iv * 0.2;
      const remDb = minNsGain > 0.0001 ? Math.min(0, 20 * Math.log10(minNsGain)) : -60;
      this.nsRemovedSmooth = this.nsRemovedSmooth * 0.72 + remDb * 0.28;
    } else {
      this.nsVoiceSmooth *= 0.8;
      this.nsRemovedSmooth *= 0.72;
    }

    this.samplesSinceEmit += len;
    if (this.samplesSinceEmit >= this.emitInterval) {
      const avgOnset = this.onsetCount > 0 ? this.onsetSum / this.onsetCount : 0;
      this.port.postMessage({
        inPeakL: this.inPeakL,
        inPeakR: this.inPeakR,
        outPeakL: this.outPeakL,
        outPeakR: this.outPeakR,
        nsDetectDb: this.nsEnv > 0.00001 ? 20 * Math.log10(this.nsEnv) : -60,
        nsVoicePct: Math.round(this.nsVoiceSmooth),
        nsRemovedDb: this.nsRemovedSmooth,
        nsActive: this.nsEnabled && this.nsEnv >= this.nsThrLin,
        trOnset: avgOnset,
        trFast: this.trFast,
        trSlow: this.trSlow,
      });
      this.inPeakL = 0;
      this.inPeakR = 0;
      this.outPeakL = 0;
      this.outPeakR = 0;
      this.onsetSum = 0;
      this.onsetCount = 0;
      this.samplesSinceEmit = 0;
    }

    return true;
  }
}
registerProcessor('wam-strip-processor', WamStripProcessor);
`;

interface WorkletMeterMsg {
  inPeakL: number;
  inPeakR: number;
  outPeakL: number;
  outPeakR: number;
  nsDetectDb: number;
  nsVoicePct: number;
  nsRemovedDb: number;
  nsActive: boolean;
  trOnset: number;
  trFast: number;
  trSlow: number;
}

type SinkAudioElement = Omit<HTMLAudioElement, 'setSinkId'> & {
  setSinkId?: (sinkId: string) => Promise<void>;
};

type SinkAudioContext = AudioContext & {
  outputLatency?: number;
  setSinkId?: (sinkId: string) => Promise<void>;
};

interface InputPipeline {
  routeId: string;
  outputId: string;
  stream: MediaStream | null;
  oscillatorNodes: AudioNode[];
  source: AudioNode;
  worklet: AudioWorkletNode | null;
  fallbackProcessor: ScriptProcessorNode | null;
  fallbackFxChain: FxChain | null;
  trimGain: GainNode;
  panner: StereoPannerNode;
  deEsserFilter: BiquadFilterNode;
  compressor: DynamicsCompressorNode;
  compMakeup: GainNode;
  limiter: DynamicsCompressorNode;
  eqFilters: BiquadFilterNode[];
  faderGain: GainNode;
  silentSink: GainNode | null;
  lastMeter: WorkletMeterMsg;
  lastNsParamKey: string;
}

interface OutputPipeline {
  busId: string;
  sumGain: GainNode;
  eqFilters: BiquadFilterNode[];
  masterGain: GainNode;
  meterAnalyser: AnalyserNode;
  meterBuf: Float32Array;
  silentSink: GainNode | null;
  fallbackProcessor: ScriptProcessorNode | null;
  fallbackEq: EqProcessor | null;
  destStream: MediaStreamAudioDestinationNode | null;
  audioEl: SinkAudioElement | null;
}

function createEqFilterBank(ctx: AudioContext): BiquadFilterNode[] {
  const filters: BiquadFilterNode[] = [];
  for (let i = 0; i < MAX_EQ_BANDS; i++) {
    const f = ctx.createBiquadFilter();
    f.type = 'peaking';
    f.frequency.value = 1000;
    f.gain.value = 0;
    f.Q.value = 1;
    filters.push(f);
  }
  for (let i = 0; i < filters.length - 1; i++) {
    filters[i].connect(filters[i + 1]);
  }
  return filters;
}

function syncEqFilterBank(
  filters: BiquadFilterNode[],
  eq: EqConfig | undefined,
  enabled: boolean,
  now: number,
): void {
  const bands = eq && enabled && !eq.bypass ? eq.bands : [];
  const tau = 0.014;
  for (let i = 0; i < filters.length; i++) {
    const f = filters[i];
    if (i < bands.length) {
      const b = bands[i];
      const nextType = mapEqKindToBiquad(b.kind);
      if (f.type !== nextType) f.type = nextType;
      f.frequency.setTargetAtTime(clamp(b.freq, 20, 20000), now, tau);
      f.Q.setTargetAtTime(clamp(b.q, 0.1, 18), now, tau);
      const g =
        b.kind === EqKind.LowPass || b.kind === EqKind.HighPass || b.kind === EqKind.Notch
          ? 0
          : clamp(b.gain, -24, 24);
      f.gain.setTargetAtTime(g, now, tau);
    } else {
      if (f.type !== 'peaking') f.type = 'peaking';
      f.gain.setTargetAtTime(0, now, tau);
    }
  }
}

export class AudioEngine {
  private ctx: SinkAudioContext | null = null;
  private inputPipelines: InputPipeline[] = [];
  private outputPipelines: OutputPipeline[] = [];
  private setupRef: { current: MixerSetup };
  private onStatus: (status: EngineStatus) => void;
  private inputPeaks: Record<string, number> = {};
  private outputPeaks: Record<string, number> = {};
  private error: string | null = null;
  private meterRafId: number | null = null;
  private lastMeterEmit = 0;
  private runId = 0;
  private masterScalar = 1;
  private masterMute = false;
  private micScalar = 1;
  private micMute = false;
  private workletLoaded = false;
  private usedFallbackBlock = false;

  constructor(setupRef: { current: MixerSetup }, onStatus: (status: EngineStatus) => void) {
    this.setupRef = setupRef;
    this.onStatus = onStatus;
  }

  setSessionControls(masterVol: number, masterMute: boolean, micVol: number, micMute: boolean): void {
    this.masterScalar = masterVol;
    this.masterMute = masterMute;
    this.micScalar = micVol;
    this.micMute = micMute;
    this.syncLiveParams();
  }

  /**
   * Push live parameter changes smoothly to native Web Audio C++ nodes and AudioWorklet
   * with exponential smoothing (no zipper noise or clicks while speaking).
   */
  private syncLiveParams(): void {
    const ctx = this.ctx;
    if (!ctx || ctx.state === 'closed') return;
    const now = ctx.currentTime;
    const tau = 0.012;
    const routes = this.setupRef.current.routes;

    for (let i = 0; i < this.inputPipelines.length; i++) {
      const pipe = this.inputPipelines[i];
      const route = routes.find((r) => r.id === pipe.routeId);
      if (!route || route.mute || this.micMute) {
        pipe.faderGain.gain.setTargetAtTime(0, now, tau);
        if (pipe.worklet) {
          pipe.worklet.port.postMessage({ nsEnabled: false, trEnabled: false });
          pipe.lastNsParamKey = 'muted';
        }
        continue;
      }

      const faderLin = gainFromDb(route.gainDb) * this.micScalar;
      pipe.faderGain.gain.setTargetAtTime(faderLin, now, tau);

      if (pipe.fallbackProcessor) {
        continue;
      }

      const active = route.useFx;
      const find = (kind: FxNode['kind']) =>
        active ? route.fxNodes.find((n) => n.kind === kind && !n.bypass) : undefined;

      // 1. Noise Suppression & Transient Shaper (AudioWorklet thread)
      const ns = find('noise_suppression');
      const tr = find('transient');
      if (pipe.worklet) {
        const msg = {
          nsEnabled: Boolean(ns),
          nsMix: ns ? clamp((ns.params.mix_pct ?? 100) / 100, 0, 1) : 0,
          nsThrDb: ns ? (ns.params.threshold_db ?? -42) : -60,
          nsFloorDb: ns ? -clamp((ns.params.strength ?? 2.5) * 12, 0, 60) : 0,
          nsAtkMs: ns ? (ns.params.attack_ms ?? 4) : 4,
          nsRelMs: ns ? (ns.params.release_ms ?? 120) : 120,
          trEnabled: Boolean(tr),
          trAttackDb: tr ? ((tr.params.attack_pct ?? 0) / 100) * 14 : 0,
          trSustainDb: tr ? ((tr.params.sustain_pct ?? 0) / 100) * 14 : 0,
          trMix: tr ? clamp((tr.params.mix_pct ?? 100) / 100, 0, 1) : 0,
          trSens: tr ? clamp((tr.params.sensitivity_db ?? 6) / 6, 0.15, 2.5) : 1,
        };
        const key = `${msg.nsEnabled}|${msg.nsMix.toFixed(2)}|${msg.nsThrDb.toFixed(1)}|${msg.nsFloorDb.toFixed(1)}|${msg.nsAtkMs.toFixed(1)}|${msg.nsRelMs.toFixed(0)}|${msg.trEnabled}|${msg.trAttackDb.toFixed(1)}|${msg.trSustainDb.toFixed(1)}|${msg.trMix.toFixed(2)}|${msg.trSens.toFixed(2)}`;
        if (key !== pipe.lastNsParamKey) {
          pipe.lastNsParamKey = key;
          pipe.worklet.port.postMessage(msg);
        }
      }

      // 2. Gain / Pan / Phase Invert (native C++ nodes)
      const gainNode = find('gain');
      if (gainNode) {
        const sign = (gainNode.params.phase_invert ?? 0) > 0.5 ? -1 : 1;
        pipe.trimGain.gain.setTargetAtTime(toLinear(gainNode.params.gain_db ?? 0) * sign, now, tau);
        pipe.panner.pan.setTargetAtTime(clamp(gainNode.params.pan ?? 0, -1, 1), now, tau);
      } else {
        pipe.trimGain.gain.setTargetAtTime(1, now, tau);
        pipe.panner.pan.setTargetAtTime(0, now, tau);
      }

      // 3. De-Esser (native C++ peaking shelf attenuation targeting sibilance band)
      const de = find('de_esser');
      if (de) {
        const freq = clamp(de.params.center_freq ?? 6500, 2000, 12000);
        const bw = clamp(de.params.bandwidth ?? 1.5, 0.5, 4);
        const cutDb = -clamp((de.params.range_db ?? 6) * 0.65, 0, 18);
        pipe.deEsserFilter.frequency.setTargetAtTime(freq, now, tau);
        pipe.deEsserFilter.Q.setTargetAtTime(clamp(1.5 / bw, 0.4, 6), now, tau);
        pipe.deEsserFilter.gain.setTargetAtTime(cutDb, now, tau);
      } else {
        pipe.deEsserFilter.gain.setTargetAtTime(0, now, tau);
      }

      // 4. Compressor (native C++ DynamicsCompressorNode)
      const comp = find('compressor');
      if (comp) {
        pipe.compressor.threshold.setTargetAtTime(clamp(comp.params.threshold_db ?? -18, -60, 0), now, tau);
        pipe.compressor.ratio.setTargetAtTime(clamp(comp.params.ratio ?? 3, 1, 20), now, tau);
        pipe.compressor.attack.setTargetAtTime(clamp((comp.params.attack_ms ?? 5) / 1000, 0.001, 0.5), now, tau);
        pipe.compressor.release.setTargetAtTime(clamp((comp.params.release_ms ?? 120) / 1000, 0.01, 1), now, tau);
        pipe.compressor.knee.setTargetAtTime(clamp(comp.params.knee_db ?? 6, 0, 40), now, tau);
        pipe.compMakeup.gain.setTargetAtTime(toLinear(clamp(comp.params.makeup_gain_db ?? 0, 0, 24)), now, tau);
      } else {
        pipe.compressor.threshold.setTargetAtTime(0, now, tau);
        pipe.compressor.ratio.setTargetAtTime(1, now, tau);
        pipe.compMakeup.gain.setTargetAtTime(1, now, tau);
      }

      // 5. Limiter (native C++ DynamicsCompressorNode brickwall ceiling)
      const lim = find('limiter');
      if (lim) {
        const ceil = clamp(lim.params.ceiling_db ?? -1, -24, 0);
        pipe.limiter.threshold.setTargetAtTime(ceil, now, tau);
        pipe.limiter.ratio.setTargetAtTime(20, now, tau);
        pipe.limiter.knee.setTargetAtTime(0, now, tau);
        pipe.limiter.attack.setTargetAtTime(clamp((lim.params.attack_ms ?? 0.5) / 1000, 0.0005, 0.02), now, tau);
        pipe.limiter.release.setTargetAtTime(clamp((lim.params.release_ms ?? 40) / 1000, 0.005, 0.5), now, tau);
      } else {
        pipe.limiter.threshold.setTargetAtTime(0, now, tau);
        pipe.limiter.ratio.setTargetAtTime(1, now, tau);
      }

      // 6. Parametric EQ (native C++ BiquadFilterNode bank)
      const eq = find('eq');
      syncEqFilterBank(pipe.eqFilters, eq?.eq, Boolean(eq), now);
    }

    // Output buses
    for (let i = 0; i < this.outputPipelines.length; i++) {
      const out = this.outputPipelines[i];
      const bus = this.setupRef.current.buses[out.busId];
      const busGain = bus?.mute ? 0 : bus ? gainFromDb(bus.gainDb) : 1;
      const mGain = this.masterMute ? 0 : this.masterScalar;
      out.masterGain.gain.setTargetAtTime(busGain * mGain, now, tau);
      if (!out.fallbackProcessor) {
        syncEqFilterBank(out.eqFilters, bus?.eq, Boolean(bus && !bus.mute), now);
      }
    }
  }

  private scheduleMeterLoop(myRunId: number): void {
    const tick = (now: number) => {
      if (this.runId !== myRunId || !this.ctx || this.ctx.state === 'closed') return;

      // Sync smooth parameter updates and emit ~30 fps meter telemetry without blocking audio
      if (now - this.lastMeterEmit >= 32) {
        this.lastMeterEmit = now;
        this.syncLiveParams();

        if (!document.hidden) {
          const nodeMeters: Record<string, Record<string, NodeMeterState>> = {};
          const routes = this.setupRef.current.routes;

          for (let i = 0; i < this.inputPipelines.length; i++) {
            const pipe = this.inputPipelines[i];
            if (pipe.fallbackFxChain) {
              nodeMeters[pipe.routeId] = pipe.fallbackFxChain.getMetersSnapshot();
              continue;
            }
            const route = routes.find((r) => r.id === pipe.routeId);
            const meters: Record<string, NodeMeterState> = {};
            const lm = pipe.lastMeter;
            const inPeak = Math.max(lm.inPeakL, lm.inPeakR);
            const outPeak = Math.max(lm.outPeakL, lm.outPeakR);
            this.inputPeaks[pipe.routeId] =
              route && !route.mute && !this.micMute ? outPeak * gainFromDb(route.gainDb) * this.micScalar : 0;

            if (route) {
              const compGr = Math.max(0, -(pipe.compressor.reduction ?? 0));
              const limGr = Math.max(0, -(pipe.limiter.reduction ?? 0));
              for (const n of route.fxNodes) {
                const m = emptyNodeMeter();
                m.inPeakL = lm.inPeakL;
                m.inPeakR = lm.inPeakR;
                m.outPeakL = lm.outPeakL;
                m.outPeakR = lm.outPeakR;
                if (n.kind === 'noise_suppression') {
                  m.detectDb = lm.nsDetectDb;
                  m.voicePct = lm.nsVoicePct;
                  m.noiseRemovedDb = lm.nsRemovedDb;
                  m.grDb = Math.max(0, -lm.nsRemovedDb);
                  m.active = lm.nsActive;
                } else if (n.kind === 'compressor') {
                  m.grDb = compGr;
                  m.detectDb = toDb(inPeak);
                  m.active = compGr > 0.2;
                } else if (n.kind === 'limiter') {
                  m.grDb = limGr;
                  m.active = limGr > 0.1;
                } else if (n.kind === 'transient') {
                  m.onsetLevel = lm.trOnset;
                  m.fastEnv = lm.trFast;
                  m.slowEnv = lm.trSlow;
                  m.active = lm.trOnset > 0.05;
                } else if (n.kind === 'de_esser') {
                  m.detectDb = toDb(inPeak);
                  m.active = route.useFx && !n.bypass && inPeak > 0.03;
                } else {
                  m.active = route.useFx && !n.bypass && outPeak > 0.001;
                }
                meters[n.id] = m;
              }
            }
            nodeMeters[pipe.routeId] = meters;
          }

          // Sample live output bus peaks from native C++ AnalyserNodes
          for (let i = 0; i < this.outputPipelines.length; i++) {
            const out = this.outputPipelines[i];
            if (!out.fallbackProcessor) {
              out.meterAnalyser.getFloatTimeDomainData(out.meterBuf as Float32Array<ArrayBuffer>);
              let max = 0;
              const buf = out.meterBuf;
              for (let j = 0; j < buf.length; j++) {
                const a = Math.abs(buf[j]);
                if (a > max) max = a;
              }
              this.outputPeaks[out.busId] = max;
            }
          }

          const sr = this.ctx.sampleRate ?? SAMPLE_RATE;
          const blk = this.usedFallbackBlock ? 2048 : BLOCK_SIZE;
          this.onStatus({
            inputs: { ...this.inputPeaks },
            outputs: { ...this.outputPeaks },
            nodeMeters,
            sampleRate: sr,
            blockSize: blk,
            blockLatencyMs: (blk / sr) * 1000,
            baseLatencyMs: (this.ctx.baseLatency ?? 0) * 1000,
            outputLatencyMs: (this.ctx.outputLatency ?? 0) * 1000,
            error: this.error,
          });
        }
      }

      this.meterRafId = window.requestAnimationFrame(tick);
    };
    this.meterRafId = window.requestAnimationFrame(tick);
  }

  async start(): Promise<void> {
    this.stop();
    const myRunId = ++this.runId;
    this.error = null;
    this.inputPeaks = {};
    this.outputPeaks = {};
    this.usedFallbackBlock = false;
    this.workletLoaded = false;

    const AudioCtx =
      window.AudioContext ||
      (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
    if (!AudioCtx) {
      throw new Error('Web Audio API is not supported in this browser.');
    }

    // Do NOT force sampleRate — lock directly to hardware device rate to prevent resampling cracks
    const ctx = new AudioCtx({ latencyHint: 'interactive' }) as SinkAudioContext;
    this.ctx = ctx;

    if (ctx.state === 'suspended') {
      await ctx.resume();
    }
    if (this.runId !== myRunId) {
      safeCloseContext(ctx);
      return;
    }

    // Load lightweight AudioWorklet processor onto the dedicated real-time audio thread
    if (typeof AudioWorkletNode !== 'undefined' && ctx.audioWorklet) {
      try {
        const blob = new Blob([WORKLET_SOURCE], { type: 'application/javascript' });
        const url = URL.createObjectURL(blob);
        try {
          await ctx.audioWorklet.addModule(url);
          this.workletLoaded = true;
        } finally {
          URL.revokeObjectURL(url);
        }
      } catch {
        this.workletLoaded = false;
      }
    }
    if (this.runId !== myRunId) {
      safeCloseContext(ctx);
      return;
    }

    const sr = ctx.sampleRate;
    const routes = this.setupRef.current.routes;
    const configuredBusIds = Object.keys(this.setupRef.current.buses);
    const routeBusIds = routes.map((r) => r.outputId).filter((id) => Boolean(id));
    const uniqueOutputIds = Array.from(new Set([...configuredBusIds, ...routeBusIds])).sort();
    const outputMap = new Map<string, OutputPipeline>();

    try {
      for (const busId of uniqueOutputIds) {
        const sumGain = ctx.createGain();
        sumGain.gain.value = 1;

        const eqFilters = createEqFilterBank(ctx);
        const masterGain = ctx.createGain();
        masterGain.gain.value = 1;

        const meterAnalyser = ctx.createAnalyser();
        meterAnalyser.fftSize = 256;
        meterAnalyser.smoothingTimeConstant = 0;
        const meterBuf = new Float32Array(meterAnalyser.fftSize);

        let fallbackProcessor: ScriptProcessorNode | null = null;
        let fallbackEq: EqProcessor | null = null;

        if (this.workletLoaded) {
          sumGain.connect(eqFilters[0]);
          eqFilters[eqFilters.length - 1].connect(masterGain);
          masterGain.connect(meterAnalyser);
        } else {
          this.usedFallbackBlock = true;
          fallbackEq = new EqProcessor();
          fallbackProcessor = ctx.createScriptProcessor(2048, 2, 2);
          fallbackProcessor.onaudioprocess = (ev) => {
            const inL = ev.inputBuffer.getChannelData(0);
            const inR = ev.inputBuffer.numberOfChannels > 1 ? ev.inputBuffer.getChannelData(1) : inL;
            const outL = ev.outputBuffer.getChannelData(0);
            const outR = ev.outputBuffer.getChannelData(1);
            const bus = this.setupRef.current.buses[busId];
            if (bus?.mute || this.masterMute) {
              outL.fill(0);
              outR.fill(0);
              this.outputPeaks[busId] = 0;
              return;
            }
            outL.set(inL);
            outR.set(inR);
            if (bus && fallbackEq) {
              fallbackEq.update(bus.eq, sr);
              fallbackEq.processStereo(outL, outR);
            }
            const g = (bus ? gainFromDb(bus.gainDb) : 1) * this.masterScalar;
            let peak = 0;
            for (let i = 0; i < outL.length; i++) {
              const vl = clamp(outL[i] * g, -1, 1);
              const vr = clamp(outR[i] * g, -1, 1);
              outL[i] = vl;
              outR[i] = vr;
              const m = Math.max(Math.abs(vl), Math.abs(vr));
              if (m > peak) peak = m;
            }
            this.outputPeaks[busId] = peak;
          };
          sumGain.connect(fallbackProcessor);
          fallbackProcessor.connect(masterGain);
          masterGain.connect(meterAnalyser);
        }

        let destStream: MediaStreamAudioDestinationNode | null = null;
        let audioEl: SinkAudioElement | null = null;
        let silentSink: GainNode | null = null;
        const sinkDeviceId = this.setupRef.current.buses[busId]?.deviceId ?? busId;

        if (sinkDeviceId === VIRTUAL_OUTPUT_ID) {
          silentSink = ctx.createGain();
          silentSink.gain.value = 0;
          masterGain.connect(silentSink);
          silentSink.connect(ctx.destination);
        } else if (sinkDeviceId !== DEFAULT_OUTPUT_ID && typeof HTMLAudioElement !== 'undefined') {
          // Prefer native AudioContext.setSinkId (zero MediaStream double-buffer jitter) when available
          if (typeof ctx.setSinkId === 'function' && uniqueOutputIds.length === 1) {
            try {
              await ctx.setSinkId(sinkDeviceId);
            } catch {
              // Fall back to default sink silently
            }
            masterGain.connect(ctx.destination);
          } else {
            const tmpEl = new Audio() as SinkAudioElement;
            if (typeof tmpEl.setSinkId === 'function') {
              try {
                destStream = ctx.createMediaStreamDestination();
                masterGain.connect(destStream);
                tmpEl.srcObject = destStream.stream;
                await tmpEl.setSinkId(sinkDeviceId);
                await tmpEl.play();
                if (this.runId !== myRunId) {
                  tmpEl.pause();
                  tmpEl.srcObject = null;
                  masterGain.disconnect();
                  return;
                }
                audioEl = tmpEl;
              } catch {
                try {
                  masterGain.disconnect();
                } catch {
                  // ignore
                }
                masterGain.connect(ctx.destination);
                destStream = null;
                audioEl = null;
              }
            } else {
              masterGain.connect(ctx.destination);
            }
          }
        } else {
          masterGain.connect(ctx.destination);
        }

        const outPipe: OutputPipeline = {
          busId,
          sumGain,
          eqFilters,
          masterGain,
          meterAnalyser,
          meterBuf,
          silentSink,
          fallbackProcessor,
          fallbackEq,
          destStream,
          audioEl,
        };
        outputMap.set(busId, outPipe);
        this.outputPipelines.push(outPipe);
      }

      for (let index = 0; index < routes.length; index++) {
        const route = routes[index];
        const routeId = route.id;
        const outPipe = route.outputId ? outputMap.get(route.outputId) : undefined;

        let stream: MediaStream | null = null;
        let source: AudioNode;
        const oscNodes: AudioNode[] = [];

        if (route.inputId === TEST_SIGNAL_ID) {
          const osc1 = ctx.createOscillator();
          osc1.type = 'sawtooth';
          osc1.frequency.value = 165;
          const osc2 = ctx.createOscillator();
          osc2.type = 'triangle';
          osc2.frequency.value = 330;
          const lfo = ctx.createOscillator();
          lfo.type = 'sine';
          lfo.frequency.value = 2.2;
          const lfoGain = ctx.createGain();
          lfoGain.gain.value = 0.08;
          const amp = ctx.createGain();
          amp.gain.value = 0.1;
          const filter = ctx.createBiquadFilter();
          filter.type = 'lowpass';
          filter.frequency.value = 3200;

          lfo.connect(lfoGain);
          lfoGain.connect(amp.gain);
          osc1.connect(filter);
          osc2.connect(filter);
          filter.connect(amp);
          osc1.start();
          osc2.start();
          lfo.start();
          oscNodes.push(osc1, osc2, lfo, lfoGain, filter, amp);
          source = amp;
        } else {
          if (!navigator.mediaDevices?.getUserMedia) {
            throw new Error('Microphone access is not available in this browser.');
          }
          const audioConstraints: MediaTrackConstraints = {
            echoCancellation: false,
            noiseSuppression: false,
            autoGainControl: false,
            channelCount: { ideal: 2 },
            ...(route.inputId !== DEFAULT_INPUT_ID ? { deviceId: { exact: route.inputId } } : {}),
          };
          stream = await navigator.mediaDevices.getUserMedia({ audio: audioConstraints, video: false });
          if (this.runId !== myRunId) {
            for (const track of stream.getTracks()) track.stop();
            return;
          }
          source = ctx.createMediaStreamSource(stream);
        }

        const trimGain = ctx.createGain();
        const panner = ctx.createStereoPanner();
        const deEsserFilter = ctx.createBiquadFilter();
        deEsserFilter.type = 'peaking';
        deEsserFilter.gain.value = 0;

        const compressor = ctx.createDynamicsCompressor();
        compressor.threshold.value = 0;
        compressor.ratio.value = 1;

        const compMakeup = ctx.createGain();
        compMakeup.gain.value = 1;

        const limiter = ctx.createDynamicsCompressor();
        limiter.threshold.value = 0;
        limiter.ratio.value = 1;
        limiter.knee.value = 0;

        const eqFilters = createEqFilterBank(ctx);
        const faderGain = ctx.createGain();

        const lastMeter: WorkletMeterMsg = {
          inPeakL: 0,
          inPeakR: 0,
          outPeakL: 0,
          outPeakR: 0,
          nsDetectDb: -60,
          nsVoicePct: 0,
          nsRemovedDb: 0,
          nsActive: false,
          trOnset: 0,
          trFast: 0,
          trSlow: 0,
        };

        let worklet: AudioWorkletNode | null = null;
        let fallbackProcessor: ScriptProcessorNode | null = null;
        let fallbackFxChain: FxChain | null = null;

        if (this.workletLoaded) {
          worklet = new AudioWorkletNode(ctx, 'wam-strip-processor', {
            numberOfInputs: 1,
            numberOfOutputs: 1,
            outputChannelCount: [2],
          });
          worklet.port.onmessage = (ev: MessageEvent<WorkletMeterMsg>) => {
            if (ev.data) {
              Object.assign(lastMeter, ev.data);
            }
          };

          // Native C++ audio rendering thread graph:
          // source -> worklet (NS + Transient + Meter) -> trim -> pan -> de-esser -> comp -> makeup -> limiter -> eq -> fader
          source.connect(worklet);
          worklet.connect(trimGain);
          trimGain.connect(panner);
          panner.connect(deEsserFilter);
          deEsserFilter.connect(compressor);
          compressor.connect(compMakeup);
          compMakeup.connect(limiter);
          limiter.connect(eqFilters[0]);
          eqFilters[eqFilters.length - 1].connect(faderGain);
        } else {
          this.usedFallbackBlock = true;
          fallbackFxChain = new FxChain();
          fallbackProcessor = ctx.createScriptProcessor(2048, 2, 2);
          fallbackProcessor.onaudioprocess = (ev) => {
            const inL = ev.inputBuffer.getChannelData(0);
            const inR = ev.inputBuffer.numberOfChannels > 1 ? ev.inputBuffer.getChannelData(1) : inL;
            const outL = ev.outputBuffer.getChannelData(0);
            const outR = ev.outputBuffer.getChannelData(1);
            const liveRoute = this.setupRef.current.routes.find((r) => r.id === routeId);
            if (!liveRoute || liveRoute.mute || this.micMute || !fallbackFxChain) {
              outL.fill(0);
              outR.fill(0);
              this.inputPeaks[routeId] = 0;
              fallbackFxChain?.resetMeters();
              return;
            }
            outL.set(inL);
            outR.set(inR);
            if (liveRoute.useFx) {
              fallbackFxChain.update(liveRoute.fxNodes, sr);
              fallbackFxChain.processStereo(outL, outR, sr);
            } else {
              fallbackFxChain.resetMeters();
            }
            const g = gainFromDb(liveRoute.gainDb) * this.micScalar;
            let peak = 0;
            for (let i = 0; i < outL.length; i++) {
              const vl = outL[i] * g;
              const vr = outR[i] * g;
              outL[i] = vl;
              outR[i] = vr;
              const m = Math.max(Math.abs(vl), Math.abs(vr));
              if (m > peak) peak = m;
            }
            this.inputPeaks[routeId] = peak;
          };
          source.connect(fallbackProcessor);
          fallbackProcessor.connect(faderGain);
        }

        let routeSilentSink: GainNode | null = null;
        if (outPipe) {
          faderGain.connect(outPipe.sumGain);
        } else {
          routeSilentSink = ctx.createGain();
          routeSilentSink.gain.value = 0;
          faderGain.connect(routeSilentSink);
          routeSilentSink.connect(ctx.destination);
        }

        this.inputPipelines.push({
          routeId,
          outputId: route.outputId,
          stream,
          oscillatorNodes: oscNodes,
          source,
          worklet,
          fallbackProcessor,
          fallbackFxChain,
          trimGain,
          panner,
          deEsserFilter,
          compressor,
          compMakeup,
          limiter,
          eqFilters,
          faderGain,
          silentSink: routeSilentSink,
          lastMeter,
          lastNsParamKey: '',
        });
      }

      this.syncLiveParams();
      this.lastMeterEmit = 0;
      this.scheduleMeterLoop(myRunId);
    } catch (err) {
      this.stop();
      const message =
        err instanceof Error ? err.message : 'Unknown error while starting the audio engine.';
      this.error = message;
      throw new Error(message);
    }
  }

  stop(): void {
    this.runId++;
    if (this.meterRafId !== null) {
      window.cancelAnimationFrame(this.meterRafId);
      this.meterRafId = null;
    }

    for (const pipe of this.inputPipelines) {
      try {
        pipe.source.disconnect();
        pipe.worklet?.disconnect();
        if (pipe.worklet) pipe.worklet.port.onmessage = null;
        pipe.fallbackProcessor?.disconnect();
        if (pipe.fallbackProcessor) pipe.fallbackProcessor.onaudioprocess = null;
        pipe.trimGain.disconnect();
        pipe.panner.disconnect();
        pipe.deEsserFilter.disconnect();
        pipe.compressor.disconnect();
        pipe.compMakeup.disconnect();
        pipe.limiter.disconnect();
        for (const f of pipe.eqFilters) f.disconnect();
        pipe.faderGain.disconnect();
        pipe.silentSink?.disconnect();
      } catch {
        // Ignore disconnect errors on shutdown
      }
      for (const node of pipe.oscillatorNodes) {
        if ('stop' in node && typeof (node as OscillatorNode).stop === 'function') {
          try {
            (node as OscillatorNode).stop();
          } catch {
            // Ignore already-stopped oscillators
          }
        }
      }
      if (pipe.stream) {
        for (const track of pipe.stream.getTracks()) track.stop();
      }
    }
    this.inputPipelines = [];

    for (const out of this.outputPipelines) {
      try {
        out.sumGain.disconnect();
        for (const f of out.eqFilters) f.disconnect();
        out.fallbackProcessor?.disconnect();
        if (out.fallbackProcessor) out.fallbackProcessor.onaudioprocess = null;
        out.masterGain.disconnect();
        out.meterAnalyser.disconnect();
        out.silentSink?.disconnect();
      } catch {
        // Ignore disconnect errors on shutdown
      }
      if (out.audioEl) {
        out.audioEl.pause();
        out.audioEl.srcObject = null;
      }
    }
    this.outputPipelines = [];

    if (this.ctx) {
      safeCloseContext(this.ctx);
      this.ctx = null;
    }

    this.inputPeaks = {};
    this.outputPeaks = {};
  }
}
