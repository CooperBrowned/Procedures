import { describe, expect, it } from 'vitest';
import { Client, email } from './client';
import { inv, workspace } from './make-fixtures';

// NFR-07: several reads in one request, each answered exactly as if it were asked alone.

describe('batched reads (NFR-07)', () => {
  it('answers each path in order, the same as asked alone', async () => {
    const { c, ws } = await workspace();
    const paths = ['/api/me', '/api/workspaces', `/api/workspaces/${ws}`, inv(ws, 'tree'), '/api/workspaces/nope', inv(ws, 'parts/nope')];
    const r = await c.post('/api/batch', { paths });
    expect(r.status, JSON.stringify(r.body)).toBe(200);
    const results = r.body.results as { status: number; body: any }[];
    expect(results).toHaveLength(paths.length);
    for (const [i, p] of paths.entries()) {
      const alone = await c.get(p);
      expect(results[i]!.status, p).toBe(alone.status);
      if (alone.status === 200 && p !== inv(ws, 'tree')) expect(results[i]!.body, p).toEqual(alone.body);
    }
    expect(results[3]!.body.tree.categories.map((x: any) => x.id).sort()).toEqual(['e', 'e-pw']);
  });

  it('checks each path for the caller: another user and nobody get what they would alone', async () => {
    const { ws } = await workspace();
    const other = await Client.login(email('umd.edu'), 'Outsider');
    const r = await other.post('/api/batch', { paths: [`/api/workspaces/${ws}`, inv(ws, 'tree'), '/api/me'] });
    expect(r.status).toBe(200);
    expect(r.body.results.map((x: any) => x.status)).toEqual([(await other.get(`/api/workspaces/${ws}`)).status, (await other.get(inv(ws, 'tree'))).status, 200]);
    expect(r.body.results[0].status).not.toBe(200);
    expect(r.body.results[1].status).not.toBe(200);
    const anon = await Client.anonymous().post('/api/batch', { paths: ['/api/me', '/api/workspaces'] });
    expect(anon.body.results.map((x: any) => x.status)).toEqual([401, 401]);
  });

  it('only reads API paths on this site, a few at a time, from this site', async () => {
    const c = await Client.login(email('umd.edu'));
    for (const paths of [['/api/batch'], ['/auth/logout'], ['//evil.example/api/me'], ['/api/images/sha256:' + '0'.repeat(64)], ['/api/runs/x/ws'], [], Array(13).fill('/api/me')]) {
      const r = await c.post('/api/batch', { paths });
      expect(r.status, JSON.stringify(paths)).toBe(400);
    }
    // SEC-05: a POST from another site is refused before anything is read.
    const cross = await c.req('POST', '/api/batch', { paths: ['/api/me'] }, { Origin: 'https://evil.example' });
    expect(cross.status).toBe(403);
  });
});
