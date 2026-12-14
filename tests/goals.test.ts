import { describe, expect, it } from 'vitest';
import { Client, email } from './client';
import { inv, line, procedure, spec, workspace } from './make-fixtures';

// v0.3 SCHED-01..08: goals, their plan worked out from BOMs, stock and the procedures that make
// each part, scheduled backwards from the due date.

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
  const locked = await c.post(`/api/revisions/${assemble.revisionId}/lock`);
  expect(locked.status).toBe(200);
  return { ...w, pcb, mcu, screw, board, fc, populate, assemble, hash: locked.body.hash as string };
}

const byPart = (rows: any[], id: string) => rows.find((r) => (r.part_id ?? r.row?.part_id) === id && (r.live ?? true));

describe('goals (SCHED-01..08)', () => {
  it('SCHED-02..04 plans a goal: tasks from the BOM, stock subtracted, dates backwards from the due date', async () => {
    const { c, ws, fc, board, pcb, mcu, screw, assemble, populate } = await shop();
    const ask = { part_id: fc.id, qty: '2', due: '2027-03-01' };
    const r = await c.post(`/api/workspaces/${ws}/goals/plan`, ask);
    expect(r.status, JSON.stringify(r.body)).toBe(200);
    const rows = r.body.rows as any[];
    expect(r.body.title).toBe('2 × Flight computer');
    // Assemble: 2 runs of 6 h = 12 h, 2 days at 8 h a day.
    expect(byPart(rows, fc.id)).toMatchObject({ kind: 'make', runs: 2, qty: '2', hours: '12', days: 2, start: '2027-02-27', end: '2027-03-01' });
    expect(byPart(rows, fc.id).maker).toMatchObject({ procedure_id: assemble.procedureId });
    // Populate makes 4 a run: one run; the board's 3-day lead time beats its 10 h.
    expect(byPart(rows, board.id)).toMatchObject({ kind: 'make', runs: 1, qty: '4', days: 3, start: '2027-02-24', end: '2027-02-27', depth: 1 });
    expect(byPart(rows, board.id).maker.procedure_id).toBe(populate.procedureId);
    // The PCB is ordered 14 days before the board starts; 4 of them, for the 4 boards.
    expect(byPart(rows, pcb.id)).toMatchObject({ kind: 'buy', qty: '4', days: 14, start: '2027-02-10', end: '2027-02-24' });
    expect(byPart(rows, mcu.id)).toMatchObject({ kind: 'buy', flags: ['no_lead_time'] });
    // Screws are in stock: no task.
    expect(byPart(rows, screw.id)).toMatchObject({ kind: 'stock', need: '8', in_stock: '8', qty: '0' });
    expect(r.body.warnings).toEqual([]);
    // Make everything: no stock counted.
    const all = (await c.post(`/api/workspaces/${ws}/goals/plan`, { ...ask, use_stock: false })).body.rows;
    expect(byPart(all, screw.id)).toMatchObject({ kind: 'buy', qty: '8' });
    // Bad input.
    expect((await c.post(`/api/workspaces/${ws}/goals/plan`, { ...ask, due: '2027-02-30' })).status).toBe(400);
    expect((await c.post(`/api/workspaces/${ws}/goals/plan`, { ...ask, qty: '0' })).status).toBe(400);
    expect((await c.post(`/api/workspaces/${ws}/goals/plan`, { ...ask, part_id: 'nope' })).status).toBe(404);
  });

  it('SCHED-01/05..08 goals are numbered, tasks numbered in their goal, re-dated, pinned, re-planned', async () => {
    const { c, ws, fc, board, pcb, screw } = await shop();
    const made = await c.post(`/api/workspaces/${ws}/goals`, { part_id: fc.id, qty: '2', due: '2027-03-01', title: 'Flight 3 avionics' });
    expect(made.status, JSON.stringify(made.body)).toBe(201);
    expect(made.body.code).toBe('G00001');
    const id = made.body.id as string;
    const get = async () => (await c.get(`/api/goals/${id}?today=2027-02-25`)).body;
    let g = await get();
    expect(g.goal).toMatchObject({ code: 'G00001', title: 'Flight 3 avionics', qty: '2', due: '2027-03-01', state: 'active', owner_name: 'Maker' });
    // Tasks are numbered TK1, TK2… in plan order; stock rows aren't tasks.
    expect(g.tasks.map((t: any) => [t.number, t.kind])).toEqual([
      [1, 'make'],
      [2, 'make'],
      [3, 'buy'],
      [4, 'buy'],
      [null, 'stock'],
    ]);
    expect(g.tasks.filter((t: any) => t.kind !== 'stock').every((t: any) => t.owner_id === g.goal.owner_id)).toBe(true);

    // The Schedule tab: progress and lateness (today is Feb 25: the board, PCB and MCU should have started).
    let list = (await c.get(`/api/workspaces/${ws}/goals?today=2027-02-25`)).body;
    expect(list).toHaveLength(1);
    expect(list[0]).toMatchObject({ code: 'G00001', tasks: 4, done: 0, late: 3, part_name: 'Flight computer' });

    // SCHED-03: a second goal counting the same screws is warned about.
    const second = await c.post(`/api/workspaces/${ws}/goals`, { part_id: fc.id, qty: '1', due: '2027-04-01' });
    expect(second.body.code).toBe('G00002');
    const g2 = (await c.get(`/api/goals/${second.body.id}`)).body;
    expect(g2.goal.title).toBe('1 × Flight computer');
    expect(g2.warnings).toEqual([{ part_id: screw.id, goals: [{ id, code: 'G00001', title: 'Flight 3 avionics' }] }]);

    // SCHED-08: ordering the PCB counts as done.
    const pcbTask = byPart(g.tasks, pcb.id);
    expect((await c.patch(`/api/goals/${id}/tasks/${pcbTask.id}`, { ordered_on: '2027-02-09' })).status).toBe(200);
    list = (await c.get(`/api/workspaces/${ws}/goals?today=2027-02-25`)).body;
    expect(list.find((x: any) => x.id === id)).toMatchObject({ done: 1, late: 2 });
    const boardTask = byPart(g.tasks, board.id);
    expect((await c.patch(`/api/goals/${id}/tasks/${boardTask.id}`, { ordered_on: '2027-02-09' })).status).toBe(400);

    // SCHED-04: moving the due date moves every task.
    expect((await c.patch(`/api/goals/${id}`, { due: '2027-03-08' })).status).toBe(200);
    g = await get();
    expect(byPart(g.tasks, fc.id)).toMatchObject({ start: '2027-03-06', end: '2027-03-08' });
    expect(byPart(g.tasks, pcb.id)).toMatchObject({ start: '2027-02-17', end: '2027-03-03' });

    // SCHED-07: pinning the board earlier moves what's under it, not what's above.
    expect((await c.patch(`/api/goals/${id}/tasks/${boardTask.id}`, { pinned_end: '2027-02-20' })).status).toBe(200);
    g = await get();
    expect(byPart(g.tasks, board.id)).toMatchObject({ start: '2027-02-17', end: '2027-02-20', pinned_end: '2027-02-20' });
    expect(byPart(g.tasks, pcb.id).end).toBe('2027-02-17');
    expect(byPart(g.tasks, fc.id).end).toBe('2027-03-08');

    // SCHED-06: buy the board instead: its parts leave the plan (kept, not deleted), it keeps TK2.
    expect((await c.patch(`/api/goals/${id}/tasks/${boardTask.id}`, { choice: 'buy' })).status).toBe(200);
    g = await get();
    expect(byPart(g.tasks, board.id)).toMatchObject({ id: boardTask.id, number: 2, kind: 'buy' });
    expect(byPart(g.tasks, pcb.id)).toBeUndefined();
    expect(g.goal.choices).toBe(JSON.stringify({ [g.tasks[1].key]: 'buy' }));
    // And back: the PCB task returns with its number and its ordered date.
    expect((await c.patch(`/api/goals/${id}/tasks/${boardTask.id}`, { choice: null })).status).toBe(200);
    g = await get();
    expect(byPart(g.tasks, pcb.id)).toMatchObject({ id: pcbTask.id, number: 3, ordered_on: '2027-02-09' });

    // Owners must be members; a field nobody knows is refused.
    const outsider = await Client.login(email('umd.edu'), 'Outsider');
    const me = (await outsider.get('/api/me')).body.user?.id ?? (await outsider.get('/api/me')).body.id;
    expect((await c.patch(`/api/goals/${id}/tasks/${boardTask.id}`, { owner_id: me })).status).toBe(400);
    expect((await c.patch(`/api/goals/${id}/tasks/${boardTask.id}`, { colour: 'red' })).status).toBe(400);
    // Outsiders see nothing.
    expect((await outsider.get(`/api/goals/${id}`)).status).toBe(403);

    // SCHED-10: done and cancelled goals keep their plan but can't be re-planned.
    expect((await c.patch(`/api/goals/${id}`, { state: 'cancelled' })).status).toBe(200);
    expect((await c.post(`/api/goals/${id}/replan`, {})).status).toBe(409);
    expect((await c.patch(`/api/goals/${id}`, { state: 'active' })).status).toBe(200);
    expect((await c.post(`/api/goals/${id}/replan`, {})).status).toBe(200);
  });

  it('SCHED-01 viewers see goals; only editors make them', async () => {
    const { c, ws, fc } = await shop();
    const viewerEmail = email('umd.edu');
    await c.post(`/api/workspaces/${ws}/members`, { email: viewerEmail, role: 'viewer' });
    const viewer = await Client.login(viewerEmail, 'Viewer');
    const made = await c.post(`/api/workspaces/${ws}/goals`, { part_id: fc.id, qty: '1', due: '2027-03-01' });
    expect(made.status).toBe(201);
    expect((await viewer.get(`/api/workspaces/${ws}/goals`)).body).toHaveLength(1);
    expect((await viewer.get(`/api/goals/${made.body.id}`)).status).toBe(200);
    expect((await viewer.post(`/api/workspaces/${ws}/goals`, { part_id: fc.id, qty: '1', due: '2027-03-01' })).status).toBe(403);
    expect((await viewer.patch(`/api/goals/${made.body.id}`, { title: 'Mine now' })).status).toBe(403);
    // Viewers can preview plans (it changes nothing).
    expect((await viewer.post(`/api/workspaces/${ws}/goals/plan`, { part_id: fc.id, qty: '1', due: '2027-03-01' })).status).toBe(200);
  });
});
