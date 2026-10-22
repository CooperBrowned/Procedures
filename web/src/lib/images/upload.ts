// Upload a processed image to R2 through the Worker (IMG-02, IMG-06..08).

import { ApiError } from '../api';
import type { ImageAttachment } from '../run/events';
import { processImage, type ProcessedImage } from './process';

function b64url(text: string): string {
  const bytes = new TextEncoder().encode(text);
  let s = '';
  for (const b of bytes) s += String.fromCharCode(b);
  return btoa(s).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

async function put(procedureId: string, variant: 'compressed' | 'thumb' | 'full', blob: Blob, sha: string, p: ProcessedImage) {
  const q = new URLSearchParams({ procedure_id: procedureId, variant, sha256: sha, width: String(p.width), height: String(p.height) });
  const headers: Record<string, string> = { 'Content-Type': blob.type || 'image/jpeg' };
  if (variant === 'compressed') headers['X-Image-Metadata'] = b64url(JSON.stringify(p.metadata));
  const res = await fetch(`/api/images?${q}`, { method: 'POST', body: blob, headers, credentials: 'same-origin' });
  if (!res.ok) {
    const body = await res.json().catch(() => null);
    const message = body?.error === 'storage_full' ? 'Storage is full, so new photos can’t be uploaded right now.' : (body?.error ?? res.statusText);
    throw new ApiError(res.status, message);
  }
}

export interface Uploaded {
  attachment: ImageAttachment;
  processed: ProcessedImage;
}

/** Process and upload one photo; returns what a run event or draft stores. */
export async function uploadImage(procedureId: string, file: File, keepFull: boolean): Promise<Uploaded> {
  const p = await processImage(file, keepFull);
  await put(procedureId, 'thumb', p.thumb, p.thumbSha, p);
  await put(procedureId, 'compressed', p.compressed, p.compressedSha, p);
  if (p.full && p.fullSha) await put(procedureId, 'full', p.full, p.fullSha, p);
  return { attachment: { sha256: p.compressedSha, thumb_sha256: p.thumbSha, full_sha256: p.fullSha }, processed: p };
}

export interface StorageMeter {
  used_bytes: number;
  cap_bytes: number;
  warn: boolean;
  full: boolean;
}

export const storageMeter = async (): Promise<StorageMeter> => (await fetch('/api/storage', { credentials: 'same-origin' })).json();
