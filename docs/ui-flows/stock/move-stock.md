# Move stock to another shelf or bin

**Who:** team member (editor) · **How often:** daily (one bag), monthly (reorganizing) ·
**Device:** phone in the shop · **Requirements:** STK-01, STK-05, LBL-04, UI-02

## Starting point

A bag is in the wrong bin, a delivery is being put away, or a shelf is being reorganized. Items and
bins have QR labels, or the person knows the part name.

## Today

Start: a team member's `/` (Home, titled **Personal**, error where the procedures would be).

**A. One item, from its page**

1. magnifier → search → under **Stock**, tap the item (`StockItem.svelte`). 2 taps.
2. **Move** (the main button, top right). 1 tap.
3. Dialog **Move: <item>**: **How much (blank: all of it)** for lot and untracked items; **Move to**,
   a dropdown of every location as a full path, minus the current one. 2 taps.
4. **Move**. Toast "Done". 1 tap.

**B. Scan to move** (`lib/scan/ScanMove.svelte`)

1. magnifier → **Scan** → **Scan to move stock…** (3 taps), or **Workspaces** → workspace →
   **Stock** → **Scan to move** (4 taps, editors only).
2. Dialog **Scan to move**: scan each item's label (listed, ✕ to drop one), then the location's
   label ("To **Storage › Shelf B**"). Typing the code and **Go** works too.
3. **Move 2 items**. Toast "Moved 2 items to Storage › Shelf B". 1 tap.

**C. A whole shelf:** **Locations** → pick it → **Move** → **Put it inside** → **Move**. Everything in
it moves along (see [set-up-locations.md](set-up-locations.md)).

**Taps:** A 6 · B 4 (via Search) or 5 (via Stock) · **Screens:** 2 + dialog

## Problems

- **New user:** scan to move is hard to find: a button on the Stock page, or a secondary button inside
  the Search page's scanner. Nothing on an item or location page mentions it.
- **New user:** **Move** is the item page's main action, but the more common action is **Use**.
- **Veteran:** the **Move to** dropdown is one long list. With 200 bins that's a long scroll, with no
  search, no recent locations and no way to scan the bin from this dialog.
- **Veteran:** scan to move moves whole items. Moving 10 of a 24-piece lot needs route A.
- Scanning a part label explains itself ("That's a part label…"), which is good.
- **Offline:** both routes fail on submit (STK-15).

## Proposed

1. **One item:** item page bottom bar **Use · Move · ⋯** → **Move** → location picker: **Recent**
   (last 5 used on this device), a search box, **Scan location**, then the tree. No destination is
   preselected, so a careless tap can't move stock. **Move**.
2. **Scan to move:** Home **Scan** → the scanner has two modes, **Open** and **Move** (it remembers
   the mode for this session). In **Move**, scan items, scan the bin, **Move 3 items**.
3. In the list, tap a lot item to set how much (default all of it).
4. A location's view in Stock (**By location**) has **Move stock here**: scan to move with the target
   already set, so you scan the bin once and then the bags.
5. **Stock** tab → **⋯** → **Scan to move**, for people who start from Stock.

**Taps:** 6 (new user: **Stock** tab, search, item, **Move**, recent location, **Move**) ·
3 (veteran: **Scan**, **Move** mode, **Move n items**)

**Veteran shortcuts:** scan mode remembered; recent locations; **Move stock here** on a location.

## Edge cases

- **Viewer:** no **Move** and no scan-to-move mode; **Open** still works.
- **Empty:** only Storage exists → the picker says so and offers **Add a location** (editors).
- **Mixed workspaces:** "That's in a different workspace from what you've scanned so far" stays.
- **Installed item scanned:** listed with "Installed in … — uninstall it first", not moved.
- **Offline:** **Move** disabled with "Needs a connection".
- **Desktop:** the picker's search takes the keyboard; scan to move accepts typed codes.

## Changes needed

- [ ] Location picker with recent, search and scan; use it in `StockOpDialog.svelte` and
  `AddStockDialog.svelte` (replaces `LocationSelect.svelte`).
- [ ] One scanner with **Open / Move** modes, opened from Home's **Scan**
  (`lib/scan/ScanDialog.svelte`, `ScanMove.svelte`).
- [ ] Partial amounts per lot item in scan to move (`ScanMove.svelte`, `moveMany` in `api.ts`
  and the server's bulk move).
- [ ] **Move stock here** on a location (`Locations.svelte` or its replacement in Stock).
- [ ] Bottom action bar on phones (`StockItem.svelte`).
