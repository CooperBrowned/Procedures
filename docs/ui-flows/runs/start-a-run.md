# Start a run of a procedure

**Who:** team member, lead · **How often:** daily · **Device:** phone in the shop, desktop for leads ·
**Requirements:** RUN-01, RUN-03, RUN-03a, RUN-04, MAKE-06, OFF-03, UI-02

## Starting point

The person is about to do a job that has a procedure, and nobody started a run for them. They
know the procedure's name. Taps are counted from `/` (`Home.svelte`, titled **Personal**), which is
where the logo goes and where everyone lands today.

## Today

1. Home (`/` → `web/src/routes/Home.svelte`): only personal procedures are listed. Since the server
   change, someone with no personal workspace sees an error here instead. Tap the **Workspaces** tab.
2. Workspaces (`/w` → `Workspaces.svelte`): tap the team workspace.
3. Workspace (`/w/:id` → `Workspace.svelte`): tap the procedure (one more tap per folder level).
4. Procedure (`/p/:id` → `Procedure.svelte`): tap **Start run**. It only shows for editors, once a
   revision is locked.
5. **Start a run** dialog (`lib/components/StartRunDialog.svelte`): the latest locked revision is
   chosen. It says "This will be **Seal check Rev B Run 7**". Name, Deadline and Assign to are
   optional. Tap **Start run**.
6. The run page opens on its first step (`/r/:id` → `Run.svelte`).

Other ways in: the revision page (`/p/:id/rev/B`) also has **Start run**. Search (magnifier, or
<kbd>/</kbd>) finds the procedure in 3 taps: magnifier, type, tap the result.

Offline it works the same. The toast says "Run started on this device. It will sync when you're
back online", and the run gets its number when it syncs.

**Taps:** 5 (no folders) · 4 via search · **Screens:** 4 plus the dialog

## Problems

- **New user:** team procedures sit two levels down, under a tab called **Workspaces**. The first
  screen is "Personal", which for most team members is empty or an error.
- **New user:** MAKE-06 says starting a run shows the build check. The dialog shows nothing about
  stock. A shortage only appears as a banner on the run page, after the run exists (and only online).
- **Veteran:** no shortcut back to procedures they run all the time. Three taps of navigation every
  time, before the one tap that matters.
- **Viewer:** **Start run** just isn't there, with no reason given.

## Proposed

Using the model in [navigation.md](../navigation.md).

1. Workspace Home: tap the **Procedures** tab (bottom bar on phone).
2. Tap the procedure.
3. Procedure page: **Start run**, the page's main action (top right).
4. Dialog: revision chosen, the run's name preview, and for procedures that make parts a one-line
   build check ("Stock for 3 runs" or "Short: 18650 cell, 2 ea"). Name, deadline and people sit
   under one **More options** line, closed. **Start run** has focus.

**Taps:** 4 (new user) · 3 (veteran, from **Recent** on Home: procedure, Start run, Start run)

**Veteran shortcuts:** Recent on Home, search, Enter to start (focus is on **Start run**).

The dialog stays: a run can't be deleted (RUN-05), so one confirming tap is fair. Nothing else
stands between the person and the work.

## Edge cases

- **Viewer:** in place of **Start run**, "You can view this procedure. To run it, ask an admin
  (Alex, Sam) for edit access."
- **Empty:** no locked revision yet. The runs list says "Lock a revision to start running this
  procedure" (exists) and links to the draft.
- **Makes an old revision (RUN-01a):** when what the run makes has been superseded by a newer
  locked revision, or the part is obsolete, a warning above the build check names it ("Nameplate
  Rev A has been superseded by Rev B, and this run would make more of it") and suggests updating
  the procedure. **Start run** still works: sometimes the old one is what's wanted.
- **Offline:** works for any procedure whose latest locked revision is on the device (OFF-02c).
  The build check line says "Stock check needs a connection."
- **Phone vs desktop:** same steps. On a phone the dialog's options stay closed so **Start run**
  is above the keyboard.

## Changes needed

- [ ] Show a build check line in `StartRunDialog.svelte` when the revision touches stock (MAKE-06),
      using `inventory(ws).deriveMake(spec)`, which works before a run exists.
- [ ] Fold Name, Deadline and Assign to under **More options** in `StartRunDialog.svelte`.
- [ ] **Recent** procedures on workspace Home (navigation.md §4).
- [ ] Viewer note in place of **Start run** in `Procedure.svelte` and `Revision.svelte`.
