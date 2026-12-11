# See what a made part was built from

**Who:** lead, quality; team member with a part in hand · **How often:** weekly, more after a
failure · **Device:** either · **Requirements:** TRC-02, TRC-03, MAKE-09, MAKE-10, LBL-01, LBL-04

## Starting point

A battery pack SN001 failed. Which cell lot went into it, who built it, with which procedure
revision, and what else used that lot? The person has the pack (with its label) or just the serial.
Taps are counted from `/` (`Home.svelte`, titled **Personal**).

## Today

**Getting to the item**

- With the label: point the phone's camera at the QR code; `/q/{code}` (`QCode.svelte`) opens the
  item. In the app: magnifier → **Scan** → aim (2 taps).
- Without: **Workspaces** → workspace → **Stock** → search "SN001" → the item (4 taps + typing). Or
  search from the magnifier (2 taps + typing).

**On the item** (`/w/:id/stock/:itemId` → `StockItem.svelte`)

1. Quantity, Where, Revision, and **Made by: Run** (links to the run).
2. Editable fields (supplier, lot, expiry, mass, price, notes), then **Contents** (serial items),
   then photos.
3. **Traceability** (`lib/exchange/Traceability.svelte`), both closed:
   - **What went into it**: "Made by the run, using: 4 ea of L0001 …", each lot a link, recursive,
     batches ("Batch 3 of Propellant: 500 mixed, 12 wasted"), and "Installed in it:".
   - **Where lot L0001 went** (on lots): the runs it was used in and what they made.
4. **History**: every stock movement.

**Taps:** 3 with the label (scan 2, open **What went into it** 1) · 5+ without

## Problems

- **Bug:** every "the run" link inside the trace tree goes to `/runs/{id}`
  (`lib/exchange/TraceTree.svelte`); the route is `/r/:id`, so it opens "Not found". Only the
  **Made by: Run** link works.
- **Everyone:** "Run" says nothing. The procedure, revision, run number and builder are one click
  away at best. MAKE-10 wants the item linked to the procedure revision too; the item only stores
  the run.
- **New user:** the answer is closed and placed below a screen of editable fields; on a phone it's
  far down.
- **Run → items:** the run page doesn't link to what it made, so the trail only goes one way.

## Proposed

Using the model in [navigation.md](../navigation.md).

1. Scan the label (Home's **Scan** button on phone, or the camera app).
2. The item page, right under the title: "Made by **Build a battery pack Rev A Run 3** · Sam ·
   1 Dec 2026", linking to the run and to the procedure revision.
3. **What went into it** comes straight after Quantity and Where, open by default for made items.
   **Where it went** stays closed.
4. Editable fields move below the trace.

**Taps:** 1 with the label (Scan, then aim) · 2 by search (magnifier, type, tap)

**Veteran shortcuts:** scan; search by serial or lot; the history's CSV export (exists).

## Edge cases

- **Viewer:** sees all of it.
- **Bought, not made:** "Bought from DigiKey, lot 23-114" instead of the made-by line; the trace
  says "It wasn't made by a run here" (exists).
- **Run in a procedure you can't open:** show the run's title as plain text and "You can't open
  this run".
- **Offline:** stock is online-only (STK-15): "Traceability needs a connection."

## Changes needed

- [ ] Fix the run link in `lib/exchange/TraceTree.svelte`: `/r/${id}`, not `/runs/${id}`.
- [ ] Return run title, procedure revision and builder with the item (`made_by_run` →
      run summary in the item and genealogy endpoints).
- [ ] Made-by line and trace placement on `StockItem.svelte`; open **What went into it** for made
      items.
- [ ] Links to made items on the completed run page (`Run.svelte`).
