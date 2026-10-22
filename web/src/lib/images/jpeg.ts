// JPEG/EXIF byte handling for IMG-05: copy every metadata block from an original photo into its
// compressed copy, patch only the pixel-dimension fields, and read a short summary (IMG-05a).

export interface Segment {
  marker: number;
  /** Whole segment including the 0xFF marker and length bytes. */
  bytes: Uint8Array;
}

export interface JpegInfo {
  segments: Segment[];
  /** Offset where entropy-coded data handling starts (the SOS segment). */
  sosOffset: number;
  width: number;
  height: number;
}

const SOI = 0xd8;
const SOS = 0xda;
const isSOF = (m: number) => m >= 0xc0 && m <= 0xcf && m !== 0xc4 && m !== 0xc8 && m !== 0xcc;

export const isJpeg = (b: Uint8Array) => b.length > 3 && b[0] === 0xff && b[1] === SOI;

/** Parse the header segments of a JPEG up to the start of scan. Throws on malformed input. */
export function parseJpeg(b: Uint8Array): JpegInfo {
  if (!isJpeg(b)) throw new Error('not a JPEG');
  const segments: Segment[] = [];
  let i = 2;
  let width = 0;
  let height = 0;
  while (i + 4 <= b.length) {
    if (b[i] !== 0xff) throw new Error(`bad marker at ${i}`);
    const marker = b[i + 1]!;
    if (marker === 0xff) {
      i++;
      continue;
    }
    if (marker === SOS) return { segments, sosOffset: i, width, height };
    const len = (b[i + 2]! << 8) | b[i + 3]!;
    if (len < 2 || i + 2 + len > b.length) throw new Error('truncated segment');
    const seg = b.subarray(i, i + 2 + len);
    if (isSOF(marker)) {
      height = (seg[5]! << 8) | seg[6]!;
      width = (seg[7]! << 8) | seg[8]!;
    }
    segments.push({ marker, bytes: seg });
    i += 2 + len;
  }
  throw new Error('no start of scan');
}

const startsWith = (seg: Uint8Array, text: string) => {
  for (let k = 0; k < text.length; k++) if (seg[4 + k] !== text.charCodeAt(k)) return false;
  return true;
};

const isExif = (s: Segment) => s.marker === 0xe1 && startsWith(s.bytes, 'Exif\0\0');

/** IMG-05: the blocks we carry over: EXIF (incl. GPS, maker notes), XMP, ICC profile, IPTC. */
export function metadataSegments(info: JpegInfo): Segment[] {
  return info.segments.filter(
    (s) =>
      isExif(s) ||
      (s.marker === 0xe1 && startsWith(s.bytes, 'http://ns.adobe.com/')) ||
      (s.marker === 0xe2 && startsWith(s.bytes, 'ICC_PROFILE')) ||
      (s.marker === 0xed && startsWith(s.bytes, 'Photoshop 3.0')),
  );
}

// ---- TIFF/EXIF reading and patching ---------------------------------------------------------

class Tiff {
  readonly le: boolean;
  constructor(
    readonly view: DataView,
    readonly base: number,
  ) {
    const order = view.getUint16(base);
    if (order !== 0x4949 && order !== 0x4d4d) throw new Error('bad TIFF header');
    this.le = order === 0x4949;
  }
  u16 = (o: number) => this.view.getUint16(this.base + o, this.le);
  u32 = (o: number) => this.view.getUint32(this.base + o, this.le);
  i32 = (o: number) => this.view.getInt32(this.base + o, this.le);
  setU16 = (o: number, v: number) => this.view.setUint16(this.base + o, v, this.le);
  setU32 = (o: number, v: number) => this.view.setUint32(this.base + o, v, this.le);

  /** Entries of the IFD at `offset`: [tag, type, count, valueOffsetPosition]. */
  *entries(offset: number): Generator<[number, number, number, number]> {
    if (offset + 2 > this.view.byteLength - this.base) return;
    const n = this.u16(offset);
    for (let k = 0; k < n && k < 512; k++) {
      const e = offset + 2 + k * 12;
      if (e + 12 > this.view.byteLength - this.base) return;
      yield [this.u16(e), this.u16(e + 2), this.u32(e + 4), e + 8];
    }
  }
}

function exifTiff(seg: Segment): Tiff {
  const view = new DataView(seg.bytes.buffer, seg.bytes.byteOffset, seg.bytes.byteLength);
  return new Tiff(view, 10); // 2 marker + 2 length + "Exif\0\0"
}

