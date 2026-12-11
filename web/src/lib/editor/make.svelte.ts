// MAKE-01..05: the editor's view of what a procedure makes and uses, shared by the Parts panel
// and the part and number checks that link to an input.
import { getContext, setContext } from 'svelte';
import type { MakeDerived } from '../inventory/api';
import type { MakeSpec } from './content';

export interface InputOption {
  part_id: string;
  name: string;
  unit: string | null;
}

export class MakeState {
  spec = $state<MakeSpec | null>(null);
  derived = $state<MakeDerived | null>(null);
  /** Inputs that part and number checks link to (MAKE-04/05). */
  checks = $state<string[]>([]);
  constructor(public workspaceId: string | null) {}

  /** What a check can link to: every input, once per part. */
  get inputs(): InputOption[] {
    const seen = new Map<string, InputOption>();
    for (const i of this.derived?.inputs ?? []) if (!seen.has(i.part_id)) seen.set(i.part_id, { part_id: i.part_id, name: i.name ?? 'Unknown part', unit: i.unit });
    const s = this.spec;
    if (s) for (const l of [...s.materials, ...s.installs, ...s.uninstalls]) if (!seen.has(l.part_id)) seen.set(l.part_id, { part_id: l.part_id, name: l.name, unit: null });
    return [...seen.values()];
  }
}

const KEY = Symbol('make');
export const provideMake = (m: MakeState) => setContext(KEY, m) as MakeState;
export const useMake = () => getContext<MakeState | undefined>(KEY);
