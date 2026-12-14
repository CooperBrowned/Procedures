# Start a new part-number year, and move old parts

**Who:** admin (new year); editors (change category) · **How often:** once a year · **Device:** desktop ·
**Requirements:** IPN-01, IPN-04, IPN-07, IPN-09, LBL-01

## Starting point

It's January. The admin wants new parts to be filed under 27 instead of 26, and maybe reshuffle the
category tree. Old numbers must keep working and decoding; they never change.

## Today

Start: a team member's `/`.

**New year (admin)**

1. **Workspaces** → the workspace → **Parts** (small link) → **⋯ › Categories & part numbers**. 5
   taps.
2. Scroll to **Year stamp**: "New parts get **26**…". **New year** (number field, placeholder 27)
   → **Start new year**.
3. Confirmation **Start year 27?** ("This year’s categories are copied to the new year, and the 26
   tree becomes read-only… This can’t be undone.") → **Start new year**.
4. The page now shows the year-27 tree, editable. A **Year** dropdown appears for looking at older
   trees. Parts filed in 26 keep showing their 26 codes (`S_00012_A · 26LAV`) until moved.

**Change a part's category (editor)**

5. On a part filed last year: **⋯ › Change category…** → dialog → **Category** dropdowns (any leaf
   of this year's tree) → **Change**. The number stays; history records "Moved from 26LAV to
   27LAV". The dialog then offers **Print new labels** for the part and its stock items.

**New revision of a designed part** keeps the part's category; it no longer asks for one (see
[lock-a-part-revision.md](lock-a-part-revision.md)).

**Taps:** new year 8 (5 + New year field, Start new year, confirm) · change category 6 per part
(search, result, ⋯, Change category, category dropdowns) · **Screens:** 4 + dialog

## Problems

- **New user:** the year stamp is at the bottom of the categories page, below the diagram and the
  format. Admins won't look there in January without being told.
- **New user:** nothing explains whether moving parts is needed. It isn't: old parts keep working
  under last year's codes. Moving only matters if you want the part under this year's categories.
- **Veteran:** moving many parts is one at a time.

## Proposed

1. **More › Categories & part numbers** (2 taps). A **Year** section near the top: "New parts get
   26. **Start year 27…**". Same confirmation (it can't be undone).
2. In January, admins see one line in Home's **Needs attention**: "It's 2027. New parts are still
   filed under 26. **Start year 27** or **Not this year**". Shown once per year, gone when either is tapped.
3. **Change category…** stays in the part's ⋯. Its dialog says plainly: "Optional. The part keeps working with
   its old category and the same number."
4. Bulk: on the Parts list, filter "Filed in 26", select, **Change category to 27…** with one category
   choice per source category, pre-picked where codes match.

**Taps:** new year 4 (More, Categories, Start year 27, confirm) · 2 from the January prompt ·
change category unchanged per part

**Veteran shortcuts:** the January prompt; bulk change of category.

## Edge cases

- **Viewer / editor:** the year section is read-only for them.
- **Old labels:** QR codes open the part after a category change (LBL-01, works today). New labels
  are offered, not required.
- **Offline:** needs a connection.

## Changes needed

- [ ] Move the year stamp near the top of `web/src/routes/Categories.svelte`.
- [ ] January prompt in workspace Home's Needs attention (admins only).
- [ ] "Optional" text in the change-category dialog (`web/src/routes/Part.svelte`).
- [ ] Bulk change category on `web/src/routes/Parts.svelte` (later).
