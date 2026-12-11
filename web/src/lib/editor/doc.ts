// The collaborative draft document (EDIT-13/14). Layout matches crates/worker/src/draftdoc.rs:
//
//   root map "nodes": { [nodeId]: Y.Map { parent, order, title: Y.Text, instructions: Y.Text,
//                        images: Y.Array<{sha256, alt}>, verifications: Y.Map<vid, Y.Map> } }
//
// Nodes are keyed by id with a fractional `order` key, so moves and text edits merge cleanly.

import * as Y from 'yjs';
import { uuidv7 } from '../ids';
import { emptyMake, type MakeSpec, type NodeDef, type RevisionContent, type VerificationDef, type VerificationKind, type VerificationType } from './content';
import { keyBetween, keysBetween } from './order';

export const ROOT = 'nodes';

export interface OutlineNode {
  id: string;
  map: Y.Map<unknown>;
  parent: string | null;
  order: string;
  children: OutlineNode[];
}

export const nodesOf = (doc: Y.Doc) => doc.getMap<Y.Map<unknown>>(ROOT);

const str = (v: unknown) => (typeof v === 'string' ? v : '');
const textOf = (v: unknown) => (v instanceof Y.Text ? v.toString() : str(v));
const byOrder = (a: { order: string; id: string }, b: { order: string; id: string }) =>
  a.order < b.order ? -1 : a.order > b.order ? 1 : a.id < b.id ? -1 : a.id > b.id ? 1 : 0;

/** Steps with their substeps, sorted. Same rules as the server: anything not under a step is a step. */
export function outline(doc: Y.Doc): OutlineNode[] {
  const all: OutlineNode[] = [];
  nodesOf(doc).forEach((map, id) => {
    if (map instanceof Y.Map) all.push({ id, map, parent: (map.get('parent') as string | null) ?? null, order: str(map.get('order')), children: [] });
  });
  all.sort(byOrder);
  const top = new Set(all.filter((n) => n.parent === null).map((n) => n.id));
  const steps: OutlineNode[] = [];
  const kids = new Map<string, OutlineNode[]>();
  for (const n of all) {
    if (n.parent !== null && top.has(n.parent)) kids.set(n.parent, [...(kids.get(n.parent) ?? []), n]);
    else steps.push(n);
  }
  for (const s of steps) s.children = kids.get(s.id) ?? [];
  return steps;
}

function verificationsOf(map: Y.Map<unknown>): { id: string; map: Y.Map<unknown>; order: string }[] {
  const vm = map.get('verifications');
  if (!(vm instanceof Y.Map)) return [];
  const out: { id: string; map: Y.Map<unknown>; order: string }[] = [];
  vm.forEach((v, id) => {
    if (v instanceof Y.Map) out.push({ id, map: v, order: str(v.get('order')) });
  });
  return out.sort(byOrder);
}

export function readVerification(id: string, m: Y.Map<unknown>): VerificationDef {
  const type = str(m.get('type')) as VerificationType;
  const opt = (k: string) => {
    const v = m.get(k);
    return typeof v === 'string' && v !== '' ? v : null;
  };
  let kind: VerificationKind;
  if (type === 'number') {
    const d = m.get('decimals');
    kind = { type, min: opt('min'), max: opt('max'), unit: opt('unit'), target: opt('target'), decimals: typeof d === 'number' ? d : null };
  } else if (type === 'text' || type === 'image' || type === 'part') kind = { type };
  else kind = { type: 'checkbox' };
  const input = opt('input');
  return { id, label: textOf(m.get('label')), optional: m.get('optional') === true, kind, ...(input ? { input } : {}) };
}

export function readNode(n: OutlineNode): NodeDef {
  const images = n.map.get('images');
  return {
    id: n.id,
    title: textOf(n.map.get('title')),
    instructions: textOf(n.map.get('instructions')),
    images: images instanceof Y.Array ? (images.toArray() as { sha256: string; alt: string }[]) : [],
    verifications: verificationsOf(n.map).map((v) => readVerification(v.id, v.map)),
    children: n.children.map(readNode),
  };
}

/** The document as plain content (what the server locks). */
export const toContent = (doc: Y.Doc): RevisionContent => {
  const make = readMake(doc);
  return make ? { steps: outline(doc).map(readNode), make } : { steps: outline(doc).map(readNode) };
};

