# Add stock that just arrived

**Who:** team member (editor), lead · **How often:** daily to weekly, several parts per box ·
**Device:** phone in the shop · **Requirements:** STK-01, STK-08, STK-09, STK-15, LBL-02, TRC-06, UI-02

## Starting point

A supplier box is open on the bench: bags of parts, a packing slip, maybe a price. The parts
already exist in the workspace (making a new part is in [parts/](../parts/)). The person wants each
bag counted in, put in a bin, and labelled.

## Today

Start: a team member's `/` (Home, titled **Personal**, error where the procedures would be).

1. Top bar magnifier → **Search** (`Search.svelte`). Type the part name or MPN. 1 tap.
2. Under **Parts**, tap the part → part page (`Part.svelte`). 1 tap.
3. Scroll past the details and **Parameters** to the **Stock** section (`PartStock.svelte`). Tap
   **Add stock** (editors only). 1 tap.
4. Dialog **Add stock: <part>** (`AddStockDialog.svelte`): **Revision** (designed parts, locked
   revisions only), **Amount / Packs** (only if the part has supplier listings), **Quantity**. It
   says "This becomes lot **L0003**." or "Serial numbers start at **SN004**…". 1 tap.
5. **Total paid (USD)** (optional, gives the unit price). 1 tap.
6. **Location**: preselected **Storage** (the root). Change it from a dropdown of full paths. 2 taps.
7. Folded **Supplier, lot and expiry**: supplier, supplier's lot or serial, expiry, notes.
8. **Add stock**. Toast "Stock added" or "5 items added". You stay on the part page. 1 tap.

Without search: **Workspaces** → workspace → **Parts** link → find the part: 4 taps before step 3.
The Stock page (`Stock.svelte`) has no **Add stock**; its empty state says "No stock yet. Add stock
from a part's page." with no link. Many parts at once: Parts → **⋯** → **Import from CSV…**
creates parts with opening stock (`lib/exchange/ImportDialog.svelte`).

To label it: tap the new lot in the part's stock list → **Label** → **PDF**. 3 more taps.

**Taps:** 8 per part (5 minimum, at Storage with no price), 11 with a label · **Screens:** 3 + dialog
(dropdown = 2 taps, tapping into a field = 1, typing not counted)

## Problems

- **New user:** the obvious place, the Stock page, can't add stock, and doesn't link to where you can.
- **New user:** on a phone the Stock section sits below the fold of the part page.
- **Veteran:** the location resets to Storage on every part page. A box of 10 parts going to one
  shelf means picking the shelf 10 times.
- **Veteran:** no label offer after adding. 5 serial units mean 5 trips to 5 item pages to label.
- Photos (STK-08) can't be added in the dialog, only afterwards on each item page.
- The **Unit** field is hidden for count parts, so "350 g" can't be entered even when the part has a
  unit mass ("Lets stock be counted by weighing").
- **Offline:** **Add stock** first fetches the locations; offline that fails and nothing visible
  happens. Stock is online-only (STK-15).

## Proposed

1. **Stock** tab → **Add stock** (the page's main action, at the bottom on a phone). 2 taps.
2. **Which part?**: a search box with a **Scan** button and the parts you used recently. Scanning a
   part label picks it; a manufacturer barcode is searched for. 1 tap.
3. Same form as today. **Quantity** first. 1 tap.
4. **Location** defaults to the last location used on this device in this workspace, with recent
   locations as chips and **Scan location**. 0 taps if it's the same bin.
5. **Add photo** (camera) in the form; supplier prefilled from the preferred listing.
6. **Add stock** → a result sheet: "Added 24 to Shelf B · L0003" with **Print label** (all new
   items on one sheet), **Add another part** (back to step 2, location kept) and **Open item**. 1 tap.

The part page keeps **Add stock**, with the stock summary moved up under the header on a phone.

**Taps:** 5 (new user) · 4 (veteran: Home **Scan** a part label → **Add stock** → Quantity →
**Add stock**); next part in the same box: 3

**Veteran shortcuts:** scan the part label; remembered location; **Add another part**; Enter submits
on desktop; CSV import for big deliveries.

## Edge cases

- **Viewer:** no **Add stock**. The empty state says who can add stock (the workspace's editors).
- **Empty:** no parts yet → the part step says so and offers **New part** and **Import from CSV**.
- **Designed part, nothing locked:** as today, "Only locked revisions can be stocked", plus a link.
- **Offline:** **Add stock** disabled with "Needs a connection", not a form that fails.
- **Desktop:** same dialog; Enter submits.

## Changes needed

- [ ] **Add stock** on the Stock page with a part step (`Stock.svelte`, reuse `PartPicker.svelte`).
- [ ] Remember the last location per workspace on the device; recent chips; scan
  (`AddStockDialog.svelte`, a new location picker replacing `LocationSelect.svelte`).
- [ ] Photos and a **Unit** field for count parts with a unit mass (`AddStockDialog.svelte`).
- [ ] Result sheet with **Print label** for every item returned by `addStock` (`LabelDialog.svelte`).
- [ ] Stock summary near the top of the part page on phones (`Part.svelte`, `PartStock.svelte`).
- [ ] Empty state with the button, and disabled-offline state.
