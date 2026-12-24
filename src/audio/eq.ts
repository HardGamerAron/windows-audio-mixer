/**
 * Multi-band stereo parametric EQ with O(1) steady-state update and zero audio-thread allocations.
 */
import { Biquad } from './dsp';

export enum EqKind {
  Peak = 0,
  LowShelf = 1,
  HighShelf = 2,
  LowPass = 3,
  HighPass = 4,
  Notch = 5,
}

export const EQ_KINDS: EqKind[] = [
  EqKind.Peak,
  EqKind.LowShelf,
  EqKind.HighShelf,
  EqKind.LowPass,
  EqKind.HighPass,
  EqKind.Notch,
];

export const EQ_KIND_NAMES: Record<EqKind, string> = {
  [EqKind.Peak]: 'PEAK',
  [EqKind.LowShelf]: 'LOW SHELF',
  [EqKind.HighShelf]: 'HIGH SHELF',
  [EqKind.LowPass]: 'LOW PASS',
  [EqKind.HighPass]: 'HIGH PASS',
  [EqKind.Notch]: 'NOTCH',
};

export interface EqBand {
  kind: EqKind;
  freq: number;
  gain: number;
  q: number;
}

export interface EqConfig {
  bypass: boolean;
  bands: EqBand[];
}

export function createBandFilter(band: EqBand, sr: number): Biquad {
  switch (band.kind) {
    case EqKind.Peak:
      return Biquad.peaking(band.freq, band.gain, band.q, sr);
    case EqKind.LowShelf:
      return Biquad.lowShelf(band.freq, band.gain, band.q, sr);
    case EqKind.HighShelf:
      return Biquad.highShelf(band.freq, band.gain, band.q, sr);
    case EqKind.LowPass:
      return Biquad.lowPass(band.freq, band.q, sr);
    case EqKind.HighPass:
      return Biquad.highPass(band.freq, band.q, sr);
    case EqKind.Notch:
      return Biquad.notch(band.freq, band.q, sr);
  }
}

export function defaultEq(): EqConfig {
  const band = (kind: EqKind, freq: number): EqBand => ({
    kind,
    freq,
    gain: 0,
    q: 0.7,
  });
  return {
    bypass: false,
    bands: [
      band(EqKind.LowShelf, 80),
      band(EqKind.Peak, 250),
      band(EqKind.Peak, 1000),
      band(EqKind.Peak, 4000),
      band(EqKind.HighShelf, 10000),
    ],
  };
}

export function cloneEq(eq: EqConfig): EqConfig {
  return {
    bypass: eq.bypass,
    bands: eq.bands.map((b) => ({ ...b })),
  };
}

function eqEquals(a: EqConfig | null, b: EqConfig): boolean {
  if (!a || a.bypass !== b.bypass || a.bands.length !== b.bands.length) {
    return false;
  }
  for (let i = 0; i < a.bands.length; i++) {
    const ba = a.bands[i];
    const bb = b.bands[i];
    if (
      ba.kind !== bb.kind ||
      ba.freq !== bb.freq ||
      ba.gain !== bb.gain ||
      ba.q !== bb.q
    ) {
      return false;
    }
  }
  return true;
}

export class EqProcessor {
  private lastEqRef: EqConfig | null = null;
  private lastSr = 0;
  private current: EqConfig | null = null;
  private filters: Array<[Biquad, Biquad]> = [];

  /** Recomputes coefficients only when changed, updating filters in-place without resetting state. */
  update(eq: EqConfig, sr: number): void {
    if (eq === this.lastEqRef && sr === this.lastSr) return;
    this.lastEqRef = eq;
    this.lastSr = sr;

    if (eqEquals(this.current, eq)) return;
    const count = eq.bypass ? 0 : eq.bands.length;
    if (this.filters.length > count) {
      this.filters.length = count;
    }
    for (let i = 0; i < count; i++) {
      const next = createBandFilter(eq.bands[i], sr);
      if (i < this.filters.length) {
        const pair = this.filters[i];
        pair[0].copyCoefficientsFrom(next);
        pair[1].copyCoefficientsFrom(next);
      } else {
        this.filters.push([next.clone(), next.clone()]);
      }
    }
    this.current = cloneEq(eq);
  }

  processStereo(left: Float32Array, right: Float32Array): void {
    const len = left.length;
    const filterCount = this.filters.length;
    for (let f = 0; f < filterCount; f++) {
      const fl = this.filters[f][0];
      const fr = this.filters[f][1];
      for (let i = 0; i < len; i++) {
        left[i] = fl.process(left[i]);
        right[i] = fr.process(right[i]);
      }
    }
  }
}