/** IMG-05: rewrite only the pixel-dimension tags in a copy of the EXIF segment. */
export function patchExifDimensions(seg: Segment, width: number, height: number): Segment {
  const bytes = seg.bytes.slice();
  const copy = { marker: seg.marker, bytes };
  const t = exifTiff(copy);
  const write = (type: number, pos: number, v: number) => (type === 3 ? t.setU16(pos, v) : type === 4 ? t.setU32(pos, v) : undefined);
  const ifd0 = t.u32(4);
  let exifIfd = 0;
  for (const [tag, type, , pos] of t.entries(ifd0)) {
    if (tag === 0x8769) exifIfd = t.u32(pos);
    if (tag === 0x0100) write(type, pos, width);
    if (tag === 0x0101) write(type, pos, height);
  }
  if (exifIfd) {
    for (const [tag, type, , pos] of t.entries(exifIfd)) {
      if (tag === 0xa002) write(type, pos, width);
      if (tag === 0xa003) write(type, pos, height);
    }
  }
  return copy;
}

export interface PhotoMetadata {
  make?: string;
  model?: string;
  lens?: string;
  orientation?: number;
  taken?: string;
  offset?: string;
  gps?: { lat: number; lon: number; altitude?: number };
}

function ascii(t: Tiff, type: number, count: number, pos: number): string {
  if (type !== 2) return '';
  const off = count > 4 ? t.u32(pos) : pos;
  let s = '';
  for (let k = 0; k < count - 1 && k < 256; k++) {
    const c = t.view.getUint8(t.base + off + k);
    if (c === 0) break;
    s += String.fromCharCode(c);
  }
  return s.trim();
}

function rationals(t: Tiff, type: number, count: number, pos: number): number[] {
  if (type !== 5 && type !== 10) return [];
  const off = t.u32(pos);
  const out: number[] = [];
  for (let k = 0; k < count && k < 8; k++) {
    const num = type === 5 ? t.u32(off + k * 8) : t.i32(off + k * 8);
    const den = type === 5 ? t.u32(off + k * 8 + 4) : t.i32(off + k * 8 + 4);
    out.push(den ? num / den : 0);
  }
  return out;
}

/** IMG-05a: the human-readable parts of EXIF (capture time, camera, location). */
export function readMetadata(info: JpegInfo): PhotoMetadata {
  const seg = info.segments.find(isExif);
  if (!seg) return {};
  const out: PhotoMetadata = {};
  try {
    const t = exifTiff(seg);
    let exifIfd = 0;
    let gpsIfd = 0;
    for (const [tag, type, count, pos] of t.entries(t.u32(4))) {
      if (tag === 0x010f) out.make = ascii(t, type, count, pos);
      if (tag === 0x0110) out.model = ascii(t, type, count, pos);
      if (tag === 0x0112) out.orientation = t.u16(pos);
      if (tag === 0x8769) exifIfd = t.u32(pos);
      if (tag === 0x8825) gpsIfd = t.u32(pos);
    }
    for (const [tag, type, count, pos] of exifIfd ? t.entries(exifIfd) : []) {
      if (tag === 0x9003) out.taken = ascii(t, type, count, pos);
      if (tag === 0x9011) out.offset = ascii(t, type, count, pos);
      if (tag === 0xa434) out.lens = ascii(t, type, count, pos);
    }
    let latRef = 'N';
    let lonRef = 'E';
    let lat: number[] = [];
    let lon: number[] = [];
    let alt: number | undefined;
    let altRef = 0;
    for (const [tag, type, count, pos] of gpsIfd ? t.entries(gpsIfd) : []) {
      if (tag === 1) latRef = String.fromCharCode(t.view.getUint8(t.base + pos));
      if (tag === 2) lat = rationals(t, type, count, pos);
      if (tag === 3) lonRef = String.fromCharCode(t.view.getUint8(t.base + pos));
      if (tag === 4) lon = rationals(t, type, count, pos);
      if (tag === 5) altRef = t.view.getUint8(t.base + pos);
      if (tag === 6) alt = rationals(t, type, count, pos)[0];
    }
    const dms = (v: number[]) => (v[0] ?? 0) + (v[1] ?? 0) / 60 + (v[2] ?? 0) / 3600;
    if (lat.length && lon.length) {
      out.gps = { lat: dms(lat) * (latRef === 'S' ? -1 : 1), lon: dms(lon) * (lonRef === 'W' ? -1 : 1) };
      if (alt !== undefined) out.gps.altitude = altRef === 1 ? -alt : alt;
    }
  } catch {
    // Unreadable EXIF: the bytes are still copied verbatim; we just can't summarize them.
  }
  return out;
}

/** Splice `metadata` into an encoder's JPEG output, replacing its own APP0/APP1 headers. */
export function withMetadata(encoded: Uint8Array, metadata: Segment[]): Uint8Array {
  const info = parseJpeg(encoded);
  const kept = info.segments.filter((s) => s.marker !== 0xe0 && s.marker !== 0xe1 && s.marker !== 0xe2);
  const parts = [new Uint8Array([0xff, SOI]), ...metadata.map((s) => s.bytes), ...kept.map((s) => s.bytes), encoded.subarray(info.sosOffset)];
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const p of parts) {
    out.set(p, at);
    at += p.length;
  }
  return out;
}
