# Look over a finished run

**Who:** lead, quality reviewer; team members now and then · **How often:** weekly ·
**Device:** desktop mostly · **Requirements:** RUN-08, RUN-21, RUN-23, HIST-01..03, EXP-02

## Starting point

A run was completed. The lead wants to check the numbers, look at the photos, see what was skipped
and why, and maybe export it. Taps are counted from `/` (`Home.svelte`, titled **Personal**).

## Today

1. Home (`/`): completed runs aren't listed. Tap **Workspaces**, the workspace, the procedure
   (3 taps).
2. Procedure (`/p/:id` → `Procedure.svelte`), **Runs**: filters for revision, **Open and
   completed / Open / Completed**, **Anyone / Assigned to me**, **With issues**, **Show
   inactive**. They're kept in the URL, so Back from a run keeps them. Set **Completed** (2 taps),
   tap the run.
3. Run page (`/r/:id` → `Run.svelte`), read-only:
   - **Completed** tag and the banner "Completed by Sam. The run is read-only; comments can still
     be added."
   - Step list with ✓ / ⤼ marks and **!** on steps with issues. Each step says "Completed by Sam ·
     10:42" and shows a skip reason. Values show grayed.
   - **N issues** → list → tap to jump.
   - The history icon on a step, or **⋯** → **History**: every event, filterable by step, person
     and kind (`lib/run/HistoryDialog.svelte`).
   - **⋯** → **Export…** (zip or Markdown).
   - If it made parts: "Made 1 stock item." and **Labels for it**.

The revision page (`/p/:id/rev/B`) also lists "Runs of Rev B" with **All runs and filters**.

**Taps:** 5 to 7 · **Screens:** 5 · Reading the values is one step at a time: one more tap per step.

## Problems

- **Everyone:** there's no list of completed runs across procedures ("what got finished this
  week?"). Each procedure is checked on its own.
- **Reviewer:** to see all values you step through the run one step at a time, the way it was
  worked. A 30-step run is 30 taps, or an export.
- **Veteran:** the **Completed** filter is forgotten once you leave the procedure.
- **Phone:** the step list is behind **Steps**, so jumping around takes two taps each time.

## Proposed

Using the model in [navigation.md](../navigation.md).

1. **Procedures** tab → procedure → **Runs**, which remembers the last filter for that procedure
   on this device. Tap the run.
2. A completed run opens on a **Summary**: every step on one scrolling page, its values, photos
   as thumbnails, who and when, issues at the top. **Work view** (today's one-step screen) is a
   toggle away.
3. Across procedures: the workspace **Runs** view (see
   [check on the team's runs](check-on-the-teams-runs.md)) with **Completed** and a date range.

**Taps:** 4 (new user) · 3 (veteran, filter remembered) · reading the whole run: 0 more

**Veteran shortcuts:** remembered filters, the **With issues** filter, export from the Summary.

## Edge cases

- **Viewer:** sees everything; can't comment (RUN-20).
- **Empty:** no completed runs: "No completed runs yet." with **Show open runs**.
- **Offline:** a run opened in the last 30 days, or kept offline, opens from the device copy.
  Photos not yet on the device show as placeholders.
- **Phone vs desktop:** the Summary suits both; on a phone it replaces paging through **Steps**.

## Changes needed

- [ ] Summary view for completed runs (`Run.svelte`, using `RevisionView`-style layout with values).
- [ ] Remember run filters per procedure on the device (`Procedure.svelte`, `urlstate.ts`).
- [ ] Completed runs in the workspace **Runs** view, with a date filter (`runs.rs` list endpoint).
