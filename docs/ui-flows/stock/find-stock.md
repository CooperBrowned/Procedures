# Find where something is

**Who:** everyone, including viewers · **How often:** many times a day · **Device:** phone in the
shop, sometimes desktop · **Requirements:** LBL-05, STK-07, UI-07, STK-01, STK-16

## Starting point

"Where are the M3 nuts?" "Do we have any 18650 cells?" The person knows a name, an MPN, part of the
part number, or a serial or lot. Or they're standing at a bin and want to know what's in it.

## Today

Start: a team member's `/` (Home, titled **Personal**, error where the procedures would be).

1. Top bar magnifier, or <kbd>/</kbd> on desktop → **Search** (`Search.svelte`), focused. 1 tap.
2. Type. Results: **Procedures**, then per workspace **Parts** (IPN and name) and **Stock** (item
   name with serial or lot, then "24 ea · Storage › Shelf B", or its status if it has no location).
   Search covers name, any IPN, bare number, MPN, SKU and parameters for parts, plus serial and lot
   for stock (LBL-05). Up to 20 of each per workspace.
3. Tap a stock row for the item page, or a part for its page, whose **Stock** section lists every
   item with its location. 1 tap.

Other ways:
- **Workspaces** → workspace → **Stock** (3 taps): search box "Part, part number, serial, lot…",
  **Location** filter (**Everywhere** or any location) and **Status** filter. One row per part
  revision (STK-16): name, Rev, part number, **total**, the serials or lots ("3 lots: L0001,
  L0002, L0003"), the place or "2 places", and "runs out ~Mar 3" when there's a date. A row of
  one item opens it; a row of several opens **that revision's list** (`StockPart.svelte`): what's
  available, the runout date and what it rests on, then every serial, lot or place, with the
  list's filters kept ("Only what matches … **Show all**").
- At a bin: scan its label → `Locations.svelte` with that location selected, contents listed
  (**Include locations inside** for sub-bins). On a phone the contents sit below the whole tree.

**Taps:** 1 + typing to see the location in the results · 2 to open it · **Screens:** 1–2

## Problems

- **New user:** fine. The magnifier is visible and search finds stock with its location.
- **Veteran:** part rows don't show how many are available; you open the part to find out.
- ~~**Veteran:** stock rows are per item. Ten lots of a resistor are ten rows; there's no "340 in all,
  mostly on Shelf B".~~ Fixed: one row per part revision with its total (STK-16).
- Stock results stop at 20 per workspace with no "show all in Stock" link.
- Search can't find a supplier's lot or serial number, only ours (`stock?q=` matches serial, lot and
  part text).
- Scanning a bin on a phone shows the tree first; the contents are off screen.
- Inventory search needs a connection; offline, only procedures are searched, with no note saying so.

## Proposed

1. Top bar **Search** (or <kbd>/</kbd>), as today. 1 tap.
2. Part results show the total and where most of it is: "M3 nut · 340 available · Shelf B (300),
   Bin 4 (40)". One line answers the question without opening anything.
3. **Stock** results grouped by part; **Show all n in Stock** opens the Stock tab with the search
   filled in.
4. **Stock** tab: the same search box at the top, one row per part revision with its total and
   runout date (done, STK-16), filters for **Location** and status; **By location** to browse.
5. Scanning a bin opens its view in Stock with the contents first.
6. Search matches supplier lots and serials too.
7. Offline: "Parts and stock need a connection" under the procedure results.

**Taps:** 1 + typing (new user and veteran) · 0 extra to read the location

**Veteran shortcuts:** <kbd>/</kbd>; scan a bin; the Stock tab remembers its last search and filters.

## Edge cases

- **Viewer:** same results; nothing to change.
- **Several workspaces:** results grouped by workspace, as today ("Parts in Shop").
- **Nothing found:** "No parts or stock match …" with **Scan** and, for editors, **New part**.
- **Installed or used-up stock:** shown with its status, not a location; hidden unless the status
  filter asks for it on the Stock tab.
- **Desktop:** <kbd>/</kbd> anywhere; arrow keys through results.

## Changes needed

- [ ] Available total and top locations on part hits (`/api/search/inventory` in
  `crates/worker/src/labels.rs`, `Search.svelte`).
- [ ] Group stock results by part; **Show all in Stock** link (`Search.svelte`, `Stock.svelte`).
- [ ] Include `supplier_lot` in stock search (`crates/worker/src/workspace_room/stock.rs`).
- [ ] Location view shows contents first on phones (see [set-up-locations.md](set-up-locations.md)).
- [ ] Offline note for inventory results.
