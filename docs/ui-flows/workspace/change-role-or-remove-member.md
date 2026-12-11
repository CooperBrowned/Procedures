# Change someone's role, or remove them

**Who:** workspace admin · **How often:** rarely · **Device:** desktop mostly ·
**Requirements:** WS-04, WS-05, WS-07, WS-08, WS-13, UI-06

## Starting point

An admin wants to make a member an editor, viewer or admin, or take them out of the workspace.

## Today

Assumed start: the workspace page (`/w/<id>`, `Workspace.svelte`).

**Change role**

1. Tap **Members & invite links**: `/w/<id>/members` (`Members.svelte`).
2. Find the person; tap the role dropdown next to their name.
3. Pick **Viewer**, **Editor** or **Admin**. Viewer and Editor save at once. **Admin** asks first:
   "Make *name* an admin?" explaining what admins can do; tap **Make admin**.

**Remove**

1. **Members & invite links**.
2. Tap **Remove** on their row.
3. "Remove *name*? They lose access to everything in this workspace right away…"; tap **Remove**.

**Taps:** 3 (4 for admin) · **Screens:** 2 (and a dialog)

Rules the page enforces: the last admin can't be demoted or removed (their role shows as text, with
a tooltip); **Admin** is disabled for someone who hasn't signed in yet. Non-admins see roles as text
and no buttons. A **What each role can do** fold explains the three roles.

## Problems

- **New user:** fine; the dropdown and button are where you'd look. The last-admin rule shows only as
  a tooltip, which phones don't show.
- **Veteran:** with many members, finding one person means scrolling; there's no filter.
- Removing is immediate and confirmed; changing editor ↔ viewer isn't confirmed, which is right
  (it's easy to undo).

## Proposed

1. **More** › **Members & invite links**.
2. Type in the **Find a member** box (shown once there are more than ~10 members), or scroll.
3. Change the role in place, or tap **Remove** and confirm (as today).

**Taps:** 3 (new user) · 3 (veteran, with the filter)

**Veteran shortcuts:** the filter box; keyboard: Tab through rows, dropdown with arrow keys.

## Edge cases

- **Last admin:** show "Only admin" as a visible tag on the row, and the line "Make someone else an
  admin before you can leave" (already shown to the admin themself).
- **Pending member:** **Remove** works; **Admin** stays disabled with "after they first sign in"
  visible, not only on hover.
- **Removed while they're using the app:** their next request is refused (WS-08); their app should
  say "You've been removed from *workspace*" and go to their next workspace or Welcome.
- **Offline:** needs a connection.

## Changes needed

- [ ] Visible "Only admin" tag and pending-member hint instead of tooltips (`Members.svelte`).
- [ ] Member filter box above a long list (`Members.svelte`).
- [ ] Handle "removed from the current workspace" gracefully (current-workspace logic, `App.svelte`).
