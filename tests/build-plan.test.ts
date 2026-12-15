import { describe, expect, it } from 'vitest';
import { Client, email } from './client';
import { inv, line, procedure, spec, workspace } from './make-fixtures';

// v0.3 BOM-09: the part page's build timeline: how long a part would take to build if started
// today, from its BOM, the procedures that make each part, lead times and stock on hand.

/**
 * Flight computer = 1 board + 4 screws. Board = 1 PCB (bought, 14-day lead time) + 1 MCU (bought,
 * no lead time). "Assemble" makes 1 flight computer per run in 6 h; "Populate" makes 4 boards per
 * run in 10 h, and the board's own lead time is 3 days. 100 screws are in stock.
 */
async function shop() {
  const w = await workspace();
  const { c, ws, part, lock, add } = w;
  const pcb = await part({ kind: 'catalogue', name: 'FC PCB', tracking: 'none' });
  await c.patch(inv(ws, `parts/${pcb.id}`), { field: 'lead_days', value: '14' });
  const mcu = await part({ kind: 'catalogue', name: 'MCU', tracking: 'none' });
  const screw = await part({ kind: 'catalogue', name: 'M3 screw', tracking: 'none' });
  await add({ part_id: screw.id, qty: '100' });
  let board = await part({ kind: 'designed', name: 'FC board', tracking: 'serial' });
  await c.put(inv(ws, `parts/${board.id}/revisions/${board.revisions[0].id}/bom`), { lines: [{ child_part_id: pcb.id, qty: '1' }, { child_part_id: mcu.id, qty: '1' }] });
  await c.patch(inv(ws, `parts/${board.id}`), { field: 'lead_days', value: '3' });
  board = await lock(board);
  let fc = await part({ kind: 'designed', name: 'Flight computer', tracking: 'serial' });
  await c.put(inv(ws, `parts/${fc.id}/revisions/${fc.revisions[0].id}/bom`), {
    lines: [
      { child_part_id: board.id, child_revision_id: board.revisions[0].id, qty: '1' },
      { child_part_id: screw.id, qty: '4' },
    ],
  });
  fc = await lock(fc);
  const populate = await procedure(c, ws, spec({ outputs: [line(board, '4')], build_hours: '10' }));
  expect((await c.post(`/api/revisions/${populate.revisionId}/lock`)).status).toBe(200);
  const assemble = await procedure(c, ws, spec({ outputs: [line(fc, '1')], build_hours: '6' }));
  expect((await c.post(`/api/revisions/${assemble.revisionId}/lock`)).status).toBe(200);
  return { ...w, pcb, mcu, screw, board, fc, populate, assemble };
}

const byPart = (rows: any[], id: string) => rows.find((r) => r.part_id === id);

describe('build timeline (BOM-09)', () => {
  it('works out what to make, buy and take from stock, forward from today, with the longest chain', async () => {
    const { c, ws, fc, board, pcb, mcu, screw, assemble, populate } = await shop();
    const url = (q: string) => inv(ws, `parts/${fc.id}/revisions/${fc.revisions[0].id}/build-plan?${q}`);
    const r = await c.get(url('qty=2&today=2027-01-04'));
    expect(r.status, JSON.stringify(r.body)).toBe(200);
    const rows = r.body.rows as any[];
    // PCB 14 days → board 3 days → assembly 2 days (12 h at 8 h a day): done Jan 23, 19 days.
    expect(r.body).toMatchObject({ today: '2027-01-04', done: '2027-01-23', days: 19, hours: '22' });
    expect(byPart(rows, pcb.id)).toMatchObject({ kind: 'buy', qty: '4', days: 14, start: '2027-01-04', end: '2027-01-18', critical: true });
    expect(byPart(rows, board.id)).toMatchObject({ kind: 'make', runs: 1, qty: '4', days: 3, start: '2027-01-18', end: '2027-01-21', critical: true, depth: 1 });
    expect(byPart(rows, board.id).maker.procedure_id).toBe(populate.procedureId);
    expect(byPart(rows, fc.id)).toMatchObject({ kind: 'make', runs: 2, hours: '12', days: 2, start: '2027-01-21', end: '2027-01-23', critical: true });
    expect(byPart(rows, fc.id).maker).toMatchObject({ procedure_id: assemble.procedureId, code: expect.stringMatching(/^P\d{5}$/) });
    // The MCU has no lead time: flagged and assumed two weeks, as long as the PCB, so it's on the
    // longest chain too.
    expect(byPart(rows, mcu.id)).toMatchObject({ kind: 'buy', days: 14, end: '2027-01-18', critical: true, flags: ['no_lead_time'] });
    // Screws are in stock: ready today.
    expect(byPart(rows, screw.id)).toMatchObject({ kind: 'stock', need: '8', in_stock: '8', start: '2027-01-04', end: '2027-01-04' });
    // Without counting stock the screws are bought too (no lead time either).
    const all = (await c.get(url('qty=2&stock=0&today=2027-01-04'))).body.rows;
    expect(byPart(all, screw.id)).toMatchObject({ kind: 'buy', qty: '8' });
    // One is the default.
    expect(byPart((await c.get(url('today=2027-01-04'))).body.rows, fc.id)).toMatchObject({ runs: 1, days: 1 });
    // Bad input.
    expect((await c.get(url('qty=0'))).status).toBe(400);
    expect((await c.get(inv(ws, `parts/${fc.id}/revisions/nope/build-plan`))).status).toBe(404);
  });

  it('names the procedure that makes an earlier revision when none makes this one (MAKE-01)', async () => {
    const { c, ws, fc, assemble, lock } = await shop();
    const withB = await lock((await c.post(inv(ws, `parts/${fc.id}/revisions`), {})).body.part);
    const revB = withB.revisions.find((r: any) => r.letter === 'B');
    const r = await c.get(inv(ws, `parts/${fc.id}/revisions/${revB.id}/build-plan?today=2027-01-04`));
    expect(r.status, JSON.stringify(r.body)).toBe(200);
    const row = byPart(r.body.rows, fc.id);
    expect(row.flags).toContain('no_procedure');
    expect(row.other_makers).toEqual([
      expect.objectContaining({ procedure_id: assemble.procedureId, letter: 'A', makes_letter: 'A', wanted_letter: 'B', code: expect.stringMatching(/^P\d{5}$/) }),
    ]);
    // Rev A is made, so names nothing.
    const a = await c.get(inv(ws, `parts/${fc.id}/revisions/${fc.revisions[0].id}/build-plan?today=2027-01-04`));
    expect(byPart(a.body.rows, fc.id).other_makers).toBeUndefined();
  });

  it('viewers can see it; people outside the workspace cannot', async () => {
    const { c, ws, fc } = await shop();
    const viewerEmail = email('umd.edu');
    await c.post(`/api/workspaces/${ws}/members`, { email: viewerEmail, role: 'viewer' });
    const viewer = await Client.login(viewerEmail, 'Viewer');
    const path = inv(ws, `parts/${fc.id}/revisions/${fc.revisions[0].id}/build-plan`);
    expect((await viewer.get(path)).status).toBe(200);
    const outsider = await Client.login(email('umd.edu'), 'Outsider');
    expect((await outsider.get(path)).status).toBe(403);
  });
});
