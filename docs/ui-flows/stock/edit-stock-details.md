# Record a stock item's details (expiry, supplier lot, price, photos)

**Who:** team member (editor), lead · **How often:** weekly, mostly right after adding stock ·
**Device:** phone in the shop · **Requirements:** STK-02, STK-07, STK-08, PART-22, IMG-*

## Starting point

Stock is in, but the expiry on the tube, the supplier's lot on the reel, a photo of the damage, or
the price from the invoice wasn't entered at the time. The item is in hand.

## Today

Start: a team member's `/` (Home, titled **Personal**, error where the procedures would be).

1. magnifier → search → under **Stock**, tap the item (`StockItem.svelte`). 2 taps.
2. Below the **Quantity / Where** box, fields that save as you type (`LiveField.svelte`: on blur, after
   2 s idle, at least every 10 s): **Supplier**, **Supplier's lot or serial**, **Expires
   (YYYY-MM-DD)**, **Measured mass (g)** (serial items only), **Unit price (USD)**, **Notes**. If
   someone else is in a field: "✎ Sam is editing…". 1 tap per field.
3. **Add photos** (`PartPhotos.svelte`): camera or library, reorder with ‹ ›, remove with ×. 1 tap.

**Taps:** 3 per field · **Screens:** 1

## Problems

- **New user:** the fields look like a form but there's no **Save**; nothing says they save by
  themselves until a field is left.
- **Expiry** is a free-text "YYYY-MM-DD" box here, but a date picker in **Add stock**. Typing a date
  on a phone keyboard is slow and easy to get wrong.
- **Viewers** see the same input boxes, read-only, so they look editable but aren't.
- Photos and price could have been entered in **Add stock**; photos can't (see
  [add-stock-that-arrived.md](add-stock-that-arrived.md)).
- Changing **Unit price** silently changes the value in exports; no "from invoice" note is kept,
  though the history row records the change.
- Expired stock is flagged on the part page ("exp. 2026-10-01" in red) but nowhere lists what's
  expired across the workspace.

## Proposed

1. Same page, same autosave. A small "Saved" tick next to a field after it saves.
2. **Expires** uses the date picker, as in Add stock.
3. Viewers see plain text values, not input boxes.
4. On a phone, these fields sit in the item page's **Details** section (jump row **Details · Trace ·
   History**). **Use** and **Move** stay in the bottom bar, since they're far more common.
5. Stock tab: an **Expired** filter next to **Low stock** (STK-07 keeps expired stock available, so
   this is a list to check, not a block).

**Taps:** 3 per field (new user: **Search**, item, field) · 2 (veteran: scan, field)

**Veteran shortcuts:** scan to the item; date picker; enter it all in **Add stock** next time.

## Edge cases

- **Viewer:** plain text, no photo buttons.
- **Two people:** the lease note stays ("✎ Sam is editing…"); the other sees live typing.
- **Bad value** (price not a number): field error under the field, as today.
- **Offline:** fields read-only with "Needs a connection" (STK-15); typing is not silently lost.
- **Photo storage full:** the existing banner explains; photos wait on the device (IMG rules).

## Changes needed

- [ ] Date input for **Expires** (`StockItem.svelte`, `LiveField.svelte` with a `type` prop).
- [ ] Plain-text rendering for viewers (`LiveField.svelte`).
- [ ] "Saved" indicator after commit (`LiveField.svelte`).
- [ ] **Expired** filter on the Stock page (`Stock.svelte`; server `stock` query by expiry).
- [ ] Read-only fields when offline (`StockItem.svelte` already knows `live.status`).
