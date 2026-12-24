/**
 * Shared DSP helpers: dB conversion, time constants, NaN sanitization, and RBJ biquad filter.
 */

export const SAMPLE_RATE = 48_000;

export function toLinear(db: number): number {
  return Math.pow(10, db / 20);
}

export function toDb(linear: number): number {
  return 20 * Math.log10(Math.max(linear, 1e-9));
}

export function clamp(value: number, min: number, max: number): number {
  return Math.min(Math.max(value, min), max);
}

/** Fast finite sample guard to prevent NaN/Infinity from latching in IIR filters. */
export function sanitizeSample(x: number): number {
  return x > -1e6 && x < 1e6 ? x : 0;
}

/** One-pole filter coefficient for the given time constant in milliseconds. */
export function timeCoef(ms: number, sr: number = SAMPLE_RATE): number {
  return Math.exp(-1 / (Math.max(ms, 0.01) * 0.001 * sr));
}

/** Transposed Direct Form II Biquad filter (RBJ cookbook). */
export class Biquad {
  b0 = 1;
  b1 = 0;
  b2 = 0;
  a1 = 0;
  a2 = 0;
  z1 = 0;
  z2 = 0;

  static fromRaw(
    b0: number,
    b1: number,
    b2: number,
    a0: number,
    a1: number,
    a2: number,
  ): Biquad {
    const f = new Biquad();
    const invA0 = Math.abs(a0) > 1e-12 ? 1 / a0 : 1;
    f.b0 = b0 * invA0;
    f.b1 = b1 * invA0;
    f.b2 = b2 * invA0;
    f.a1 = a1 * invA0;
    f.a2 = a2 * invA0;
    return f;
  }

  private static angle(freq: number, q: number, sr: number): [number, number] {
    const w = (2 * Math.PI * clamp(freq, 10, sr * 0.49)) / sr;
    return [Math.cos(w), Math.sin(w) / (2 * Math.max(q, 0.05))];
  }

  static peaking(freq: number, gainDb: number, q: number, sr: number): Biquad {
    const a = Math.pow(10, gainDb / 40);
    const w = (2 * Math.PI * clamp(freq, 10, sr * 0.49)) / sr;
    const s = Math.sin(w);
    const c = Math.cos(w);
    const alpha = s / (2 * Math.max(q, 0.05));
    return Biquad.fromRaw(
      1 + alpha * a,
      -2 * c,
      1 - alpha * a,
      1 + alpha / a,
      -2 * c,
      1 - alpha / a,
    );
  }

  static bandpass(freq: number, q: number, sr: number): Biquad {
    const w = (2 * Math.PI * clamp(freq, 10, sr * 0.49)) / sr;
    const s = Math.sin(w);
    const c = Math.cos(w);
    const alpha = s / (2 * Math.max(q, 0.05));
    return Biquad.fromRaw(alpha, 0, -alpha, 1 + alpha, -2 * c, 1 - alpha);
  }

  private static shelf(
    freq: number,
    gainDb: number,
    q: number,
    sr: number,
    s: number,
  ): Biquad {
    const a = Math.pow(10, gainDb / 40);
    const w = (2 * Math.PI * clamp(freq, 10, sr * 0.49)) / sr;
    const sin = Math.sin(w);
    const c = Math.cos(w);
    const k = (Math.sqrt(a) * sin) / Math.max(q, 0.05);
    const p = a + 1;
    const m = a - 1;
    return Biquad.fromRaw(
      a * (p - s * m * c + k),
      s * 2 * a * (m - s * p * c),
      a * (p - s * m * c - k),
      p + s * m * c + k,
      -s * 2 * (m + s * p * c),
      p + s * m * c - k,
    );
  }

  static lowShelf(freq: number, gainDb: number, q: number, sr: number): Biquad {
    return Biquad.shelf(freq, gainDb, q, sr, 1);
  }

  static highShelf(freq: number, gainDb: number, q: number, sr: number): Biquad {
    return Biquad.shelf(freq, gainDb, q, sr, -1);
  }

  static lowPass(freq: number, q: number, sr: number): Biquad {
    const [c, alpha] = Biquad.angle(freq, q, sr);
    return Biquad.fromRaw(
      (1 - c) / 2,
      1 - c,
      (1 - c) / 2,
      1 + alpha,
      -2 * c,
      1 - alpha,
    );
  }

  static highPass(freq: number, q: number, sr: number): Biquad {
    const [c, alpha] = Biquad.angle(freq, q, sr);
    return Biquad.fromRaw(
      (1 + c) / 2,
      -(1 + c),
      (1 + c) / 2,
      1 + alpha,
      -2 * c,
      1 - alpha,
    );
  }

  static notch(freq: number, q: number, sr: number): Biquad {
    const [c, alpha] = Biquad.angle(freq, q, sr);
    return Biquad.fromRaw(1, -2 * c, 1, 1 + alpha, -2 * c, 1 - alpha);
  }

  /** Magnitude response in dB at a given frequency (used to draw the EQ curve). */
  responseDb(freq: number, sr: number): number {
    const w = (2 * Math.PI * freq) / sr;
    const s1 = Math.sin(w);
    const c1 = Math.cos(w);
    const s2 = Math.sin(2 * w);
    const c2 = Math.cos(2 * w);
    const power = (a0: number, a1: number, a2: number) =>
      Math.pow(a0 + a1 * c1 + a2 * c2, 2) + Math.pow(a1 * s1 + a2 * s2, 2);
    const denom = power(1, this.a1, this.a2);
    const ratio = denom > 1e-18 ? power(this.b0, this.b1, this.b2) / denom : 1;
    return 10 * Math.log10(Math.max(ratio, 1e-12));
  }

  /** Copy filter coefficients from another instance in place, keeping z1/z2 delay state intact. */
  copyCoefficientsFrom(src: Biquad): this {
    this.b0 = src.b0;
    this.b1 = src.b1;
    this.b2 = src.b2;
    this.a1 = src.a1;
    this.a2 = src.a2;
    return this;
  }

  /** Copy filter delay state from an older instance to avoid clicks on parameter updates. */
  withStateOf(old: Biquad): Biquad {
    this.z1 = old.z1;
    this.z2 = old.z2;
    return this;
  }

  reset(): void {
    this.z1 = 0;
    this.z2 = 0;
  }

  clone(): Biquad {
    const f = new Biquad();
    f.b0 = this.b0;
    f.b1 = this.b1;
    f.b2 = this.b2;
    f.a1 = this.a1;
    f.a2 = this.a2;
    f.z1 = this.z1;
    f.z2 = this.z2;
    return f;
  }

  process(x: number): number {
    const sx = x > -1e6 && x < 1e6 ? x : 0;
    const y = this.b0 * sx + this.z1;
    const nz1 = this.b1 * sx - this.a1 * y + this.z2;
    const nz2 = this.b2 * sx - this.a2 * y;
    // Flush NaN/denormal explosions safely
    if (!(y > -1e6 && y < 1e6)) {
      this.z1 = 0;
      this.z2 = 0;
      return 0;
    }
    this.z1 = Math.abs(nz1) > 1e-24 ? nz1 : 0;
    this.z2 = Math.abs(nz2) > 1e-24 ? nz2 : 0;
    return y;
  }
}
