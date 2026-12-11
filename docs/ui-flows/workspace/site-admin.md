# Manage the site: orgs, site admins, quotas

**Who:** site admin (Cooper and a few others; not workspace admins) · **How often:** rarely ·
**Device:** desktop · **Requirements:** ORG-01, ORG-04, ORG-05, ORG-06, WS-12, AUD-01

## Starting point

A site admin wants to check free-plan usage, add a domain to an org, see which workspaces exist, or
make someone else a site admin.

## Today

1. Tap **Admin** in the top bar (desktop only; it's hidden on narrow screens), or on a phone: the
   person icon → **Admin: organizations, admins and quotas** at the top of Settings. Either opens
   `/admin` (`web/src/routes/Admin.svelte`).

The page, top to bottom:

- "Admins manage organizations and other admins. Being an admin doesn't give access to anyone's
  procedures."
- **Free-plan usage** with **Refresh** (`QuotaPanel.svelte`).
- **Organizations:** each with its domains (chips with **×**), **Add domain**, **Rename**; then **New
  organization** (Name, Domains, **Create organization**). Removing a domain asks first.
- **Workspaces:** names, members, procedures and photo storage of team workspaces, and one line
  totalling the personal ones. No links in: admins can't open a workspace they're not in (WS-12).
- **Users and admins:** search by name or email, **Make admin** / **Revoke admin** (confirmed);
  deploy-config admins show "Admin (deploy config)".

**Taps:** 1 on desktop, 2 on a phone · **Screens:** 1

## Problems

- **New user (new site admin):** fine; the page explains itself.
- **Veteran:** the page is long; the section they want is a scroll away.
- **Admin** in the top bar takes space on every page for a handful of people, and disappears on
  phones anyway.

## Proposed

1. **Account** › **Admin** (shown only to site admins), on every screen size.
2. The same page, with a short row of section links at the top (**Usage · Organizations ·
   Workspaces · Users**) that jump down the page.

**Taps:** 2 (new user) · 2 (veteran; the section links save the scroll)

**Veteran shortcuts:** section anchors in the URL (`/admin#users`), so a bookmark goes straight there.

## Edge cases

- **Not a site admin** opening `/admin`: "You need to be an admin to see this page." Proposed: say
  who the site admins are, or how to contact them.
- **Workspace admins** often think they're "admins": the Account menu never shows **Admin** to them,
  and workspace settings live under **More** in the workspace.
- **Offline:** the page needs a connection; say so instead of empty lists.
- **Phone:** usable; the forms stack.

## Changes needed

- [ ] Move **Admin** from the top bar to the Account menu (`App.svelte`); drop the button from
      `Settings.svelte`.
- [ ] Section links and anchors on `Admin.svelte`.
- [ ] Clearer no-access text on `Admin.svelte`.
