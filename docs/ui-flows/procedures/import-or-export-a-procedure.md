# Export a procedure to a file, or import one

**Who:** lead / solo (export: any viewer) · **How often:** rarely · **Device:** desktop ·
**Requirements:** EXP-01, EXP-03–07, AUD-01, IMG-07

## Starting point

**Export:** someone wants a copy outside the app (an archive, a review by email, a paper checklist
for the pad). **Import:** a lead has a `.zip` or `.md` exported from Procedures (another
workspace, another deployment) and wants it as a new procedure.

## Today

**Export** (from a revision, not the procedure page). Solo: tap the procedure, then a revision under
**Revisions** (or **Edit draft**). Team: **Workspaces** → **Rockets** → procedure → revision. Then
on the revision page (`Revision.svelte`):

1. **⋯ → Export…**. Dialog "Export Rev B" (`ExportDialog.svelte`): **Markdown with images (.zip)**
   (default) or **Markdown only (.md)**.
2. **Download**.

Or **⋯ → Export as PDF checklist**: opens the browser's print dialog with a checklist (EXP-07).

**Import.** Solo from `/`: **⋯ → Import procedure…** (`Home.svelte`). Team: **Workspaces** →
**Rockets** → **⋯ → Import procedure…**. Imports are filed under the category being browsed (PROC-03). Dialog "Import a procedure"
(`ImportDialog.svelte`):

1. **File**: choose a `.zip` or `.md`.
2. **Import**. It becomes a new procedure with a Rev A draft, opened right away. Errors list line
   numbers (EXP-06); a toast reports missing images.

**Taps:** export 5 solo · 7 team (PDF the same). Import 4 solo · 6 team (plus the OS picker). · **Screens:** 2–3 + dialog

**Broken since the server change:** **Import procedure…** on `/` sends no workspace, so a user
without a personal workspace gets "choose which workspace it goes in".

## Problems

- **New user:** export isn't on the procedure page, where people look; you have to know to open a
  revision. It's not obvious which revision a "procedure export" should be.
- **Veteran:** the format resets to .zip each time (fine: it's the default most want).
- Import lands in the workspace root or the open folder; no choice in the dialog.

## Proposed

**Export:**
1. **Procedures** tab → the procedure → **⋯ → Export…**. The dialog has **Revision**: latest locked
   (default), or any other, plus the format and **PDF checklist** as a third choice.
2. **Download** (or **Print** for the checklist).

**Import:**
1. **Procedures** tab → **⋯ → Import procedure…**. The dialog shows **Into: Rockets › Avionics ▾**
   (the folder you're in).
2. Choose the file, **Import**. On desktop, dropping a `.zip` on the list opens the same dialog.

**Taps:** export 5 (new user) · 3 (veteran, from the revision page). Import 5 · 2 (drop + Import).

**Veteran shortcuts:** export from the revision page's **⋯** stays; drop to import; remembered format.

## Edge cases

- **Viewer:** can export and print (EXP-01, EXP-07); no **Import procedure…**.
- **A run export imported by mistake:** refused with a clear message (EXP-04, as today).
- **Offline:** .zip export of a cached locked revision could work; import needs a connection.
- **Phone:** export works (file goes to Downloads/Files); import is rare.

## Changes needed

- [ ] **Export…** on the procedure page with a revision picker and the PDF option
      (`Procedure.svelte`, `ExportDialog.svelte`).
- [ ] Destination picker in `ImportDialog.svelte`; always send `workspace_id`.
- [ ] Drop-to-import on the procedure list (desktop).
