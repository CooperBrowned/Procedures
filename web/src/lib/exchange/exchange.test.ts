import { describe, expect, it } from 'vitest';
import { parseCsv, toCsv } from './csv';
import { guess, mapRows, PRESETS } from './presets';

const preset = (id: string) => PRESETS.find((p) => p.id === id)!;

describe('CSV (TRC-05/06)', () => {
  it('round-trips quotes, commas, newlines and guards formulas', () => {
    const text = toCsv([
      ['Name', 'Note'],
      ['Resistor, 10k', 'say "hi"\nthere'],
      ['=SUM(A1)', '-5'],
    ]);
    expect(text).toBe('Name,Note\r\n"Resistor, 10k","say ""hi""\nthere"\r\n\'=SUM(A1),-5\r\n');
    expect(parseCsv(text)).toEqual([
      ['Name', 'Note'],
      ['Resistor, 10k', 'say "hi"\nthere'],
      ["'=SUM(A1)", '-5'],
    ]);
    expect(parseCsv('\uFEFFa;b\n1;2\n\n')).toEqual([
      ['a', 'b'],
      ['1', '2'],
    ]);
  });

  it('KiCad and InvenTree presets map their columns', () => {
    const kicad = parseCsv('"Reference","Value","Footprint","Qty","MPN","Manufacturer"\n"R1,R2","10k","Resistor_SMD:R_0603_1608Metric",2,RC0603FR-0710KL,Yageo\n');
    const k = preset('kicad');
    expect(mapRows(k, kicad[0]!, kicad.slice(1), guess(k, kicad[0]!))).toEqual([
      { name: '10k R_0603_1608Metric', description: 'Used at R1,R2', mpn: 'RC0603FR-0710KL', manufacturer: 'Yageo', url: '' },
    ]);
    const inv = parseCsv('ID,Name,IPN,Description,Category Name,Category Path,Units,Trackable,Assembly,Active\n7,Buck converter,PWR-001,3 A buck,General,Power/General,,True,False,True\n8,Board,,,Assemblies,Assemblies,pcs,False,True,True\n');
    const p = preset('inventree-parts');
    expect(mapRows(p, inv[0]!, inv.slice(1), guess(p, inv[0]!))).toEqual([
      { name: 'Buck converter', former_ipn: 'PWR-001', description: '3 A buck', category: 'Power/General', tracking: 'True', kind: 'catalogue', unit: '' },
      { name: 'Board', category: 'Assemblies', tracking: 'False', kind: 'designed', unit: '' },
    ]);
    const st = parseCsv('Part,Part Name,Part IPN,Location Name,Quantity,Batch,Purchase Price\n7,Buck converter,PWR-001,Shelf B,3,,3.10\n');
    const s = preset('inventree-stock');
    expect(mapRows(s, st[0]!, st.slice(1), guess(s, st[0]!))).toEqual([{ name: 'Buck converter', former_ipn: 'PWR-001', location: 'Shelf B', qty: '3', unit_price: '3.10' }]);
  });
});
