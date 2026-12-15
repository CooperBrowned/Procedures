import { describe, expect, it } from 'vitest';
import { Client, email } from './client';
import { inv, workspace } from './make-fixtures';

// RAW-16: before a raw material is made, the ones that are probably it already: the same shape
// (or both liquids) and a name that says the same material.

describe('similar materials (RAW-16)', () => {
  it('finds the same material by another name, shape for shape; never another grade', async () => {
    const { c, ws, part } = await workspace();
    const block = await part({ kind: 'raw', name: '6061 Rectangular Stock', shape: 'block', tracking: 'lot', category_id: '' });
    const plate = await part({ kind: 'raw', name: '6061 Plate Stock', shape: 'plate', tracking: 'lot', category_id: '' });
    const bar7075 = await part({ kind: 'raw', name: '7075 bar', shape: 'block', tracking: 'lot', category_id: '' });
    const epoxy = await part({ kind: 'raw', name: 'West System epoxy', form: 'liquid', tracking: 'lot', category_id: '' });
    const pla = await part({ kind: 'raw', name: 'PLA 1.75 mm black', form: 'filament', tracking: 'lot', category_id: '' });
    const find = async (name: string, shape: string) => {
      const r = await c.get(inv(ws, `parts/similar-materials?${new URLSearchParams({ name, shape })}`));
      expect(r.status, JSON.stringify(r.body)).toBe(200);
      return (r.body.parts as any[]).map((p) => p.id);
    };
    // Plain "aluminum" could be either aluminum block, but not the plate.
    expect((await find('Aluminum', 'block')).sort()).toEqual([block.id, bar7075.id].sort());
    // A grade picks its own.
    expect(await find('Aluminum 6061-T6511', 'block')).toEqual([block.id]);
    expect(await find('AL7075T7351', 'block')).toEqual([bar7075.id]);
    expect(await find('aluminium 6061-T6', 'plate')).toEqual([plate.id]);
    expect(await find('Alumnium 6061', 'block')).toEqual([block.id]);
    // Another grade, another shape, another material: nothing.
    expect(await find('7075', 'plate')).toEqual([]);
    expect(await find('6061', 'tube')).toEqual([]);
    expect(await find('4130 steel', 'block')).toEqual([]);
    // Liquids against liquids.
    expect(await find('Epoxy resin', 'liquid')).toEqual([epoxy.id]);
    expect(await find('Epoxy resin', 'block')).toEqual([]);
    // RAW-17: filament against filament, never a liquid (neither has a shape).
    expect(await find('PLA black', 'filament')).toEqual([pla.id]);
    expect(await find('PLA black', 'liquid')).toEqual([]);
    expect(await find('Epoxy resin', 'filament')).toEqual([]);
    const hit = (await c.get(inv(ws, `parts/similar-materials?name=6061&shape=block`))).body.parts[0];
    expect(hit).toMatchObject({ name: '6061 Rectangular Stock', ipn: expect.stringMatching(/^M\d{5}$/), obsolete: false, shape: 'block' });
    // Voided parts don't count.
    expect((await c.post(inv(ws, `parts/${block.id}/void`), { ipn: hit.ipn, reason: 'duplicate' })).status).toBe(200);
    expect(await find('Aluminum', 'block')).toEqual([bar7075.id]);
  });

  it('is for the workspace only', async () => {
    const { ws } = await workspace();
    const outsider = await Client.login(email('umd.edu'), 'Outsider');
    expect((await outsider.get(inv(ws, 'parts/similar-materials?name=6061&shape=block'))).status).toBe(403);
  });
});
