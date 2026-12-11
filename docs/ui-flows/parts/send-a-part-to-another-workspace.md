# Send a part to another workspace (bundle)

**Who:** lead / author in two workspaces, or sending to another team · **How often:** rarely ·
**Device:** desktop · **Requirements:** TRC-07, PART-24

## Starting point

A board or assembly designed in one workspace (say a personal one, or last year's team) is needed in
another, with its BOM. Stock and history stay behind.

## Today

Start: a team member's `/`. Find the part: top-bar search → tap (2 taps).

**Export**

1. On the part (`Part.svelte`): **⋯ › Export as a bundle…** (anyone, viewers included).
2. Dialog **Export as a bundle**: what a bundle is; **Include every part in its BOM, all the way
   down** (ticked, shown only if there's a BOM) → **Download bundle**. A zip downloads; toast
   "Exported N parts".

**Import**

3. **Workspaces** → the other workspace → **Parts** (small link) → **⋯ › Import a part bundle…**
   (editors).
4. Dialog **Import a part bundle** (`BundleImportDialog.svelte`): **Bundle (.zip)** → pick the file.
   "From Shop: 2 parts. New parts get numbers here, start as Rev A drafts…"
5. Each part: **Category here (was Electronics › Power)**, pre-picked when the same codes exist, or
   "Already here as … (same MPN), so that part is used."
6. **Import**. The new part says "imported from S26EPW_00003_A in Shop".

**Taps:** 12 for a two-part bundle with pre-picked categories (search, result, ⋯, Export, Download,
Workspaces, workspace, Parts, ⋯, Import a part bundle, file, Import… plus 2 per category to pick) ·
**Screens:** 5 + 2 dialogs + file picker

## Problems

- **New user:** "bundle" means nothing until the dialog explains it. Someone wanting to "move" or
  "copy to another workspace" looks for those words.
- **New user:** after downloading, nothing says where to go next; the import door is in another
  workspace's Parts ⋯ menu.
- **Veteran:** when the same person is an editor in both workspaces, a file round-trip through
  Downloads is pure overhead.
- Designed parts arrive as Rev A drafts (by design), so the BOM must be re-locked bottom-up there.
  The dialog says so; good.

## Proposed

1. Find the part (search / Recent: 2 taps). **⋯ › Copy to another workspace…**.
2. The dialog lists the workspaces where you're an editor (from the switcher) plus **Download a
   bundle file instead** (for people outside them).
3. Pick a workspace → the same per-part category step as today's import, inline → **Copy N parts**.
   Toast with **Open it there**.
4. The file route stays: **Download a bundle file**, and in the target workspace **Parts › ⋯ ›
   Import a part bundle…**.

**Taps:** 6 (search, result, ⋯, Copy to another workspace, workspace, Copy) plus any category picks
· file route unchanged

**Veteran shortcuts:** last target workspace preselected; categories pre-picked by matching codes
(works today).

## Edge cases

- **Viewer in source:** can download a bundle (as today); only lists targets where they can edit.
- **No other workspace:** the direct option is hidden; only the file download shows.
- **Same MPN in target:** reused, not duplicated (as today).
- **Void / obsolete parts in the tree:** say so in the list before copying.
- **Offline:** needs a connection.

## Changes needed

- [ ] Rename the menu item and add the direct workspace-to-workspace copy (`web/src/routes/Part.svelte`;
  a worker endpoint that runs export + import server-side, or the client chaining
  `web/src/lib/exchange/bundle.ts` into the import call).
- [ ] Toast with **Open it there** after a copy.
