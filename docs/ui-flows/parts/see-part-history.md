# See who changed a part, and when

**Who:** lead / author, admin; anyone curious · **How often:** monthly · **Device:** desktop ·
**Requirements:** PART-23, TRC-04, TRC-08

## Starting point

A value looks wrong ("who changed the lead time?"), or an audit asks for the record of a part's
changes: created, fields changed, revisions started and locked, obsolete, void, category changed.

## Today

Start: a team member's `/`. Find the part: top-bar search → tap (2 taps).

1. On the part (`Part.svelte`): **⋯ › History** (everyone, viewers included).
2. Dialog **History**: newest events with what happened ("Changed lead days", "Locked Rev A",
   "Moved from 27LAV to 28LAV"), old → new values for field changes, who and when.
3. **Export CSV** at the top downloads `<name>-history.csv` (When, Who, What, Before, After).

The list updates live while open if someone edits the part.

**Taps:** 4 to read (search, result, ⋯, History) · 5 to export · **Screens:** 2 + dialog

## Problems

- **New user:** history is under ⋯ as a dialog; PART-23 calls it a "History tab". People look for it
  near the fields, not in a menu.
- **New user:** field names are the code's names with the underscore swapped ("Changed est price",
  "Changed min qty"), not the form's labels. Parameters and suppliers show as raw JSON.
- **Veteran:** no filter by field or person; on a busy part the one change you want is buried.
- **Gap:** stock history for this part's items lives on each stock item; there's no combined view
  here.

## Proposed

1. Find the part (search / Recent: 2 taps). A **History** link sits in the part header's meta line
   ("Last changed 3 days ago by Ana · History"), and stays in ⋯.
2. Opens as a section or panel at the bottom of the page (a "tab" in PART-23's sense), so the URL can
   point at it (`?view=history`).
3. Field changes use the same labels as the form ("Lead time (days): 14 → 21"). Parameters,
   suppliers and BOM changes show as a short diff ("+ Package: 0603", "Digi-Key price 0.10 → 0.12").
4. A filter: **All · Fields · Revisions · Status**; and by person.
5. **Export CSV** as today.

**Taps:** 3 (search, result, History) · 4 to export

**Veteran shortcuts:** the "Last changed … by …" line answers the common question without opening
anything.

## Edge cases

- **Viewer:** sees history (as today).
- **Void part:** history stays readable; the void event is first.
- **Imported or copied part:** first event says where it came from.
- **Offline:** needs a connection.

## Changes needed

- [ ] "Last changed … · History" in the header meta (`web/src/routes/Part.svelte`).
- [ ] History as a linkable section; human field labels and diffs in `describe()` (`Part.svelte`).
- [ ] Filters by event type and person.
