# Export parts or a BOM as CSV

**Who:** lead / author, admin · **How often:** monthly (BOM for ordering: per build) ·
**Device:** desktop · **Requirements:** TRC-04, TRC-05, BOM-07

## Starting point

Someone needs a spreadsheet: the parts list for a review or backup, a board's BOM to order from or
send to an assembler, or a part's history for an audit.

## Today

Start: a team member's `/`.

**Parts list**

1. **Workspaces** → the workspace → **Parts** (small link). 3 taps.
2. Optional: search, **Category**, **Kind**, **Obsolete**, **Void**, parameter filters.
3. **⋯ › Export this list as CSV** → `parts.csv` downloads, with the same filters applied
   (`Parts.svelte`). Anyone in the workspace can do this, viewers included.

**A BOM**

1. Find the designed part: top-bar search → tap (2 taps).
2. In **Bill of materials** (`BomSection.svelte`), **CSV (indented)** or **CSV (flat)**. They show
   only when the revision has lines, in or out of edit mode, for the revision being viewed.

**A part's history**

1. On the part: **⋯ › History** → dialog → **Export CSV** (`Part.svelte`).

**Taps:** parts list 5 · BOM 3 · history 5 (search, result, ⋯, History, Export CSV) · **Screens:** 2–3

## Problems

- **New user:** "Export this list" depends on filters set above it, but the menu item doesn't say
  whether a filter is on. An export with a forgotten category filter looks complete.
- **New user:** the BOM buttons say "indented" and "flat" with no hint which one an assembler or a
  shopping cart wants.
- **Veteran:** the parts export is behind the hard-to-find Parts link and a menu; fine once there.
- Stock on hand with value (also TRC-05) lives on the Stock page; it isn't in this area, but a
  person looking for "export everything" has to know both places.

## Proposed

1. **Parts** tab → optional filters → **⋯ › Export CSV (42 parts)**; with filters on, "(42 of 310
   parts, filtered)". 3 taps.
2. BOM: one **Export CSV ▾** button with two choices: **Flat: one line per part, totals (for
   ordering)** and **Indented: the full tree with levels (for review)**. Same place as today.
3. History: unchanged.
4. **More › Workspace settings** gets **Export everything** later (parts, stock, BOMs as a zip),
   for backups. Not needed now; noted so the menus don't grow a third export door.

**Taps:** parts list 3 · BOM 4 (search, result, Export CSV, choice) · history 5

**Veteran shortcuts:** filters in the URL, so a bookmarked filtered list exports the same set.

## Edge cases

- **Viewer:** can export everything they can see (as today).
- **Empty:** export items hidden when the list or BOM is empty (BOM already does this).
- **Offline:** exports are built by the server; disable with "Needs a connection".
- **Phone:** works, but the file lands in Downloads; rarely wanted on a phone.

## Changes needed

- [ ] Count and "filtered" in the export label (`web/src/routes/Parts.svelte`).
- [ ] One **Export CSV** menu with explained flat / indented choices
  (`web/src/lib/inventory/BomSection.svelte`).
- [ ] Later: workspace-wide export under More.
