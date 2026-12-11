# Invite my team with a link

**Who:** workspace admin · **How often:** a few times a term (new members, a new link each time one
expires) · **Device:** desktop mostly, phone sometimes · **Requirements:** WS-06, WS-07, WS-13, AUTH-09

## Starting point

An admin wants a link to paste in the team chat so people can join. They're in the workspace.

## Today

Assumed start: the workspace page (`/w/<id>`, `Workspace.svelte`); from `/` add 2 taps
(**Workspaces**, then the workspace).

1. Tap **Members & invite links** in the page's subtitle (or **⋯** › **Members & invite links**):
   `/w/<id>/members` (`web/src/routes/Members.svelte`).
2. Scroll past the member list to **Invite links**. Set **Joins as** (default **Viewer**), **Expires
   after** (default **7 days**; 1, 7, 30 days or **Never**), **Max uses** (blank = no limit) and **Only
   for email domain** (optional). Tap **Create link**.
3. The link appears in a box with **Copy**. Tap **Copy** ("Link copied"). "Copy it now: for safety,
   the link isn't shown again."

Live links are listed with what they do ("Joins as editor · 3 uses · expires …") and **Turn off**
(confirm **Turn off**). Old links hide behind **Show N old links**.

**Taps:** 3 (4 if changing the role) · **Screens:** 2. Matches `e2e/flows.spec.ts` (`ws_06`).

## Problems

- **New user:** the invite form is below the member list; on a phone it's a long scroll. The
  default role is Viewer, which is rarely what a team wants for builders.
- **Veteran:** the role, expiry and domain reset every time. A lost link can't be copied again, so
  they make a new one (and the old one stays live until it expires or is turned off).
- **Phone:** no share sheet; copy, switch app, paste.
- Links don't get past the sign-up allowlist; the page says so, but not who that affects.

## Proposed

1. **More** tab › **Members & invite links**. (On a new workspace, **Get started** › **Invite your
   team** goes straight here.)
2. **Invite links** comes first for admins, above the member list, with the last-used settings as
   the defaults (remembered per workspace, on the device). Tap **Create link**.
3. Tap **Share** (phone: the system share sheet) or **Copy** (desktop).

**Taps:** 3 (new user) · 3 (veteran, settings remembered)

**Veteran shortcuts:** remembered role, expiry and domain; the share sheet on phones.

## Edge cases

- **Editor or viewer:** sees the member list only, no invite section; the page says "Ask an admin
  for an invite link" and names the admins.
- **Archived workspace:** no invite section; links to it are refused at join.
- **Allowlist:** under the domain field, one line: "People whose email isn't allowed to sign up here
  can't use links. Add them by email instead." (Adding by email passes the allowlist, see
  [add a member by email](add-member-by-email.md).)
- **Lost link:** keep it unrecoverable (it's stored hashed), but put **Turn off** right next to the
  new link so replacing it is one more tap.
- **Offline:** creating needs a connection; the button says so.

## Changes needed

- [ ] Invite links above the member list for admins (`Members.svelte`).
- [ ] Remember the last link settings per workspace (`Members.svelte`, localStorage).
- [ ] **Share** via `navigator.share` where available, **Copy** otherwise (`Members.svelte`).
- [ ] Allowlist hint pointing to add-by-email (`Members.svelte`).
- [ ] **More** tab entry (navigation.md §3).
