// Upload a processed image to R2 through the Worker (IMG-02, IMG-06..08).

import { ApiError } from '../api';
import type { ImageAttachment } from '../run/events';
import { isNetworkError } from '../offline/cache';
import { outbox } from '../offline/outbox.svelte';
import { storage } from '../storage.svelte';
import { processImage, type ProcessedImage } from './process';

function b64url(text: string): string {
  const bytes = new TextEncoder().encode(text);
  let s = '';
  for (const b of bytes) s += String.fromCharCode(b);
  return btoa(s).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

/** Where an image belongs: a procedure (IMG-07), or a workspace's parts (PART-04). */
type Target = { procedure_id: string } | { workspace_id: string };

async function put(target: string | Target, variant: 'compressed' | 'thumb' | 'full', blob: Blob, sha: string, p: ProcessedImage) {
  const t: Target = typeof target === 'string' ? { procedure_id: target } : target;
  const q = new URLSearchParams({ ...t, variant, sha256: sha, width: String(p.width), height: String(p.height) });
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

/**
 * Process and upload one photo; returns what a run event or draft stores. With no connection (or
 * storage full, IMG-08) the files wait on the device and upload later (OFF-07); the hashes are
 * known up front, so the photo can be attached right away.
 */
export async function uploadImage(procedureId: string, file: File, keepFull: boolean): Promise<Uploaded> {
  const p = await processImage(file, keepFull);
  const variants: ['thumb' | 'compressed' | 'full', Blob, string][] = [
    ['thumb', p.thumb, p.thumbSha],
    ['compressed', p.compressed, p.compressedSha],
  ];
  if (p.full && p.fullSha) variants.push(['full', p.full, p.fullSha]);
  let deferred = !navigator.onLine;
  for (const [variant, blob, sha] of variants) {
    if (!deferred) {
      try {
        await put(procedureId, variant, blob, sha, p);
        continue;
      } catch (e) {
        if (!isNetworkError(e) && !(e instanceof ApiError && e.status === 507)) throw e;
        if (e instanceof ApiError && e.status === 507) storage.refresh();
        deferred = true;
      }
    }
    await outbox.addBlob({ sha, procedureId, variant, blob, width: p.width, height: p.height, metadata: variant === 'compressed' ? p.metadata : undefined });
  }
  return { attachment: { sha256: p.compressedSha, thumb_sha256: p.thumbSha, full_sha256: p.fullSha }, processed: p };
}

/**
 * PART-04: a part photo. Inventory is online-only, so nothing waits in the outbox; returns the
 * compressed image's hash, which the part stores.
 */
export async function uploadPartPhoto(workspaceId: string, file: File): Promise<string> {
  const p = await processImage(file, false);
  await put({ workspace_id: workspaceId }, 'compressed', p.compressed, p.compressedSha, p);
  return p.compressedSha;
}

export interface StorageMeter {
  used_bytes: number;
  cap_bytes: number;
  warn: boolean;
  full: boolean;
}

export async function storageMeter(): Promise<StorageMeter> {
  const res = await fetch('/api/storage', { credentials: 'same-origin' });
  if (!res.ok) throw new ApiError(res.status, res.statusText);
  return res.json();
}
