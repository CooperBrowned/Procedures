# Trace a lot: where it went, or what went into something

**Who:** lead, quality; sometimes a team member after a failure · **How often:** rarely, but it
matters when it happens · **Device:** desktop mostly · **Requirements:** TRC-02, TRC-03, TRC-04,
STK-04, STK-09, MAKE-10

## Starting point

A supplier recalls a reel, a batch of cells tests bad, or an assembly failed and someone wants to
know which lots are inside it. They have our lot or serial number (from a label), or the supplier's
lot number from a recall notice.

## Today

Start: a team member's `/` (Home, titled **Personal**, error where the procedures would be).

1. magnifier → type the lot, e.g. "L0003". Lot numbers restart per part (STK-09), so every part's
   L0003 is listed; the part name in each row tells them apart. Tap the right one
   (`StockItem.svelte`). 2 taps.
2. Scroll past the details, fields and photos to **Traceability** (`lib/exchange/Traceability.svelte`).
3. **Where lot L0003 went** (or **Where it went**): tap to expand. A tree (`TraceTree.svelte`):
   "6 used in the run, which made:" → the items it made → onward, plus "Installed in:". "The lot is in
   3 items." when it was split or moved. 1 tap.
4. **What went into it**: for something made by a run or holding installed parts: "Made by the run,
   using:" with amounts, batches, and "Installed in it:". 1 tap.
5. Every item in the tree links to its page. **"the run" links are broken**: they point to
   `/runs/<id>`, which isn't a route, so they open **Not found** (the run page is `/r/<id>`).

Empty answers: "It hasn't been used in a run or installed in anything." / "It wasn't made by a run
here, and nothing is installed in it."

**Taps:** 3 (search, item, expand) · **Screens:** 2

## Problems

- **Broken:** every run link in a trace goes to Not found.
- **New user:** traceability is at the bottom of a long item page, under a plain heading; nobody
  expects it there.
- **Veteran:** a recall gives the supplier's lot, which search can't find; you must know which part
  and look through its lots.
- No export of a trace. For a recall you want the list of affected serials to hand to someone
  (TRC-04 covers history, not traces).
- Stock used outside a run (**Use up**) has no link to what it went into, so the trace stops there
  without saying so.
- Used-up items show "Used up", not "Used up in …" as STK-04 asks.

## Proposed

1. Search finds our lot, serial, or the supplier's lot. 1 tap + typing, then the item. 2 taps.
2. On a phone, the item page has sections with a jump row under the header: **Details · Trace ·
   History**. **Trace** shows both trees, collapsed to the first level. 1 tap.
3. Run links open the run (`/r/<id>`); each run line names its procedure and date, not "the run".
4. **Export** on the trace: CSV of every affected item (part, IPN, serial or lot, status, where it is
   now, run).
5. Where the trace ends at a manual **Use up**, it says "6 used up outside a run on 2026-11-03 by Sam:
   <reason>".
6. A part page's **Stock** section can list all lots including used-up ones, so a recall by part
   starts there.

**Taps:** 3 (new user) · 2 (veteran: scan the label, **Trace**)

**Veteran shortcuts:** scan a label; supplier-lot search; CSV of the affected list.

## Edge cases

- **Viewer:** can trace and export; nothing changes stock.
- **Large trees:** "Only the first 500 items are shown." stays, with the export holding all of them.
- **Other workspaces:** traces stop at the workspace edge; say so if a bundle import is the source.
- **Offline:** needs a connection.

## Changes needed

- [ ] Fix the run link: `/runs/${id}` → `/r/${id}` in `web/src/lib/exchange/TraceTree.svelte`.
- [ ] Name the run (procedure title, date) in trace rows (genealogy/trace API in the worker).
- [ ] Section jump row on the item page (`StockItem.svelte`).
- [ ] Trace CSV export (`Traceability.svelte`).
- [ ] Supplier-lot search (`crates/worker/src/workspace_room/stock.rs`).
- [ ] "Used up in …" wording and manual use-up notes in traces (STK-04).
