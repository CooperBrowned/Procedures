# Work through a run's steps

**Who:** team member · **How often:** daily · **Device:** phone in the shop, one hand ·
**Requirements:** RUN-09 to RUN-19, RUN-22, RT-04, UI-02, UI-03

## Starting point

The person has a run open (see [continue a run](continue-a-run.md): 1 tap from `/` if it's
assigned to them). Gloves, a part in the other hand, a phone on the bench.

## Today

All on the run page (`/r/:id` → `web/src/routes/Run.svelte`). The top tabs are hidden here to keep
the work on screen.

1. It opens on the next step that isn't done (or the step in `?n=`). Above it: the progress bar,
   an **N issues** button and the sync state (**Live**, **Saving…**, **Offline**).
2. The step card shows its number and title, a **To do** tag, a history icon, the instructions
   (tap an image to zoom) and its checks (`lib/run/VerificationInput.svelte`):
   - **Checkbox:** tap the row.
   - **Number:** decimal keyboard. As you type: "In range." or "Out of range. It will be flagged
     as an issue, but you can still complete the step." A **±** button adds the minus sign iOS
     lacks.
   - **Text:** a text box. If someone else is in it: "✎ Sam is editing this…".
   - **Photo:** **📷 Take photo** (phones only) and **Add photos**, with **Keep full resolution**
     (remembered on the device). No prompt between shots. Tap a thumbnail for **Remove photo**.
   - **Part used:** see [build parts with a run](../build/build-parts-with-a-run.md).
3. The bottom bar stays put: **‹ Previous**, **Steps** (phone), **Skip**, **Complete**,
   **Next ›**. Above it, "To complete: Seal intact, 2 substeps" while something's missing;
   **Complete** is disabled until then.
4. **Complete** → toast "Completed 1.2" with **Undo**, and the next open step comes up by itself.
5. **Skip** → dialog "Skip 2?" with "Why are you skipping it?" (required) → **Skip 2**. Open
   substeps are skipped too. Toast with **Undo**.
6. A finished step shows **Undo** in the bar and "Undo this step to change its values."
7. Substeps are listed in their step's card; the step completes once they're all resolved.

Desktop adds a step list on the left and shortcuts: <kbd>Ctrl</kbd>+<kbd>Enter</kbd> complete,
<kbd>J</kbd>/<kbd>K</kbd> move, <kbd>N</kbd> next open, <kbd>S</kbd> skip, <kbd>U</kbd> undo,
<kbd>?</kbd> help.

**Taps per step:** checkbox 2 · number 1 + typing · photo about 3 (Take photo, the camera's shutter
and OK) + Complete · skip 2 + reason + 1

## Problems

- **New user:** **Next ›** sits beside **Complete** and moves on without completing. Someone can
  page through the whole run thinking it's done; they only find out at **Complete run**.
- **Viewer:** the buttons just vanish and the fields go gray, with no line saying why.
- **Phone:** there's no back arrow. With the tabs hidden, leaving means the small breadcrumb or
  the logo.
- **Veteran:** the screen works well: auto-advance, Undo in the toast, nothing asked twice.

## Proposed

Using the model in [navigation.md](../navigation.md). The run page keeps its own layout, no tab bar
(as navigation.md §3 says). Small changes only:

1. Unchanged: step card, checks, bottom bar, auto-advance, Undo toast.
2. **Next ›** on a step that isn't done shows a brief hint in the bar: "Not completed. It's still in
   the list." No dialog.
3. A **‹** back button at the left of the top bar on the run page, back to where the person came
   from (Home, the procedure, a list).
4. Viewers see "You can view this run. Ask an admin (Alex) for edit access to work on it."

**Taps per step:** unchanged · **Veteran shortcuts:** keyboard shortcuts, Undo in the toast,
auto-advance.

## Edge cases

- **Viewer:** reads everything, including comments; no comment box (RUN-20).
- **Offline:** every step action works; see [work on a run offline](work-on-a-run-offline.md).
- **Two people at once:** changes show up live (RUN-09). A text box someone else holds is read-only
  for you, with their name.
- **Phone vs desktop:** phone has **Steps** in the bar (a dialog listing every step); desktop shows
  the list beside the work.

## Changes needed

- [ ] Hint when **Next ›** leaves a step unresolved (`Run.svelte`, action bar).
- [ ] Back button on the run page's top bar (`App.svelte`, shown on `/r/`).
- [ ] Viewer note on the run page (`Run.svelte`, when `!conn.canEdit`).
