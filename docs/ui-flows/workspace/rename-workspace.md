# Rename a workspace

**Who:** workspace admin · **How often:** rarely · **Device:** either · **Requirements:** WS-09, WS-13

## Starting point

The team's name changed, or the first name was a placeholder.

## Today

Assumed start: the workspace page (`/w/<id>`, `Workspace.svelte`).

1. Tap **⋯** (More actions).
2. Tap **Rename workspace**: a dialog with **Name**, pre-filled.
3. Edit, tap **Save**. The page title updates.

**Taps:** 3 (plus typing) · **Screens:** 1 (and a dialog)

Hidden for non-admins and for archived workspaces. The personal workspace isn't offered (its page
redirects to `/`, which has no rename).

## Problems

- **New user:** fine.
- **Veteran:** fine.
- None on phone or offline beyond "needs a connection".

## Proposed

1. **More** › **Workspace settings**.
2. **Name** field at the top, with **Save**.

**Taps:** 2 (plus typing) (new user and veteran)

**Veteran shortcuts:** Enter saves.

The personal workspace can be renamed too (the server allows it); it's still marked as personal in
the switcher.

## Edge cases

- **Viewer / editor:** sees the name, not the field.
- **Archived:** read-only; unarchive first.
- **Offline:** needs a connection; the button says so.

## Changes needed

- [ ] Rename on the new **Workspace settings** page (`WorkspaceSettings.svelte`), removed from **⋯**.
