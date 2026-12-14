# Add a part we design and make (designed part)

**Who:** lead / author · **How often:** weekly · **Device:** desktop ·
**Requirements:** PART-01..05, PART-13, IPN-10, BOM-01

## Starting point

A new board, bracket or assembly exists in CAD or KiCad. The lead wants a number for it now, and
will fill in the BOM, photos and description as the design firms up.

## Today

Start: a team member's `/` (Home, titled **Personal**, error where the procedures would be).

1. **Workspaces** tab → the workspace → **Parts** (small link under the name). 3 taps.
2. **New part** → dialog (`NewPartDialog.svelte`). Kind: **Designed** (then Catalogue, Raw
   material and Recipe; nothing is pre-picked).
3. **Name**; **Category** dropdowns; the preview reads "Will be **S_00001_A · 27LAV**" (number, then the category of the chosen leaf).
4. Optional: template parameters, **Tracking** (collapsed: "How many do you expect to have?"
   suggests Serial / Lot / None) and **Source**. No unit form: a designed part is counted
   (PART-02). A mix is the **Recipe** kind instead, which asks how it's measured and nothing
   about tracking (PART-03).
5. **Create** → part page (`Part.svelte`) on draft **Rev A**, read-only.
6. To fill it in: **Edit** → description, parameters, photos and the **Bill of materials** section
   appear as editable. **Lock Rev A** sits next to **Edit** from the first second.

**Taps:** 10 to create (2-level category, dropdown = 2) · +1 to start filling it in ·
**Screens:** 4 + dialog

## Problems

- **New user:** after **Create** the page is read-only, so the first thing to do with a part you
  just made is find the **Edit** button. The empty BOM says "No lines." until edit mode is on, so the
  BOM tools (picker, **Import from KiCad**) are invisible.
- **New user:** nothing says what comes next: description, BOM, photos, then lock. **Lock Rev A**
  on an empty draft is the most prominent action after Edit.
- **New user:** **Source** isn't defaulted to Make for a designed part, so cost roll-ups and the
  build-time field depend on a setting hidden in a collapsed section.
- **Veteran:** kind and category reset each time (less painful here: designed parts come one at a
  time).

## Proposed

1. **Parts** tab → **New part** → **Made here** (remembered) → Name → Category (pre-picked from
   the filter or last used) → **Create**.
2. Land on the new part **in edit mode** (creating it was the intent to edit).
3. The empty draft shows a short **Next** list in place of the empty sections: "Describe it · Add
   the BOM (pick parts or **Import from KiCad**) · Add photos · **Lock Rev A** when it's released."
   Each line goes away once done, so it's gone before it can annoy anyone.
4. **Source** defaults to **Make** for designed parts.
5. **Lock Rev A** moves into the revision bar beside the Draft tag, styled as a secondary
   action, and only becomes prominent when the draft passes its checks (see
   [lock-a-part-revision.md](lock-a-part-revision.md)).

**Taps:** 9 (new user) · 5 (veteran)

**Veteran shortcuts:** remembered category (kind is always chosen); **Copy to a new part** for a variant
([copy-a-part.md](copy-a-part.md)); starting from KiCad ([import-a-bom-from-kicad.md](import-a-bom-from-kicad.md)).

## Edge cases

- **Viewer:** no **New part**.
- **Empty:** no categories → dialog links to categories or names an admin.
- **Offline:** needs a connection.
- **Phone:** possible, but this is desktop work; nothing phone-specific needed.

## Changes needed

- [ ] After create, open the part with edit mode on (`NewPartDialog.svelte` passes a flag;
  `web/src/routes/Part.svelte` reads it).
- [ ] **Next** list on an empty draft (`Part.svelte`, `web/src/lib/inventory/BomSection.svelte`).
- [ ] Default **Source** to Make for designed parts (`NewPartDialog.svelte`).
- [ ] Move **Lock Rev X** into the revision bar (`Part.svelte`).
