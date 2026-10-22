// IDs and clocks shared by the editor and runs. Mirrors procedures-core (ids.rs, hlc.rs).

/** OFF-04: UUIDv7 — 48-bit Unix ms timestamp, version 7, RFC 4122 variant, random rest. */
export function uuidv7(now = Date.now()): string {
  const b = new Uint8Array(16);
  crypto.getRandomValues(b);
  let ms = now;
  for (let i = 5; i >= 0; i--) {
    b[i] = ms % 256;
    ms = Math.floor(ms / 256);
  }
  b[6] = (b[6]! & 0x0f) | 0x70;
  b[8] = (b[8]! & 0x3f) | 0x80;
  const h = Array.from(b, (x) => x.toString(16).padStart(2, '0')).join('');
  return `${h.slice(0, 8)}-${h.slice(8, 12)}-${h.slice(12, 16)}-${h.slice(16, 20)}-${h.slice(20)}`;
}

export interface Hlc {
  ms: number;
  c: number;
}

export const compareHlc = (a: Hlc, b: Hlc) => a.ms - b.ms || a.c - b.c;

/** Hybrid Logical Clock (SYNC-04/05). Persist `last` so it stays monotonic across launches. */
export class HlcClock {
  constructor(public last: Hlc = { ms: 0, c: 0 }) {}

  tick(wall = Date.now()): Hlc {
    this.last = wall > this.last.ms ? { ms: wall, c: 0 } : { ms: this.last.ms, c: this.last.c + 1 };
    return this.last;
  }

  observe(remote: Hlc, wall = Date.now()): Hlc {
    const ms = Math.max(wall, this.last.ms, remote.ms);
    let c = 0;
    if (ms === this.last.ms && ms === remote.ms) c = Math.max(this.last.c, remote.c) + 1;
    else if (ms === this.last.ms) c = this.last.c + 1;
    else if (ms === remote.ms) c = remote.c + 1;
    this.last = { ms, c };
    return this.last;
  }
}

/** The IANA timezone of this device (SYNC-04). */
export const deviceTimezone = () => Intl.DateTimeFormat().resolvedOptions().timeZone || 'UTC';
