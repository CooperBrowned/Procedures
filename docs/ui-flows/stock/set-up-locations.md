# Set up shelves and bins (locations)

**Who:** lead, workspace admin, sometimes a team member (editor) · **How often:** once at setup,
then rarely · **Device:** desktop to build the tree, phone to label bins · **Requirements:** STK-01,
STK-12, LBL-01, LBL-02, INV-05

## Starting point

A shop with cabinets, shelves and bins, none in the app yet, or a new shelf just went up. Every
workspace starts with one root location called **Storage**. Using more is optional (STK-01).

## Today

Start: a team member's `/` (Home, titled **Personal**, error where the procedures would be).

1. **Workspaces** → workspace → **Stock** → **Locations** (in the row under the title,
   `InvNav.svelte`) → `Locations.svelte`. 4 taps.
2. The tree is on the left (on a phone, above); **Storage** is selected. Its panel shows its path,
   **Label**, and for editors **Add location inside**, **Rename**; non-root ones also **Move** and
   **Retire**.
3. **Add location inside** → dialog **Add location**: **Name**, "Inside Storage" → **Add**. Toast
   "Location added". 3 taps.
4. For a bin in that shelf: tap the shelf in the tree, then step 3 again. 4 taps per bin.
5. Label each one: select it → **Label** → **PDF** (see [print-a-label.md](print-a-label.md)). 3 taps.
6. Later: **Rename**; **Move** → **Put it inside** ("Everything stored in it moves along"); **Retire**
   (refused while it holds stock) and **Restore**. Nothing is ever deleted (STK-01).

**Taps:** 7 for the first shelf, 4 per extra location, +3 per label · a cabinet of 3 shelves × 6 bins
≈ 4 + 21 × 4 + 21 × 3 ≈ 150 · **Screens:** 1 + dialogs

## Problems

- **New user:** Locations is a small link in a row under the Stock title, three taps deep.
- **New user:** nothing explains that the tree is optional or how deep it can go (16 levels).
- **Veteran:** one location per dialog. Typing "Bin 1 … Bin 12" is 12 dialogs.
- **Veteran:** labels one at a time; no sheet of labels for every bin in a shelf.
- **Phone:** the tree stacks above the panel. Tapping a location in a long tree shows its panel below
  the whole tree, off screen.
- The selected location lives in the URL (`?at=`), which is good: labels and Back work.

## Proposed

1. **Stock** tab → **By location** toggle. A drill-down list on phones (tap a shelf to go into it,
   breadcrumb at the top: **Storage › Cabinet A**), tree + panel on desktop. 2 taps.
2. **Add location** (main action in this view) → **Names**, one per line ("Bin 1" … "Bin 12"), with a
   **Number them** helper: prefix, from, to. All go inside the location you're in. **Add 12**.
3. **⋯** → **Labels for everything inside** → one sheet (Avery 5160 or a Brother roll).
4. **⋯** → **Rename**, **Move**, **Retire** for the location you're in. Retire says what to empty
   first and links to its stock.
5. First visit, Storage only: the empty state says "Storage holds everything until you add shelves
   and bins. Add as many levels as you like." with **Add location**.

**Taps:** first shelf 5 (new user: **Stock**, **By location**, **Add location**, name, **Add**) ·
12 bins in a shelf: 6 (veteran: **Stock**, **By location**, shelf, **Add location**, **Number them**,
**Add 12**) · their labels: 3 more

**Veteran shortcuts:** many names at once; number ranges; labels for a whole subtree; scan a shelf
label to land inside it.

## Edge cases

- **Viewer:** browses and prints labels; no add/rename/move/retire.
- **Depth limit:** at 16 levels, **Add location** is disabled with the reason (INV-05).
- **Duplicate names in one parent:** allowed today; warn but allow.
- **Retired location:** greyed with **Restore**; hidden from pickers.
- **Offline:** read-only from what's cached; changes need a connection.

## Changes needed

- [ ] Fold `Locations.svelte` into the Stock page as a **By location** view; phone drill-down list.
- [ ] Multi-name add with a numbering helper (one call per name, or a bulk endpoint).
- [ ] **Labels for everything inside** (`LabelDialog.svelte` with many location records).
- [ ] Empty state explaining the tree; depth-limit message.
- [ ] Remove `InvNav.svelte` once Stock holds these views.
