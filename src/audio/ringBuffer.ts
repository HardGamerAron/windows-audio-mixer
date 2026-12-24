/**
 * Fixed-capacity ring buffer ported from src/core.rs.
 */
export class RingBuffer {
  private data: Float32Array;
  private readIdx = 0;
  private length = 0;

  constructor(capacity: number) {
    this.data = new Float32Array(Math.max(capacity, 1));
  }

  get capacity(): number {
    return this.data.length;
  }

  get available(): number {
    return this.length;
  }

  get free(): number {
    return this.data.length - this.length;
  }

  writeNonBlocking(samples: Float32Array): number {
    const n = Math.min(samples.length, this.free);
    const cap = this.data.length;
    for (let i = 0; i < n; i++) {
      this.data[(this.readIdx + this.length + i) % cap] = samples[i];
    }
    this.length += n;
    return n;
  }

  readNonBlocking(maxOut: number): Float32Array {
    const n = Math.min(maxOut, this.length);
    const out = new Float32Array(n);
    const cap = this.data.length;
    for (let i = 0; i < n; i++) {
      out[i] = this.data[(this.readIdx + i) % cap];
    }
    this.readIdx = (this.readIdx + n) % cap;
    this.length -= n;
    return out;
  }
}
