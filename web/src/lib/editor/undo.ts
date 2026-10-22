// Undo in the draft editor: only this person's own changes, never a collaborator's (EDIT-13).
// Removing a step, verification or image happens at once with "Undo" in a toast, instead of
// asking first (UI-06 asks for confirmation only for irreversible actions).

import { getContext, setContext } from 'svelte';
import * as Y from 'yjs';
import { toast } from '../ui/feedback.svelte';

/** Transaction origin for typing in text fields (see YTextField). */
export const LOCAL_TEXT = Symbol('local-text');

const KEY = Symbol('editor-undo');

// eslint-disable-next-line @typescript-eslint/no-explicit-any
export function createUndoManager(root: Y.AbstractType<any>): Y.UndoManager {
  // `null` is doc.transact() without an origin: every other local change in doc.ts.
  return new Y.UndoManager(root, { trackedOrigins: new Set([null, LOCAL_TEXT]), captureTimeout: 600 });
}

export function provideUndo(get: () => Y.UndoManager | null) {
  setContext(KEY, get);
}

/** Call during component setup; returns `(message, change)` that applies `change` as one undo step. */
export function useUndoable(): (message: string, change: () => void) => void {
  const get = getContext<(() => Y.UndoManager | null) | undefined>(KEY);
  return (message, change) => {
    const m = get?.() ?? null;
    m?.stopCapturing();
    change();
    m?.stopCapturing();
    toast(message, 'info', m ? { label: 'Undo', run: () => m.undo() } : undefined);
  };
}
