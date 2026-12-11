# See which runs are open, overdue or stuck

**Who:** lead · **How often:** daily · **Device:** desktop ·
**Requirements:** RUN-03, RUN-04, RUN-08, RUN-23

## Starting point

Morning. The lead wants to know what's in progress across the workspace, who has what, what's past
its deadline and which runs have issues. Taps are counted from `/` (`Home.svelte`, titled
**Personal**).

## Today

There's no workspace-wide list of runs.

1. Home (`/`): **Assigned to me** shows only the lead's own runs.
2. **Workspaces** → workspace → a procedure (3 taps).
3. Procedure (`/p/:id` → `Procedure.svelte`), **Runs**: filter **Open** (2 taps), and **With
   issues** or **Assigned to me** if wanted. Rows show "due 12 Dec" in plain text, the progress
   bar and "2 issues".
4. Back, next procedure, repeat.

**Taps:** 5 for the first procedure, about 4 for each one after · **Screens:** 4

Overdue runs aren't highlighted anywhere. No list by person.

## Problems

- **Lead:** the question is about the workspace, and the answer is split across every procedure.
  With 20 procedures it's not something anyone does daily.
- **Lead:** a passed deadline looks the same as one next month.
- **New user (lead):** nothing suggests where "all runs" would be, because it isn't anywhere.

## Proposed

Using the model in [navigation.md](../navigation.md), plus a **Runs** view it doesn't have yet.

1. Workspace Home, **Needs attention**: runs past their deadline and runs with issues, shown only
   when there are some (navigation.md §4). Tap one to open it.
2. **Procedures** tab, which has two views at the top: **Procedures | Runs**. **Runs** lists every
   run in the workspace, open ones first, soonest deadline first.
3. Filters: **Open / Completed**, **Assigned to** (anyone, a person, nobody), **Overdue**, **With
   issues**, **Procedure**. Remembered on the device.
4. Each row: run title, procedure, assignees, deadline (red when past), progress, issue count.

**Taps:** 1 (Needs attention on Home) · 2 (Procedures tab, Runs) · +2 per filter

**Veteran shortcuts:** remembered filters, the **Overdue** filter, search by run name.

## Edge cases

- **Viewer:** sees the list read-only (RUN-08 lets viewers list runs).
- **Empty:** "No runs in this workspace yet. Start one from a procedure." with **Go to
  procedures**.
- **Offline:** shows the last saved copy with its time ("as of 08:10").
- **Phone:** the same list, one column. Team members can use it to find a teammate's run.

## Changes needed

- [ ] Workspace runs endpoint with filters (`crates/worker/src/runs.rs`).
- [ ] **Procedures | Runs** switch and the runs list (new view under the Procedures tab, reusing
      `RunList.svelte` with assignees and overdue styling).
- [ ] Overdue and issues lines in workspace Home's **Needs attention**.
- [ ] Add the **Runs** view to `navigation.md` §3.
