# Edit a BOM

**Who:** lead / author · **How often:** weekly during design · **Device:** desktop ·
**Requirements:** BOM-01..05, PART-13, PART-15, PART-22

## Starting point

A designed part with a draft revision (or a locked one that needs changing). The lead has the
assembly in their head or in CAD and wants to add, remove or change lines.

## Today

Start: a team member's `/`. Find the part: top-bar search → tap it (2 taps).

1. On the part (`Part.svelte`), the **Bill of materials** section (`BomSection.svelte`) shows the
   lines read-only. If the latest revision is locked: **⋯ › Start a new revision** first (no
   confirmation; edit mode turns on).
2. **Edit**. The BOM becomes editable on a draft only.
3. **Add a part to the BOM**: type name, number or MPN → pick from the list (Enter picks the first).
   The line arrives with qty 1.
4. **Quantity of …** (any compatible unit, e.g. "250 mm"), **Reference designators for …**.
5. Line **⋯**: **Notes**, **Substitutes** → **Add a substitute**. **×** removes the line.
6. Flags: "Rev B is out", Obsolete, Void, Draft revision. **Use Rev B** per line, or **Bump all
   to latest** in the "N lines need a look" box.
7. Totals for cost and mass at the bottom; "The cost leaves out … (no price)" when data is missing.
   **Build check** below.
8. **Done editing**. While you edit, others see "✎ Ana is editing this BOM…" and can't change it.

**Taps:** 7 for one line (search, result, Edit, picker, pick, qty, Done) · +3 per extra line ·
+2 if a new revision is needed first · **Screens:** 2

## Problems

- **New user:** the BOM tools only appear in edit mode on a draft. On a locked revision the BOM just
  looks read-only, and the way forward is in **⋯**.
- **New user:** a BOM line must pin a locked revision before the parent can lock (PART-18); a draft
  child shows a "Draft revision" tag but nothing says it will block locking.
- **Veteran:** after picking a part, focus stays in the picker, not the new line's quantity, so
  each line is pick → mouse to qty → type → mouse back.
- **Phone:** the table collapses into labelled rows; usable for a look, cramped for editing (fine,
  it's desktop work).

## Proposed

1. Find the part (search, Recent: 2 taps). The BOM header always shows **Edit BOM** to editors.
   - Draft: turns on edit mode and scrolls to the BOM.
   - Locked: "Rev A is locked. **Start Rev B** to change the BOM" (with the PART-14 confirmation),
     then edit mode on Rev B.
2. Picking a part adds the line and moves focus to its **Qty**; Enter returns to the picker.
3. The "needs a look" box also lists lines that will block locking ("Draft revision: lock it first").
4. **Done editing** or leave the page; changes are already saved.

**Taps:** 6 for one line (new user: search, result, Edit BOM, picker, pick, qty) · +2 per extra
line, keyboard only for a veteran

**Veteran shortcuts:** keyboard picker → qty → Enter loop; **Import from KiCad** for boards
([import-a-bom-from-kicad.md](import-a-bom-from-kicad.md)); **Bump all to latest**.

## Edge cases

- **Viewer:** read-only table with totals, flags and CSV links.
- **Someone else editing:** the lease note, inputs disabled; keep as today.
- **Empty:** "No lines yet. Add parts below, or import a KiCad BOM." shown to editors even outside
  edit mode, with both buttons.
- **Catalogue part:** no BOM section (correct).
- **Offline:** needs a connection.

## Changes needed

- [ ] **Edit BOM** button in the BOM header that enables edit mode, or starts a revision on a
  locked one (`web/src/lib/inventory/BomSection.svelte`, `web/src/routes/Part.svelte`).
- [ ] Confirmation for **Start a new revision** (PART-14 requires one; missing in `Part.svelte`).
- [ ] Focus the new line's qty after a pick (`BomSection.svelte`, `PartPicker.svelte`).
- [ ] List lock-blocking lines in the "needs a look" box.
