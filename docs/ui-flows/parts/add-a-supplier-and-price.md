# Add a supplier and price (and price breaks)

**Who:** lead / author, editors · **How often:** weekly; price updates monthly ·
**Device:** desktop, often with a supplier tab open · **Requirements:** PART-09..11, PART-16

## Starting point

A supplier page is open: Digi-Key, McMaster, a resin vendor. It shows a SKU, a pack size (a bag
of 100, a 200 g pot) and a price, maybe with breaks at quantity.

## Today

Start: a team member's `/`. Find the part first: top-bar search → tap it (2 taps).

1. On the part (`Part.svelte`), tap **Edit**.
2. Scroll to the bottom: **Suppliers** → **Edit suppliers** (only in edit mode).
3. Dialog **Suppliers** (`SuppliersDialog.svelte`) → **Add a supplier**. A listing appears with
   pack size 1, the part's unit, one price row and, if it's the first, **Preferred** ticked.
4. Fill **Supplier**, **SKU**, **Link**, **Pack size**, **Unit**, **Min. order (packs)**, **Lead
   time (days)**, and the price row: "from [1] packs $ [ ]". **Add price break** for more rows.
5. Designed parts: **For** → "any revision" or a specific **Rev**.
6. **Save suppliers** → dialog closes → **Done editing**.
7. The page shows "Estimated price $0.092 per g (preferred supplier)" unless an **Estimated price**
   was typed by hand (that field says "Blank uses the preferred supplier’s price").

**Taps:** 10 (search, result, Edit, Edit suppliers, Add a supplier, Supplier, Pack size, price,
Save, Done) · +2 for SKU and link · **Screens:** part page + dialog

## Problems

- **New user:** two gates: **Edit**, then a button at the very bottom of a long page. On a designed
  part the Suppliers section doesn't exist at all until edit mode is on.
- **New user:** prices are per pack, not per unit. The dialog never shows the unit price that
  results, so a typo (18.40 vs 1.840) only shows after saving.
- **New user:** "Min. order (packs)" and "from N packs" in price breaks look like the same thing.
- **Veteran:** updating one price means opening the whole list of listings, finding the right one,
  then saving all of them.

## Proposed

1. Find the part (search, Recent or scan: 2 taps).
2. **Suppliers** sits right under the part details for catalogue parts. Editors see
   **Add supplier** on the section itself; tapping it turns on edit mode and opens the dialog for one
   new listing (an explicit edit, so PART-22's read-only default still holds).
3. Tapping an existing listing opens just that one to edit.
4. The listing form shows the result live: "= $0.092 per g at 1 pack". Price breaks are labelled
   "Price at quantity", min. order sits beside them with "Can't buy fewer than".
5. Pasting a **Link** fills **Supplier** from known domains (digikey.com → Digi-Key) when empty.
6. **Save**. The first listing is preferred (as today).

**Taps:** 7 (new user: search, result, Add supplier, Supplier, Pack size, price, Save) · 5
(veteran updating a price: search, result, listing, price, Save)

**Veteran shortcuts:** search / scan to the part; edit one listing in place; CSV import with
supplier, SKU and price columns for many parts at once.

## Edge cases

- **Viewer:** listings with supplier, SKU, pack, "from $x" and **Open** link; no buttons.
- **Empty:** "None yet." becomes "No suppliers yet. Add one to get an estimated price." with the
  button (editors).
- **Designed part made in-house:** Suppliers stays hidden unless a listing exists, but **Add
  supplier** is in ⋯ for outsourced builds.
- **Offline:** needs a connection.
- **Phone:** the form is long; one column, numeric keyboards for pack and price (`inputmode`
  already set).

## Changes needed

- [ ] Move **Suppliers** up for catalogue parts; **Add supplier** on the section
  (`web/src/routes/Part.svelte`).
- [ ] Single-listing edit mode for `web/src/lib/inventory/SuppliersDialog.svelte`.
- [ ] Live unit-price line and clearer price-break / MOQ labels (`SuppliersDialog.svelte`).
- [ ] Supplier name from link domain (small lookup table).
