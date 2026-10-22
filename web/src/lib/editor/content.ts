// Revision content as the server stores it (procedures-core/src/revision.rs). Locked revisions,
// runs, exports and the clipboard all use this shape.

export type VerificationKind =
  | { type: 'checkbox' }
  | { type: 'text' }
  | { type: 'image' }
  | { type: 'number'; min: string | null; max: string | null; unit: string | null; target: string | null; decimals: number | null };

export type VerificationType = VerificationKind['type'];

export interface VerificationDef {
  id: string;
  label: string;
  optional: boolean;
  kind: VerificationKind;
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

export interface RevisionContent {
  steps: NodeDef[];
}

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
};

/** One-line description of a number verification's range, e.g. "1.0 – 2.5 Ω". */
export function rangeText(kind: VerificationKind): string {
  if (kind.type !== 'number') return '';
  const unit = kind.unit ? ` ${kind.unit}` : '';
  if (kind.min && kind.max) return `${kind.min} – ${kind.max}${unit}`;
  if (kind.min) return `≥ ${kind.min}${unit}`;
  if (kind.max) return `≤ ${kind.max}${unit}`;
  return unit.trim();
}
