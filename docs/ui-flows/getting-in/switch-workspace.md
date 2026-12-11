# Switch to another workspace

**Who:** anyone in two or more workspaces (leads, solo users with a team) · **How often:** daily
for some, never for most · **Device:** either · **Requirements:** WS-01, WS-03

## Starting point

Someone is in Rockets and wants Payload, or their personal workspace. They're anywhere in the app.

## Today

Assumed start: a page inside Rockets with the top tabs showing (every page except a run).

1. Tap the **Workspaces** tab (`/w`, `web/src/routes/Workspaces.svelte`): a list of their workspaces,
   personal first, each with member count and role.
2. Tap **Payload**: its workspace page (`/w/<id>`, `Workspace.svelte`).

For the personal workspace it's one tap: the **Personal** tab (`/`, `Home.svelte`).

**Taps:** 2 (1 for Personal) · **Screens:** 2

Notes from the code:

- The app doesn't remember the workspace. The logo and `/` always mean Personal, which now errors
  for anyone who doesn't have one.
- Nothing on a page says which workspace you're in, except the breadcrumbs (**Workspaces ›
  Rockets** on Parts, Stock, Members).
- On the run page the tabs are hidden, so the only ways out are Back or the logo (→ Personal).
- Archived workspaces only appear with **Show archived** ticked.

## Problems

- **New user:** "Personal" vs "Workspaces" as tabs suggests two kinds of thing, not one list of
  places. Someone without a personal workspace sees a **Personal** tab that leads to an error.
- **Veteran:** fine at 2 taps, but every inventory page is one level deeper than it should be, and
  `/` never remembers where they work.

## Proposed

1. Tap the **workspace switcher** (the current name with ▾, top bar, every page including runs).
2. Tap **Payload**. They land on the same tab they were on (Parts stays Parts) if it exists there,
   otherwise Home. Payload becomes current, so `/` and the logo go there from now on.

The menu lists their workspaces (Personal among them only if they have one), then **Shared with me**
(only when something is), then **All workspaces**.

**Taps:** 2 (new user) · 2 (veteran)

**Veteran shortcuts:** search finds parts and procedures in every workspace, and opening a result
switches to its workspace; keyboard: arrow keys and Enter in the open menu.

## Edge cases

- **One workspace:** the switcher still shows, with that one and **All workspaces**. It costs nothing
  and teaches where workspaces live.
- **Removed from the current workspace:** the next page load says so and falls back to the most
  recently joined workspace, or Welcome.
- **Offline:** the list comes from the device cache; switching to a workspace with nothing cached
  shows what's available offline.
- **Phone:** the switcher is the left of the top bar; long names truncate with the ▾ kept visible.

## Changes needed

- [ ] Workspace switcher component in the top bar (`App.svelte`, new `lib/components/WorkspaceSwitcher.svelte`).
- [ ] Remember the current workspace per device; `/` and the logo use it.
- [ ] Replace **Personal · Workspaces · Shared with me** with the workspace tabs (navigation.md §3).
- [ ] Keep the switcher visible on the run page (it's in the top bar, not the tab row).
- [ ] Personal workspace at `/w/<id>` like any other (`Workspace.svelte` stops redirecting to `/`).
