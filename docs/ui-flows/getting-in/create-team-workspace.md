# Create a workspace for my team

**Who:** lead / admin · **How often:** rarely (once per team) · **Device:** desktop, usually ·
**Requirements:** WS-01, WS-02, WS-05, WS-06, IPN-02, IPN-04

## Starting point

A lead wants a shared place for their team's procedures, parts and stock. They may already be in
other workspaces, or in none.

## Today

Assumed start: any page with the top tabs.

1. Tap the **Workspaces** tab (`/w`, `web/src/routes/Workspaces.svelte`).
2. Tap **New workspace** (top right). A dialog: **Name**.
3. Type the name, tap **Create**: the new workspace page (`/w/<id>`, `Workspace.svelte`), "You're an
   admin here", an empty list: "Nothing here yet. Create a procedure or folder to get started."

**Taps:** 3 (plus typing) · **Screens:** 2 (and a dialog). Matches `e2e/flows.spec.ts` (`ws_06`).

What the new workspace has: part numbers default to `S`/`C`, 5 digits, this year's stamp, and no
categories. Nothing tells the admin that categories, members and invite links come next; they're
small links in the page's subtitle (**Members & invite links**, **Parts**, **Stock**) and in **⋯**.

Someone with no workspace at all can't get here easily: `/` errors (no personal workspace), so they'd
have to find the **Workspaces** tab on their own.

## Problems

- **New user:** the empty workspace says to create a procedure, but the first useful steps for a team
  are categories and inviting people. The Workspaces page text still says parts and stock are
  coming "soon".
- **Veteran:** fine; 3 taps for something done once a year.
- A team member who opened the site without their invite link might make a workspace by mistake,
  thinking it's how to get in.

## Proposed

1. Open the **workspace switcher** › **All workspaces** (or, with no workspace yet, the Welcome page).
2. Tap **New workspace**. The dialog asks for **Name** and says in one line: "For a team. You'll be its
   admin and can invite people next."
3. Tap **Create**: the new workspace's **Home**, showing the **Get started** list (navigation.md §4):
   **Invite your team** (opens Members & invite links), **Set up part categories** (opens
   Categories & part numbers), **Write a procedure**. Each line disappears once done.

**Taps:** 3 (new user) · 3 (veteran)

**Veteran shortcuts:** none needed. The **Get started** list is gone once its items are done, so it
never gets in the way of a second workspace's admin who skips it; add a small **Hide** on it.

## Edge cases

- **Welcome page** (in no workspace): **Create a workspace for a team** sits below "Got an invite
  link? Open it to join your team", so someone looking for their team reads that first.
- **Name limits:** 1–100 characters (server checks); the dialog shows the error inline.
- **Rate limit:** 20 per hour per person; the error should say "try again later".
- **Offline:** needs a connection; disable **Create** with "Needs a connection".
- **Phone:** works; the Get started links lead to desktop-heavy pages, which is fine.

## Changes needed

- [ ] **All workspaces** page with **New workspace** (today's `Workspaces.svelte`, reworded: drop "soon").
- [ ] One-line purpose text in the New workspace dialog (`Workspaces.svelte`, `NameDialog`).
- [ ] **Get started** list on a new workspace's Home (new Home page, navigation.md §4).
- [ ] Welcome page entry point (new, see [first sign-in with no invite](first-sign-in-no-invite.md)).
