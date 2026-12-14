# Retire a procedure we don't use any more

**Who:** lead / solo · **How often:** rarely · **Device:** either ·
**Requirements:** PROC-02, REV-08, REV-09, UI-06, UI-07, AUD-01

## Starting point

The team replaced the old igniter, so "Wire the Estes igniter" shouldn't show up any more. Nothing
is ever deleted; it should just get out of the way, with its runs kept.

## Today

**Solo, from `/`:** tap the procedure. **Team member:** **Workspaces** → **Rockets** → the
procedure. On the procedure page (`Procedure.svelte`):

1. **⋯ → Mark inactive** (red).
2. Confirmation "Mark "Wire the Estes igniter" inactive?": "It will be hidden from lists and search.
   Nothing is deleted and you can reactivate it any time." Tap **Mark inactive**.

The page shows an **Inactive** tag. Lists and search hide it unless **⋯ › Show inactive** is on;
the URL still opens it. To undo: turn on **⋯ › Show inactive**, open it, **⋯ → Reactivate** (confirmed).

The same exists for a folder (folder **⋯ → Mark inactive**) and for one revision (revision page
**⋯ → Mark revision inactive**: "no new runs can start from it", REV-09).

**Taps:** 4 solo · 6 team member · reactivate +1 (the toggle) · **Screens:** 2–3 + dialog

## Problems

- **New user:** "inactive" is the app's word; people look for "Archive" or "Retire". The menu item
  is fine once seen.
- **An inactive procedure can still be run.** **Start run** stays on its page, and the server only
  blocks runs from inactive *revisions*. Someone with an old link starts a run of a retired
  procedure without being told.
- Open runs and runs assigned to people are not mentioned in the confirmation.
- **Veteran:** fine for a rare task.

## Proposed

1. **Procedures** tab → the procedure → **⋯ → Retire (mark inactive)**.
2. The confirmation says what happens and what's affected: "Hidden from lists and search. 2 open
   runs stay open and can be finished. Nothing is deleted." **Mark inactive**.
3. The page shows a banner: "Inactive since 4 Dec (Ana). **Reactivate**". **Start run** is hidden,
   or asks "This procedure is inactive. Run it anyway?", whichever Cooper prefers.

**Taps:** 5 (new user) · 4 (veteran, via search)

**Veteran shortcuts:** search with **⋯ › Show inactive** remembered; **Reactivate** on the banner.

## Edge cases

- **Viewer:** no menu item; sees the **Inactive** tag and banner.
- **Assigned runs:** stay on people's Home lists until finished.
- **Folder inactive:** its contents disappear from lists with it; the banner on the folder says so.
- **Offline:** needs a connection; disable with a reason.
- **Phone:** same.

## Changes needed

- [ ] Banner with **Reactivate** on inactive procedures (`Procedure.svelte`).
- [ ] Confirmation counts open runs (`Procedure.svelte`; data from `runsApi.list`).
- [ ] Decide whether an inactive procedure can start runs; enforce it in `runs.rs` and hide or
      confirm **Start run** (open question against PROC-02 / REV-09).
- [ ] Menu wording "Retire (mark inactive)", or keep "Mark inactive" everywhere for consistency.
