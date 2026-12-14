# Find a part

**Who:** everyone, team members most · **How often:** daily · **Device:** phone in the shop, desktop
when designing · **Requirements:** PART-06, PART-07, IPN-03, IPN-11, UI-07, LBL-01, LBL-05

## Starting point

Someone needs a part: they know its name, part of its number, an MPN, a value ("10k 0603"), or
they're holding something with a label on it.

## Today

Start: a team member's `/` (Home, titled **Personal**). Its search box says "Search procedures by
title", although search also finds parts.

**By search (fastest today)**

1. Magnifier in the top bar (or <kbd>/</kbd>) → `/search` (`Search.svelte`).
2. Type. Parts show under **Parts** (per workspace when you're in several), matched by name, any
   IPN, bare number, MPN or SKU. Obsolete and void parts are left out. Tap one.

**By scanning**

1. Magnifier → **Scan** → point at a label → the part's page (`ScanDialog.svelte`).

**By browsing**

1. **Workspaces** → the workspace → **Parts** (small link) (`Parts.svelte`).
2. Search box "Name, part number, MPN…", **Category** dropdown (one flat list: "LAV — Launch
   vehicle › Avionics"), **Kind**, **Obsolete**, **Void**.
3. With a category picked, **Filter by parameter** opens fields per template parameter
   ("1000..10000" is a range).
4. Tap a part. The newest 200 show; "Search or filter to narrow it down".

**Taps:** search 2 · scan 2 + scan · browse by category 6 · by parameter 8 · **Screens:** 2–4

## Problems

- **New user:** the Home search box says procedures only, so nobody tries a part there. The Parts
  page itself is a small link two screens away.
- **New user:** categories are a long flat dropdown sorted by code, not the tree people set up.
  IPN-11 says the category tree is how parts are browsed; the Categories page shows "N parts" per
  category, but they aren't links.
- **New user:** parameter filters only appear after picking a category, with no hint that they
  exist.
- **Phone:** the filter row (search, two dropdowns, two checkboxes) wraps into a tall block above
  the results.
- **Offline:** global search skips parts and stock when offline, without saying so.

## Proposed

1. **Parts** tab (1 tap, bottom bar on phone). The search box is at the top; on desktop it has
   focus.
2. With no search typed, the list starts with the **category tree** as drill-down rows ("Electrical
   › 12 parts"), then **Recent parts**. Tapping a category narrows the list and shows breadcrumbs
   (**Parts › Electrical › Passives**).
3. Inside a category that has templates, its parameters show as filter chips ("Resistance",
   "Package"); tapping one opens its field.
4. Kind, Obsolete and Void move behind a **Filters** button with a count.
5. Top-bar search and Home's **Scan** stay the veteran paths. Home's search box says "Search
   procedures, parts and stock".
6. Offline: "Parts need a connection. Showing parts you opened recently." with the cached ones.

**Taps:** search 2 (Parts tab, result) · browse 3–4 (Parts, category, sub-category, result) ·
scan 1 + scan

**Veteran shortcuts:** <kbd>/</kbd>; Scan on Home; Recent parts on Home and Parts; filters stay in
the URL so Back returns to them (already true).

## Edge cases

- **Viewer:** same as everyone; find is read-only anyway.
- **Empty:** no parts yet → "No parts yet" with **New part** (editors) or who to ask; no categories
  → see [set-up-categories.md](set-up-categories.md).
- **Several workspaces:** the Parts tab searches the current one; top-bar search covers all, grouped
  by workspace (as today).
- **Old numbers:** a former IPN (from the renumbering) or an earlier revision's IPN still finds the part (IPN-03).

## Changes needed

- [ ] Home search placeholder (`web/src/lib/components/SearchBox.svelte`).
- [ ] Category drill-down and breadcrumbs in `web/src/routes/Parts.svelte` in place of the flat
  dropdown.
- [ ] Parameter filters as chips; **Filters** button for kind / obsolete / void.
- [ ] Offline message and cached recent parts in `Search.svelte` and `Parts.svelte`.
- [ ] **Parts** tab (navigation.md §3).
