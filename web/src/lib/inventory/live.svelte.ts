// Live inventory for one workspace (PART-22, STK-13): changes others commit arrive at once, and on
// a part page you see who else has it open and which field they're editing, with their typing.

import { feedback } from '../ui/feedback.svelte';
import type { Part, PartSummary } from './api';

export interface Presence {
  key: string;
  user_id: string;
  name: string;
  field: string | null;
}

type Listener = {
  part?: (p: Part, s: PartSummary) => void;
  parts?: () => void;
  tree?: (year: number) => void;
  /** STK-13: stock changed for these parts and items. */
  stock?: (parts: string[], items: string[]) => void;
  locations?: () => void;
};

export class InventoryLive {
  status = $state<'connecting' | 'online' | 'offline'>('connecting');
  myKey = $state<string | null>(null);
  /** Others on the part this connection is viewing. */
  presence = $state<Presence[]>([]);
  /** field → what someone else is typing there right now. */
  typing = $state<Record<string, { text: string; name: string }>>({});

  private ws: WebSocket | null = null;
  private closed = false;
  private retry = 0;
  private viewing: string | null = null;
  private listeners = new Set<Listener>();
  private pingTimer: ReturnType<typeof setInterval> | null = null;

  constructor(readonly workspaceId: string) {
    this.connect();
  }

  on(l: Listener): () => void {
    this.listeners.add(l);
    return () => this.listeners.delete(l);
  }

  view(partId: string | null) {
    this.viewing = partId;
    this.presence = [];
    this.typing = {};
    this.send({ type: 'view', part_id: partId });
  }

  lease(partId: string, field: string) {
    this.send({ type: 'lease', part_id: partId, field });
  }

  release(partId: string, field: string) {
    this.send({ type: 'release', part_id: partId, field });
  }

  sendTyping(partId: string, field: string, text: string) {
    this.send({ type: 'typing', part_id: partId, field, text });
  }

  /** Someone else holds this field (PART-22: one editor per field). */
  heldByOther(field: string): Presence | undefined {
    return this.presence.find((p) => p.field === field && p.key !== this.myKey);
  }

  close() {
    this.closed = true;
    if (this.pingTimer) clearInterval(this.pingTimer);
    this.ws?.close();
  }

  private send(msg: unknown) {
    if (this.ws?.readyState === WebSocket.OPEN) this.ws.send(JSON.stringify(msg));
  }

  private connect() {
    if (this.closed) return;
    this.status = 'connecting';
    const ws = new WebSocket(`${location.origin.replace(/^http/, 'ws')}/api/workspaces/${encodeURIComponent(this.workspaceId)}/inv/ws`);
    this.ws = ws;
    ws.onopen = () => {
      this.status = 'online';
      this.retry = 0;
      if (this.viewing) this.send({ type: 'view', part_id: this.viewing });
      this.pingTimer ??= setInterval(() => this.send({ type: 'ping' }), 30_000);
    };
    ws.onmessage = (e) => this.onMessage(String(e.data));
    ws.onclose = () => {
      if (this.ws !== ws) return;
      this.ws = null;
      if (this.closed) return;
      this.status = 'offline';
      setTimeout(() => this.connect(), Math.min(30_000, 500 * 2 ** this.retry++));
    };
  }

  private onMessage(text: string) {
    let msg: { type: string; [k: string]: unknown };
    try {
      msg = JSON.parse(text);
    } catch {
      return;
    }
    switch (msg.type) {
      case 'hello':
        this.myKey = msg.key as string;
        break;
      case 'part':
        for (const l of this.listeners) l.part?.(msg.part as Part, msg.summary as PartSummary);
        for (const l of this.listeners) l.parts?.();
        break;
      case 'parts':
        for (const l of this.listeners) l.parts?.();
        break;
      case 'tree':
        for (const l of this.listeners) l.tree?.(msg.year as number);
        break;
      case 'stock':
        for (const l of this.listeners) l.stock?.(msg.parts as string[], msg.items as string[]);
        break;
      case 'locations':
        for (const l of this.listeners) l.locations?.();
        break;
      case 'presence':
        if (msg.part_id === this.viewing) {
          this.presence = msg.people as Presence[];
          // Typing from someone who let go of the field is stale.
          const held = new Set(this.presence.map((p) => p.field).filter(Boolean));
          this.typing = Object.fromEntries(Object.entries(this.typing).filter(([f]) => held.has(f)));
        }
        break;
      case 'typing':
        if (msg.part_id === this.viewing) this.typing = { ...this.typing, [msg.field as string]: { text: msg.text as string, name: msg.name as string } };
        break;
      case 'lease_denied':
        feedback.toast('Someone else is editing that field right now.', 'error');
        break;
      case 'error':
        feedback.toast(String(msg.message), 'error');
        break;
    }
  }
}
