# Share a procedure with someone outside the workspace

**Who:** lead / owner · **How often:** rarely · **Device:** desktop ·
**Requirements:** SHR-01–04, SHR-07–09, WS-04, WS-11, AUTH-01

## Starting point

A contractor or the range safety officer needs to see "Arm the flight computer", but isn't in
Rockets and shouldn't see the rest. The lead has their email.

## Today

**Solo, from `/`:** tap the procedure. **Team member:** **Workspaces** → **Rockets** → the
procedure. Then on the procedure page (`Procedure.svelte`):

1. **⋯ → Share** (shown to editors). Dialog "Share "Arm the flight computer""
   (`ShareDialog.svelte`).
2. Type an email in **Add people by email**, choose **Viewer** or **Editor**, tap **Share**. The
   person appears under **People with access** (role can be changed; **Remove** asks first).
   An email with no account gets a pending grant that activates at their first sign-in (SHR-03).
3. Tap **Copy link** ("People need access (above) to open it."), and send it yourself: the app sends
   no email (AUTH-01).

Also: **General access** → **Anyone with the link who signs in can view**; an old org-wide grant
shows with **Remove**; a notice that run photos keep GPS data; and, for the owner, **Transfer
ownership** (email + **Transfer**, confirmed). Folders share the same way (folder **⋯ → Share**).

The recipient finds it under **Shared with me** (`Shared.svelte`), or opens the link.

**Taps:** 5–6 solo · 7–8 team member · **Screens:** 2 + dialog

## Problems

- **New user:** the dialog lists only the owner and direct shares. In a team workspace it looks as
  if nobody else can see the procedure, when all of Rockets can. Leads add teammates by hand
  "to be safe".
- **Recipient:** nothing tells them; the sharer must remember **Copy link** and send it. The link
  is the procedure's URL, so it's the same for everyone.
- **Veteran:** fine for a rare task. The role resets to **Viewer** every time.
- Lists don't show which items are shared outside the workspace.

## Proposed

1. **Procedures** tab → the procedure → **⋯ → Share** (rare, so it stays under **⋯**).
2. The dialog starts with a line: "**Everyone in Rockets** can edit or view this (workspace
   members)". Below it, **Add people outside Rockets**: email, role, **Share**.
3. After **Share**, the dialog shows "Send them this link" with **Copy link** right there.
4. Lists show a small "Shared" marker on items with outside grants.

**Taps:** 6 (new user) · 5 (veteran: last role remembered)

**Veteran shortcuts:** remembered role; <kbd>Enter</kbd> to share.

## Edge cases

- **Teammate's email:** say "Already in Rockets as an editor" instead of adding a grant.
- **Viewer:** no **Share** (as today).
- **Outsider opening the link:** they see the procedure only, under **Shared with me**; referenced
  parts show name and IPN only (WS-11).
- **Offline:** sharing needs a connection.
- **Phone:** same dialog, full screen.

## Changes needed

- [ ] Show workspace access in the dialog, and recognize members' emails (`ShareDialog.svelte`,
      `sharing.list` returns the workspace and role).
- [ ] "Send them this link" step after **Share** (`ShareDialog.svelte`).
- [ ] Remember the last role (per device).
- [ ] "Shared" marker in lists (`ItemList.svelte`, `ListItem` gains a flag).
