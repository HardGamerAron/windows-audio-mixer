/**
 * Unified 7-node per-input FX & EQ chain matching the studio rack screenshots:
 * Noise Suppression, Gain, De-Esser, Compressor, Limiter, Transient, EQ.
 */
import { SAMPLE_RATE } from './dsp';
import { cloneEq, defaultEq, EqConfig, EqProcessor } from './eq';
import {
  CompressorPlugin,
  DeEsser,
  emptyNodeMeter,
  GainPlugin,
  Limiter,
  NodeMeterState,
  NoiseSuppressor,
  StereoNodeProcessor,
  Transient,
} from './plugins';

export type FxNodeKind =
  | 'noise_suppression'
  | 'gain'
  | 'de_esser'
  | 'compressor'
  | 'limiter'
  | 'transient'
  | 'eq';

export type ParamTier = 'beginner' | 'intermediate' | 'advanced';

export interface FxParamDef {
  key: string;
  label: string;
  unit: string;
  tier: ParamTier;
  kind: 'slider' | 'toggle';
  min: number;
  max: number;
  step: number;
  defaultValue: number;
  log?: boolean;
  description: string;
  toggleLabels?: [off: string, on: string];
}

export interface FxNodeMeta {
  kind: FxNodeKind;
  name: string;
  shortName: string;
  description: string;
  dspLatencyMs: number;
  latencyNote: string;
  params: FxParamDef[];
}

export interface FxNode {
  id: string;
  kind: FxNodeKind;
  bypass: boolean;
  params: Record<string, number>;
  eq?: EqConfig;
}

export const ALL_FX_KINDS: FxNodeKind[] = [
  'noise_suppression',
  'gain',
  'de_esser',
  'compressor',
  'limiter',
  'transient',
  'eq',
];

