# Change my name, theme or offline settings

**Who:** everyone · **How often:** rarely · **Device:** either ·
**Requirements:** AUTH-07, UI-04, OFF-02, OFF-02a, OFF-02d, OFF-06, IMG (photo storage)

## Starting point

Someone wants to fix their display name, switch to dark mode, or free space on their phone.

## Today

1. Tap the person icon at the top right (with their name on desktop; icon only on a phone):
   `/settings` (`web/src/routes/Settings.svelte`).

The page, top to bottom:

- Site admins only: **Admin: organizations, admins and quotas** (a button).
- **Profile:** **Display name** and **Save**; "Email: … (from your Google account)".
- **Appearance:** **Match system**, **Light**, **Dark** (saves on tap).
- **Offline on this device:** how many items are saved and their size; **Kept offline** list with
  **Stop keeping**; a tick box for full-resolution run photos; **Clear offline copies** (confirmed).
  A note if the browser may clear offline copies.
- **Photo storage:** the shared quota meter.
- **Sign out**.
- Links to the Privacy Policy and Terms.

**Taps:** 1 to open, then 1–2 per change · **Screens:** 1

## Problems

- **New user:** the person icon is a reasonable guess for settings. Fine.
- **Veteran:** fine.
- **Photo storage** is a site-wide quota shown to everyone; useful to admins, noise to most. It's
  also what explains why uploads stopped, so it shouldn't vanish.
- Device settings (offline, photos) and account settings (name) are mixed; on a shared device that
  matters little.

## Proposed

1. Tap **Account** (name or avatar, top right) › **Settings**.

Same page, regrouped: **Profile**, **Appearance**, **This device** (offline copies, photo
resolution, **Install the app**), and **Photo storage** shown only when it's above 75% or for site
admins. **Sign out** and **Admin** move to the Account menu, so they're one tap from anywhere.

**Taps:** 2 to open (new user) · 2 (veteran)

**Veteran shortcuts:** none needed; theme follows the system by default.

Going from one tap to two is the cost of a menu. It's worth it: the menu also holds **Sign out**,
**Install the app** and **Admin**, which are each one tap away instead of buried.

## Edge cases

- **Offline:** the page opens; the name can't be saved (say "needs a connection"); offline settings
  work.
- **Long names:** truncate in the top bar, full on the page.
- **Phone:** the Account button is icon-only, as today.

## Changes needed

- [ ] Account menu in the top bar: **Settings**, **Install the app**, **Admin** (site admins),
      **Sign out** (`App.svelte`, new `lib/components/AccountMenu.svelte`).
- [ ] Regroup `Settings.svelte` into Profile / Appearance / This device.
- [ ] Show **Photo storage** only when near full or for site admins (`Settings.svelte`).