/** MAKE-01/02: the stock declaration lives in root map "make" as one JSON value. */
export const MAKE = 'make';

export function readMake(doc: Y.Doc): MakeSpec | null {
  const raw = doc.getMap<string>(MAKE).get('spec');
  if (typeof raw !== 'string' || !raw) return null;
  try {
    return { ...emptyMake(), ...(JSON.parse(raw) as Partial<MakeSpec>) };
  } catch {
    return null;
  }
}

export function setMake(doc: Y.Doc, spec: MakeSpec | null) {
  doc.transact(() => {
    const m = doc.getMap<string>(MAKE);
    if (spec) m.set('spec', JSON.stringify(spec));
    else m.delete('spec');
  });
}

export const verificationMaps = verificationsOf;

// ---- Building nodes -------------------------------------------------------------------------

function verificationMap(order: string, v: Omit<VerificationDef, 'id'>): Y.Map<unknown> {
  const m = new Y.Map<unknown>();
  m.set('order', order);
  m.set('type', v.kind.type);
  m.set('label', v.label);
  m.set('optional', v.optional);
  if (v.input) m.set('input', v.input);
  if (v.kind.type === 'number') {
    m.set('min', v.kind.min);
    m.set('max', v.kind.max);
    m.set('unit', v.kind.unit);
    m.set('target', v.kind.target);
    m.set('decimals', v.kind.decimals);
  }
  return m;
}

function nodeMap(parent: string | null, order: string, n: Omit<NodeDef, 'id' | 'children'>, freshIds: boolean): Y.Map<unknown> {
  const m = new Y.Map<unknown>();
  m.set('parent', parent);
  m.set('order', order);
  m.set('title', new Y.Text(n.title));
  m.set('instructions', new Y.Text(n.instructions));
  const images = new Y.Array<{ sha256: string; alt: string }>();
  images.push(n.images.map((i) => ({ sha256: i.sha256, alt: i.alt })));
  m.set('images', images);
  const vm = new Y.Map<Y.Map<unknown>>();
  keysBetween(null, null, n.verifications.length).forEach((key, i) => {
    const v = n.verifications[i]!;
    vm.set(freshIds ? uuidv7() : v.id, verificationMap(key, v));
  });
  m.set('verifications', vm);
  return m;
}

const blankNode = (): Omit<NodeDef, 'id' | 'children'> => ({ title: '', instructions: '', images: [], verifications: [] });

/** Siblings of a position, sorted. */
function siblings(doc: Y.Doc, parent: string | null): OutlineNode[] {
  const steps = outline(doc);
  if (parent === null) return steps;
  return steps.find((s) => s.id === parent)?.children ?? [];
}

/** The order key for inserting at `index` among `parent`'s children (index = length → end). */
function keyAt(doc: Y.Doc, parent: string | null, index: number, excluding?: string): string {
  const sibs = siblings(doc, parent).filter((s) => s.id !== excluding);
  index = Math.max(0, Math.min(index, sibs.length));
  const before = sibs[index - 1]?.order ?? null;
  const after = sibs[index]?.order ?? null;
  return keyBetween(before, after && before !== null && after <= before ? null : after);
}

// ---- Edits (each runs in one transaction) ---------------------------------------------------

/** Add an empty step (parent null) or substep at `index` (default: end). Returns its id. */
export function addNode(doc: Y.Doc, parent: string | null, index?: number): string {
  const id = uuidv7();
  doc.transact(() => {
    const at = index ?? siblings(doc, parent).length;
    nodesOf(doc).set(id, nodeMap(parent, keyAt(doc, parent, at), blankNode(), true));
  });
  return id;
}

/** Delete a node; a step's substeps go with it (EDIT-03, drafts only). */
export function deleteNodes(doc: Y.Doc, ids: string[]) {
  doc.transact(() => {
    const steps = outline(doc);
    for (const id of ids) {
      const step = steps.find((s) => s.id === id);
      step?.children.forEach((c) => nodesOf(doc).delete(c.id));
      nodesOf(doc).delete(id);
    }
  });
}

