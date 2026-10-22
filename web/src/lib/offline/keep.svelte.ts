// OFF-02a: "Keep offline" per procedure and run, on this device only.

import { feedback } from '../ui/feedback.svelte';
import { keepSet, setKeep, syncCache } from './cache';

class KeepOffline {
  procedures = $state<string[]>([]);
  runs = $state<string[]>([]);
  private loaded = false;

  async load() {
    if (this.loaded) return;
    this.loaded = true;
    const k = await keepSet().catch(() => ({ procedures: [], runs: [] }));
    this.procedures = k.procedures;
    this.runs = k.runs;
  }

  has(kind: 'procedures' | 'runs', id: string): boolean {
    return this[kind].includes(id);
  }

  async toggle(kind: 'procedures' | 'runs', id: string) {
    const on = !this.has(kind, id);
    await setKeep(kind, id, on);
    this[kind] = on ? [...this[kind], id] : this[kind].filter((x) => x !== id);
    const what = kind === 'procedures' ? 'This procedure and its runs' : 'This run';
    feedback.toast(on ? `${what} will stay on this device.` : `${what} will be removed after 30 days unused.`);
    if (on) syncCache().catch(() => {});
  }

  /** A menu item for the page's "More" menu. */
  item(kind: 'procedures' | 'runs', id: string | undefined) {
    return {
      label: id && this.has(kind, id) ? 'Stop keeping offline' : 'Keep offline on this device',
      hidden: !id,
      onselect: () => id && this.toggle(kind, id),
    };
  }
}

export const keepOffline = new KeepOffline();
keepOffline.load();
