import { describe, expect, it } from 'vitest';
import { inv, workspace } from './make-fixtures';

// STK-17: a stock item can have a name of its own ("Fin stock"): given when added, changed on
// its page (in its history), found by search, kept by offcuts.

const round = (l: string, d: string) => ({ shape: 'round', l, d });

describe('Stock items with names (STK-17)', () => {
  it('named when added, renamed, searched, and kept by an offcut', async () => {
    const { c, ws, part, add } = await workspace();
    const rod = await part({ kind: 'raw', name: '6061 round', shape: 'round', tracking: 'lot' });
    const screw = await part({ kind: 'catalogue', name: 'M3 screw', tracking: 'lot' });
    const bar = (await add({ part_id: rod.id, qty: '2', size: round('914.4', '25.4'), name: '  Fin stock ' })).body.items[0];
    expect(bar.name).toBe('Fin stock');
    const box = (await add({ part_id: screw.id, qty: '50', name: 'Spare set' })).body.items[0];
    expect(box.name).toBe('Spare set');
    // No name stays none; too long is refused on edit.
    const plain = (await add({ part_id: rod.id, qty: '1', size: round('250', '25.4') })).body.items[0];
    expect(plain.name).toBeUndefined();
    expect((await c.patch(inv(ws, `stock/${plain.id}`), { field: 'name', value: 'x'.repeat(101) })).status).toBe(400);
    expect((await c.patch(inv(ws, `stock/${plain.id}`), { field: 'name', value: 'Nose stock' })).status).toBe(200);
    expect((await c.get(inv(ws, `stock/${plain.id}`))).body.item.name).toBe('Nose stock');
    expect((await c.patch(inv(ws, `stock/${box.id}`), { field: 'name', value: '' })).status).toBe(200);
    expect((await c.get(inv(ws, `stock/${box.id}`))).body.item.name).toBeUndefined();

    // Search finds it by name.
    const found = (await c.get(inv(ws, 'stock?q=fin%20sto'))).body;
    expect(found.map((v: any) => v.item.id)).toEqual([bar.id]);

    // An offcut cut from it keeps the name.
    const r = await c.post(inv(ws, `stock/${bar.id}/cut`), { blank: round('100', '25'), reason: 'Fin' });
    expect(r.status, JSON.stringify(r.body)).toBeLessThan(300);
    const items = (await c.get(inv(ws, `parts/${rod.id}/stock`))).body.items.map((v: any) => v.item);
    const lt1 = items.filter((i: any) => i.lot === 'LT1');
    expect(lt1.map((i: any) => [i.piece ?? 0, i.name]).sort()).toEqual([
      [0, 'Fin stock'],
      [1, 'Fin stock'],
    ]);
  });
});
