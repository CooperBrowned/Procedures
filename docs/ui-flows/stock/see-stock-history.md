# See what happened to stock (history)

**Who:** lead, team member checking "who took the last one" · **How often:** weekly ·
**Device:** either · **Requirements:** STK-11, STK-12, TRC-04, TRC-08

## Starting point

A count is off, a part went missing, or someone wants to know who moved the reel. They know the
item, the part, or the shelf.

## Today

Start: a team member's `/` (Home, titled **Personal**, error where the procedures would be).

History is shown by `lib/inventory/StockHistory.svelte` in three places:

- **One item:** magnifier → search → the item (2 taps) → scroll to **History** at the bottom of
  `StockItem.svelte`.
- **One part:** search → the part (2 taps) → **Stock** section → **Stock history** (dialog). 3 taps.
- **One location:** **Workspaces** → workspace → **Stock** → **Locations** → the location →
  **History** (button, loads on tap). 6 taps.

Each row: what happened (**Added**, **Moved**, **Count corrected**, **Split**, **Status changed**,
**Used up**…), who, when, "24 → 8", "Storage → Shelf B", status, and the reason in italics.
Filters: **Every operation** and **Everyone** (when more than one person appears). **Export CSV**
downloads what's shown (TRC-04).

There is no workspace-wide history ("everything that happened in the shop today"), no date filter,
and no "History verified" line for the stock ledger (STK-11). The worker can check the chain
(`GET …/ledger/verify`) and the run history shows its result (`lib/run/HistoryDialog.svelte`), but no
stock screen does.

**Taps:** item 2 + scroll · part 3 · location 6 · **Screens:** 2

## Problems

- **New user:** three different places, three different looks (a section, a dialog, a button that
  reveals a list). Location history is six taps deep.
- **Veteran:** no shop-wide view; "what changed since Friday" means opening items one by one.
- **Veteran:** no date range filter; long histories scroll.
- STK-11's "history verified" indicator is missing for stock.
- Run-caused rows don't link to the run, though each row carries its `run_id`.

## Proposed

1. **Stock** tab → **⋯** → **History**: the whole workspace's stock ledger, newest first. Filters:
   operation, person, date range, location (and inside). **Export CSV**. A line at the top:
   "✓ History verified: every event is intact and in order." 3 taps.
2. Item page: **History** section (jump row **Details · Trace · History** on phones). 1 tap.
3. Part page: **Stock history** opens the same history view filtered to the part (a page, not a
   dialog, so Back works and the URL can be shared).
4. Location view in **Stock › By location**: **⋯** → **History**, the same view filtered to it.
5. Rows caused by a run link to it.

**Taps:** workspace 3 · item 3 (new user: **Search**, item, **History**) · 2 (veteran: scan,
**History**) · location 5 (**Stock**, **By location**, location, **⋯**, **History**)

**Veteran shortcuts:** filters in the URL; date range; scan to the item.

## Edge cases

- **Viewer:** sees all history, can export.
- **Empty:** "No history yet." (as today), or "No history matches." with **Clear filters**.
- **Broken chain:** "⚠ History check failed at event #n." in red, as the run history does.
- **Offline:** needs a connection.
- **Phone:** rows wrap; filters fold into a **Filter** button.

## Changes needed

- [ ] Workspace-wide stock history page with date and location filters (new route under Stock;
  worker endpoint over the ledger with filters, `exchange.rs` has op filtering already).
- [ ] Show the result of `ledger/verify` in the view (STK-11).
- [ ] Part stock history as a filtered page instead of a dialog (`PartStock.svelte`).
- [ ] Run links on run-caused rows (`StockHistory.svelte`).