export const FX_NODE_META: Record<FxNodeKind, FxNodeMeta> = {
  noise_suppression: {
    kind: 'noise_suppression',
    name: 'NOISE SUPPRESSION',
    shortName: 'NOISE SUPPRE...',
    description: 'Reduces constant room noise, fan hum, and keyboard bleed while keeping your voice clear.',
    dspLatencyMs: 0,
    latencyNote: '0.0 ms DSP look-ahead (zero-latency envelope gate/expander; browser block adds ~10.7 ms)',
    params: [
      {
        key: 'mix',
        label: 'MIX',
        unit: '%',
        tier: 'beginner',
        kind: 'slider',
        min: 0,
        max: 100,
        step: 1,
        defaultValue: 86,
        description: 'Blends between the unprocessed signal (0%) and full noise suppression (100%).',
      },
      {
        key: 'threshold',
        label: 'THRESHOLD',
        unit: 'dB',
        tier: 'beginner',
        kind: 'slider',
        min: -70,
        max: -10,
        step: 0.5,
        defaultValue: -45,
        description: 'Level where the gate opens for speech. Set just above your quiet room noise floor.',
      },
      {
        key: 'strength',
        label: 'STRENGTH',
        unit: 'x',
        tier: 'intermediate',
        kind: 'slider',
        min: 0,
        max: 5,
        step: 0.1,
        defaultValue: 2.0,
        description: 'How deeply background noise is attenuated when you are not speaking (up to -60 dB).',
      },
      {
        key: 'attack',
        label: 'ATTACK',
        unit: 'ms',
        tier: 'advanced',
        kind: 'slider',
        min: 0.1,
        max: 50,
        step: 0.1,
        defaultValue: 2.0,
        description: 'How fast suppression opens when speech starts. Fast values prevent clipped word starts.',
      },
      {
        key: 'release',
        label: 'RELEASE',
        unit: 'ms',
        tier: 'advanced',
        kind: 'slider',
        min: 10,
        max: 500,
        step: 1,
        defaultValue: 120,
        description: 'How smoothly suppression closes after you stop speaking. Avoids abrupt cutoffs.',
      },
    ],
  },
  gain: {
    kind: 'gain',
    name: 'GAIN',
    shortName: 'GAIN',
    description: 'Adjusts channel volume, stereo balance, and polarity before dynamics processing.',
    dspLatencyMs: 0,
    latencyNote: '0.0 ms added delay (instant sample multiplication)',
    params: [
      {
        key: 'gain',
        label: 'GAIN',
        unit: 'dB',
        tier: 'beginner',
        kind: 'slider',
        min: -24,
        max: 24,
        step: 0.1,
        defaultValue: 2.0,
        description: 'Raises or lowers input volume before the rest of the chain. Leave headroom to avoid clipping.',
      },
      {
        key: 'pan',
        label: 'PAN',
        unit: '',
        tier: 'beginner',
        kind: 'slider',
        min: -1,
        max: 1,
        step: 0.01,
        defaultValue: 0,
        description: 'Places the signal between the left (L) and right (R) stereo channels.',
      },
      {
        key: 'phaseInvert',
        label: 'PHASE INVERT',
        unit: '',
        tier: 'intermediate',
        kind: 'toggle',
        min: 0,
        max: 1,
        step: 1,
        defaultValue: 0,
        description: 'Flips signal polarity by 180°. Helpful to fix hollow cancellation with multiple microphones.',
        toggleLabels: ['Normal', 'Inverted'],
      },
    ],
  },
  de_esser: {
    kind: 'de_esser',
    name: 'DE-ESSER',
    shortName: 'DE-ESSER',
    description: 'Tames harsh high-frequency S, SH, and T sibilance without dulling the rest of your voice.',
    dspLatencyMs: 0,
    latencyNote: '0.0 ms added delay (minimum-phase biquad sidechain)',
    params: [
      {
        key: 'threshold',
        label: 'THRESHOLD',
        unit: 'dB',
        tier: 'beginner',
        kind: 'slider',
        min: -60,
        max: 0,
        step: 0.5,
        defaultValue: -28.0,
        description: 'Sibilance level where reduction begins. Lower values catch softer harsh sounds.',
      },
      {
        key: 'range',
        label: 'RANGE',
        unit: 'dB',
        tier: 'beginner',
        kind: 'slider',
        min: 0,
        max: 24,
        step: 0.5,
        defaultValue: 9.0,
        description: 'Maximum reduction allowed on sharp sounds so speech never sounds lispy.',
      },
      {
        key: 'frequency',
        label: 'FREQUENCY',
        unit: 'Hz',
        tier: 'beginner',
        kind: 'slider',
        min: 2000,
        max: 12000,
        step: 50,
        defaultValue: 6500,
        log: true,
        description: 'Center frequency of the harsh sibilance band to target (typically 5–8 kHz for speech).',
      },
      {
        key: 'bandwidth',
        label: 'BANDWIDTH',
        unit: 'x',
        tier: 'beginner',
        kind: 'slider',
        min: 0.5,
        max: 4.0,
        step: 0.05,
        defaultValue: 1.5,
        description: 'Width of the detected frequency region. Narrower focuses on one whistle; wider softens more air.',
      },
      {
        key: 'splitBand',
        label: 'MODE',
        unit: '',
        tier: 'intermediate',
        kind: 'toggle',
        min: 0,
        max: 1,
        step: 1,
        defaultValue: 1,
        description: 'Split-band ducks only the sibilant highs. Wide-band turns down the whole signal briefly.',
        toggleLabels: ['Wide-band', 'Split-band'],
      },
      {
        key: 'ratio',
        label: 'RATIO',
        unit: ':1',
        tier: 'intermediate',
        kind: 'slider',
        min: 1,
        max: 20,
        step: 0.1,
        defaultValue: 6.0,
        description: 'Controls how aggressively sibilance above the threshold is reduced.',
      },
      {
        key: 'attack',
        label: 'ATTACK',
        unit: 'ms',
        tier: 'advanced',
        kind: 'slider',
        min: 0.1,
        max: 10,
        step: 0.1,
        defaultValue: 1.0,
        description: 'How quickly the de-esser catches sharp S bursts. Fast catches crisp consonants immediately.',
      },
      {
        key: 'release',
        label: 'RELEASE',
        unit: 'ms',
        tier: 'advanced',
        kind: 'slider',
        min: 20,
        max: 200,
        step: 1,
        defaultValue: 60,
        description: 'How quickly high frequencies return to normal after a sibilant sound ends.',
      },
    ],
  },
  compressor: {
    kind: 'compressor',
    name: 'COMPRESSOR',
    shortName: 'COMPRESSOR',
    description: 'Evens out loud and quiet passages so speech stays steady, warm, and intelligible.',
    dspLatencyMs: 0,
    latencyNote: '0.0 ms added delay (zero-look-ahead soft-knee detector)',
    params: [
      {
        key: 'threshold',
        label: 'THRESHOLD',
        unit: 'dB',
        tier: 'beginner',
        kind: 'slider',
        min: -60,
        max: 0,
        step: 0.5,
        defaultValue: -18.0,
        description: 'Level where compression starts reducing loud peaks.',
      },
      {
        key: 'ratio',
        label: 'RATIO',
        unit: ':1',
        tier: 'beginner',
        kind: 'slider',
        min: 1,
        max: 20,
        step: 0.1,
        defaultValue: 3.0,
        description: 'Strength of compression above threshold (e.g., 3:1 turns a 3 dB spike into 1 dB).',
      },
      {
        key: 'attack',
        label: 'ATTACK',
        unit: 'ms',
        tier: 'beginner',
        kind: 'slider',
        min: 0.1,
        max: 50,
        step: 0.1,
        defaultValue: 10,
        description: 'How quickly compression engages on loud sounds. Slower keeps natural punch.',
      },
      {
        key: 'release',
        label: 'RELEASE',
        unit: 'ms',
        tier: 'beginner',
        kind: 'slider',
        min: 10,
        max: 1000,
        step: 1,
        defaultValue: 80,
        description: 'How fast gain recovers after a loud peak passes. Too fast can pump; too slow dulls energy.',
      },
      {
        key: 'knee',
        label: 'KNEE',
        unit: 'dB',
        tier: 'intermediate',
        kind: 'slider',
        min: 0,
        max: 12,
        step: 0.5,
        defaultValue: 6.0,
        description: 'Softens the transition into compression. Higher values sound smoother and more transparent.',
      },
      {
        key: 'makeup',
        label: 'MAKEUP GAIN',
        unit: 'dB',
        tier: 'intermediate',
        kind: 'slider',
        min: 0,
        max: 24,
        step: 0.1,
        defaultValue: 0.0,
        description: 'Brings overall level back up after peaks have been compressed.',
      },
      {
        key: 'scHp',
        label: 'SIDECHAIN HP',
        unit: 'Hz',
        tier: 'advanced',
        kind: 'slider',
        min: 20,
        max: 2000,
        step: 1,
        defaultValue: 20.0,
        log: true,
        description: 'Ignores low-end rumble below this frequency when triggering compression.',
      },
      {
        key: 'scLp',
        label: 'SIDECHAIN LP',
        unit: 'Hz',
        tier: 'advanced',
        kind: 'slider',
        min: 1000,
        max: 20000,
        step: 50,
        defaultValue: 20000,
        log: true,
        description: 'Ignores bright hiss above this frequency when triggering compression.',
      },
    ],
  },
  limiter: {
    kind: 'limiter',
    name: 'LIMITER',
    shortName: 'LIMITER',
    description: 'Safety ceiling that catches sudden shouts or spikes so the output never clips.',
    dspLatencyMs: 0,
    latencyNote: '0.0 ms added delay (instant zero-look-ahead peak limiter)',
    params: [
      {
        key: 'ceiling',
        label: 'CEILING',
        unit: 'dB',
        tier: 'beginner',
        kind: 'slider',
        min: -20,
        max: 0,
        step: 0.1,
        defaultValue: -2.5,
        description: 'Hard upper limit that output audio cannot exceed. -1.0 to -2.5 dB avoids clipping.',
      },
      {
        key: 'release',
        label: 'RELEASE',
        unit: 'ms',
        tier: 'beginner',
        kind: 'slider',
        min: 1,
        max: 100,
        step: 1,
        defaultValue: 50,
        description: 'How quickly the limiter lets go once peaks drop back below the ceiling.',
      },
      {
        key: 'attack',
        label: 'ATTACK',
        unit: 'ms',
        tier: 'intermediate',
        kind: 'slider',
        min: 0.1,
        max: 10,
        step: 0.1,
        defaultValue: 0.5,
        description: 'Response speed on sudden peaks. Lower values clamp transients tighter.',
      },
    ],
  },
  transient: {
    kind: 'transient',
    name: 'TRANSIENT SHAPER',
    shortName: 'TRANSIENT',
    description: 'Independently boosts or softens word starts (attack) and trailing body (sustain).',
    dspLatencyMs: 0,
    latencyNote: '0.0 ms added delay (dual-envelope fast/slow detector)',
    params: [
      {
        key: 'attack',
        label: 'ATTACK',
        unit: '%',
        tier: 'beginner',
        kind: 'slider',
        min: -100,
        max: 100,
        step: 1,
        defaultValue: 0,
        description: 'Positive adds crispness and punch to consonant starts; negative softens sharp hits.',
      },
      {
        key: 'sustain',
        label: 'SUSTAIN',
        unit: '%',
        tier: 'beginner',
        kind: 'slider',
        min: -100,
        max: 100,
        step: 1,
        defaultValue: 0,
        description: 'Positive brings up room body and tail; negative tightens speech and reduces echo.',
      },
      {
        key: 'mix',
        label: 'MIX',
        unit: '%',
        tier: 'beginner',
        kind: 'slider',
        min: 0,
        max: 100,
        step: 1,
        defaultValue: 100,
        description: 'Blends between the dry original signal (0%) and the shaped signal (100%).',
      },
      {
        key: 'sensitivity',
        label: 'SENSITIVITY',
        unit: 'dB',
        tier: 'intermediate',
        kind: 'slider',
        min: 0,
        max: 12,
        step: 0.1,
        defaultValue: 6.0,
        description: 'How easily sudden level rises are classified as starts (transients) versus body.',
      },
    ],
  },
  eq: {
    kind: 'eq',
    name: 'EQ',
    shortName: 'EQ',
    description: 'Multi-band parametric equalizer for cutting mud, taming resonances, and adding clarity.',
    dspLatencyMs: 0,
    latencyNote: '0.0 ms added delay (minimum-phase RBJ biquad filters)',
    params: [],
  },
};

