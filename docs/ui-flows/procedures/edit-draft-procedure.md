# Edit the draft of a procedure

**Who:** lead / solo · **How often:** daily while writing · **Device:** desktop, mostly ·
**Requirements:** EDIT-01–17, EDIT-19, REV-01, PROC-01, UI-01, UI-05

## Starting point

A draft exists (Rev A of a new procedure, or a new revision). The lead wants to add steps, write
instructions, add verifications, or fix the title.

## Today

**Solo, from `/`:** tap the procedure in **Procedures and folders** (`Home.svelte`), then
**Edit draft Rev B** on the procedure page (`Procedure.svelte`). **Team member:** **Workspaces** →
**Rockets** → the procedure → **Edit draft Rev B** (+1 per folder).

The draft page (`/p/:id/rev/B`, `Revision.svelte` + `web/src/lib/editor/Editor.svelte`):

- **Header:** revision switcher, **Draft** tag, "Started … · **All changes saved**" (or
  "Connecting…", "Offline, read-only"), **Preview run**, **Lock Rev B**, and **⋯** (**Version
  history**, **Import steps from another procedure**, **Paste steps**, **Export…**, **Export as
  PDF checklist**, **Mark revision inactive**).
- **Desktop (≥ 900 px):** step list on the left (drag rows, or <kbd>Alt</kbd>+↑↓; caret shows
  substeps; **+ Add step** at the bottom), the open step on the right (`NodeCard.svelte`) with
  **← Previous** / **Next →**, Undo/Redo bottom right.
- **Phone:** one card per step, tap ▸ to expand, drag handle ⠿, **+ Substep in 2** under each step.
  A docked bar holds **+ Add step**, **Paste steps**, Undo, Redo.
- **Each step:** title ("Step title", 200 chars), **Write / Preview** toggle, **Instructions**
  (Markdown, 50,000 chars), **+ Image**, **Verifications** with **+ Add verification…**
  (**Checkbox**, **Text**, **Number**, **Photo**, **Part used**). Each verification has a label
  ("What to record, e.g. Resistance"), an optional switch, and for numbers **Min**, **Target**,
  **Max**, **Unit**.
- **Row ⋯:** **Add substep**, **Insert step below**, **Duplicate**, **Copy**, **Select**, **Paste
  below**, **Import steps below…**, **Make substep / Make step**, **Delete**.
- **Keyboard:** <kbd>Ctrl</kbd>+Z / Y, C, V, D, <kbd>Delete</kbd>, <kbd>Esc</kbd>, arrows in the list.
- **Together:** others in the draft show as "Also here:" chips and a dot on the step they're in.

Title and description of the procedure are not in the editor: **Rename** and **Edit description**
are on the procedure page's **⋯**.

**Taps:** 2 solo · 4 team member to open the draft; then 1 per step added · **Screens:** 3

## Problems

- **New user:** "Edit draft Rev B" only appears when a draft exists; otherwise there's no **Edit**
  at all (see [start-a-new-revision](start-a-new-revision.md)). Renaming the procedure means
  leaving the editor.
- **Veteran:** nothing on Home leads back to the draft they were writing yesterday.
- **Phone:** works, but collapsed cards and the docked bar make long drafts slow. Fine for fixes.

## Proposed

1. **Procedures** tab → the procedure → **Edit draft Rev B** (a visible button beside **Start
   run**). Or from Home's **Recent**, where a draft shows as "Arm the flight computer · Rev B
   draft" and opens the editor directly.
2. The editor as today. Add the procedure title as an editable heading at the top of the draft,
   and the description under it.

**Taps:** 3 (new user) · 1 (veteran, from Recent)

**Veteran shortcuts:** Recent drafts on Home, keyboard as today, `/` search.

## Edge cases

- **Viewer:** the same page read-only with "You can view this draft." Say who can edit (names),
  not just "Ask the owner".
- **Empty:** "No steps yet. Use + Add step to write the first one." (as today).
- **Offline:** read-only from the device copy, with a banner (EDIT-16, as today).
- **Phone:** hide the bottom tab bar in the editor so it doesn't stack on the docked bar.

## Changes needed

- [ ] Home **Recent** includes drafts I edited, linking to `/p/:id/rev/:letter` (new Home).
- [ ] Editable procedure title and description at the top of the editor (`Revision.svelte`).
- [ ] Viewer banner names the editors (`Editor.svelte`).
- [ ] Hide the phone bottom bar on draft pages (navigation shell).
