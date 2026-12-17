// Revision content as the server stores it (procedures-core/src/revision.rs). Locked revisions,
// runs, exports and the clipboard all use this shape.
import type { Blank } from '../inventory/raw';

export type VerificationKind =
  | { type: 'checkbox' }
  | { type: 'text' }
  | { type: 'image' }
  /** MAKE-04: pick or scan the stock used for an input. */
  | { type: 'part' }
  | { type: 'number'; min: string | null; max: string | null; unit: string | null; target: string | null; decimals: number | null };

export type VerificationType = VerificationKind['type'];

export interface VerificationDef {
  id: string;
  label: string;
  optional: boolean;
  kind: VerificationKind;
  /** MAKE-04/05: the input (part id) a part or number check is linked to. */
  input?: string | null;
}

export interface ImageRef {
  sha256: string;
  alt: string;
}

export interface NodeDef {
  id: string;
  title: string;
  instructions: string;
  images: ImageRef[];
  verifications: VerificationDef[];
  children: NodeDef[];
}

/** MAKE-01/02: one line of what a procedure makes or uses, in the part's canonical unit. */
export interface MakeLine {
  part_id: string;
  revision_id?: string | null;
  qty: string;
  /** STK-15: as written, so a cached revision renders offline. */
  name: string;
  ipn: string;
  /** RAW-09: a raw material's blank; `qty` is then a whole number of blanks. */
  blank?: Blank | null;
}

export interface MakeSpec {
  outputs: MakeLine[];
  materials: MakeLine[];
  installs: MakeLine[];
  uninstalls: MakeLine[];
  build_hours?: string | null;
  /** BOM-10: this procedure's own way for a serial part from its outputs' BOMs, where it differs from the BOM. */
  fit?: { part_id: string; used_up: boolean }[];
}

export const emptyMake = (): MakeSpec => ({ outputs: [], materials: [], installs: [], uninstalls: [], build_hours: null });

export interface RevisionContent {
  steps: NodeDef[];
  /** MAKE-01: absent for procedures that don't touch stock. */
  make?: MakeSpec | null;
}

/** True when a run of this content makes or uses stock (needs the online completion screen). */
export const touchesStock = (c: RevisionContent): boolean =>
  !!c.make && c.make.outputs.length + c.make.materials.length + c.make.installs.length + c.make.uninstalls.length > 0;

/** EDIT-04: "1", "1.2" … in display order. */
export function numbered(content: RevisionContent): { number: string; node: NodeDef; parent: NodeDef | null }[] {
  const out: { number: string; node: NodeDef; parent: NodeDef | null }[] = [];
  content.steps.forEach((step, i) => {
    out.push({ number: `${i + 1}`, node: step, parent: null });
    step.children.forEach((child, j) => out.push({ number: `${i + 1}.${j + 1}`, node: child, parent: step }));
  });
  return out;
}

export const verificationTypeLabel: Record<VerificationType, string> = {
  checkbox: 'Checkbox',
  text: 'Text',
  number: 'Number',
  image: 'Photo',
  part: 'Part used',
};

/** What a check is called where people see it: its label, else its type ("Number", not "Untitled"). */
export const checkName = (v: { label: string; kind: { type: VerificationType } }) => v.label.trim() || verificationTypeLabel[v.kind.type];

/** Per type, so the example fits what the check records. */
export const checkPlaceholder: Record<VerificationType, string> = {
  checkbox: 'Name, e.g. Gloves on',
  text: 'Name, e.g. Weld notes',
  number: 'Name, e.g. Cell voltage',
  image: 'Name, e.g. Finished weld',
  part: 'Name, e.g. Cell used',
};

/** One-line description of a number verification's range, e.g. "1.0 – 2.5 Ω". */
/**
 * What a number verification asks for, in words: "Min: 1 g · Target: 3.8 g · Max: 5 g", any of
 * those that are set, or just "Units: g" when only the unit is. Empty when there's nothing to say.
 */
export function specText(kind: VerificationKind): string {
  if (kind.type !== 'number') return '';
  const unit = kind.unit ? ` ${kind.unit}` : '';
  const parts = (
    [
      ['Min', kind.min],
      ['Target', kind.target],
      ['Max', kind.max],
    ] as const
  )
    .filter(([, v]) => v)
    .map(([label, v]) => `${label}: ${v}${unit}`);
  if (parts.length) return parts.join(' · ');
  return kind.unit ? `Units: ${kind.unit}` : '';
}
