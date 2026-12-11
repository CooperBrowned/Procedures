# Import parts (and opening stock) from a spreadsheet

**Who:** admin or lead · **How often:** once when moving in, then rarely · **Device:** desktop ·
**Requirements:** TRC-06, PART-09, IPN-05

## Starting point

A spreadsheet of parts already exists: an old inventory sheet, an InvenTree export, a distributor
order history. The admin wants it in without typing.

## Today

Start: a team member's `/`.

1. **Workspaces** → the workspace → **Parts** (small link). 3 taps.
2. **⋯ › Import from CSV…** (editors and admins) → dialog **Import parts and stock from CSV**
   (`web/src/lib/exchange/ImportDialog.svelte`).
3. **What kind of file**: **Any spreadsheet**, **KiCad BOM**, **InvenTree parts export**,
   **InvenTree stock export** (`presets.ts`). A hint explains each.
4. **CSV file** → pick it. "parts.csv: 120 rows. Row 1 is the headings…"
5. **Columns**: each field (Name, IPN of an existing part, Kind, Category, MPN, Supplier, Opening
   quantity, Location, Unit price…) is guessed from the headings; change any dropdown.
6. **Categories**: each category value in the file → a leaf here, or "Match by name". Then
   **Category for rows without one** and **Location for stock without one**.
7. **Check rows**. Either "N rows can’t be imported. Nothing has been made…" with row numbers, or
   "Every row checks out: N new parts, N with stock…".
8. **Import N rows**. Toast "Imported: N new parts, N stock entries."

**Taps:** 8 (3 + ⋯, Import from CSV…, file, Check rows, Import) plus any mapping fixes ·
**Screens:** 3 + dialog + file picker

## Problems

- **New user:** the starting point is a menu item on a page that is hard to find. Someone moving in
  looks for "Import" on the empty Parts list and finds "No parts yet." with no button.
- **New user:** with no categories, the category dropdowns are empty and the check fails row by row.
  The dialog doesn't say "set up categories first".
- **New user:** the dialog is long: preset, file, column table, category map, two defaults, check,
  import. All of it is needed, but it's one tall scroll with Check at the bottom.
- **Veteran:** column mappings aren't remembered, so the monthly distributor export needs the same
  fixes each time.

## Proposed

1. **Parts** tab → **⋯ › Import from CSV…** (3 taps). Also on the empty Parts list (**Import from a
   spreadsheet**) and in Home's **Get started** ("Bring in your parts list").
2. If there are no categories: the dialog's first line says so with **Set up categories** (admins).
3. Same dialog, split into three short steps with **Next**: **File** (kind + file), **Columns and
   categories**, **Check and import**. The check runs on entering step 3.
4. Mappings are remembered per preset and set of headings on this device.

**Taps:** 7 (Parts, ⋯, Import, file, Next, Next, Import) · 7 for a veteran too, but with no
mapping fixes (remembered) and no separate Check press

**Veteran shortcuts:** remembered column and category mappings; drag a file onto the Parts list.

## Edge cases

- **Viewer:** no import item.
- **Bad rows:** nothing is created; row-numbered errors (first 100) as today.
- **Very large file:** over 5,000 rows is refused; over 2,500 warns about the free plan's daily
  limit (as today).
- **Existing parts:** rows with an IPN add stock or suppliers to that part (as today).
- **Offline:** needs a connection.

## Changes needed

- [ ] **Import from a spreadsheet** on the empty Parts list (`web/src/routes/Parts.svelte`).
- [ ] No-categories notice in `web/src/lib/exchange/ImportDialog.svelte`.
- [ ] Split the dialog into steps; run the check on entering the last step.
- [ ] Remember mappings per preset + headings (localStorage).
