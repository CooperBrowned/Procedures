// procedures-core in the browser (crates/client). Loaded on first use; cached by the service
// worker like the rest of the app, so it works offline.

import type { RevisionContent } from '../editor/content';
import type { Issue, Remaining, RunPayload, RunState } from '../run/api';
import type { EventDraft, StoredEvent } from '../run/events';
import init, { run_state } from './pkg/procedures_core';

let ready: Promise<unknown> | null = null;

export function loadCore(): Promise<unknown> {
  ready ??= init();
  return ready;
}

export interface LocalRunState {
  state: RunState;
  progress: RunPayload['progress'];
  issues: Issue[];
  remaining: Remaining[];
  event_count: number;
  head_hash: string;
  /** What the server will most likely say about each not-yet-synced event. */
  pending: { id: string; status: 'accepted' | 'rejected' | 'duplicate' | 'invalid'; reason?: string }[];
}

/** RT-01 offline: the server's events plus this device's outbox, through the same reducer. */
export async function localRunState(content: RevisionContent, events: StoredEvent[], pending: EventDraft[], actor: string, role: string): Promise<LocalRunState> {
  await loadCore();
  return JSON.parse(run_state(JSON.stringify(content), JSON.stringify(events), JSON.stringify(pending), actor, role, Date.now()));
}
