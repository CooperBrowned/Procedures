# Leave a workspace

**Who:** team member / lead · **How often:** rarely (graduated, switched teams) · **Device:** either ·
**Requirements:** WS-05, WS-08, WS-13, UI-06

## Starting point

Someone no longer works with a team and wants it out of their list.

## Today

Assumed start: the workspace page (`/w/<id>`, `Workspace.svelte`).

1. Tap **Members** in the subtitle (admins see **Members & invite links**): `Members.svelte`.
2. Find their own row ("(you)") and tap **Leave**.
3. Confirm: "Leave *name*? You'll lose access to everything in this workspace right away, unless
   something is shared with you directly." Tap **Leave**.

They go to the **Workspaces** list (`/w`).

**Taps:** 3 · **Screens:** 2 (and a dialog)

The only admin can't leave: no **Leave** button, and "You're the only admin. Make someone else an
admin before you can leave."

## Problems

- **New user:** "leave" lives on the member list, which isn't where people look for it.
- **Veteran:** fine; it's rare.
- If it was their only workspace, they end up on an empty Workspaces list with no text.

## Proposed

1. **More** › **Workspace settings**.
2. **Leave workspace** (for everyone; for the only admin it's disabled with the reason and a link to
   **Members** to make someone else admin).
3. Confirm **Leave** (same text as today).

They land on their next workspace's Home, or Welcome if this was their last.

**Taps:** 3 (new user) · 3 (veteran)

**Veteran shortcuts:** none needed.

**Leave** also stays on their own row in **Members**, where people who look there find it.

## Edge cases

- **Personal workspace:** can't be left (one member, WS-03); no button.
- **Offline:** needs a connection.
- **Unsynced run changes** in that workspace: warn in the confirmation that they'll be refused once
  they've left.

## Changes needed

- [ ] **Leave workspace** on **Workspace settings** (new `WorkspaceSettings.svelte`).
- [ ] After leaving, go to the next workspace or Welcome, not `/w` (`Members.svelte`).
- [ ] Warn about unsynced changes for that workspace (`Members.svelte`, outbox).
