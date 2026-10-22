// NFR-03 chaos test (§18 T-SYNC): three devices, two of them other people, make 1,000 changes and
// attach 50 photos to one run while their connections drop at random. Responses get lost (so the
// device resends everything it isn't sure about), devices go offline and come back with a
// backlog, and batches arrive out of order between devices. Afterwards nothing may be missing.

import { createHash } from 'node:crypto';
import { describe, expect, it } from 'vitest';
import { uuidv7 } from '../web/src/lib/ids';
import type { EventBody, EventDraft } from '../web/src/lib/run/events';
import { BASE, Client, email } from './client';
import { device, lockedProcedure, startRun } from './fixtures';

/** Deterministic, so a failure can be replayed (mulberry32). */
function rng(seed: number) {
  return () => {
    seed = (seed + 0x6d2b79f5) | 0;
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const EVENTS = 1_000;
const IMAGES = 50;

interface Device {
  client: Client;
  factory: ReturnType<typeof device>;
  /** Made on the device, not yet confirmed by the server (the outbox). */
  outbox: EventDraft[];
  offlineRounds: number;
}

describe('NFR-03 chaos', () => {
  it('nfr_03_no_event_or_image_is_lost', { timeout: 600_000 }, async () => {
    const random = rng(20261022);
    const pick = <T>(xs: readonly T[]) => xs[Math.floor(random() * xs.length)]!;

    const owner = await Client.login(email('umd.edu', 'chaos-owner'), 'Chaos Owner');
    const p = await lockedProcedure(owner, 'Chaos');
    const others = await Promise.all([email('umd.edu', 'chaos-a'), email('example.org', 'chaos-b')].map((e) => Client.login(e)));
    for (const o of others) {
      const me = (await o.get('/api/me')).body.email;
      expect((await owner.post(`/api/procedures/${p.procedureId}/shares`, { kind: 'email', email: me, role: 'editor' })).status).toBeLessThan(300);
    }
    const first = device();
    const { runId, res } = await startRun(owner, first, p, { name: 'Chaos run' });
    expect(res.status).toBe(201);

    const devices: Device[] = [owner, ...others].map((client, i) => ({ client, factory: i === 0 ? first : device(), outbox: [], offlineRounds: 0 }));
    const made: string[] = [];

    // ---- Photos: uploaded with lost responses and retries, then attached by events. ----
    const images: { sha: string; bytes: Uint8Array }[] = [];
    for (let i = 0; i < IMAGES; i++) {
      const bytes = new Uint8Array(1024 + Math.floor(random() * 4096)).map(() => Math.floor(random() * 256));
      const sha = `sha256:${createHash('sha256').update(bytes).digest('hex')}`;
      images.push({ sha, bytes });
      const d = pick(devices);
      // Every photo is sent at least once; a "lost" response means it's sent again.
      do {
        const up = await fetch(`${BASE}/api/images?procedure_id=${p.procedureId}&variant=compressed&sha256=${sha}&width=8&height=8`, {
          method: 'POST',
          headers: { Cookie: d.client.cookie, Origin: BASE, 'Content-Type': 'image/jpeg' },
          body: bytes,
        });
        expect([200, 201]).toContain(up.status);
      } while (random() < 0.3);
    }

    // ---- Changes, made on whichever device, in random order. ----
    const bodies = (i: number): EventBody => {
      const img = images[Math.floor(i / 6) % IMAGES]!;
      switch (i % 6) {
        case 0:
          return { type: 'verify.checkbox_set', payload: { node_id: p.s2, verification_id: p.chk, checked: random() < 0.5 } };
        case 1:
          return { type: 'verify.number_set', payload: { node_id: p.s1, verification_id: p.num, value: (random() * 3).toFixed(2) } };
        case 2:
          return { type: 'verify.text_committed', payload: { node_id: p.s1a, verification_id: p.txt, text: `lot ${i}` } };
        case 3:
          return { type: 'verify.image_added', payload: { node_id: p.s3, verification_id: p.img, image: { sha256: img.sha, thumb_sha256: img.sha, full_sha256: null } } };
        case 4:
          return { type: 'comment.added', payload: { node_id: pick([p.s1, p.s2, p.s3]), comment_id: uuidv7(), text: `note ${i}`, images: [] } };
        default:
          return { type: pick(['node.completed', 'node.undone'] as const), payload: { node_id: pick([p.s1a, p.s2, p.s3]) } };
      }
    };
    const order = [...Array(EVENTS).keys()];
    for (let i = 0; i < EVENTS; i++) {
      const d = pick(devices);
      const draft = d.factory.make(runId, bodies(order[i]!)) as EventDraft;
      d.outbox.push(draft);
      made.push(draft.id);

      // Now and then a device tries to sync what it has.
      if (random() < 0.15) await sync(d);
    }
    // Everyone reconnects for good and drains their outbox.
    for (const d of devices) d.offlineRounds = 0;
    for (let tries = 0; devices.some((d) => d.outbox.length) && tries < 50; tries++) for (const d of devices) await sync(d, true);

    async function sync(d: Device, reliable = false) {
      if (!reliable && d.offlineRounds > 0) {
        d.offlineRounds--;
        return;
      }
      if (!reliable && random() < 0.1) {
        d.offlineRounds = 1 + Math.floor(random() * 8); // drops off the network for a while
        return;
      }
      // Send the oldest unconfirmed changes, in order, as the outbox does.
      const batch = d.outbox.slice(0, 1 + Math.floor(random() * 120));
      const r = await d.client.post(`/api/runs/${runId}/events`, { events: batch, connect_wall_ms: Date.now() });
      if (r.status !== 200) throw new Error(`sync failed: ${r.status} ${JSON.stringify(r.body)}`);
      if (!reliable && random() < 0.3) return; // the response never arrived: all of it gets resent
      const done = new Set((r.body.results as { id: string; status: string }[]).filter((x) => x.status !== 'invalid').map((x) => x.id));
      const invalid = (r.body.results as { id: string; status: string; reason?: string }[]).filter((x) => x.status === 'invalid');
      expect(invalid, JSON.stringify(invalid)).toEqual([]);
      d.outbox = d.outbox.filter((e) => !done.has(e.id));
    }

    // ---- Nothing lost. ----
    expect(devices.map((d) => d.outbox.length)).toEqual([0, 0, 0]);
    const history = (await owner.get(`/api/runs/${runId}/events`)).body;
    const stored = new Set((history.events as { id: string }[]).map((e) => e.id));
    const missing = made.filter((id) => !stored.has(id));
    expect(missing).toEqual([]);
    expect(history.events).toHaveLength(EVENTS + 1); // plus run.created; duplicates stored once
    expect(history.chain.ok).toBe(true);

    for (const { sha, bytes } of images) {
      const r = await fetch(`${BASE}/api/images/${sha}`, { headers: { Cookie: owner.cookie } });
      expect(r.status, sha).toBe(200);
      expect(new Uint8Array(await r.arrayBuffer())).toEqual(bytes);
    }
    const run = (await owner.get(`/api/runs/${runId}`)).body.run;
    const attached = new Set(run.state.verifications[p.img].images.map((a: { image: { sha256: string } }) => a.image.sha256));
    expect(attached.size).toBe(IMAGES);
  });
});
