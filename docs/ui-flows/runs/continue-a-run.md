# Get back to a run I'm in the middle of

**Who:** team member · **How often:** daily, often several times a day · **Device:** phone ·
**Requirements:** RUN-04, RUN-10, OFF-02, UI-07

## Starting point

The person stopped a run (lunch, waiting on glue, end of shift) and opens the app again. Or a
teammate started a run and asked them to finish it. Taps are counted from `/` (`Home.svelte`,
titled **Personal**).

## Today

**A run this device worked on, or one assigned to me**

1. Home (`/` → `web/src/routes/Home.svelte`). Two lists, above the procedures:
   - **Continue where you left off**: open runs this device opened lately (up to 5), from the
     device's offline copies (`recentItems` in `lib/offline/cache.ts`). Assigned runs are left out
     here, since they're in the next list.
   - **Assigned to me**: open runs assigned to me in every workspace, soonest deadline first.
2. Tap the run row (`lib/components/RunList.svelte`: title, progress bar, "due …").
3. The run opens on the next step that isn't done.

**Taps:** 1 · **Screens:** 2

**Someone else's run, never opened on this device**

1. **Workspaces** → workspace → procedure (3 taps).
2. Procedure page, **Runs**: set the state filter to **Open** (2 taps, optional), tap the row.

**Taps:** 4 to 6 · A shared link (`/r/:id`) opens it directly.

## Problems

- **New user:** the lists are on a page called **Personal**, above an error for anyone with no
  personal workspace (`/api/library` returns 404 since the server change).
- **New user:** "Continue where you left off" is per device. A run worked on from the shop tablet
  doesn't show on your phone unless it's assigned to you.
- **Veteran:** a teammate's open run takes 4–6 taps, and search doesn't find runs at all
  (`Search.svelte` covers procedures, parts and stock).

## Proposed

Using the model in [navigation.md](../navigation.md).

1. Workspace Home: **Continue where you left off**, then **Assigned to me** (navigation.md §4).
   Tap the run.
2. Someone else's run: **Procedures** tab → procedure → run. Or search "Run 7" or the run's name.

**Taps:** 1 (own or assigned) · 3 (someone else's, by browsing) · 3 (by search: magnifier, type,
tap)

**Veteran shortcuts:** search finds runs by number and name; the list order puts the run touched
last at the top.

"Continue" should mean runs **I** worked on, from the server, not only this device. Runs this device
has saved still show offline.

## Edge cases

- **Viewer:** can open a run from a link or the procedure's list and read it. It's never in
  "Assigned to me" unless someone assigned a viewer.
- **Empty:** both lists hide when empty (today). On a new workspace Home the **Get started** list
  takes their place.
- **Offline:** both lists show the last copy saved on the device. A run whose copy isn't on the
  device says so when tapped, and offers **Try again**.
- **Completed runs** leave both lists at once. That's right for continuing; reviewing is
  [its own flow](review-a-finished-run.md).

## Changes needed

- [ ] Move **Continue** and **Assigned to me** to workspace Home (`Home.svelte` → the new
      workspace Home); assigned runs from other workspaces go to the switcher count
      ([assign a run](assign-a-run.md)).
- [ ] A server list of open runs I acted on lately (`crates/worker/src/runs.rs`), merged with the
      device list.
- [ ] Runs in search (`Search.svelte`, worker search) by procedure title, run number and name.
- [ ] Until then: don't show an error on `/` when there's no personal workspace (`Home.svelte`).
