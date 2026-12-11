# Export stock on hand as CSV

**Who:** lead, admin, whoever does stocktakes or insurance · **How often:** monthly or less ·
**Device:** desktop · **Requirements:** TRC-04, TRC-05, STK-07

## Starting point

Someone wants a spreadsheet: what we hold and what it's worth, for a stocktake, insurance, a
budget, or to check a shelf on paper.

## Today

Start: a team member's `/` (Home, titled **Personal**, error where the procedures would be).

1. **Workspaces** → workspace → **Stock** (`Stock.svelte`). 3 taps.
2. **Export CSV** (a plain button, everyone sees it). Downloads `stock-on-hand.csv`. 1 tap.
   Columns: IPN, Part, Revision, Serial, Lot, Quantity, Unit, Location, Status, Expiry, Supplier,
   Unit price (USD), Value (USD). It holds every OK or damaged item that sits in a location
   (`stock_csv` in `crates/worker/src/workspace_room/exchange.rs`).

Other CSVs:
- Any history view → **Export CSV** (see [see-stock-history.md](see-stock-history.md)).
- **Parts** → **⋯** → **Export this list as CSV** (parts, with filters).
- A BOM's CSV is on the part page (see [parts/](../parts/)).

**Taps:** 4 · **Screens:** 1

## Problems

- **New user:** fine; the button is visible and says what it does.
- **The export ignores the page's filters.** Search, **Location** and **Status** filters narrow the
  list on screen, but the file is always the whole workspace. The server accepts `?location=`
  (that location and everything inside), but no screen uses it.
- **Veteran:** no export for one shelf from the Locations page, where you'd want it.
- Damaged items are mixed in with OK ones; only the Status column tells them apart, and the value
  total counts both.
- No total row; fine for a spreadsheet, but worth saying in the file name or a note.

## Proposed

1. **Stock** tab → **⋯** → **Export CSV**. 3 taps (the visible button moves under **⋯**; **Add stock**
   becomes the main action).
2. The export follows the view: with a **Location** filter or inside a location in **By location**,
   it's that location and everything inside; the menu says so: "Export CSV (Shelf B and inside)".
   With the **Low stock** filter it's the low list with ordering columns
   ([check-low-stock.md](check-low-stock.md)).
3. Status filter respected too: **OK** only gives available stock; **Everything** adds installed,
   used-up and scrapped rows with their status.
4. File name includes the workspace, the filter and the date: `shop-stock-shelf-b-2026-12-11.csv`.

**Taps:** 3 (new user and veteran)

**Veteran shortcuts:** the filters and location carry into the file; the URL keeps them for next time.

## Edge cases

- **Viewer:** can export (read-only data), as today.
- **Empty:** "No stock to export" instead of a file with only headings.
- **Large workspace:** the server caps at 60,000 items today; say so if hit.
- **Offline:** needs a connection; the menu item is disabled with the reason.
- **Phone:** works, but the file lands in Downloads; fine for emailing on.

## Changes needed

- [ ] Pass the current location (and status) to `stockCsvUrl` (`Stock.svelte`, `api.ts`); add
  status and search support to `stock_csv` in the worker.
- [ ] Move **Export CSV** under **⋯** on the Stock page; label shows the scope.
- [ ] Dated, descriptive file name (Content-Disposition in the worker or `download` attribute).
- [ ] Empty-export message.
