# Make a personal workspace, just for me

**Who:** solo user; occasionally a team member who wants a private sandbox · **How often:** once
per person, at most · **Device:** either · **Requirements:** WS-03 (v0.4), SHR-05, D85

## Starting point

Someone signed in wants a place only they can see: their own procedures, parts and stock. They may
be in a team workspace already, or in none.

## Today

There is no way to do this in the UI.

- The server has it: `POST /api/workspaces/personal` makes one (or returns the existing one), as of
  the WS-03 v0.4 change. Nothing in `web/src` calls it.
- People who had their own procedures before the upgrade got one in the migration
  (`migrations/0004_workspaces.sql`); they see it as the **Personal** tab (`/`, `Home.svelte`).
- Everyone else sees a **Personal** tab that leads to an error (`no_personal_workspace`, **Try
  again**). The page looks like a personal workspace and offers **New procedure**, which fails.
- The Workspaces page (`Workspaces.svelte`) says "Your personal workspace is just for you", as if
  everyone has one.

**Taps:** not possible · **Screens:** —

## Problems

- **New user:** the app shows a **Personal** tab they can't use and gives no way to fix it.
- **Team member:** must never end up with one by accident (D85). Today that's true only because
  the feature is missing.
- **Solo user** arriving without an invite: has no way to start at all.

## Proposed

A personal workspace is something you ask for on purpose. It's never in the workspace switcher's
menu and never the main button anywhere.

1. Open the **workspace switcher** › **All workspaces**.
2. At the bottom, below the list and **New workspace**, a plain link: **Just for yourself? Create a
   personal workspace**.
3. A dialog explains it: "A personal workspace is only for you. Nobody else can join it, and it can't
   be shared as a workspace. If you're here to work with your team, you don't need one: everything
   for your team is in its workspace." Buttons: **Cancel** (default) and **Create personal
   workspace**.
4. Tap **Create personal workspace**: its **Home**, named **Personal**, with its own **Get started**
   list (write a procedure, set up part categories). It's now in the switcher.

**Taps:** 4 (new user) · 4 (veteran: it's a one-time action, so no shortcut is needed)

The friction is the point: a link instead of a button, a page away from the switcher, and a dialog
that says who it's not for. Since each person can only ever have one, no veteran meets it twice.

From the **Welcome** page (in no workspace) the same link sits under **Create a workspace for a
team**, and leads to the same dialog.

## Edge cases

- **Already has one:** the link is gone; **Personal** is in the switcher and the list.
- **Double tap / two devices:** the server returns the same workspace (`created: false`); just open it.
- **Offline:** needs a connection; the dialog's button says so.
- **Moving things in later:** procedures without parts can be moved between workspaces (WS-10), so
  a sandbox procedure can graduate to the team's workspace.

## Changes needed

- [ ] `workspaces.createPersonal()` in `web/src/lib/api.ts` calling `POST /api/workspaces/personal`.
- [ ] Link and explanation dialog on **All workspaces** and Welcome (`Workspaces.svelte`, new Welcome).
- [ ] Remove the **Personal** tab; the personal workspace shows in the switcher only when it exists.
- [ ] Personal workspace lives at `/w/<id>` (`Workspace.svelte`, `Members.svelte`, breadcrumbs in
      Parts, Stock, Locations, Low stock stop linking it to `/`).
- [ ] Reword the Workspaces page intro (`Workspaces.svelte`).
