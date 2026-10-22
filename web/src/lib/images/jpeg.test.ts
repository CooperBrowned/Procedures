import { describe, expect, it } from 'vitest';
import { metadataSegments, parseJpeg, patchExifDimensions, readMetadata, withMetadata } from './jpeg';

/** Build a big-endian EXIF APP1 with IFD0 {Make, Orientation, ExifIFD, GPS}, ExifIFD {DateTimeOriginal, PixelX/YDimension}, GPS IFD. */
function exifSegment(): Uint8Array {
  const tiff: number[] = [];
  const u16 = (v: number) => tiff.push((v >> 8) & 255, v & 255);
  const u32 = (v: number) => tiff.push((v >>> 24) & 255, (v >>> 16) & 255, (v >>> 8) & 255, v & 255);
  const entry = (tag: number, type: number, count: number, value: number, short = false) => {
    u16(tag);
    u16(type);
    u32(count);
    if (short) {
      u16(value);
      u16(0);
    } else u32(value);
  };
  // Layout: header(8) | IFD0 @8 (4 entries: 2+48+4=54) → 62 | ExifIFD @62 (3 entries: 2+36+4=42) → 104 | GPS @104 (4 entries: 54) → 158 | data @158
  const make = 158; // "Cam\0"
  const date = 166; // 20 bytes
  const lat = 186; // 3 rationals = 24
  const lon = 210;
  tiff.push(0x4d, 0x4d);
  u16(42);
  u32(8);
  u16(4);
  entry(0x010f, 2, 8, make);
  entry(0x0112, 3, 1, 6, true);
  entry(0x8769, 4, 1, 62);
  entry(0x8825, 4, 1, 104);
  u32(0);
  u16(3);
  entry(0x9003, 2, 20, date);
  entry(0xa002, 4, 1, 4000);
  entry(0xa003, 4, 1, 3000);
  u32(0);
  u16(4);
  entry(1, 2, 2, 0x4e000000); // 'N'
  entry(2, 5, 3, lat);
  entry(3, 2, 2, 0x57000000); // 'W'
  entry(4, 5, 3, lon);
  u32(0);
  for (const c of 'TestCam\0') tiff.push(c.charCodeAt(0));
  for (const c of '2026:10:22 10:00:00\0') tiff.push(c.charCodeAt(0));
  for (const [n, d] of [[38, 1], [59, 1], [0, 1], [76, 1], [56, 1], [24, 1]] as const) {
    u32(n);
    u32(d);
  }
  const body = [...'Exif\0\0'].map((c) => c.charCodeAt(0)).concat(tiff);
  const len = body.length + 2;
  return new Uint8Array([0xff, 0xe1, len >> 8, len & 255, ...body]);
}

/** Minimal JPEG header: SOI, APP0, SOF0 (w×h), SOS + 2 bytes of "data", EOI. */
function jpeg(w: number, h: number, extra: Uint8Array[] = []): Uint8Array {
  const app0 = [0xff, 0xe0, 0, 16, 0x4a, 0x46, 0x49, 0x46, 0, 1, 1, 0, 0, 1, 0, 1, 0, 0];
  const sof = [0xff, 0xc0, 0, 11, 8, h >> 8, h & 255, w >> 8, w & 255, 1, 1, 0x11, 0];
  const sos = [0xff, 0xda, 0, 8, 1, 1, 0, 0, 0x3f, 0, 0x12, 0x34, 0xff, 0xd9];
  const parts = [[0xff, 0xd8], app0, ...extra.map((e) => [...e]), sof, sos];
  return new Uint8Array(parts.flat());
}

describe('JPEG metadata (IMG-05)', () => {
  it('reads dimensions and the metadata summary', () => {
    const info = parseJpeg(jpeg(4000, 3000, [exifSegment()]));
    expect([info.width, info.height]).toEqual([4000, 3000]);
    const m = readMetadata(info);
    expect(m).toMatchObject({ make: 'TestCam', orientation: 6, taken: '2026:10:22 10:00:00' });
    expect(m.gps!.lat).toBeCloseTo(38.9833, 3);
    expect(m.gps!.lon).toBeCloseTo(-76.94, 2);
  });

  it('copies metadata verbatim except pixel dimensions, and drops the encoder’s JFIF header', () => {
    const original = parseJpeg(jpeg(4000, 3000, [exifSegment()]));
    const segs = metadataSegments(original).map((s) => (s.marker === 0xe1 ? patchExifDimensions(s, 3072, 2304) : s));
    const out = parseJpeg(withMetadata(jpeg(3072, 2304), segs));
    expect(out.segments.some((s) => s.marker === 0xe0)).toBe(false);
    const before = metadataSegments(original)[0]!.bytes;
    const after = metadataSegments(out)[0]!.bytes;
    expect(after.length).toBe(before.length);
    const diffs = [...before].map((b, i) => (b === after[i] ? -1 : i)).filter((i) => i >= 0);
    // Only bytes inside the two PixelX/YDimension values changed.
    expect(diffs.length).toBeGreaterThan(0);
    expect(diffs.length).toBeLessThanOrEqual(4);
    expect(readMetadata(out)).toEqual(readMetadata(original));
  });

  it('rejects non-JPEG input', () => {
    expect(() => parseJpeg(new Uint8Array([1, 2, 3, 4]))).toThrow();
  });
});
