# Sign out

**Who:** everyone (mostly on shared or borrowed devices) · **How often:** rarely · **Device:** either ·
**Requirements:** AUTH-06, AUTH-08, OFF-02, OFF-05

## Starting point

Someone is done on a shop computer or a borrowed phone, or wants to switch Google accounts.

## Today

1. Tap the person icon at the top right: `/settings` (`web/src/routes/Settings.svelte`).
2. Scroll to the bottom (past Profile, Appearance, Offline, Photo storage) and tap **Sign out** (red).
3. If changes are waiting to sync: "Sign out with unsynced changes? **N unsynced changes**. These
   changes are only on this device. If you sign out now they may be lost." Tap **Sign out anyway**
   (or cancel).

The app shows the landing page, but the address stays `/settings`, so signing straight back in
returns to Settings.

**Taps:** 2 (3 with unsynced changes) · **Screens:** 2

Offline copies of procedures and runs stay on the device after sign-out (nothing in
`lib/offline/` clears them on sign-out). The waiting changes are kept per user and sync when that
person signs in again.

## Problems

- **New user:** **Sign out** is at the very bottom of a long page; on a phone it takes a long scroll.
- **Veteran:** same; 2 taps plus a scroll.
- **Shared device:** the next person can't open the previous person's data through the app while
  signed out, but it's still in the browser's storage. There's no "remove my data from this device".

## Proposed

1. Tap **Account** (top right).
2. Tap **Sign out**. Confirmation only when there are unsynced changes (AUTH-08), as today.

After signing out, go to `/` (the landing page).

On the confirmation (and in Settings › **This device**), offer **Also remove offline copies from this
device**, unticked, for shared devices. Waiting changes are never removed by it.

**Taps:** 2 (new user) · 2 (veteran)

**Veteran shortcuts:** none needed.

## Edge cases

- **Offline:** today **Sign out** silently does nothing: the logout request fails, the error isn't
  caught, and they stay signed in (`signOut` in `Settings.svelte`). Proposed: sign out on the device
  at once and end the server session when back online (or let it expire); warn that unsynced
  changes can't sync until they sign in again.
- **Session already expired:** the red "Your session expired" banner with **Sign in** shows instead
  (`App.svelte`); signing out isn't needed.
- **Viewer / any role:** same for everyone.

## Changes needed

- [ ] **Sign out** in the Account menu (`App.svelte`, new `AccountMenu.svelte`).
- [ ] After sign-out, navigate to `/` (`Settings.svelte` / `AccountMenu.svelte`).
- [ ] Sign out works offline (catch the failed request, clear the session locally).
- [ ] Optional "remove offline copies" on sign-out (`lib/offline/cache.ts`: clear everything but the
      outbox).
