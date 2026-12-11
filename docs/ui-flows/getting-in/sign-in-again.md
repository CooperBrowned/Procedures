# Sign in again

**Who:** everyone · **How often:** rarely (sessions last 30 days and slide with use) ·
**Device:** either · **Requirements:** AUTH-01, AUTH-06, AUTH-08, OFF-05

## Starting point

Someone who already has an account opens the app and isn't signed in: their session ran out, they
signed out, or it's a new device. Sometimes changes are waiting on the device to sync.

## Today

Signed out, every URL shows the landing page (`web/src/routes/SignIn.svelte`) in place of the page
asked for (`App.svelte`).

1. Tap **Sign in with Google**.
2. Google's account chooser: pick the account (often skipped if Google remembers it).
3. The server sends them back to the URL they opened (`?return=` in `signInUrl`, `web/src/lib/api.ts`).

If the session expired while changes were waiting, a red banner on every page says "Your session
expired. N changes are waiting on this device until you sign in again" with **Sign in**
(`App.svelte`, `outbox.needsSignIn`). The changes sync after sign-in.

Offline, the app opens with the account it last saw (`/api/me` comes from the device cache), so a
lapsed session doesn't block offline work.

**Taps:** 1–2 · **Screens:** 2–3

What happens after depends on the URL. If it was `/` (the logo, or the installed app's icon), they
land on **Personal**. For anyone without a personal workspace, that page now shows the error
`no_personal_workspace` and **Try again** (see [first sign-in from an invite](first-sign-in-from-invite.md)).

## Problems

- **New user:** the landing page is a marketing page; a returning user has to find the one button
  among feature cards. Fine, but it doesn't say "Welcome back".
- **Veteran:** none for deep links; for `/`, they land somewhere that isn't their team.
- After **Sign out**, the URL stays `/settings`, so signing straight back in returns to Settings.

## Proposed

1. Same landing page. **Sign in with Google** stays the first thing on it.
2. Google's chooser.
3. Back to the URL they opened. For `/`, the workspace they last used on this device (navigation.md
   §5); on a new device, the workspace they joined most recently.

**Taps:** 1–2 (new user) · 1 (veteran, Google remembers the account)

**Veteran shortcuts:** the remembered workspace; Google's remembered account.

## Edge cases

- **Waiting changes:** keep the banner and its **Sign in** button; it's the right place.
- **Different account on a shared device:** the outbox holds changes per user, so another person's
  changes don't sync under the wrong name. Offline copies of the previous person's procedures stay
  on the device (see [sign out](../workspace/sign-out.md)).
- **Removed from their workspace meanwhile:** the remembered workspace is skipped; if they're in
  none, they get Welcome.
- **Offline, no session ever on this device:** say "Sign in needs a connection" instead of sending
  them to Google.

## Changes needed

- [ ] `/` resolves to the last-used workspace (shared with the first-sign-in change, `App.svelte`).
- [ ] After **Sign out**, show the landing page at `/`, not the old URL (`Settings.svelte`).
- [ ] Offline sign-in message on the landing page (`SignIn.svelte`).
