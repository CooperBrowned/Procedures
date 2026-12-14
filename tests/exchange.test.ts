import { createHash, randomBytes } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { initSync, render_markdown } from '../web/src/lib/core/pkg/procedures_core.js';
import { BASE, Client, email, sql } from './client';
import { lockedProcedure, type Locked } from './fixtures';

// The browser's renderer (procedures-core compiled to wasm by `npm --prefix web run build:core`).
initSync({ module: readFileSync(join(__dirname, '..', 'web', 'src', 'lib', 'core', 'pkg', 'procedures_core_bg.wasm')) });

let owner: Client;
let p: Locked;

beforeAll(async () => {
  owner = await Client.login(email('umd.edu'), 'Exporter');
  p = await lockedProcedure(owner, 'Export me');
});

const ZIP_LINKS = { prefix: 'images/', suffix: '.jpg' };

function render(content: unknown, meta: Record<string, unknown> = {}, extras: unknown = {}) {
  return render_markdown(
    JSON.stringify({ kind: 'revision', procedure: 'Export me', revision: 'A', ...meta }),
    JSON.stringify(content),
    JSON.stringify(ZIP_LINKS),
    JSON.stringify(extras),
  );
}

const importMd = (c: Client, md: string, query = '') => c.req('POST', `/api/import${query}`, md);

async function draftContent(c: Client, procedureId: string) {
  const rev = (await c.get(`/api/procedures/${procedureId}`)).body.revisions[0];
  return (await c.get(`/api/revisions/${rev.id}`)).body;
}

const procedureCount = (ownerId: string) => Number(sql<{ c: number }>(`SELECT COUNT(*) AS c FROM procedures WHERE owner_id = '${ownerId}'`)[0]!.c);

describe('export and import (M8)', () => {
  it('EXP-04/05 a locked revision exported, imported and exported again is identical', async () => {
    const locked = (await owner.get(`/api/revisions/${p.revisionId}`)).body;
    const first = render(locked.content, { hash: locked.content_hash });
    const res = await importMd(owner, first);
    expect(res.status, JSON.stringify(res.body)).toBe(201);
    expect(res.body.letter).toBe('A');

    const draft = await draftContent(owner, res.body.id);
    expect(draft.state).toBe('draft');
    expect(draft.procedure_title).toBe('Export me');
    expect(draft.content.steps).toHaveLength(3);
    expect(draft.content.steps[0].children).toHaveLength(1);
    // New ids, same everything else.
    expect(draft.content.steps[0].id).not.toBe(locked.content.steps[0].id);
    const second = render(draft.content, { hash: locked.content_hash });
    expect(second).toBe(first);

    const audit = sql<{ action: string }>(`SELECT action FROM audit_log WHERE procedure_id = '${res.body.id}'`).map((a) => a.action);
    expect(audit).toEqual(expect.arrayContaining(['procedure.imported', 'revision.created']));
  });

  it('EXP-04 imports land in the chosen workspace and category, only where the importer can edit', async () => {
    const ws = (await owner.post('/api/workspaces', { name: 'Imports' })).body.id as string;
    await owner.put(`/api/workspaces/${ws}/inv/tree`, { level_widths: [1], categories: [{ id: 'imp', parent_id: null, code: 'I', name: 'Imported' }] });
    const md = render({ steps: [] });
    const res = await importMd(owner, md, `?workspace_id=${ws}&category_id=imp`);
    expect(res.status).toBe(201);
    expect((await owner.get(`/api/procedures/${res.body.id}`)).body).toMatchObject({ category_id: 'imp', workspace: { id: ws } });
    expect((await importMd(owner, md, `?workspace_id=${ws}&category_id=nope`)).status).toBe(400);

    const stranger = await Client.login(email('example.org', 'importer'));
    expect([403, 404]).toContain((await importMd(stranger, md, `?workspace_id=${ws}`)).status);
  });

  it('EXP-04 run exports are refused', async () => {
    const md = render({ steps: [] }, { kind: 'run', extra: [['run', 'Run 1']] }, { tail: '## History' });
    const res = await importMd(owner, md);
    expect(res.status).toBe(422);
    expect(res.body.errors[0].message).toMatch(/run export/);
  });

  it('EXP-06 malformed input gives line-numbered errors and creates nothing', async () => {
    const me = (await owner.get('/api/me')).body.id;
    const before = procedureCount(me);
    const md = '---\nformat: procedures/v1\nkind: revision\nprocedure: "Broken"\n---\n\n# Broken — Rev A\n\n## 1. Fine\n\n## 3. Skipped a number\n\n```verify\n- type: number\n  min: x\n```\n';
    const res = await importMd(owner, md);
    expect(res.status).toBe(422);
    expect(res.body.errors).toEqual(
      expect.arrayContaining([expect.objectContaining({ line: 11 }), expect.objectContaining({ line: 15, message: expect.stringMatching(/not a number/) })]),
    );
    expect(procedureCount(me)).toBe(before);
    expect((await importMd(owner, 'just some text')).status).toBe(422);
  });

  it('EXP-03/04 images the importer can see are attached; others are reported missing', async () => {
    const withPhoto = (await owner.post('/api/procedures', { title: 'Has a photo' })).body.id;
    const bytes = new Uint8Array(randomBytes(2048));
    const hex = createHash('sha256').update(bytes).digest('hex');
    const up = await fetch(`${BASE}/api/images?procedure_id=${withPhoto}&variant=compressed&sha256=sha256:${hex}&width=4&height=4`, {
      method: 'POST',
      headers: { Cookie: owner.cookie, Origin: BASE, 'Content-Type': 'image/jpeg' },
      body: bytes,
    });
    expect(up.status).toBe(201);
    const unknown = 'b'.repeat(64);
    const md = `---\nformat: procedures/v1\nkind: revision\nprocedure: "Photos"\n---\n# Photos — Rev A\n## 1. Look\n\n![Known](images/${hex}.jpg)\n![Unknown](https://elsewhere.example/api/images/sha256:${unknown})\n`;
    const res = await importMd(owner, md);
    expect(res.status, JSON.stringify(res.body)).toBe(201);
    expect(res.body.missing_images).toEqual([`sha256:${unknown}`]);
    const draft = await draftContent(owner, res.body.id);
    expect(draft.content.steps[0].images.map((i: { sha256: string }) => i.sha256)).toEqual([`sha256:${hex}`, `sha256:${unknown}`]);
    expect(draft.content.steps[0].instructions).toContain(`(/api/images/sha256:${hex})`);
    // The new procedure's viewers can see the attached image.
    const img = await fetch(`${BASE}/api/images/sha256:${hex}`, { headers: { Cookie: owner.cookie } });
    expect(img.status).toBe(200);
  });

  it('AUD-01 exports are recorded, for viewers only', async () => {
    expect((await owner.post(`/api/revisions/${p.revisionId}/exported?format=md`)).status).toBe(200);
    const activity = (await owner.get(`/api/procedures/${p.procedureId}/activity`)).body.map((a: { action: string }) => a.action);
    expect(activity).toContain('revision.exported');
    const stranger = await Client.login(email('example.org', 'nosy'));
    expect([403, 404]).toContain((await stranger.post(`/api/revisions/${p.revisionId}/exported`)).status);
  });
});
