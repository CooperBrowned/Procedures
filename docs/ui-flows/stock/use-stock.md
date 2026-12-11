# Use some stock (outside a run)

**Who:** team member (editor) · **How often:** daily · **Device:** phone in the shop ·
**Requirements:** STK-04, STK-05, STK-06, STK-07, MAKE-04, MAKE-07, UI-02

## Starting point

Someone took 6 screws or a sensor off the shelf for a repair, a test or a prototype. It isn't part of
a run. The bag or bin has a label, or they know the part's name.

Using stock **inside a run** is different: the run's part checks record what went in, and
completion uses it up (`lib/run/PartCheck.svelte`, `CompleteMakeDialog.svelte`). See [runs/](../runs/).

## Today

Start: a team member's `/` (Home, titled **Personal**, error where the procedures would be).

1. Get to the stock item (`StockItem.svelte`), one of:
   - magnifier → type the name or lot → under **Stock**, tap the item. 2 taps.
   - magnifier → **Scan** → point at the item's label. 2 taps.
   - phone camera app on the label → `/q/<code>` → item page. 0 taps in the app.
   - **Workspaces** → workspace → **Stock** → search → item. 5 taps.
2. **⋯** (More actions) → **Use up…**. 2 taps. (The main button is **Move**.)
3. Dialog **Use up: <item>**: **How much was used** (lot and untracked only), **Reason** (required).
   It says "Used up means gone into something for good. To put it inside an assembly where it can
   come out again, use Install." 2 taps.
4. **Use up**. Too much is refused with the shortfall: "24 available, 30 needed". Toast "Done";
   history shows "Used up · 24 → 18". 1 tap.

**Taps:** 7 (search or in-app scan) · 10 (via Workspaces) · **Screens:** 2 + dialog

## Problems

- **New user:** "Use up" is hidden under **⋯**, while **Move** gets the main button. Using is the
  more common shop action.
- **New user:** "Use up…" reads as "all of it" when you used 6 of 24.
- **Veteran:** a typed **Reason** every time, on a phone keyboard, with nothing remembered.
- **Veteran:** a part with several lots means choosing the right item first. Outside a run nothing
  suggests the oldest or earliest-expiring lot (MAKE-07 does that only in runs).
- The action buttons sit at the top right, out of thumb reach (UI-02).
- **Damaged items** get **Use up…** in the menu, and the server then refuses it with an error.
- **Offline:** the dialog opens and fails. Stock writes are online-only (STK-15).

## Proposed

1. Home **Scan** → scan the bag or bin label → the item, or the location's contents. 1 tap.
   Without a label: **Stock** tab → search → item. 3 taps.
2. Item page, phone: a bottom action bar **Use · Move · ⋯**. Tap **Use**. 1 tap.
3. **How much was used**, with an **All of it** chip. 1 tap.
4. **Reason**: the last three reasons used in this workspace as chips, or type one. 1 tap.
5. **Use**. Toast: "Used 6 · 18 left". 1 tap.

On the part page, **Use…** picks the item for you (earliest-expiring, then oldest, as MAKE-07) and
says which one it took, so "I took 4 M3 nuts" doesn't need the right bag.

**Taps:** 7 (new user, via Stock tab) · 5 (veteran: scan, Use, amount, reason chip, Use)

**Veteran shortcuts:** scan; reason chips; **All of it**; **Use…** from the part page.

## Edge cases

- **Viewer:** no **Use**; the item page is read-only and says who can change stock.
- **Serial item:** no amount, only a reason. **Install** is offered next to it for assemblies.
- **Damaged item:** today the menu offers **Use up…**, but the server refuses it (only OK stock can
  be used). Proposed: hide **Use** and show "Damaged: mark it OK or scrap it".
- **Short:** refused with the shortfall (STK-06); the amount field keeps the value to fix.
- **Offline:** **Use** disabled with "Needs a connection".
- **Desktop:** same actions in the header row.

## Changes needed

- [ ] Phone bottom action bar with **Use** and **Move** (`StockItem.svelte`).
- [ ] Rename **Use up…** to **Use…** in the menu and dialog title; keep "Used up" in history
  (`StockItem.svelte`, `StockOpDialog.svelte`).
- [ ] **All of it** chip and remembered reason chips per workspace (`StockOpDialog.svelte`).
- [ ] **Use…** on the part page that picks the item by MAKE-07 order (`PartStock.svelte`; server
  pick helper exists for runs).
- [ ] Disable stock actions offline instead of failing.
