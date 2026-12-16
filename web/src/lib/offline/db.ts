// IndexedDB on this device (OFF-02, SYNC-01, OFF-07). The service worker reads the `blobs` store
// to serve photos that haven't been uploaded yet, so both share this schema.

import { openDB, type DBSchema, type IDBPDatabase } from 'idb';

export const DB_NAME = 'procedures';
export const DB_VERSION = 1;

export interface CachedResponse {
  /** GET path, e.g. /api/runs/{id}. */
  path: string;
  data: unknown;
  savedAt: number;
  /** Last time the user opened or changed this item (OFF-02b: evicted after 30 days). */
  usedAt: number;
  /** Procedure this belongs to, for "keep offline forever" and access purges. */
  procedureId?: string;
  runId?: string;
  /** Saved only to show a page at once (cache.ts SaveOpts.quick). */
  quick?: boolean;
}

export interface OutboxItem {
  /** The event's id: retransmits are deduplicated by it (SYNC-02). */
  id: string;
  runId: string;
  /** Who made the change. Only synced while that user is signed in (AUTH-06). */
  userId: string;
  draft: unknown;
  createdAt: number;
  attempts: number;
  /** Last refusal or failure, shown in the pending list. */
  error?: string;
  /** The server refused it; kept so nothing is silently dropped (SYNC-03). */
  rejected?: boolean;
}

export interface PendingBlob {
  sha: string;
  procedureId: string;
  variant: 'compressed' | 'thumb' | 'full';
  blob: Blob;
  width: number;
  height: number;
  metadata?: unknown;
  userId: string;
  createdAt: number;
  attempts: number;
  error?: string;
}

interface Schema extends DBSchema {
  responses: { key: string; value: CachedResponse; indexes: { usedAt: number; procedureId: string } };
  outbox: { key: string; value: OutboxItem; indexes: { runId: string; createdAt: number } };
  blobs: { key: string; value: PendingBlob };
  meta: { key: string; value: unknown };
}

let db: Promise<IDBPDatabase<Schema>> | null = null;

export function openStore(): Promise<IDBPDatabase<Schema>> {
  db ??= openDB<Schema>(DB_NAME, DB_VERSION, {
    upgrade(d) {
      const r = d.createObjectStore('responses', { keyPath: 'path' });
      r.createIndex('usedAt', 'usedAt');
      r.createIndex('procedureId', 'procedureId');
      const o = d.createObjectStore('outbox', { keyPath: 'id' });
      o.createIndex('runId', 'runId');
      o.createIndex('createdAt', 'createdAt');
      d.createObjectStore('blobs', { keyPath: 'sha' });
      d.createObjectStore('meta');
    },
  });
  return db;
}

export async function getMeta<T>(key: string): Promise<T | undefined> {
  return (await (await openStore()).get('meta', key)) as T | undefined;
}

export async function setMeta(key: string, value: unknown): Promise<void> {
  await (await openStore()).put('meta', value, key);
}

export async function deleteMeta(key: string): Promise<void> {
  await (await openStore()).delete('meta', key);
}
