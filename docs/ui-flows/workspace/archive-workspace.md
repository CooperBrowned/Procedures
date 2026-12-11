# Archive a workspace (and bring it back)

**Who:** workspace admin · **How often:** rarely (end of a project or team) · **Device:** desktop ·
**Requirements:** WS-03, WS-09, WS-13, UI-06

## Starting point

A project is over. The admin wants its workspace read-only and out of everyone's list, without
losing anything. Later, someone may need it back.

## Today

Assumed start: the workspace page (`/w/<id>`, `Workspace.svelte`).

**Archive**

1. Tap **⋯** (More actions) at the top right.
2. Tap **Archive workspace**.
3. Confirm: "Archive *name*? Everything in it becomes read-only for every member, and it's hidden
   from the workspace list. An admin can unarchive it at any time. Nothing is deleted." Tap
   **Archive**.

A toast says "Workspace archived". The page stays open with an **Archived** tag and the notice "This
workspace is archived, so everything in it is read-only."

**Unarchive**

1. Tap the **Workspaces** tab (`Workspaces.svelte`).
2. Tick **Show archived**.
3. Tap the workspace (it has an **Archived** tag).
4. Tap **⋯**, then **Unarchive workspace** (no confirmation; it's harmless).

**Taps:** 3 to archive · 5 to unarchive · **Screens:** 1 / 2

The personal workspace can't be archived (the server refuses; the UI never offers it).

## Problems

- **New user:** fine; **⋯** is where a rare, admin-only action belongs.
- **Veteran:** fine.
- Members aren't told; the workspace just vanishes from their list. That's acceptable: it's still
  reachable by link and read-only.

## Proposed

**Archive**

1. **More** › **Workspace settings**.
2. In a **Danger zone** box at the bottom: **Archive workspace**.
3. Confirm **Archive** (same text as today).

**Unarchive**

1. **Workspace switcher** › **All workspaces**.
2. Expand **Archived (n)** at the bottom of the list (instead of a checkbox that changes the URL).
3. Open it: the archived notice at the top has **Unarchive** right in it, for admins.

**Taps:** 3 to archive · 3 to unarchive (new user and veteran)

**Veteran shortcuts:** none needed; it's rare.

## Edge cases

- **Viewer / editor:** **Workspace settings** shows only **Leave workspace**; no archive.
- **Current workspace archived:** it stays current for whoever archived it (they may want to check
  it); for others, `/` skips archived workspaces when choosing where to land.
- **Invite links** to an archived workspace are refused at join (as today).
- **Offline:** needs a connection.

## Changes needed

- [ ] **Workspace settings** page with rename, archive and leave (new
      `web/src/routes/WorkspaceSettings.svelte`; actions move out of `Workspace.svelte`'s **⋯**).
- [ ] **Unarchive** button inside the archived notice (`Workspace.svelte` / new Home).
- [ ] **Archived (n)** fold on All workspaces (`Workspaces.svelte`).
- [ ] `/` landing skips archived workspaces (`App.svelte`).
