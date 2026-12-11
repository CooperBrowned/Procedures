# Assign a run to someone

**Who:** lead · **How often:** daily to weekly · **Device:** desktop ·
**Requirements:** RUN-03, RUN-04, WS-04

## Starting point

A lead wants Sam to do a job (build unit 4, run the pad checklist), maybe by Friday. Assignment is
a reminder of who should do it; anyone with edit access can still work on the run (RUN-04).
Taps are counted from `/` (`Home.svelte`, titled **Personal**).

## Today

**A new run, assigned as it starts**

1. Home (`/`): tap **Workspaces**, then the workspace, then the procedure (3 taps).
2. Procedure (`/p/:id` → `Procedure.svelte`): **Start run**.
3. **Start a run** dialog (`StartRunDialog.svelte`): under **Assign to (optional)**, type in
   "Search by name or email" and tap the person (`PeoplePicker.svelte`). Only members of the
   procedure's workspace are listed. Optional **Deadline** (a date-time field, in your timezone,
   "No reminders are sent"). Tap **Start run**.
4. The lead lands on the run page, a run they won't work on, and has to go back.

**Taps:** 6 (+ typing, + about 3 for a deadline) · **Screens:** 5

**An existing run**

1. Find the run (procedure page → **Runs** list → row): 4 taps from Home.
2. Run page: **⋯** → **Assign people** → search, tap the person. **×** on a name unassigns.

**Taps:** 7

**What the assignee sees:** nothing until they next open `/`, where the run is under **Assigned to
me** (all workspaces, soonest deadline first). No notice, no badge. The notices bell only shows
access requests.

## Problems

- **Bug:** **Assign people** in the run's **⋯** menu is hidden unless the user's email domain
  belongs to an org (`Run.svelte`, `!session.me?.org_id`). Assignment is by workspace membership
  now (RUN-04 amended), so most leads can't assign after a run has started.
- **Veteran:** after **Start run** the lead is taken into the run. Setting up four runs for four
  people means four trips there and back.
- **Veteran:** the same few people are picked every time, but each is searched for again.
- **New user (assignee):** nothing tells them a run is waiting. They have to open the app and look.
- **Lead:** no single list of who has what across the workspace (see
  [check on the team's runs](check-on-the-teams-runs.md)).

## Proposed

Using the model in [navigation.md](../navigation.md).

1. **Procedures** tab → procedure → **Start run**.
2. Dialog: **More options** → **Assign to**. People you assigned recently show as one-tap chips
   above the search box. Tap one. Optional deadline.
3. **Start run**. If you didn't assign yourself, you stay on the procedure page. The toast says
   "Run 7 assigned to Sam" with **Open**.
4. Reassign: **⋯** → **Assign people**, on the run page or on a run's row in any run list.

**Taps:** 6 (new user) · 4 (veteran: Recent procedure on Home, Start run, recent-person chip,
Start run)

**Veteran shortcuts:** recent-people chips, Recent on Home, Enter to start.

## Edge cases

- **Viewer:** can't start or assign. A viewer can be assigned, but can't work the run; the picker
  should mark viewers "can view only".
- **Empty:** no other members yet. The picker says "Only you are in this workspace" with
  **Invite people** (admins).
- **Offline:** assigning at start works offline (it's part of the queued run). Changing assignees
  on an open run works offline too (queued events).
- **Phone:** the same dialog works. Leads mostly do this on desktop.

## Changes needed

- [ ] Fix the **Assign people** gate in `Run.svelte` (menu item): check workspace membership
      (`proc.workspace.role`), not `org_id`.
- [ ] Stay on the procedure page after starting a run you're not assigned to
      (`StartRunDialog.svelte`).
- [ ] Recent-people chips in `PeoplePicker.svelte` (remembered per workspace on the device).
- [ ] **Assign** in a run row's menu (`RunList.svelte`).
- [ ] Assigned-run count on the workspace switcher, so an assignee sees work waiting in another
      workspace.
- [ ] Mark viewers in `PeoplePicker.svelte`.