export function createNode(kind: FxNodeKind, id?: string): FxNode {
  const meta = FX_NODE_META[kind];
  const params: Record<string, number> = {};
  for (const p of meta.params) {
    params[p.key] = p.defaultValue;
  }
  if (kind === 'de_esser' || kind === 'compressor') {
    params.listen = 0;
  }
  if (kind === 'de_esser') {
    params.delta = 0;
  }
  return {
    id: id ?? `${kind}_${Math.random().toString(36).slice(2, 8)}`,
    kind,
    bypass: false,
    params,
    eq: kind === 'eq' ? defaultEq() : undefined,
  };
}

export function defaultFxNodes(): FxNode[] {
  return ALL_FX_KINDS.map((kind, i) => createNode(kind, `${kind}_${i}`));
}

export function cloneFxNode(node: FxNode, targetId?: string): FxNode {
  return {
    id: targetId ?? `${node.kind}_${Math.random().toString(36).slice(2, 8)}`,
    kind: node.kind,
    bypass: node.bypass,
    params: { ...node.params },
    eq: node.eq ? cloneEq(node.eq) : undefined,
  };
}

export function cloneFxNodes(nodes: FxNode[]): FxNode[] {
  return nodes.map((node, i) => cloneFxNode(node, `${node.kind}_${i}_${Math.random().toString(36).slice(2, 5)}`));
}

