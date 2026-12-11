# Split stock, or mark it damaged, OK or scrapped

**Who:** team member (editor), lead · **How often:** weekly · **Device:** phone in the shop ·
**Requirements:** STK-03, STK-04, STK-05, STK-07, STK-11

## Starting point

Some parts came in bent, a sensor failed a bench test, a reel needs splitting so half can go to
another bench, or something is junk. The item is in hand.

**What exists:** statuses **OK**, **Damaged**, **Scrapped**, **Used up** and **Installed
(removable)** (`STATUS_LABEL` in `lib/inventory/api.ts`). There is no quarantine, hold, missing or
expired status. Expired stock is flagged but stays available (STK-07). **Damaged** is the only
"don't use this" state, and it stays in its location.

## Today

Start: a team member's `/` (Home, titled **Personal**, error where the procedures would be). Get
to the item: magnifier → search → under **Stock**, tap it (`StockItem.svelte`). 2 taps. Then, from
**⋯** (shown only while the item is OK or Damaged and in a location):

- **Mark damaged…** → **Reason (optional)** → **Mark damaged**. Tag "Damaged"; no longer available.
  3–4 taps.
- **Mark OK** (only when damaged) → dialog with no reason field → **Mark OK**. 3 taps.
- **Scrap…** → **Reason** (required) → **Scrap**. "Scrapped stock is kept on record but leaves its
  location for good." There is no way back. 4 taps.
- **Split…** (lot and untracked only) → **How much to split off** → **Split**. A new item with the
  same lot, status and location. Toast "Done", with no link to the new item. 4 taps.

Marking 3 of a lot of 10 damaged: **Split…** 3 → back to the part page or Stock list → find the
new piece among two identical-looking rows (same lot, same place) → **⋯** → **Mark damaged…** →
**Mark damaged**. About 12 taps.

The Stock page's **Status** filter shows them: **In stock or installed**, **OK**, **Damaged**,
**Installed**, **Used up**, **Scrapped**, **Everything**.

**Taps:** 5–6 for one item · ~12 to damage part of a lot · **Screens:** 2–4 + dialogs

## Problems

- **New user:** split, damaged, OK and scrap are four separate menu entries; why you'd split is not
  explained.
- **Veteran:** marking part of a lot takes two operations and a search for the piece you just made.
- **Split** leaves you on the old item. The new one, the one you wanted to act on, has no link.
- Scrap is irreversible but feels like any other menu item; the dialog is the only pause.
- No quarantine or hold state for "suspect, waiting for a decision"; people will misuse Damaged.

## Proposed

1. Item page **⋯** → **Change status…**. One dialog: **OK · Damaged · Scrapped** as three choices
   with a one-line meaning each, a **How much** field for lot and untracked items (default all of
   it), and **Reason** (required for Scrapped, optional otherwise, with recent reasons as chips).
2. A part amount splits and changes status in one step: "Mark 3 of 10 damaged" makes a new item of 3
   and opens it, with **Label** and **Move** offered (damaged stock often goes to a reject bin).
3. **Split…** stays in **⋯** for splitting without a status change, and opens the new item after.
4. **Scrapped** shows the irreversible line in red, and the button reads **Scrap 3 for good**.

**Taps:** 7 (new user: **Stock** tab, search, item, **⋯**, **Change status…**, choice, **Save**;
8 for part of a lot) · 5 (veteran: scan, **⋯**, **Change status…**, choice, **Save**; 6 for part of
a lot)

**Veteran shortcuts:** scan the item; reason chips; amount and status in one step.

## Edge cases

- **Viewer:** no **⋯** actions; the status tag is still shown.
- **Serial items:** no amount; status change only.
- **Installed or used-up items:** no status actions; **Uninstall** comes first (see
  [install-into-an-assembly.md](install-into-an-assembly.md)).
- **Offline:** disabled with "Needs a connection".

## Changes needed

- [ ] One **Change status…** dialog with an amount; split server-side and return the new item
  (`StockOpDialog.svelte`, `StockItem.svelte`; a combined op or split-then-status in the worker).
- [ ] After **Split**, go to the new item (`StockItem.svelte`; the split op already returns items).
- [ ] Stronger wording on scrap.
- [ ] Requirements question: add a **Hold / quarantine** status (STK-04), or say Damaged covers it.
