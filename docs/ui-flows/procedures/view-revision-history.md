# See what changed between revisions, and who locked them

**Who:** lead / team member / auditor · **How often:** occasionally · **Device:** either ·
**Requirements:** REV-03, REV-06, REV-07, REV-08, EDIT-17, AUD-02

## Starting point

A team member asks "what's different in Rev C?" or a lead needs to show who locked a revision and
when. Or a draft got messed up and the lead wants yesterday's version back.

## Today

**Solo, from `/`:** tap the procedure. **Team member:** **Workspaces** → **Rockets** → the
procedure. On the procedure page (`Procedure.svelte`):

1. **Revisions**: every revision newest first, with **Draft** / **Locked** / **Inactive** tags and
   "Locked 3 Dec" or "Draft started …". No names.
2. Tap one to open it (`Revision.svelte`): tags, **Superseded by Rev C**, "Locked … · Fingerprint
   …" (REV-06 hash), its runs, its steps. The switcher next to the title jumps between revisions.
3. **Activity** (collapsed `<details>` at the bottom of the procedure page): "Ana locked a
   revision (Rev B)", "started a revision", renames, moves, sharing, runs.
4. Draft only: **⋯ → Version history** opens snapshots ("3 Dec 14:02 · Ana · Editing session").
   Tap one to preview it, then **Restore this version** (with a confirmation).

There is no comparison between revisions.

**Taps:** 1–2 solo · 3–4 team member · Activity +1 · Draft history: draft + 2 · **Screens:** 2–3

## Problems

- **New user:** "what changed?" has no answer short of opening two revisions side by side and
  reading. The revisions list doesn't say who locked each one; that's in Activity, mixed with runs.
- **Veteran:** Activity is collapsed every visit and can't be filtered.
- **Version history** is only in a draft's **⋯**; locked revisions have none (correct: they never
  change), but nothing says so.

## Proposed

1. **Procedures** tab → the procedure. **Revisions** shows each row as "Rev B · Locked 3 Dec by Ana ·
   12 runs", inactive ones grayed with the reason for a letter gap (REV-03).
2. Tap a revision. Next to the switcher: **Compare with Rev A** (the previous locked one), showing
   steps added, removed and changed, with changed text highlighted.
3. **Activity** stays at the bottom, with a filter (**Revisions**, **Runs**, **Sharing**).
4. Drafts keep **⋯ → Version history**.

**Taps:** 2 (new user, list) · 3 (compare) · veteran the same, or `/p/:id/rev/C` from a link.

**Veteran shortcuts:** revision switcher; stable URLs (SHR-04); remembered Activity filter.

## Edge cases

- **Viewer:** sees everything here (AUD-02), no **Restore**.
- **Only a draft** (never locked): the list has one row, "Draft · not yet locked".
- **Offline:** locked revisions read from the device copy; version history and compare need a
  connection.
- **Phone:** compare shows changes one under the other, not side by side.

## Changes needed

- [ ] Locked-by name and run count in the revisions list (API `ProcedureDetail.revisions`,
      `Procedure.svelte`).
- [ ] Compare with the previous revision (new component; diff on `RevisionContent`).
- [ ] Activity filter (`Procedure.svelte`).
