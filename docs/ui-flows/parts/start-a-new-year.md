# Start a new part-number year, and re-file old parts

**Who:** admin (new year); editors (re-file) · **How often:** once a year · **Device:** desktop ·
**Requirements:** IPN-04, IPN-07..09, LBL-01

## Starting point

It's January. The admin wants new part numbers to say 27 instead of 26, and maybe reshuffle the
category tree. Old numbers must keep working and decoding.

## Today

Start: a team member's `/`.

**New year (admin)**

1. **Workspaces** → the workspace → **Parts** (small link) → **⋯ › Categories & part numbers**. 5
   taps.
2. Scroll to **Year stamp**: "New parts get **26**…". **New year** (number field, placeholder 27)
   → **Start new year**.
3. Confirmation **Start year 27?** ("This year’s categories are copied to the new year, and the 26
   tree becomes read-only… This can’t be undone.") → **Start new year**.
4. The page now shows the year-27 tree, unfrozen and editable. A **Year** dropdown appears for
   looking at older trees.

**Re-file a catalogue part (editor)**

5. On a catalogue part filed last year: **⋯ › Re-file in this year’s categories** → dialog →
   **Category** dropdowns → **Re-file**. It gets a new number with the same digits; the old one
   still finds it.

**New revision of a designed part** under the new year asks for a category in a **New revision**
dialog (see [lock-a-part-revision.md](lock-a-part-revision.md)).

**Taps:** new year 8 (5 + New year field, Start new year, confirm) · re-file 6 per part (search,
result, ⋯, Re-file, category dropdowns) · **Screens:** 4 + dialog

## Problems

- **New user:** the year stamp is at the bottom of the categories page, below the diagram and the
  format. Admins won't look there in January without being told.
- **New user:** nothing explains whether re-filing is needed. It isn't: old numbers keep working.
  Re-filing only matters if you want the part under this year's categories.
- **Veteran:** re-filing many parts is one at a time.

## Proposed

1. **More › Categories & part numbers** (2 taps). A **Year** section near the top: "New parts get
   26. **Start year 27…**". Same confirmation (it can't be undone).
2. In January, admins see one line in Home's **Needs attention**: "It's 2027. Part numbers still
   say 26. **Start year 27** or **Not this year**". Shown once per year, gone when either is tapped.
3. Re-file stays in the part's ⋯. Its dialog says plainly: "Optional. The part keeps working with
   its old number."
4. Bulk: on the Parts list, filter "Filed in 26", select, **Re-file in 27…** with one category
   choice per source category, pre-picked where codes match.

**Taps:** new year 4 (More, Categories, Start year 27, confirm) · 2 from the January prompt ·
re-file unchanged per part

**Veteran shortcuts:** the January prompt; bulk re-file.

## Edge cases

- **Viewer / editor:** the year section is read-only for them.
- **Old labels:** QR codes open the part after re-filing (LBL-01, works today).
- **Offline:** needs a connection.

## Changes needed

- [ ] Move the year stamp near the top of `web/src/routes/Categories.svelte`.
- [ ] January prompt in workspace Home's Needs attention (admins only).
- [ ] "Optional" text in the re-file dialog (`web/src/routes/Part.svelte`).
- [ ] Bulk re-file on `web/src/routes/Parts.svelte` (later).
