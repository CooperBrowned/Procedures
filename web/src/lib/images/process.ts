// IMG-01..05, IMG-10: prepare a photo in the browser (PLAT-03) — compressed JPEG with the
// original's metadata, an upright thumbnail, the untouched original when asked for, hashes.

import { isJpeg, metadataSegments, parseJpeg, patchExifDimensions, readMetadata, withMetadata, type PhotoMetadata } from './jpeg';

export const MAX_EDGE = 3072;
export const THUMB_EDGE = 400;
export const QUALITY = 0.85;
/** IMG-01: originals at or under these limits are uploaded as-is. */
export const PASS_THROUGH_BYTES = 1.5 * 1024 * 1024;
/** IMG-03 */
export const MAX_FULL_BYTES = 50 * 1024 * 1024;
const ACCEPTED = ['image/jpeg', 'image/png', 'image/webp', 'image/heic', 'image/heif', 'image/avif'];

export interface ProcessedImage {
  compressed: Blob;
  compressedSha: string;
  thumb: Blob;
  thumbSha: string;
  full: Blob | null;
  fullSha: string | null;
  width: number;
  height: number;
  metadata: PhotoMetadata;
}

export class ImageError extends Error {}

export async function sha256(blob: Blob): Promise<string> {
  const digest = await crypto.subtle.digest('SHA-256', await blob.arrayBuffer());
  return 'sha256:' + Array.from(new Uint8Array(digest), (b) => b.toString(16).padStart(2, '0')).join('');
}

function typeOf(file: File): string {
  const t = file.type.toLowerCase();
  if (t) return t;
  const ext = file.name.split('.').pop()?.toLowerCase();
  return ext === 'heic' ? 'image/heic' : ext === 'heif' ? 'image/heif' : '';
}

function canvas(w: number, h: number): OffscreenCanvas | HTMLCanvasElement {
  if (typeof OffscreenCanvas !== 'undefined') return new OffscreenCanvas(w, h);
  const c = document.createElement('canvas');
  c.width = w;
  c.height = h;
  return c;
}

async function encode(c: OffscreenCanvas | HTMLCanvasElement, quality: number): Promise<Blob> {
  if (c instanceof HTMLCanvasElement) {
    return new Promise((resolve, reject) => c.toBlob((b) => (b ? resolve(b) : reject(new ImageError('Could not encode image'))), 'image/jpeg', quality));
  }
  return c.convertToBlob({ type: 'image/jpeg', quality });
}

/**
 * Canvas transform that applies EXIF orientation `o` when drawing a W×H source (standard EXIF
 * mapping). Used both to make upright thumbnails and, with the inverse orientation, to put
 * browser-rotated pixels back into sensor orientation (IMG-05).
 */
function orient(ctx: OffscreenCanvasRenderingContext2D | CanvasRenderingContext2D, o: number, w: number, h: number) {
  switch (o) {
    case 2: ctx.transform(-1, 0, 0, 1, w, 0); break;
    case 3: ctx.transform(-1, 0, 0, -1, w, h); break;
    case 4: ctx.transform(1, 0, 0, -1, 0, h); break;
    case 5: ctx.transform(0, 1, 1, 0, 0, 0); break;
    case 6: ctx.transform(0, 1, -1, 0, h, 0); break;
    case 7: ctx.transform(0, -1, -1, 0, h, w); break;
    case 8: ctx.transform(0, -1, 1, 0, 0, w); break;
  }
}

const inverse = (o: number) => (o === 6 ? 8 : o === 8 ? 6 : o);
const swaps = (o: number) => o >= 5 && o <= 8;

