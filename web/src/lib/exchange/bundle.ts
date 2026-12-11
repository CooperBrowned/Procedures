// TRC-07: part bundles as a zip: bundle.json plus photos/<hex>.jpg.

import { strFromU8, strToU8, unzipSync, zipSync } from 'fflate';
import { imageSize } from '../exchange';
import { sha256 } from '../images/process';
import { inventory, type Bundle } from '../inventory/api';

const MAX_ZIP_BYTES = 200 * 1024 * 1024;

/** Export a part (and its BOM tree) as a zip. */
export async function bundleZip(ws: string, wsName: string, partId: string, tree: boolean): Promise<{ name: string; data: Uint8Array; parts: number; missing: number }> {
  const b = await inventory(ws).bundle(partId, tree);
  b.source.workspace_name = wsName;
  const files: Record<string, Uint8Array> = { 'bundle.json': strToU8(JSON.stringify(b, null, 2)) };
  let missing = 0;
  for (const sha of new Set(b.parts.flatMap((p) => p.photos))) {
    const res = await fetch(`/api/images/${sha}`, { credentials: 'same-origin' }).catch(() => null);
    if (res?.ok) files[`photos/${sha.replace(/^sha256:/, '')}.jpg`] = new Uint8Array(await res.arrayBuffer());
    else missing++;
  }
  const root = b.parts.find((p) => p.id === b.root);
  const name = `${(root?.ipn ?? 'part').replace(/[^A-Za-z0-9_-]/g, '')}-bundle.zip`;
  return { name, data: zipSync(files), parts: b.parts.length, missing };
}

/** Read a bundle zip (or a bare bundle.json). */
export async function readBundle(file: File): Promise<{ bundle: Bundle; photos: Map<string, Uint8Array> }> {
  if (file.size > MAX_ZIP_BYTES) throw new Error('That file is too big to be a part bundle.');
  const bytes = new Uint8Array(await file.arrayBuffer());
  const photos = new Map<string, Uint8Array>();
  let json: string;
  if (bytes[0] === 0x50 && bytes[1] === 0x4b) {
    let files: Record<string, Uint8Array>;
    try {
      files = unzipSync(bytes);
    } catch {
      throw new Error('That zip file is damaged.');
    }
    if (!files['bundle.json']) throw new Error('That zip has no bundle.json, so it isn’t a part bundle.');
    json = strFromU8(files['bundle.json']);
    for (const [path, data] of Object.entries(files)) {
      const m = /^photos\/([0-9a-f]{64})\.jpg$/.exec(path);
      if (m) photos.set(`sha256:${m[1]}`, data);
    }
  } else {
    json = new TextDecoder().decode(bytes);
  }
  try {
    return { bundle: JSON.parse(json) as Bundle, photos };
  } catch {
    throw new Error('That file isn’t a part bundle.');
  }
}

/** Upload the bundle's photos to this workspace, checking each is the image its name says.
 * Returns how many couldn't be uploaded. */
export async function uploadPhotos(ws: string, bundle: Bundle, photos: Map<string, Uint8Array>): Promise<number> {
  let missing = 0;
  for (const sha of new Set(bundle.parts.flatMap((p) => p.photos))) {
    const bytes = photos.get(sha);
    const blob = bytes ? new Blob([bytes as BlobPart], { type: 'image/jpeg' }) : null;
    if (!blob || (await sha256(blob)) !== sha) {
      missing++;
      continue;
    }
    const { width, height } = await imageSize(blob);
    const q = new URLSearchParams({ workspace_id: ws, variant: 'compressed', sha256: sha, width: String(width), height: String(height) });
    const up = await fetch(`/api/images?${q}`, { method: 'POST', credentials: 'same-origin', headers: { 'Content-Type': 'image/jpeg' }, body: blob }).catch(() => null);
    if (!up?.ok) missing++;
  }
  return missing;
}
