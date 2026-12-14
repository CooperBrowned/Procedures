// Live connection from a draft's Y.Doc to its Durable Object (EDIT-13..16). Protocol in
// crates/worker/src/draft_room.rs. Plain TypeScript so the integration tests can use it.

import * as Y from 'yjs';

const MSG_SYNC = 0;
const MSG_UPDATE = 1;
const MSG_STATE_VECTOR = 2;
const REMOTE = 'remote';
/** Local edits are gathered this long and sent as one message: a burst of typing is one message
 * and one stored row on the server instead of one per keystroke. Others see it this much later. */
export const BATCH_MS = 400;

export type DraftStatus = 'connecting' | 'online' | 'offline' | 'locked';

export interface Peer {
  key: string;
  user_id: string;
  name: string;
  color: string;
  node: string | null;
}

export interface DraftState {
  status: DraftStatus;
  /** True once the first full sync from the server has been applied. */
  synced: boolean;
  role: 'viewer' | 'editor' | 'owner' | null;
  inactive: boolean;
  key: string | null;
  peers: Peer[];
  error: string | null;
}

export type SocketFactory = (url: string) => WebSocket;

function frame(kind: number, payload: Uint8Array): Uint8Array {
  const out = new Uint8Array(payload.length + 1);
  out[0] = kind;
  out.set(payload, 1);
  return out;
}

export class DraftConnection {
  state: DraftState = { status: 'connecting', synced: false, role: null, inactive: false, key: null, peers: [], error: null };
  private ws: WebSocket | null = null;
  private retry = 0;
  private closed = false;
  private timer: ReturnType<typeof setTimeout> | null = null;
  private pinger: ReturnType<typeof setInterval> | null = null;
  private listeners = new Set<(s: DraftState) => void>();
  private presenceNode: string | null = null;
  private pending: Uint8Array[] = [];
  private flushTimer: ReturnType<typeof setTimeout> | null = null;

  constructor(
    private url: string,
    readonly doc: Y.Doc,
    private makeSocket: SocketFactory = (u) => new WebSocket(u),
    private batchMs = BATCH_MS,
  ) {
    doc.on('update', this.onLocalUpdate);
    // Leaving the page (or putting the phone away) mid-batch still sends it.
    if (typeof addEventListener === 'function') addEventListener('pagehide', this.flush);
    if (typeof document !== 'undefined') document.addEventListener('visibilitychange', this.flush);
    this.connect();
  }

  /** Editable only while connected to the server as an editor (EDIT-16). */
  get editable(): boolean {
    return this.state.status === 'online' && this.state.synced && !this.state.inactive && (this.state.role === 'editor' || this.state.role === 'owner');
  }

  subscribe(fn: (s: DraftState) => void): () => void {
    this.listeners.add(fn);
    fn(this.state);
    return () => this.listeners.delete(fn);
  }

  private set(patch: Partial<DraftState>) {
    this.state = { ...this.state, ...patch };
    for (const fn of this.listeners) fn(this.state);
  }

  private connect() {
    if (this.closed) return;
    this.set({ status: this.state.status === 'locked' ? 'locked' : 'connecting', synced: false });
    const ws = this.makeSocket(this.url);
    ws.binaryType = 'arraybuffer';
    this.ws = ws;
    ws.onopen = () => {
      this.retry = 0;
      ws.send(frame(MSG_SYNC, Y.encodeStateVector(this.doc)));
      if (this.presenceNode) this.setPresence(this.presenceNode);
      this.pinger = setInterval(() => ws.readyState === 1 && ws.send('{"type":"ping"}'), 25_000);
    };
    ws.onmessage = (e) => this.onMessage(e.data);
    ws.onclose = () => {
      if (this.pinger) clearInterval(this.pinger);
      if (this.ws !== ws) return;
      this.ws = null;
      if (this.closed || this.state.status === 'locked') return;
      this.set({ status: 'offline', synced: false, peers: [] });
      const delay = Math.min(30_000, 500 * 2 ** this.retry++);
      this.timer = setTimeout(() => this.connect(), delay);
    };
  }

  private onMessage(data: unknown) {
    if (typeof data === 'string') {
      let msg: { type: string; [k: string]: unknown };
      try {
        msg = JSON.parse(data);
      } catch {
        return;
      }
      if (msg.type === 'hello') {
        this.set({ status: msg.locked ? 'locked' : 'online', role: msg.role as DraftState['role'], inactive: !!msg.inactive, key: msg.key as string, error: null });
      } else if (msg.type === 'presence') this.set({ peers: (msg.peers as Peer[]).filter((p) => p.key !== this.state.key) });
      else if (msg.type === 'locked') this.set({ status: 'locked' });
      else if (msg.type === 'inactive') this.set({ inactive: !!msg.inactive });
      else if (msg.type === 'error') this.set({ error: String(msg.message) });
      return;
    }
    const bytes = new Uint8Array(data as ArrayBuffer);
    const kind = bytes[0];
    const payload = bytes.subarray(1);
    if (kind === MSG_UPDATE) {
      Y.applyUpdate(this.doc, payload, REMOTE);
      if (!this.state.synced) this.set({ synced: true });
    } else if (kind === MSG_STATE_VECTOR) {
      // Send anything we have that the server lacks (e.g. edits made just before a reconnect).
      const diff = Y.encodeStateAsUpdate(this.doc, payload);
      if (diff.length > 2) this.ws?.send(frame(MSG_UPDATE, diff));
    }
  }

  private onLocalUpdate = (update: Uint8Array, origin: unknown) => {
    if (origin === REMOTE) return;
    this.pending.push(update);
    this.flushTimer ??= setTimeout(this.flush, this.batchMs);
  };

  /** Send the edits gathered so far now. Offline, they're dropped here: on reconnect the server's
   * state vector asks for everything it lacks (onMessage, MSG_STATE_VECTOR). */
  flush = () => {
    if (this.flushTimer) clearTimeout(this.flushTimer);
    this.flushTimer = null;
    if (!this.pending.length) return;
    const update = this.pending.length === 1 ? this.pending[0]! : Y.mergeUpdates(this.pending);
    this.pending = [];
    if (this.ws?.readyState === 1) this.ws.send(frame(MSG_UPDATE, update));
  };

  /** EDIT-15: tell others which node I'm editing. */
  setPresence(node: string | null) {
    this.presenceNode = node;
    if (this.ws?.readyState === 1) this.ws.send(JSON.stringify({ type: 'presence', node }));
  }

  destroy() {
    this.flush();
    if (typeof removeEventListener === 'function') removeEventListener('pagehide', this.flush);
    if (typeof document !== 'undefined') document.removeEventListener('visibilitychange', this.flush);
    this.closed = true;
    if (this.timer) clearTimeout(this.timer);
    if (this.pinger) clearInterval(this.pinger);
    this.doc.off('update', this.onLocalUpdate);
    this.ws?.close();
    this.listeners.clear();
  }
}

/** ws(s)://host/api/revisions/{id}/ws for the current page. */
export function draftSocketUrl(revisionId: string, origin = location.origin): string {
  return `${origin.replace(/^http/, 'ws')}/api/revisions/${encodeURIComponent(revisionId)}/ws`;
}
