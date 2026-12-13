// Building run events on the client (Appendix B). Every event carries an HLC timestamp, the
// device's wall clock and IANA timezone (SYNC-04, RUN-14).

import { deviceTimezone, HlcClock, uuidv7, type Hlc } from '../ids';
import type { ImageRef } from '../editor/content';

export interface ImageAttachment {
  sha256: string;
  thumb_sha256: string;
  full_sha256: string | null;
}

export interface Deadline {
  utc_ms: number;
  tz: string;
}

/** MAKE-04: a stock item (or, offline, a scanned code resolved at completion) and how much. */
export interface PartPick {
  item_id?: string;
  code?: string;
  qty: string;
}

/** MAKE-07/10: what a completion posted. Filled in by the server only. */
export interface MakeOutcome {
  ledger_seq: number;
  made: string[];
  scrapped: { part_id: string; name: string; qty: string; reason: string }[];
  batch_id?: string;
  /** RAW-10: raw pieces left after cutting blanks (offcuts, and pieces cut down), for labels. */
  offcuts?: string[];
}

export type EventBody =
  | { type: 'run.created'; payload: { revision_id: string; content_hash: string; name: string; deadline: Deadline | null; assignees: string[] } }
  | { type: 'run.renamed'; payload: { name: string } }
  | { type: 'run.deadline_set'; payload: { deadline: Deadline | null } }
  | { type: 'run.assigned'; payload: { user_id: string } }
  | { type: 'run.unassigned'; payload: { user_id: string } }
  | { type: 'node.completed'; payload: { node_id: string } }
  | { type: 'node.skipped'; payload: { node_id: string; reason: string } }
  | { type: 'node.undone'; payload: { node_id: string } }
  | { type: 'verify.checkbox_set'; payload: { node_id: string; verification_id: string; checked: boolean } }
  | { type: 'verify.number_set'; payload: { node_id: string; verification_id: string; value: string | null } }
  | { type: 'verify.text_committed'; payload: { node_id: string; verification_id: string; text: string } }
  | { type: 'verify.image_added'; payload: { node_id: string; verification_id: string; image: ImageAttachment } }
  | { type: 'verify.image_removed'; payload: { node_id: string; verification_id: string; attachment_id: string } }
  | { type: 'comment.added'; payload: { node_id: string; comment_id: string; text: string; images: ImageAttachment[] } }
  | { type: 'comment.edited'; payload: { comment_id: string; text: string } }
  | { type: 'comment.hidden'; payload: { comment_id: string } }
  | { type: 'verify.part_set'; payload: { node_id: string; verification_id: string; picks: PartPick[] } }
  | { type: 'run.completed'; payload: { make?: MakeOutcome } }
  | { type: 'run.inactive_set'; payload: { inactive: boolean } };

export type EventDraft = EventBody & {
  id: string;
  run_id: string;
  device_id: string;
  hlc: Hlc;
  wall_ms: number;
  tz: string;
};

export type Label = 'clock_skew' | 'late_synced' | 'post_completion' | 'superseded';

/** A stored event as the server returns it in run history (HIST-01). */
export type StoredEvent = EventDraft & {
  seq: number;
  actor_user_id: string;
  received_ms: number;
  status: { status: 'accepted' } | { status: 'rejected'; reason: string };
  stored_labels: Label[];
  prev_hash: string;
  hash: string;
};

export class EventFactory {
  constructor(
    readonly deviceId: string,
    readonly clock = new HlcClock(),
    private onTick?: (last: Hlc) => void,
  ) {}

  make<B extends EventBody>(runId: string, body: B): EventDraft {
    const wall = Date.now();
    const hlc = { ...this.clock.tick(wall) };
    this.onTick?.(hlc);
    return { id: uuidv7(wall), run_id: runId, device_id: this.deviceId, hlc, wall_ms: wall, tz: deviceTimezone(), ...body };
  }

  /** SYNC-05: advance on every message from the server. */
  observe(remote: Hlc) {
    this.onTick?.({ ...this.clock.observe(remote) });
  }
}

export type { ImageRef };