export function computeChainDspLatencyMs(nodes: FxNode[], useFx: boolean): number {
  if (!useFx) return 0;
  let total = 0;
  for (const n of nodes) {
    if (!n.bypass) total += FX_NODE_META[n.kind].dspLatencyMs;
  }
  return total;
}

function paramsEqual(a: Record<string, number>, b: Record<string, number>): boolean {
  const ka = Object.keys(a);
  const kb = Object.keys(b);
  if (ka.length !== kb.length) return false;
  for (let i = 0; i < ka.length; i++) {
    const k = ka[i];
    if (a[k] !== b[k]) return false;
  }
  return true;
}

function buildProcessor(node: FxNode, sr: number): StereoNodeProcessor | null {
  const p = node.params;
  switch (node.kind) {
    case 'noise_suppression':
      return new NoiseSuppressor(
        p.mix ?? 86,
        p.threshold ?? -45,
        p.strength ?? 2,
        p.attack ?? 2,
        p.release ?? 120,
      );
    case 'gain':
      return new GainPlugin(p.gain ?? 0, p.pan ?? 0, (p.phaseInvert ?? 0) > 0.5);
    case 'de_esser':
      return new DeEsser(
        p.threshold ?? -28,
        p.range ?? 9,
        p.frequency ?? 6500,
        p.bandwidth ?? 1.5,
        (p.splitBand ?? 1) > 0.5,
        p.ratio ?? 6,
        p.attack ?? 1,
        p.release ?? 60,
        (p.listen ?? 0) > 0.5,
        (p.delta ?? 0) > 0.5,
        sr,
      );
    case 'compressor':
      return new CompressorPlugin(
        p.threshold ?? -18,
        p.ratio ?? 3,
        p.attack ?? 10,
        p.release ?? 80,
        p.knee ?? 6,
        p.makeup ?? 0,
        p.scHp ?? 20,
        p.scLp ?? 20000,
        (p.listen ?? 0) > 0.5,
        sr,
      );
    case 'limiter':
      return new Limiter(p.ceiling ?? -2.5, p.release ?? 50, p.attack ?? 0.5);
    case 'transient':
      return new Transient(p.attack ?? 0, p.sustain ?? 0, p.mix ?? 100, p.sensitivity ?? 6);
    case 'eq':
      return null;
  }
}

