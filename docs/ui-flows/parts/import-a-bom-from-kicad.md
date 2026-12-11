# Import a board's BOM from KiCad

**Who:** lead / author (electronics) · **How often:** per board revision · **Device:** desktop ·
**Requirements:** BOM-08, BOM-01, PART-13, TRC-06

## Starting point

A KiCad schematic is done. The lead exported **Tools › Generate Bill of Materials** as CSV and wants
the board's BOM in Procedures, with any missing passives created as catalogue parts.

## Today

Start: a team member's `/`. The board must already exist as a designed part
([create-a-designed-part.md](create-a-designed-part.md)). Find it: top-bar search → tap (2 taps).

1. On the part (`Part.svelte`), make sure you're on a draft revision (locked → **⋯ › Start a new
   revision**).
2. **Edit**. Only now does **Import from KiCad** appear in the **Bill of materials** header
   (`BomSection.svelte`).
3. Dialog **Import a KiCad BOM** (`KicadDialog.svelte`): **BOM file (CSV)** → pick the file. A
   preview lists Refs, Qty and what each line **Becomes**: an existing part (matched by MPN, else by
   value and footprint) or **New**.
4. If any are new: "2 new catalogue parts will be created. Choose their category:" → **Category for
   new parts** dropdowns.
5. **Import N lines**. Lines already in the BOM get their qty and ref des replaced; the rest are
   added.

A second, different door: **Parts › ⋯ › Import from CSV…** with **What kind of file: KiCad BOM**
(`ImportDialog.svelte`, `presets.ts`). That creates catalogue parts only, one per value and
footprint. Its hint says quantities aren't imported, but not where a board's BOM import lives.

**Taps:** 9 (search, result, Edit, Import from KiCad, file, 2 category dropdowns = 4, Import) ·
+2 if a new revision is needed · **Screens:** 2 + dialog + file picker

## Problems

- **New user:** the button is invisible until edit mode is on a draft. Someone looking at the empty
  BOM sees "No lines." and no way to import.
- **New user:** two "KiCad BOM" imports doing different things. Picking the one in Parts › ⋯ makes
  the parts but no BOM, and doesn't point to the board's **Import from KiCad**.
- **New user:** all new parts go into one category. A board with resistors, capacitors and an MCU
  puts them together; fixing that means re-creating them, since a part's category can't change
  within a year.
- **Veteran:** re-importing after a schematic change on a locked board is: ⋯ → Start a new revision
  → Edit → Import from KiCad → file → Import. Fine, but each step is hidden in a different place.

## Proposed

1. Find the board (search or Recent: 2 taps). The BOM header shows **Import from KiCad** to editors
   at all times.
   - Draft: opens the dialog (edit mode turns on).
   - Locked: "Rev B will be started from Rev A and the import applied to it." → confirm.
2. The preview groups new parts by what they look like (R, C, L, U by ref prefix) and lets each
   group get its own category, defaulting all groups to the last category used for KiCad imports.
3. **Import N lines**.
4. In Parts › Import from CSV, rename the preset to **KiCad BOM (as a parts list)** with a line:
   "To fill a board's BOM, open the board and use Import from KiCad."
5. A new board can start here: **New part** → Made here → **Create** → the empty BOM's **Next**
   list offers **Import from KiCad** first.

**Taps:** 6 (new user, draft: search, result, Import from KiCad, file, category, Import) · 5
(veteran, remembered categories)

**Veteran shortcuts:** remembered category per ref prefix; drag a CSV onto the BOM section.

## Edge cases

- **Viewer:** no import button.
- **Someone else editing the BOM:** the button is disabled with "Ana is editing this BOM".
- **Bad file:** errors stay in the dialog (as today: "too large", parse errors).
- **No categories:** the dialog can't create parts; it should say so and link to categories.
- **Offline:** needs a connection.

## Changes needed

- [ ] Show **Import from KiCad** outside edit mode; offer to start a revision on a locked one
  (`web/src/lib/inventory/BomSection.svelte`).
- [ ] Per-group categories for new parts (`web/src/lib/inventory/KicadDialog.svelte`; the apply
  endpoint takes one category today, so the worker needs a map).
- [ ] Rename and explain the CSV preset (`web/src/lib/exchange/presets.ts`).
- [ ] Drag-and-drop a file onto the BOM section.
