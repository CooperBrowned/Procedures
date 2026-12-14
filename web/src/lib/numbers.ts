// PROC-04, RUN-03b: how procedures and runs are numbered, like parts and their stock: a
// procedure revision is `P00001A` (its number and revision letter, as a designed part's IPN is),
// and a run is that and its run number, `P00001A RN3`, as a stock item is its part's IPN and
// `SN4`. Run numbers belong to the procedure, as serials belong to a part.

/** `P00001A`, or `null` while the procedure has no number yet. */
export function procedureNumber(code: string | null | undefined, letter: string | null | undefined): string | null {
  return code ? `${code}${letter ?? ''}` : null;
}

/** `P00001A RN3` (`RN?` until a run started offline syncs), or `null` without a number. */
export function runNumber(r: { procedure_code?: string | null; letter: string; number: number | null }): string | null {
  const p = procedureNumber(r.procedure_code, r.letter);
  return p ? `${p} RN${r.number ?? '?'}` : null;
}
