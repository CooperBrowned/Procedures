# Finish a run

**Who:** team member · **How often:** daily · **Device:** phone ·
**Requirements:** RUN-06, RUN-07, MAKE-07, MAKE-08, UI-06

## Starting point

The person has done the last step. They want the run closed and to know it counted.

## Today

On the run page (`/r/:id` → `web/src/routes/Run.svelte`).

1. Completing the last step shows the toast "All steps are done. Complete the run when you're
   ready." The bottom bar now holds **Complete run** (plus **Undo** for the current step). Desktop
   also has **Complete run** in the header.
2. A run with no parts: a dialog "Complete this run?", in large type "This can't be reopened",
   then "All 12 steps are resolved with 1 issue. After completing, the run is read-only except
   for comments." Tap **Complete run** (red).
3. Toast "Run completed". A banner: "Completed by Sam. The run is read-only; comments can still be
   added." The person stays on the run.

A run that makes or uses parts opens the completion screen instead, online only; see
[build parts with a run](../build/build-parts-with-a-run.md). Offline it says "This run updates
stock, so it can only be completed online."

**Not everything done yet:** **Complete run** isn't in the bar. It's under **⋯** →
**Complete run…**, which opens "Not ready to complete" with a button for each missing thing.

**Taps:** 2 from the last step · 3 from Home (open the run, then 2) · **Screens:** 1 plus a dialog

## Problems

- **New user:** with steps left, the way to see what's missing (RUN-06) is hidden in **⋯**. The
  bar shows no **Complete run** at all, so "how do I finish?" has no visible answer.
- **New user:** after completing, the page just turns read-only. No "done, what next". The tabs
  are hidden on the run page, so the way out is the logo or the small breadcrumb.
- **Veteran:** the confirmation every time is right; it can't be undone (RUN-07, UI-06). Nothing
  else to cut.

## Proposed

Using the model in [navigation.md](../navigation.md).

1. While steps remain, the progress bar's count reads "3 left" and is a button. It opens "Not
   ready to complete" with links to each item. **⋯** → **Complete run…** stays.
2. When everything is resolved: **Complete run** in the bar, then the confirmation (unchanged).
3. After completion, the banner offers **Back to Home** and **Start another run**. For runs that
   made parts: **Print labels** and links to the new stock items.

**Taps:** 2 (new user and veteran) · **Veteran shortcuts:** **Start another run** for repeat
jobs; Ctrl+Enter completes the last step on desktop.

## Edge cases

- **Viewer:** no **Complete run**; sees the completed banner.
- **Issues:** completing with issues is allowed; the dialog states how many.
- **Offline:** plain runs complete offline today (the event is queued). Requirements MAKE-07 and
  OFF-03 say all completion is online-only; the code only blocks runs that touch stock. One of them
  should change. Runs with parts: **Complete run** says up front that it needs a connection.
- **Two devices:** if someone else completes the run while you're on it, the banner appears live.

## Changes needed

- [ ] "N left" button on the progress bar opening the remaining list (`Run.svelte`, run bar).
- [ ] After-completion actions in the completed banner (`Run.svelte`): **Back to Home**, **Start
      another run** (opens `StartRunDialog` for the same procedure).
- [ ] Decide offline completion of plain runs: change `Run.svelte` (`completeRun`) or amend
      MAKE-07 / OFF-03.
