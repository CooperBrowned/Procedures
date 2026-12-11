# Copy a part to make a similar one

**Who:** lead / author · **How often:** weekly in bursts (variants, value families) ·
**Device:** desktop · **Requirements:** PART-24, IPN-02, PART-21

## Starting point

A part close to the new one exists: the 10k resistor when adding 4.7k, Rev C of a bracket when
making a longer version. The person wants its fields, parameters and suppliers without retyping.

## Today

Start: a team member's `/`. Find the part: top-bar search → tap (2 taps).

1. On the part (`Part.svelte`): **⋯ › Copy to a new part** (editors).
2. No dialog. The copy is created at once as "Copy of 10k 0603" in the same category (this year's
   tree), with a new number, and opens. The header says "copied from 10k 0603".
3. **Edit** → change the name, parameters, MPN → **Done editing**.

If the original's category isn't in this year's tree, it fails: "its category isn't in this year's
tree; create the part fresh instead".

**Taps:** 7 (search, result, ⋯, Copy, Edit, Name, Done) · **Screens:** 2

## Problems

- **New user:** one tap spends a part number. Numbers are never reused and parts can't be deleted,
  so a mis-tap leaves a "Copy of …" that can only be voided, and only by an admin.
- **New user:** the category can't be changed on the copy (a part's category is fixed within a
  year), so copying a part to make one for a different category doesn't work, with no warning.
- **Veteran:** good for one variant. For a family (ten values) it's ten copies, each renamed.

## Proposed

1. Find the part (search / Recent: 2 taps). **⋯ › Copy to a new part…**.
2. The **New part** dialog opens prefilled from the original: kind, name ("Copy of 10k 0603",
   selected for typing), category, unit form, parameters, MPN. The preview shows the number it will
   get. Nothing is created until **Create**.
3. Category can be changed in the dialog before the number is spent.
4. **Create and copy again** keeps the dialog open with the same prefill for the next variant.

**Taps:** 5 (search, result, ⋯, Copy, Create; typing the new name not counted) · +1 per extra
variant with Create and copy again

**Veteran shortcuts:** Create and copy again; CSV import for big families.

## Edge cases

- **Viewer:** no Copy.
- **Void part:** no Copy (can't use it).
- **Designed part:** today the copy is a Rev A draft built from the latest *locked* revision (or
  the draft if none is locked), whichever revision is on screen. The dialog should say which.
- **Offline:** needs a connection.

## Changes needed

- [ ] Open `web/src/lib/inventory/NewPartDialog.svelte` prefilled instead of creating at once
  (`web/src/routes/Part.svelte`; the worker's copy endpoint would take overrides for name and
  category, or the dialog creates the part and copies suppliers and parameters).
- [ ] **Create and copy again**.
