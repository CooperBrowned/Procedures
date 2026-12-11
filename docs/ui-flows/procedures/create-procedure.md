# Write a new procedure

**Who:** lead / solo · **How often:** weekly · **Device:** desktop, mostly ·
**Requirements:** PROC-01, REV-01, WS-01, WS-03 (v0.4), SHR-06

## Starting point

A lead has a job the team keeps doing from memory ("Arm the flight computer") and wants it written
down. Nothing in hand but the title.

## Today

Two starting points, because the app still treats `/` as the personal workspace.

**Solo user, from `/` (Personal, `web/src/routes/Home.svelte`):**

1. Tap **New procedure** (top right). Dialog "New procedure" (`NameDialog.svelte`): type the **Title**.
2. Tap **Create**. The new draft opens at `/p/:id/rev/A` (`Revision.svelte` with `Editor.svelte`).

**Team member, from `/`:**

1. Tap the **Workspaces** tab (`Workspaces.svelte`), then **Rockets** (`Workspace.svelte`).
2. Tap **New procedure**, type the **Title**, tap **Create**. Same editor.

To put it in a folder, open the folder first (+1 tap per level) and use its **New procedure**
(`Folder.svelte`). There is no folder choice in the dialog. The description is set later, from the
procedure page: **⋯ → Edit description**.

**Taps:** 2 solo · 4 team member (+1 per folder) · **Screens:** 2–3

**Broken since the server change:** a user with no personal workspace sees an error on `/`
(`GET /api/library` answers 404), and **New procedure** there fails with "choose which workspace it
goes in". Nothing in the UI calls `POST /api/workspaces/personal`, so a new solo user can't get a
personal workspace at all. Their only route is **Workspaces → New workspace → Create → New
procedure → Create** (5 taps), making a one-person team.

## Problems

- **New user:** a team member who lands on `/` sees "Personal", not their team. If they create a
  procedure there (older accounts still have a personal workspace), the team never sees it.
- **Veteran:** two taps to reach the team before anything else. Writing into a folder means
  browsing into it first; the dialog can't remember "I always put these in Avionics".
- **Phone:** works, but the editor is built for a wide screen; fine for a quick draft.

## Proposed

1. **Procedures** tab. The list of the current workspace's procedures and folders.
2. Tap **New procedure** (the page's one main action). The dialog asks for **Title**, shows
   **In: Rockets › Avionics ▾** (the folder you're looking at, else the last folder you created
   into), and a collapsed **Add a description** link.
3. Tap **Create**. The draft editor opens on Rev A with the cursor in the first step's title.

**Taps:** 3 (new user) · 3 (veteran, with the remembered folder, no browsing)

**Veteran shortcuts:** remembered folder in the dialog; <kbd>N</kbd> on the Procedures tab opens the
dialog; <kbd>Enter</kbd> submits.

## Edge cases

- **Viewer:** no **New procedure** button. The empty list says "Ask an editor or admin of Rockets
  to add procedures" and names them.
- **Empty** workspace: the Procedures tab's empty state says what a procedure is and holds the
  **New procedure** button; Home's **Get started** list has "Write your first procedure".
- **Offline:** creating needs a connection (drafts are online-only, EDIT-16). Disable the button
  with "Reconnect to create a procedure" instead of failing after the dialog.
- **Phone:** same path from the bottom bar.

## Changes needed

- [ ] Procedures tab with **New procedure** as its main action (new route under `/w/:id/procedures`,
      or `Workspace.svelte` split from the new Home).
- [ ] Folder picker and optional description in the dialog; remember the last folder per workspace
      (`NameDialog.svelte` → a `NewProcedureDialog.svelte`; `library.createProcedure` already takes
      both).
- [ ] Stop creating into "personal" by default: always send `workspace_id` (`Home.svelte`,
      `api.ts` `createProcedure`).
- [ ] Offline: disable **New procedure** with a reason.
- [ ] Viewer empty state names who can add procedures.