/** Draw `bitmap` scaled to fit `maxEdge`, with an orientation transform. */
async function draw(bitmap: ImageBitmap, o: number, maxEdge: number, quality: number) {
  // Source size after scaling, then canvas size after the transform.
  const scale = Math.min(1, maxEdge / Math.max(bitmap.width, bitmap.height));
  const w = Math.max(1, Math.round(bitmap.width * scale));
  const h = Math.max(1, Math.round(bitmap.height * scale));
  const [cw, ch] = swaps(o) ? [h, w] : [w, h];
  const c = canvas(cw, ch);
  const ctx = c.getContext('2d') as OffscreenCanvasRenderingContext2D | CanvasRenderingContext2D | null;
  if (!ctx) throw new ImageError('Canvas is not available');
  ctx.imageSmoothingQuality = 'high';
  orient(ctx, o, w, h);
  ctx.drawImage(bitmap, 0, 0, w, h);
  return { blob: await encode(c, quality), width: cw, height: ch };
}

export async function processImage(file: File, keepFull: boolean): Promise<ProcessedImage> {
  const type = typeOf(file);
  if (!ACCEPTED.includes(type)) {
    throw new ImageError(`${file.name}: only JPEG, PNG, WebP, HEIC and AVIF photos can be added (raw camera files aren’t supported).`);
  }
  if (keepFull && file.size > MAX_FULL_BYTES) {
    throw new ImageError(`${file.name} is over 50 MB, so a full-resolution copy can’t be kept. Untick “Keep full resolution” to add a compressed copy.`);
  }
  const bytes = new Uint8Array(await file.arrayBuffer());
  const jpeg = isJpeg(bytes) ? parseJpeg(bytes) : null;
  const metadata = jpeg ? readMetadata(jpeg) : {};
  const orientation = metadata.orientation && metadata.orientation >= 1 && metadata.orientation <= 8 ? metadata.orientation : 1;

  let bitmap: ImageBitmap;
  try {
    // Browsers apply EXIF orientation here, so the bitmap is upright.
    bitmap = await createImageBitmap(file);
  } catch {
    throw new ImageError(
      type.includes('hei')
        ? `${file.name}: this browser can’t read HEIC photos. On iPhone, photos are converted to JPEG automatically when added; otherwise export it as JPEG.`
        : `${file.name} couldn’t be read as an image.`,
    );
  }
  try {
    const upright = { width: bitmap.width, height: bitmap.height };
    // Did the browser rotate it? For 90° orientations the dimensions tell us; otherwise assume it did.
    const rotated = jpeg && orientation !== 1 ? !swaps(orientation) || (upright.width === jpeg.height && upright.height === jpeg.width) : false;

    let compressed: Blob;
    let width: number;
    let height: number;
    const sensorW = jpeg?.width ?? upright.width;
    const sensorH = jpeg?.height ?? upright.height;
    if (jpeg && Math.max(sensorW, sensorH) <= MAX_EDGE && file.size <= PASS_THROUGH_BYTES) {
      // IMG-01: already small enough — keep the original bytes, metadata and all.
      compressed = new Blob([bytes], { type: 'image/jpeg' });
      [width, height] = [sensorW, sensorH];
    } else {
      // Pixels go back to sensor orientation so the copied Orientation tag stays right (IMG-05).
      const o = rotated ? inverse(orientation) : 1;
      const out = await draw(bitmap, o, MAX_EDGE, QUALITY);
      [width, height] = [out.width, out.height];
      if (jpeg) {
        const segments = metadataSegments(jpeg).map((s) =>
          s.marker === 0xe1 && s.bytes[4] === 0x45 /* "Exif" */ ? patchExifDimensions(s, width, height) : s,
        );
        compressed = new Blob([withMetadata(new Uint8Array(await out.blob.arrayBuffer()), segments) as BlobPart], { type: 'image/jpeg' });
      } else {
        compressed = out.blob;
      }
    }

    // IMG-10: thumbnails carry no metadata, so they are drawn upright.
    const thumb = (await draw(bitmap, rotated || !jpeg ? 1 : orientation, THUMB_EDGE, 0.8)).blob;
    const full = keepFull ? new Blob([bytes], { type }) : null;
    const [compressedSha, thumbSha, fullSha] = await Promise.all([sha256(compressed), sha256(thumb), full ? sha256(full) : Promise.resolve(null)]);
    return { compressed, compressedSha, thumb, thumbSha, full, fullSha, width, height, metadata };
  } finally {
    bitmap.close();
  }
}