/** Move a node to `index` among `parent`'s children. Steps with substeps can't become substeps. */
export function moveNode(doc: Y.Doc, id: string, parent: string | null, index: number): string | null {
  const steps = outline(doc);
  const step = steps.find((s) => s.id === id);
  if (parent !== null && step && step.children.length > 0) return 'A step with substeps can’t become a substep. Move or delete its substeps first.';
  if (parent === id) return null;
  doc.transact(() => {
    const map = nodesOf(doc).get(id);
    if (!map) return;
    map.set('parent', parent);
    map.set('order', keyAt(doc, parent, index, id));
  });
  return null;
}

/** EDIT-03 without dragging: one place up or down among its siblings. */
export function nudgeNode(doc: Y.Doc, id: string, delta: -1 | 1): string | null {
  const steps = outline(doc);
  const parent = steps.some((s) => s.id === id) ? null : (steps.find((s) => s.children.some((c) => c.id === id))?.id ?? null);
  const sibs = siblings(doc, parent);
  const i = sibs.findIndex((s) => s.id === id);
  if (i < 0 || i + delta < 0 || i + delta >= sibs.length) return null;
  return moveNode(doc, id, parent, i + delta);
}

/**
 * The node a change was made in, from a Yjs transaction's changed types: for undo and redo to
 * show where they happened.
 */
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export function nodeTouched(doc: Y.Doc, changed: Map<Y.AbstractType<Y.YEvent<any>>, Y.YEvent<any>[]>): string | null {
  const nodes: unknown = nodesOf(doc);
  for (const [type, events] of changed) {
    if (type === nodes) {
      // Steps added or removed together with their substeps: the step is where to look.
      const keys = [...((events[0] as Y.YMapEvent<unknown> | undefined)?.keysChanged ?? [])];
      const step = keys.find((k) => nodesOf(doc).get(k)?.get('parent') == null);
      if (step ?? keys[0]) return step ?? keys[0]!;
      continue;
    }
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    for (let t: Y.AbstractType<any> | null = type; t?._item; t = t._item.parent as Y.AbstractType<any> | null) {
      if (t._item.parent === nodes) return t._item.parentSub;
    }
  }
  return null;
}

/** EDIT-03: make a step a substep of the step above it. Returns an error message if blocked. */
export function demote(doc: Y.Doc, id: string): string | null {
  const steps = outline(doc);
  const i = steps.findIndex((s) => s.id === id);
  if (i < 0) return 'Only steps can become substeps.';
  if (i === 0) return 'The first step has no step above it to go under.';
  if (steps[i]!.children.length > 0) return 'This step has substeps, so it can’t become a substep. Move or delete its substeps first.';
  const above = steps[i - 1]!;
  return moveNode(doc, id, above.id, above.children.length);
}

/** EDIT-03: make a substep a step, placed right after its parent step. */
export function promote(doc: Y.Doc, id: string): string | null {
  const steps = outline(doc);
  const pi = steps.findIndex((s) => s.children.some((c) => c.id === id));
  if (pi < 0) return null;
  return moveNode(doc, id, null, pi + 1);
}

export function addVerification(doc: Y.Doc, nodeId: string, type: VerificationType): string | null {
  const node = nodesOf(doc).get(nodeId);
  const vm = node?.get('verifications');
  if (!(vm instanceof Y.Map)) return null;
  const id = uuidv7();
  const existing = verificationsOf(node!);
  const kind: VerificationKind =
    type === 'number' ? { type, min: null, max: null, unit: null, target: null, decimals: null } : ({ type } as VerificationKind);
  // EDIT-09: required unless switched to optional.
  doc.transact(() => vm.set(id, verificationMap(keyBetween(existing.at(-1)?.order ?? null, null), { label: '', optional: false, kind })));
  return id;
}

export function setVerificationField(doc: Y.Doc, nodeId: string, vid: string, field: string, value: string | number | boolean | null) {
  const vm = nodesOf(doc).get(nodeId)?.get('verifications');
  const v = vm instanceof Y.Map ? vm.get(vid) : undefined;
  if (v instanceof Y.Map) doc.transact(() => v.set(field, value));
}

export function deleteVerification(doc: Y.Doc, nodeId: string, vid: string) {
  const vm = nodesOf(doc).get(nodeId)?.get('verifications');
  if (vm instanceof Y.Map) doc.transact(() => vm.delete(vid));
}

