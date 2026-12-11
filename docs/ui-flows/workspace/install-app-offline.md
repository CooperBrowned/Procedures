# Install the app so it works offline in the shop

**Who:** team member (phone in the shop) · **How often:** once per device · **Device:** phone,
mostly · **Requirements:** OFF-01, OFF-02, OFF-02a, OFF-05, OFF-06, UI-01

## Starting point

A team member wants Procedures on their home screen, and wants procedures and runs to work where
there's no signal.

## Today

There is no **Install** button anywhere in the app.

- **iPhone/iPad in Safari:** a banner on every page: "To keep procedures and runs available offline
  on this iPhone or iPad, tap Share, then **Add to Home Screen**, and open Procedures from there."
  with **Dismiss** (`App.svelte`, `lib/offline/device.svelte.ts`). Following it: Share (1) → scroll →
  **Add to Home Screen** (2) → **Add** (3), all in Safari's own UI.
- **Android / desktop Chrome, Edge:** only the browser's own install icon or menu item (the app has a
  manifest and service worker, `web/vite.config.ts`, `web/src/sw.ts`). Nothing in the app points to it.
- **Settings** shows "This browser may clear offline copies if the device runs low on space.
  Installing the app usually prevents this" when persistent storage was refused.

Offline already works without installing: procedures and runs opened in the last 30 days are saved
automatically; **Keep offline on this device** in a procedure's or run's **⋯** keeps one longer.
Parts and stock need a connection ("Offline: inventory needs a connection").

The installed app opens at `/` (`start_url`), which is **Personal**. For anyone without a personal
workspace, that page now errors (`no_personal_workspace`).

**Taps:** 3 in Safari on iOS; on Android, unknown to the user · **Screens:** browser UI only

## Problems

- **New user:** on Android, nothing says installing is possible or why it helps. On iOS, the banner
  shows before they've done anything, on every page, until dismissed.
- **Veteran:** once dismissed, the iOS banner is gone for good (right), but there's no way back to
  the instructions.
- The installed app opens on an error page for team members.

## Proposed

1. **Account** › **Install the app**.
   - Android / desktop Chrome and Edge: shows the browser's install prompt (`beforeinstallprompt`).
     One more tap: **Install**.
   - iOS Safari: a short sheet with the three Safari steps and a picture of the Share icon.
   - Already installed (running standalone): the item is hidden.
2. On iOS, the banner shows only after the first time something is saved offline (first procedure or
   run opened), and once dismissed, the same text lives under **Install the app**.

The installed app opens at `/`, which lands in the last workspace used (navigation.md §5).

**Taps:** 2–3 (new user) · 0 (veteran: done once)

**Veteran shortcuts:** none; it's once per device.

## Edge cases

- **Offline cold start:** the installed app opens with no network (OFF-01) and shows the last
  workspace's cached Home.
- **Inventory offline:** Parts and Stock say they need a connection; Home should still show cached
  runs and procedures.
- **Desktop:** install is optional; keep the item, it's harmless.
- **Shared device:** installing doesn't change what's cached; see [sign out](sign-out.md).

## Changes needed

- [ ] **Install the app** in the Account menu, using `beforeinstallprompt` where available and iOS
      steps otherwise (`App.svelte`, `lib/pwa.svelte.ts`, `lib/offline/device.svelte.ts`).
- [ ] Show the iOS banner only after something is cached (`device.svelte.ts`).
- [ ] `/` lands in the last workspace, so the installed app opens somewhere useful (`App.svelte`).
