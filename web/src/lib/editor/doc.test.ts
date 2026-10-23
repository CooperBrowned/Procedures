import { describe, expect, it } from 'vitest';
import * as Y from 'yjs';
import type { NodeDef } from './content';
import { addNode, addVerification, deleteNodes, demote, insertNodes, moveNode, nodesOf, nodeTouched, nudgeNode, promote, replaceContent, toContent } from './doc';
import { createUndoManager } from './undo';

const sync = (a: Y.Doc, b: Y.Doc) => {
  Y.applyUpdate(b, Y.encodeStateAsUpdate(a, Y.encodeStateVector(b)));
  Y.applyUpdate(a, Y.encodeStateAsUpdate(b, Y.encodeStateVector(a)));
};

const setTitle = (doc: Y.Doc, id: string, title: string) => {
  const t = nodesOf(doc).get(id)!.get('title') as Y.Text;
  t.delete(0, t.length);
  t.insert(0, title);
};

const titles = (doc: Y.Doc) => toContent(doc).steps.map((s) => [s.title, s.children.map((c) => c.title)]);

describe('draft document', () => {
  it('EDIT-01/04 builds a two-level outline in order', () => {
    const doc = new Y.Doc();
    const a = addNode(doc, null);
    const b = addNode(doc, null);
    const a1 = addNode(doc, a);
    setTitle(doc, a, 'A');
    setTitle(doc, b, 'B');
    setTitle(doc, a1, 'A1');
    expect(titles(doc)).toEqual([
      ['A', ['A1']],
      ['B', []],
    ]);
  });

  it('EDIT-03 demote/promote and the blocked demote', () => {
    const doc = new Y.Doc();
    const a = addNode(doc, null);
    const b = addNode(doc, null);
    addNode(doc, b);
    setTitle(doc, a, 'A');
    setTitle(doc, b, 'B');
    expect(demote(doc, a)).toMatch(/no step above/);
    expect(demote(doc, b)).toMatch(/has substeps/);
    const c = addNode(doc, null);
    setTitle(doc, c, 'C');
    expect(demote(doc, c)).toBeNull();
    expect(titles(doc)[1]).toEqual(['B', ['', 'C']]);
    expect(promote(doc, c)).toBeNull();
    expect(titles(doc).map((t) => t[0])).toEqual(['A', 'B', 'C']);
  });

  it('EDIT-14 a concurrent move and title edit both survive', () => {
    const a = new Y.Doc();
    const x = addNode(a, null);
    const y = addNode(a, null);
    setTitle(a, x, 'X');
    setTitle(a, y, 'Y');
    const b = new Y.Doc();
    sync(a, b);
    moveNode(a, x, null, 2); // A moves X to the end
    (nodesOf(b).get(x)!.get('title') as Y.Text).insert(1, '!'); // B edits X's title
    sync(a, b);
    expect(titles(a)).toEqual(titles(b));
    expect(titles(a).map((t) => t[0])).toEqual(['Y', 'X!']);
  });

  it('EDIT-08 any mix of verifications, required by default (EDIT-09)', () => {
    const doc = new Y.Doc();
    const n = addNode(doc, null);
    for (const t of ['image', 'image', 'number', 'text', 'checkbox'] as const) addVerification(doc, n, t);
    const v = toContent(doc).steps[0]!.verifications;
    expect(v.map((x) => x.kind.type)).toEqual(['image', 'image', 'number', 'text', 'checkbox']);
    expect(v.every((x) => !x.optional)).toBe(true);
  });

  it('EDIT-19/20 paste copies with fresh ids; substeps at step level become steps; nested steps refused as substeps', () => {
    const doc = new Y.Doc();
    const s = addNode(doc, null);
    const nested: NodeDef = {
      id: 'old',
      title: 'Has kids',
      instructions: '',
      images: [],
      verifications: [{ id: 'v-old', label: 'L', optional: false, kind: { type: 'checkbox' } }],
      children: [{ id: 'kid', title: 'Kid', instructions: '', images: [], verifications: [], children: [] }],
    };
    expect(insertNodes(doc, [nested], { parent: s, index: 0 })).toMatch(/can’t be pasted as substeps/);
    expect(insertNodes(doc, [nested], { parent: null, index: 1 })).toBeNull();
    const content = toContent(doc);
    expect(content.steps[1]!.title).toBe('Has kids');
    expect(content.steps[1]!.id).not.toBe('old');
    expect(content.steps[1]!.verifications[0]!.id).not.toBe('v-old');
    expect(content.steps[1]!.children[0]!.title).toBe('Kid');
  });

  it('EDIT-17 restore replaces content as a new edit', () => {
    const doc = new Y.Doc();
    const a = addNode(doc, null);
    setTitle(doc, a, 'Before');
    const snapshot = toContent(doc);
    setTitle(doc, a, 'After');
    addNode(doc, null);
    replaceContent(doc, snapshot);
    expect(toContent(doc)).toEqual(snapshot);
  });

  it('EDIT-03 nudge moves a step or substep one place among its siblings', () => {
    const doc = new Y.Doc();
    const a = addNode(doc, null);
    const b = addNode(doc, null);
    const b1 = addNode(doc, b);
    const b2 = addNode(doc, b);
    setTitle(doc, a, 'A');
    setTitle(doc, b, 'B');
    setTitle(doc, b1, 'B1');
    setTitle(doc, b2, 'B2');
    nudgeNode(doc, b, -1);
    nudgeNode(doc, b2, -1);
    nudgeNode(doc, a, 1); // already last: stays
    expect(titles(doc)).toEqual([
      ['B', ['B2', 'B1']],
      ['A', []],
    ]);
  });

  it('EDIT-13 each undo step knows which step it changed, so undo can go there', () => {
    const doc = new Y.Doc();
    const a = addNode(doc, null);
    const b = addNode(doc, null);
    const b1 = addNode(doc, b);
    const m = createUndoManager(nodesOf(doc));
    const seen: (string | null)[] = [];
    m.on('stack-item-added', (e) => seen.push(nodeTouched(doc, e.changedParentTypes)));
    setTitle(doc, b1, 'typed');
    m.stopCapturing();
    moveNode(doc, a, null, 1);
    m.stopCapturing();
    deleteNodes(doc, [b]);
    expect(seen.slice(0, 2)).toEqual([b1, a]);
    // A deleted step and its substeps can't be told apart any more; any of them will do.
    expect([b, b1]).toContain(seen[2]);
  });
});
