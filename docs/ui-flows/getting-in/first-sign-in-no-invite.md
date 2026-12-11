# Sign in for the first time without an invite

**Who:** anyone who found the site's address (a team member who skipped the link, a solo user, a
curious visitor) · **How often:** once · **Device:** either ·
**Requirements:** AUTH-01, AUTH-09, WS-02, WS-03 (v0.4), D20, D85

## Starting point

They open the site's home address, not an invite link. They have no account yet.

## Today

1. Landing page (`web/src/routes/SignIn.svelte`): what the app does, **Sign in with Google**. Tap it.
2. Google's account chooser.
3. Then one of two things:
   - **Refused** (the deployment's sign-up allowlist doesn't include them, AUTH-09; production allows
     `umd.edu` and `terpmail.umd.edu`, D20): back to the landing page with "**This site is
     invite-only.** That Google account isn't on the list, so no account was created. Ask someone who
     uses Procedures here to share a procedure with your email address…".
   - **Allowed:** they land on `/`, which is **Personal** (`Home.svelte`). They have no personal
     workspace any more, so the page shows `no_personal_workspace` and **Try again**, under a
     **New procedure** button that fails with "choose which workspace it goes in". To get anywhere
     they'd have to guess the **Workspaces** tab, which shows an empty list (no empty-state text)
     and **New workspace**.

**Taps:** 2 to a broken page · **Screens:** 3

## Problems

- **New user:** the first screen after sign-in is an error with a raw code. A team member who should
  have used the invite link gets no hint that that's what's missing.
- **Team member:** the only visible next step is **New workspace**, which makes a stray workspace
  instead of joining the team's.
- **Refused:** the advice is about sharing a procedure; for a team, the fix is an admin adding their
  email to the workspace (that passes the allowlist too).

## Proposed

1. Landing page, **Sign in with Google**.
2. Google's chooser.
3. **Welcome** page (navigation.md §5), in this order:
   - "You're not in a workspace yet."
   - **Got an invite link?** "Open it, or paste it here." A text box and **Join**. This is the main
     action: most people here are a team member who skipped the link.
   - "No link? Ask your team's admin to send one, or to add *your email*." (Shows their email.)
   - Below a divider: **Create a workspace for a team** (a plain button), and under it the link
     **Just for yourself? Create a personal workspace** (see
     [create a personal workspace](create-personal-workspace.md)).

**Taps:** 2 to Welcome, then 2 to join with a pasted link (new user) · same for a veteran (a veteran
never sees this page again)

**Veteran shortcuts:** none; Welcome only shows to someone in no workspace.

## Edge cases

- **Added by email before signing in** (WS-05): they're already a member, so they skip Welcome and
  land in that workspace's Home.
- **Something shared with them directly** (SHR-03) but no workspace: Welcome also shows **Shared
  with me** with the shared items, so they're one tap away.
- **Refused by the allowlist:** "This Google account can't create an account here. If your team uses
  Procedures, ask an admin to add *email* to the workspace, then sign in again." Plus **Use a
  different Google account**.
- **Offline:** sign-in needs a connection; say so.
- **Leaves their last workspace later:** they get Welcome again, which is right.

## Changes needed

- [ ] New Welcome page for signed-in users in no workspace (`web/src/routes/Welcome.svelte`,
      routed from `/` in `App.svelte`).
- [ ] Paste-a-link box that accepts a full URL or a token and opens `/join/<token>`.
- [ ] Rewrite the invite-only message (`SignIn.svelte`).
- [ ] Empty state for the workspaces list (`Workspaces.svelte`).
