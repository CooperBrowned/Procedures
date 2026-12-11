# Join another workspace with an invite link

**Who:** team member / lead · **How often:** rarely · **Device:** either ·
**Requirements:** WS-06, WS-08

## Starting point

Someone already uses Procedures (say, in Rockets) and is sent a link to a second workspace (say,
Payload). They're signed in on this device.

## Today

1. Tap the link: `/join/<token>` opens the Join page (`web/src/routes/Join.svelte`): "You've been
   invited to **Payload** as a **viewer**", the role's help text, **Not now** / **Join Payload**.
2. Tap **Join Payload**: the workspace page (`/w/<id>`, `Workspace.svelte`).

**Taps:** 1 · **Screens:** 2

That's the whole flow, and it's good. Details:

- A link never lowers a role. If they're already at or above the link's role, the page says "You're
  already an editor there" with **Open Payload**.
- A higher role on the link raises theirs (viewer → editor).
- To get back to Rockets afterwards: **Workspaces** tab, then **Rockets** (2 taps).
- **Not now** goes to `/`, which errors for anyone without a personal workspace.

## Problems

- **New user:** after joining, nothing shows they now have two workspaces or where to switch.
- **Veteran:** none in the join itself; switching back is 2 taps from anywhere, which is fine.
- **Not now** leads to an error page (no personal workspace).

## Proposed

1. Tap the link: the Join page as today.
2. Tap **Join Payload**: **Payload Home**. Payload becomes the current workspace; the switcher in the
   top bar now reads **Payload ▾** and lists both, which is how they learn where switching lives.

**Taps:** 1 (new user) · 1 (veteran)

**Veteran shortcuts:** none needed.

**Not now** goes back to the workspace they were in (the current workspace), not `/`.

## Edge cases

- **Signed out:** sign in first, then the Join page (as in
  [first sign-in from an invite](first-sign-in-from-invite.md)).
- **Archived workspace:** the Join page says it's archived and they can't join (as today).
- **Wrong Google account** (link limited to a domain): the page says the link is for `@domain` only.
  Proposed: add "You're signed in as *email*" with a **Sign out** link, so they can switch accounts.
- **Offline:** joining needs a connection; say so on the button rather than failing.

## Changes needed

- [ ] **Not now** returns to the current workspace (`Join.svelte`).
- [ ] Show the signed-in email on the Join page when the link has a domain limit (`Join.svelte`).
- [ ] Joining makes that workspace current (shared with the switcher work).
