# Add a part we buy (catalogue part)

**Who:** lead / author, sometimes team member (editor) · **How often:** weekly, in bursts ·
**Device:** desktop mostly · **Requirements:** PART-01..05, PART-07..09, IPN-10, PART-06

## Starting point

An order just arrived, or a design needs a bought part: a supplier page, a datasheet or the bag
in hand, with a manufacturer and MPN. Categories already exist.

## Today

Start: a team member's `/` (Home, titled **Personal**, error where the procedures would be).

1. **Workspaces** tab → the workspace → **Parts** (small link under the name). 3 taps.
2. **New part** (editors and admins only) opens the **New part** dialog (`NewPartDialog.svelte`).
3. **Kind**: tap **Catalogue**. The default is **Designed**. What each means is only in a tooltip.
4. **Name**.
5. **Category**: cascading dropdowns, one per level (`CategoryPicker.svelte`). The number appears:
   "Will be **C_00001 · 26GCH**". If the list was filtered to a leaf, it's pre-picked.
6. If the category has templates, **Parameters this category asks for (optional)**.
7. No unit form: a catalogue part is counted (PART-02). A bought liquid is a **Raw material**, chosen as **Liquid** beside the shapes (RAW-15).
8. **Manufacturer**, **Manufacturer part number**.
9. Optional: **Mix** checkbox; **Tracking** (collapsed, with "It expires, or it’s flight-critical"
   and **Source**).
10. **Create** → the part page (`Part.svelte`), read-only. Supplier and price are a separate trip
    (see [add-a-supplier-and-price.md](add-a-supplier-and-price.md)).

**Taps:** 13 (2-level category, dropdown = 2 taps, typing not counted) · **Screens:** 4 + dialog

## Problems

- **New user:** "Designed / Catalogue" is our jargon, explained only in tooltips, which phones never
  show. The default is Designed, though most parts in a shop are bought.
- **New user:** the **Mix** checkbox shows for catalogue parts, but a mix is a designed thing
  (PART-03).
- **New user:** nothing warns when the MPN is already a part here, so duplicates are easy. Numbers
  are never reused, so a duplicate can only be voided.
- **Veteran:** kind, category and unit form reset every time. Entering ten resistors is ten full
  trips: 10 taps each after the first, plus the trip back from the part page.
- **Veteran:** price and supplier need Edit → Edit suppliers afterwards: 6 more taps per part.

## Proposed

1. **Parts** tab → **New part**. 2 taps.
2. Kind as two labelled choices with the explanation visible: **Bought** ("catalogue part:
   manufacturer and MPN, no revisions") and **Made here** ("designed part: revisions and a BOM").
   The last kind used on this device is preselected.
3. For Bought: **Name**, **Manufacturer**, **MPN** first. If the MPN matches an existing part, an
   inline line: "Already here as C_00012 10k 0603. Open it?"
4. **Category**: pre-picked from the list's filter, else the last one used. Cascading dropdowns stay;
   a type-ahead "Code or name" box above them jumps straight to a leaf.
5. Collapsed **Where to buy (optional)**: supplier, SKU, link, pack size and pack price, with the
   unit price shown as you type. One dialog does the whole job.
6. **Create**, and **Create and add another**, which keeps kind and category.
7. **Mix** only appears for Made here.

**Taps:** 11 (new user) · 6 (veteran: remembered category, Create and add another; kind is always chosen)

**Veteran shortcuts:** remembered category (kind is always a deliberate choice, never pre-picked); type-ahead category; Create and add another;
**Copy to a new part** for near-duplicates ([copy-a-part.md](copy-a-part.md)); CSV import for big
batches ([import-parts-from-csv.md](import-parts-from-csv.md)).

## Edge cases

- **Viewer:** no **New part** button. The empty state says who can add parts.
- **Empty:** no categories yet → the dialog links to categories (admins) or names an admin.
- **Offline:** creating needs a connection; the button is disabled with "You're offline".
- **Phone:** works, one column. The type-ahead category matters most here.

## Changes needed

- [ ] Kind labels and visible help; remember last category per device (never the kind)
  (`web/src/lib/inventory/NewPartDialog.svelte`).
- [ ] Hide **Mix** for catalogue parts (`NewPartDialog.svelte`).
- [ ] Same-MPN warning (needs a lookup on the parts list API, `api.ts`).
- [ ] Optional supplier section in the dialog (create then save suppliers in one go).
- [ ] **Create and add another**.
- [ ] Type-ahead in `web/src/lib/inventory/CategoryPicker.svelte`.
