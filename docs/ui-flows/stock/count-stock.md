# Count stock and fix the number

**Who:** team member (editor), lead · **How often:** weekly spot checks, a full count a few times
a year · **Device:** phone in the shop · **Requirements:** STK-05, STK-06, STK-11, STK-12, UNIT-*

## Starting point

The app says 24 and the bag has 22, or it's time to count a whole shelf. Person at the bin, phone in
one hand. For small parts, maybe a scale.

## Today

Start: a team member's `/` (Home, titled **Personal**, error where the procedures would be).

1. magnifier → search → under **Stock**, tap the item (`StockItem.svelte`). 2 taps.
2. **⋯** → **Correct the count…** (hidden for serial items). 2 taps.
3. Dialog **Correct the count: <item>** (`StockOpDialog.svelte`): **Counted quantity**, prefilled with
   the current amount; "There's 24 ea in this item."; **Reason** (required). 2 taps.
4. **Correct the count**. History shows "Count corrected · 24 → 22 · <reason>". 1 tap. The count
   feeds the runout date (STK-16): 2 short counts as 2 used, more than expected cancels use, and a
   count that matched still steadies the rate.

Counting a bin: **Workspaces** → workspace → **Stock** → **Locations** → the bin (4–5 taps), then
for each item: tap it, steps 2–4, Back. About 6 taps per item.

**Taps:** 7 per item · a bin of 10 items ≈ 65 · **Screens:** 2 + dialog per item

## Problems

- **New user:** "Correct the count" is under **⋯**; "Count" is the word people look for.
- **Veteran:** no way to count a bin or shelf in one go. Every item is a round trip.
- **Veteran:** a typed reason on every item, even in a planned count.
- The prefilled number invites confirming what the app says instead of counting.
- **Count by weighing doesn't work:** parts can have **Unit mass (g each)** ("Lets stock be counted
  by weighing") and the server converts grams, but the dialog hides the **Unit** field for count
  parts, so there's nowhere to type "350 g".
- A serial item that's gone missing has no status for it; the only way out is **Scrap…**.
- Counting an item and finding it right leaves no trace that it was checked.

## Proposed

1. **One item:** item page **⋯** → **Count…**. The field starts empty; the current amount shows below
   it in small text. A **Unit** choice offers **g** when the part has a unit mass. **Reason** chips:
   **Spot check**, **Cycle count**, plus the last ones used. **Save**.
2. **A bin or shelf:** Home **Scan** → scan the bin label → its view in **Stock** (**By location**) →
   **Count this location**. Every item there in one list: name, lot or serial, a number field
   (blank = not counted), and the unit choice. One reason for the batch, default **Cycle count**.
   **Save counts** posts one correction per changed item and says "3 changed, 7 matched".
3. Something on the shelf that isn't listed: **Add stock here** at the bottom of the count list.

**Taps:** one item 6 (new user, via **Stock** tab) · 5 (veteran, via scan) ·
a bin of 10 items: 13 (scan, **Count this location**, 10 fields, **Save counts**)

**Veteran shortcuts:** scan the bin; batch count; reason chips; weigh instead of count.

## Edge cases

- **Viewer:** no **Count…**; they can still see the location's list.
- **Serial items:** shown in the bin count as present/missing ticks, not numbers. Missing needs a
  decision (see changes).
- **Short count below what's reserved:** none in v1; the count is simply saved.
- **Someone moves stock mid-count:** the list updates live (STK-13); a changed row is highlighted
  before saving.
- **Offline:** counts can't be saved; the button says so (STK-15).
- **Desktop:** the batch count works with Tab between fields.

## Changes needed

- [ ] Rename to **Count…**; empty field with current amount shown; reason chips
  (`StockItem.svelte`, `StockOpDialog.svelte`).
- [ ] Show the **Unit** field (with g) for count parts that have a unit mass, here and in
  `AddStockDialog.svelte`.
- [ ] **Count this location** view (in Stock's location view, today `Locations.svelte`); a batch
  adjust endpoint, or sequential `stockOp` calls with one reason.
- [ ] Requirements question: a **Missing** status for serial items, and whether a "matched" count
  should be recorded in the ledger (STK-04, STK-11).
