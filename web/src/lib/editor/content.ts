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
