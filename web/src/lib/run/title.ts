// RUN-03a: how a run is called everywhere: "Make a rocket Rev A Run 3", plus its own name when
// someone gave it one.

export interface Titled {
  procedure_title: string;
  letter: string;
  number: number | null;
}

/** The serial part: "Make a rocket Rev A Run 3" ("Run …" until a run started offline syncs). */
export function runSerial(r: Titled): string {
  return `${r.procedure_title} Rev ${r.letter} Run ${r.number ?? '(number when synced)'}`;
}

/**
 * The run's own name, if it adds anything. Runs started before numbering defaulted to
 * "<title> Rev <letter> — <date>", which the serial already says.
 */
export function runExtraName(r: Titled, name: string | null | undefined): string {
  const n = (name ?? '').trim();
  if (!n || n.startsWith(`${r.procedure_title} Rev ${r.letter}`)) return '';
  return n;
}

export function runTitle(r: Titled, name: string | null | undefined): string {
  const extra = runExtraName(r, name);
  return extra ? `${runSerial(r)} — ${extra}` : runSerial(r);
}
