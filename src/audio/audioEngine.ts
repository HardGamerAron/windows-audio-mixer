/**
 * Real-time Web Audio routing engine:
 * input -> unified 7-node FX/EQ chain -> input fader -> (output bus mix) -> output EQ -> output gain -> device
 */
import { clamp, SAMPLE_RATE, toLinear } from './dsp';
import { EqConfig, EqProcessor } from './eq';
import { FxChain, FxNode } from './fx';
import { NodeMeterState } from './plugins';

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

export const BLOCK_SIZE = 512;
export const TEST_SIGNAL_ID = '__test_signal__';
export const VIRTUAL_OUTPUT_ID = '__virtual__';
export const DEFAULT_INPUT_ID = 'default';
export const DEFAULT_OUTPUT_ID = 'default';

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

function measurePeak(left: Float32Array, right: Float32Array): number {
  let max = 0;
  for (let i = 0; i < left.length; i++) {
    const a = Math.abs(left[i]);
    const b = Math.abs(right[i]);
    if (a > max) max = a;
    if (b > max) max = b;
  }
  return max;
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

type SinkAudioElement = Omit<HTMLAudioElement, 'setSinkId'> & {
  setSinkId?: (sinkId: string) => Promise<void>;
};

interface InputPipeline {
  stream: MediaStream | null;
  oscillatorNodes: AudioNode[];
  source: AudioNode;
  processor: ScriptProcessorNode;
  fxChain: FxChain;
  routeId: string;
  outputId: string;
  silentSink: GainNode | null;
}

interface OutputPipeline {
  busId: string;
  sumGain: GainNode;
  processor: ScriptProcessorNode;
  masterGain: GainNode;
  silentSink: GainNode | null;
  eq: EqProcessor;
  destStream: MediaStreamAudioDestinationNode | null;
  audioEl: SinkAudioElement | null;
}

export class AudioEngine {
  private ctx: AudioContext | null = null;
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

  constructor(setupRef: { current: MixerSetup }, onStatus: (status: EngineStatus) => void) {
    this.setupRef = setupRef;
    this.onStatus = onStatus;
  }

  setSessionControls(masterVol: number, masterMute: boolean, micVol: number, micMute: boolean): void {
    this.masterScalar = masterVol;
    this.masterMute = masterMute;
    this.micScalar = micVol;
    this.micMute = micMute;
  }

  private scheduleMeterLoop(myRunId: number): void {
    const tick = (now: number) => {
      if (this.runId !== myRunId || !this.ctx) return;

      // Throttle UI meter updates to ~30 fps and pause while tab is backgrounded
      if (!document.hidden && now - this.lastMeterEmit >= 32) {
        this.lastMeterEmit = now;
        const nodeMeters: Record<string, Record<string, NodeMeterState>> = {};
        for (let i = 0; i < this.inputPipelines.length; i++) {
          const pipe = this.inputPipelines[i];
          nodeMeters[pipe.routeId] = pipe.fxChain.getMetersSnapshot();
        }
        const ctxWithLat = this.ctx as AudioContext & { outputLatency?: number };
        const sr = ctxWithLat.sampleRate ?? SAMPLE_RATE;
        this.onStatus({
          inputs: { ...this.inputPeaks },
          outputs: { ...this.outputPeaks },
          nodeMeters,
          sampleRate: sr,
          blockSize: BLOCK_SIZE,
          blockLatencyMs: (BLOCK_SIZE / sr) * 1000,
          baseLatencyMs: (ctxWithLat.baseLatency ?? 0) * 1000,
          outputLatencyMs: (ctxWithLat.outputLatency ?? 0) * 1000,
          error: this.error,
        });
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

    const AudioCtx =
      window.AudioContext ||
      (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
    if (!AudioCtx) {
      throw new Error('Web Audio API is not supported in this browser.');
    }

    const ctx = new AudioCtx({ sampleRate: SAMPLE_RATE, latencyHint: 'interactive' });
    this.ctx = ctx;

    if (ctx.state === 'suspended') {
      await ctx.resume();
    }
    if (this.runId !== myRunId) {
      void ctx.close();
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

        const eq = new EqProcessor();
        const processor = ctx.createScriptProcessor(BLOCK_SIZE, 2, 2);
        const masterGain = ctx.createGain();
        masterGain.gain.value = 1;

        processor.onaudioprocess = (ev) => {
          const inL = ev.inputBuffer.getChannelData(0);
          const inR = ev.inputBuffer.numberOfChannels > 1 ? ev.inputBuffer.getChannelData(1) : inL;
          const outL = ev.outputBuffer.getChannelData(0);
          const outR = ev.outputBuffer.getChannelData(1);

          const bus = this.setupRef.current.buses[busId];
          if (bus?.mute) {
            outL.fill(0);
            outR.fill(0);
            this.outputPeaks[busId] = 0;
            return;
          }

          outL.set(inL);
          outR.set(inR);

          const busGain = bus ? gainFromDb(bus.gainDb) : 1;
          if (bus) {
            eq.update(bus.eq, sr);
          }
          eq.processStereo(outL, outR);

          const mGain = this.masterMute ? 0 : this.masterScalar;
          const totalGain = busGain * mGain;
          for (let i = 0; i < outL.length; i++) {
            outL[i] = clamp(outL[i] * totalGain, -1, 1);
            outR[i] = clamp(outR[i] * totalGain, -1, 1);
          }
          this.outputPeaks[busId] = measurePeak(outL, outR);
        };

        sumGain.connect(processor);
        processor.connect(masterGain);

        let destStream: MediaStreamAudioDestinationNode | null = null;
        let audioEl: SinkAudioElement | null = null;
        let silentSink: GainNode | null = null;
        const sinkDeviceId = this.setupRef.current.buses[busId]?.deviceId ?? busId;

        if (sinkDeviceId === VIRTUAL_OUTPUT_ID) {
          // Keep virtual bus ScriptProcessor graph alive for EQ/metering with zero speaker bleed
          silentSink = ctx.createGain();
          silentSink.gain.value = 0;
          masterGain.connect(silentSink);
          silentSink.connect(ctx.destination);
        } else if (sinkDeviceId !== DEFAULT_OUTPUT_ID && typeof HTMLAudioElement !== 'undefined') {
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
              // Disconnect failed sink destination cleanly before falling back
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
        } else {
          masterGain.connect(ctx.destination);
        }

        const outPipe: OutputPipeline = {
          busId,
          sumGain,
          processor,
          masterGain,
          silentSink,
          eq,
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
          // Synthesized voice-range test signal with syllable-like amplitude modulation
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
          lfoGain.gain.value = 0.09;
          const amp = ctx.createGain();
          amp.gain.value = 0.11;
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
            ...(route.inputId !== DEFAULT_INPUT_ID ? { deviceId: { exact: route.inputId } } : {}),
          };
          stream = await navigator.mediaDevices.getUserMedia({ audio: audioConstraints, video: false });
          if (this.runId !== myRunId) {
            for (const track of stream.getTracks()) {
              track.stop();
            }
            return;
          }
          source = ctx.createMediaStreamSource(stream);
        }

        const fxChain = new FxChain();
        const processor = ctx.createScriptProcessor(BLOCK_SIZE, 2, 2);

        processor.onaudioprocess = (ev) => {
          const inL = ev.inputBuffer.getChannelData(0);
          const inR = ev.inputBuffer.numberOfChannels > 1 ? ev.inputBuffer.getChannelData(1) : inL;
          const outL = ev.outputBuffer.getChannelData(0);
          const outR = ev.outputBuffer.getChannelData(1);

          const currentRoutes = this.setupRef.current.routes;
          const liveRoute = currentRoutes.find((r) => r.id === routeId);
          if (!liveRoute || liveRoute.mute || this.micMute) {
            outL.fill(0);
            outR.fill(0);
            this.inputPeaks[routeId] = 0;
            fxChain.resetMeters();
            return;
          }

          outL.set(inL);
          outR.set(inR);

          if (liveRoute.useFx) {
            fxChain.update(liveRoute.fxNodes, sr);
            fxChain.processStereo(outL, outR, sr);
          } else {
            fxChain.resetMeters();
          }

          const g = gainFromDb(liveRoute.gainDb) * this.micScalar;
          if (g !== 1) {
            for (let i = 0; i < outL.length; i++) {
              outL[i] *= g;
              outR[i] *= g;
            }
          }
          this.inputPeaks[routeId] = measurePeak(outL, outR);
        };

        source.connect(processor);
        let routeSilentSink: GainNode | null = null;
        if (outPipe) {
          processor.connect(outPipe.sumGain);
        } else {
          // Keep unassigned route meters/FX active silently without output routing
          routeSilentSink = ctx.createGain();
          routeSilentSink.gain.value = 0;
          processor.connect(routeSilentSink);
          routeSilentSink.connect(ctx.destination);
        }

        this.inputPipelines.push({
          stream,
          oscillatorNodes: oscNodes,
          source,
          processor,
          fxChain,
          routeId,
          outputId: route.outputId,
          silentSink: routeSilentSink,
        });
      }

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
        pipe.processor.disconnect();
        pipe.processor.onaudioprocess = null;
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
        for (const track of pipe.stream.getTracks()) {
          track.stop();
        }
      }
    }
    this.inputPipelines = [];

    for (const out of this.outputPipelines) {
      try {
        out.sumGain.disconnect();
        out.processor.disconnect();
        out.processor.onaudioprocess = null;
        out.masterGain.disconnect();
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
      void this.ctx.close();
      this.ctx = null;
    }

    this.inputPeaks = {};
    this.outputPeaks = {};
  }
}
