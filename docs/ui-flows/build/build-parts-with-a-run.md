# Build parts from stock with a run

**Who:** team member (lead on desktop sometimes) · **How often:** daily to weekly ·
**Device:** phone in the shop · **Requirements:** MAKE-04 to MAKE-10, MAKE-12, MAKE-13, RUN-07, STK-06, LBL-02

## Starting point

A run of a build procedure is assigned to the person (or they start one). The cells are on the
shelf; at the end there should be a labelled battery pack in stock. Taps are counted from `/`
(`Home.svelte`, titled **Personal**). Ground truth: `e2e/make.spec.ts`.

## Today

1. Home: tap the run under **Assigned to me** (1). Or start one: 5 taps
   ([start a run](../runs/start-a-run.md)).
2. Run page (`Run.svelte`): if stock is short, a banner "Not enough in stock for this run: …
   You can still work through it."
   **Get the stock first** (MAKE-12, `lib/run/RunStock.svelte`): a banner "Get the stock before
   you start: 2 blanks of 6061 round, 4 of 18650 cell." with **Get stock** opens **Get stock for
   this run**: the same pickers as completion (`lib/run/StockPicks.svelte`), blanks cut from the
   bar shown on a drawing. **Take stock** takes it; the banner becomes "✓ Taken for this run: 6061
   round 2 blanks (LT1-2, LT1-3)", and what's left of the bar gets "Cut from raw material, one
   piece is left: … Print label". From a bar's own page, **Cut** or **Use** with **For a run**
   does the same for one run (`lib/inventory/RunPick.svelte`).
3. A step with a **Part used** check (`lib/run/PartCheck.svelte`): "Cells · 18650 cell, 4 ea
   planned". Pick from **Choose from stock…** ("LT1 · 10 ea · Shelf A · use by …"), or type in
   "or type or scan a serial / lot number". Type the quantity ("qty (ea)", not shown for serial
   parts). Tap **Add**. The line "LT1 × 4" appears with **✕**. Then **Complete**.
4. After the last step: **Complete run** opens **Complete this run**
   (`lib/run/CompleteMakeDialog.svelte`), online only: "Check what was made and what was used.
   Completing updates stock and can't be reopened."
   - **Made**: per output, **Good** (the planned amount), **Scrapped** (needs "Why it was
     scrapped"), **Put in** (a location; always starts at the top level), and "serial from SN1".
   - **Used**: "✓ Taken at the start: …" for what Get stock took; for the rest, prefilled from
     the part check, then a measured number, then earliest-expiring stock. Lot, quantity, **✕**,
     **+ Another**, "Picked 4 of 4", "Only 2 ea in stock". What's needed follows **Good** +
     **Scrapped**: 2 good and 1 scrapped needs 3 blanks, and the pickers refill as the numbers
     change.
   - Made more than planned, or picked other than what's needed: a warning lists it, and
     **Complete run** waits for "I’ve checked it: complete anyway" (MAKE-07).
   - **Install into** (installs), **Mixed** ("Left over or wasted").
   - **Complete run** (red). If anything's short, the error shows here and nothing is posted
     (MAKE-08).
5. Toast "Run completed. Stock updated." The run page says "Made 1 stock item." with
   **Labels for it** → label dialog: size (DK 62 mm first), **PDF**, PNG, SVG, QR only, Text, and
   3D STL / 3MF.

**Taps:** about 9 for a one-check build (1 open, 4 part check, 1 Complete run, 2 Put in, 1 Complete
run) · +2 for labels (Labels, PDF) · **Screens:** 2 plus 2 dialogs

## Problems

- **New user:** the part check says "scan" but has no scan button. A handheld scanner reading a
  stock label types the QR's `/q/…` address, which completion can't match to an item (it matches
  item id, serial or lot).
- **New user:** **Put in** starts at the top-level storage every time; finished packs end up
  "nowhere" unless someone changes it.
- **Everyone:** "Made 1 stock item." isn't a link. Finding SN1 means going to Stock or the part.
- **Veteran:** location and label size are asked again every run.
- **Phone:** the completion dialog is long; fine, it scrolls, and **Complete run** is at the end.

## Proposed

Using the model in [navigation.md](../navigation.md).

1. Open the run from **Assigned to me** on workspace Home.
2. Part check: **Choose from stock…** stays first. Beside the code box, a **Scan** button opens the
   in-app scanner; a scanned label resolves to its item at once (online) or is kept as its code and
   resolved at completion (offline).
3. Completion screen: **Put in** defaults to where this part was last put by this procedure.
4. After completion: "Made **SN1**" (links to each new item), and **Print labels** as the
   banner's main button, using the last label size.

**Taps:** about 7 (location remembered) · labels 2 (Print labels, PDF) · with scan: select becomes
1 tap (Scan) plus aiming

**Veteran shortcuts:** scan instead of picking, remembered location and label size.

## Edge cases

- **Viewer:** can't work or complete; sees what was made.
- **Short at completion:** refused with the shortfall list, no override (MAKE-08, STK-06). The
  dialog stays open with the picks kept.
- **Offline:** every step works; part checks take a typed or scanned code. Completing waits for a
  connection ([offline](../runs/work-on-a-run-offline.md)).
- **Scrap:** counts as a run issue (MAKE-07, RUN-23).
- **Lost reply:** a retry is the same completion event, so stock is posted once (INV-02). The
  same for Get stock (its `take_id`) and Cancel.
- **Cancel the run** (MAKE-13): ⋯ → **Cancel run** lists what was taken, each **Back to stock**
  (default) or **Scrapped**. **Un-cancel run** opens it again with nothing taken: Get stock again.
  A cancelled run can't be completed.

## Changes needed

- [ ] **Scan** button in `PartCheck.svelte`, reusing `lib/scan/ScanDialog.svelte`.
- [ ] Resolve `/q/{code}` label codes at completion (`resolve_code` in
      `crates/worker/src/workspace_room/make.rs`) or in the client before saving the pick.
- [ ] Remember **Put in** per procedure and part (`CompleteMakeDialog.svelte`).
- [ ] Link made items and make **Print labels** the main action after completion (`Run.svelte`).
- [ ] Remember label size on the device (`LabelDialog.svelte`).