export function moveVerification(doc: Y.Doc, nodeId: string, vid: string, delta: -1 | 1) {
  const node = nodesOf(doc).get(nodeId);
  if (!node) return;
  const list = verificationsOf(node);
  const i = list.findIndex((v) => v.id === vid);
  const j = i + delta;
  if (i < 0 || j < 0 || j >= list.length) return;
  const rest = list.filter((v) => v.id !== vid);
  const before = rest[j - 1]?.order ?? null;
  const after = rest[j]?.order ?? null;
  doc.transact(() => list[i]!.map.set('order', keyBetween(before, after)));
}

/** Move a verification to position `to` among its siblings (drag and drop). */
export function moveVerificationTo(doc: Y.Doc, nodeId: string, vid: string, to: number) {
  const node = nodesOf(doc).get(nodeId);
  if (!node) return;
  const list = verificationsOf(node);
  const i = list.findIndex((v) => v.id === vid);
  if (i < 0 || i === to) return;
  const rest = list.filter((v) => v.id !== vid);
  const j = Math.max(0, Math.min(rest.length, to));
  const before = rest[j - 1]?.order ?? null;
  const after = rest[j]?.order ?? null;
  doc.transact(() => list[i]!.map.set('order', keyBetween(before, after)));
}

export function addImage(doc: Y.Doc, nodeId: string, image: { sha256: string; alt: string }) {
  const arr = nodesOf(doc).get(nodeId)?.get('images');
  // The same picture twice is one attachment (it may still appear twice in the text).
  if (arr instanceof Y.Array && !arr.toArray().some((i) => (i as { sha256: string }).sha256 === image.sha256)) doc.transact(() => arr.push([image]));
}

// ---- Paste, import and restore (EDIT-17..20) ------------------------------------------------

export interface InsertTarget {
  /** null = at step level; a step id = as substeps of that step. */
  parent: string | null;
  /** Position among that parent's children. */
  index: number;
}

/**
 * Insert copies of `nodes` (fresh ids) at `target`. EDIT-20: substeps pasted at step level become
 * steps; a step that has substeps can't be pasted at substep level. Returns an error or null; the
 * copies' ids go in `created`, in order.
 */
export function insertNodes(doc: Y.Doc, nodes: NodeDef[], target: InsertTarget, created: string[] = []): string | null {
  if (target.parent !== null && nodes.some((n) => n.children.length > 0)) {
    return 'Steps that have substeps can’t be pasted as substeps. Paste them at step level instead.';
  }
  doc.transact(() => {
    const sibs = siblings(doc, target.parent);
    const before = sibs[target.index - 1]?.order ?? null;
    const after = sibs[target.index]?.order ?? null;
    const keys = keysBetween(before, after, nodes.length);
    nodes.forEach((n, i) => {
      const id = uuidv7();
      created.push(id);
      nodesOf(doc).set(id, nodeMap(target.parent, keys[i]!, n, true));
      const childKeys = keysBetween(null, null, n.children.length);
      n.children.forEach((c, j) => nodesOf(doc).set(uuidv7(), nodeMap(id, childKeys[j]!, c, true)));
    });
  });
  return null;
}

/** EDIT-17: replace the whole draft with an earlier version. This is a new edit, not a rewind. */
export function replaceContent(doc: Y.Doc, content: RevisionContent) {
  doc.transact(() => {
    const nodes = nodesOf(doc);
    Array.from(nodes.keys()).forEach((k) => nodes.delete(k));
    const keys = keysBetween(null, null, content.steps.length);
    content.steps.forEach((s, i) => {
      nodes.set(s.id, nodeMap(null, keys[i]!, s, false));
      const childKeys = keysBetween(null, null, s.children.length);
      s.children.forEach((c, j) => nodes.set(c.id, nodeMap(s.id, childKeys[j]!, c, false)));
    });
    const make = doc.getMap<string>(MAKE);
    if (content.make) make.set('spec', JSON.stringify(content.make));
    else make.delete('spec');
  });
}

/** Where "add after this node" lands: right after it among its siblings. */
export function targetAfter(doc: Y.Doc, nodeId: string | null): InsertTarget {
  const steps = outline(doc);
  if (nodeId === null) return { parent: null, index: steps.length };
  const si = steps.findIndex((s) => s.id === nodeId);
  if (si >= 0) return { parent: null, index: si + 1 };
  for (const s of steps) {
    const ci = s.children.findIndex((c) => c.id === nodeId);
    if (ci >= 0) return { parent: s.id, index: ci + 1 };
  }
  return { parent: null, index: steps.length };
}