function updateProcessorInPlace(proc: StereoNodeProcessor, node: FxNode, sr: number): void {
  const p = node.params;
  switch (node.kind) {
    case 'noise_suppression':
      (proc as NoiseSuppressor).updateParams(
        p.mix ?? 86,
        p.threshold ?? -45,
        p.strength ?? 2,
        p.attack ?? 2,
        p.release ?? 120,
      );
      break;
    case 'gain':
      (proc as GainPlugin).updateParams(p.gain ?? 0, p.pan ?? 0, (p.phaseInvert ?? 0) > 0.5);
      break;
    case 'de_esser':
      (proc as DeEsser).updateParams(
        p.threshold ?? -28,
        p.range ?? 9,
        p.frequency ?? 6500,
        p.bandwidth ?? 1.5,
        (p.splitBand ?? 1) > 0.5,
        p.ratio ?? 6,
        p.attack ?? 1,
        p.release ?? 60,
        (p.listen ?? 0) > 0.5,
        (p.delta ?? 0) > 0.5,
        sr,
      );
      break;
    case 'compressor':
      (proc as CompressorPlugin).updateParams(
        p.threshold ?? -18,
        p.ratio ?? 3,
        p.attack ?? 10,
        p.release ?? 80,
        p.knee ?? 6,
        p.makeup ?? 0,
        p.scHp ?? 20,
        p.scLp ?? 20000,
        (p.listen ?? 0) > 0.5,
        sr,
      );
      break;
    case 'limiter':
      (proc as Limiter).updateParams(p.ceiling ?? -2.5, p.release ?? 50, p.attack ?? 0.5);
      break;
    case 'transient':
      (proc as Transient).updateParams(
        p.attack ?? 0,
        p.sustain ?? 0,
        p.mix ?? 100,
        p.sensitivity ?? 6,
      );
      break;
    case 'eq':
      break;
  }
}

interface Slot {
  id: string;
  kind: FxNodeKind;
  bypass: boolean;
  params: Record<string, number>;
  processor: StereoNodeProcessor | null;
  eqProcessor: EqProcessor | null;
}

export class FxChain {
  private lastNodesRef: FxNode[] | null = null;
  private lastSr = 0;
  private slots: Slot[] = [];
  private meters: Record<string, NodeMeterState> = {};

  update(nodes: FxNode[], sr: number = SAMPLE_RATE): void {
    // Fast O(1) path on steady-state audio blocks (zero allocations)
    if (nodes === this.lastNodesRef && sr === this.lastSr) {
      return;
    }
    this.lastNodesRef = nodes;
    this.lastSr = sr;

    const nextSlots: Slot[] = [];
    for (let i = 0; i < nodes.length; i++) {
      const node = nodes[i];
      const existing = this.slots.find((s) => s.id === node.id && s.kind === node.kind);
      if (node.kind === 'eq') {
        const eqProc = existing?.eqProcessor ?? new EqProcessor();
        if (node.eq) {
          eqProc.update(node.eq, sr);
        }
        if (existing) {
          existing.bypass = node.bypass;
          existing.eqProcessor = eqProc;
          nextSlots.push(existing);
        } else {
          nextSlots.push({
            id: node.id,
            kind: node.kind,
            bypass: node.bypass,
            params: {},
            processor: null,
            eqProcessor: eqProc,
          });
        }
      } else if (existing) {
        existing.bypass = node.bypass;
        if (!node.bypass) {
          if (!existing.processor) {
            existing.processor = buildProcessor(node, sr);
            existing.params = { ...node.params };
          } else if (!paramsEqual(existing.params, node.params)) {
            updateProcessorInPlace(existing.processor, node, sr);
            existing.params = { ...node.params };
          }
        }
        nextSlots.push(existing);
      } else {
        nextSlots.push({
          id: node.id,
          kind: node.kind,
          bypass: node.bypass,
          params: { ...node.params },
          processor: node.bypass ? null : buildProcessor(node, sr),
          eqProcessor: null,
        });
      }

      if (!this.meters[node.id]) {
        this.meters[node.id] = emptyNodeMeter();
      }
    }

    // Prune meter entries for removed nodes
    const activeIds = new Set(nodes.map((n) => n.id));
    for (const key of Object.keys(this.meters)) {
      if (!activeIds.has(key)) {
        delete this.meters[key];
      }
    }

    this.slots = nextSlots;
  }

  resetMeters(): void {
    for (const key of Object.keys(this.meters)) {
      const m = this.meters[key];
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
  }

  processStereo(left: Float32Array, right: Float32Array, sr: number = SAMPLE_RATE): void {
    for (let i = 0; i < this.slots.length; i++) {
      const slot = this.slots[i];
      const meter = this.meters[slot.id] ?? (this.meters[slot.id] = emptyNodeMeter());
      if (slot.bypass) {
        meter.inPeakL = 0;
        meter.inPeakR = 0;
        meter.outPeakL = 0;
        meter.outPeakR = 0;
        meter.grDb = 0;
        meter.active = false;
        meter.noiseRemovedDb = 0;
        meter.onsetLevel = 0;
        meter.fastEnv = 0;
        meter.slowEnv = 0;
        continue;
      }
      if (slot.kind === 'eq' && slot.eqProcessor) {
        let inPeakL = 0;
        let inPeakR = 0;
        for (let s = 0; s < left.length; s++) {
          const al = Math.abs(left[s]);
          const ar = Math.abs(right[s]);
          if (al > inPeakL) inPeakL = al;
          if (ar > inPeakR) inPeakR = ar;
        }
        slot.eqProcessor.processStereo(left, right);
        let peakL = 0;
        let peakR = 0;
        for (let s = 0; s < left.length; s++) {
          const al = Math.abs(left[s]);
          const ar = Math.abs(right[s]);
          if (al > peakL) peakL = al;
          if (ar > peakR) peakR = ar;
        }
        meter.inPeakL = inPeakL;
        meter.inPeakR = inPeakR;
        meter.outPeakL = peakL;
        meter.outPeakR = peakR;
        meter.active = peakL > 0.001 || peakR > 0.001;
      } else if (slot.processor) {
        slot.processor.processStereo(left, right, sr, meter);
      }
    }
  }

  getMetersSnapshot(): Record<string, NodeMeterState> {
    const out: Record<string, NodeMeterState> = {};
    for (const key of Object.keys(this.meters)) {
      out[key] = { ...this.meters[key] };
    }
    return out;
  }
}
