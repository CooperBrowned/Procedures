# Change a part's details, parameters or notes

**Who:** lead / author, editors · **How often:** weekly · **Device:** desktop mostly, notes on a
phone sometimes · **Requirements:** PART-04, PART-06, PART-08, PART-15..16, PART-22..23, UNIT-01

## Starting point

A part already exists. Someone wants to fix a name, add a parameter (Voltage, Package), record a
lead time or minimum stock, add an alternate MPN, or leave a note ("conformal coat after test").

## Today

Start: a team member's `/`.

1. Find the part: magnifier in the top bar → type → tap it under **Parts** (`Search.svelte`), 2
   taps. Or **Workspaces** → workspace → **Parts** → search → tap it, 5 taps.
2. On the part (`Part.svelte`), tap **Edit**. It becomes **Done editing**. Others viewing see
   "… is editing" live, field by field (PART-22).
3. Fields save when you leave them (`LiveField.svelte`): **Name**, **Description** (Markdown),
   **Unit form** and **Tracking** (only while there's no stock), **Source**, **Manufacturer** and
   **Manufacturer part number** (catalogue), **Estimated price**, **Minimum stock**, **Lead time
   (days)**, **Build time (hours)**, the conversion factor (e.g. **Unit mass (g each)**), **Design
   mass (g)** (designed draft).
4. Catalogue only: **Alternates** → **Add alternate** (manufacturer, part number, ×).
5. **Parameters** section → **Add parameter** (name, value, unit, ×).
6. **Notes**, far down the page, below stock, photos, procedures and Used in.
7. **Done editing**.

**Taps:** 5 (via search: search, result, Edit, field, Done) · 8 via the Parts list · **Screens:** 2–4

## Problems

- **New user:** on a designed part whose latest revision is locked, edit mode explains "only
  part-wide fields … can change. Start a new revision to change the rest." The action is not there;
  it's under **⋯ › Start a new revision**.
- **New user:** adding a parameter later gives a blank row. The category's template names (asked
  at creation) aren't offered, so names drift ("Voltage", "V", "Rated voltage").
- **Veteran:** the editable sections are spread down a long page; Notes sit under stock, photos and
  Used in. Editing one field means a long scroll on a phone.
- **Veteran:** edit mode resets on every visit (required by PART-22, fine), with no keyboard toggle.

## Proposed

1. Find the part: **Parts** tab → search → tap (3), or top-bar search / **Recent** on Home (2).
2. **Edit** (stays, PART-22). In edit mode the editable sections come first, in this order:
   details, **Parameters**, **Notes**, **Suppliers**, **Photos**, **BOM**. Read-only sections
   (stock, procedures, used in) follow.
3. **Add parameter** offers the category's template names first, then names used on other parts in
   the same category.
4. On a locked revision, the note carries a **Start Rev B** button
   ([lock-a-part-revision.md](lock-a-part-revision.md)).
5. **Done editing**, or just leave: everything is already saved.

**Taps:** 6 (new user) · 4 (veteran: Recent or search, Edit, field)

**Veteran shortcuts:** <kbd>/</kbd> search; Recent parts on Home; <kbd>E</kbd> toggles edit mode,
<kbd>Esc</kbd> leaves it.

## Edge cases

- **Viewer:** no **Edit**; sections show values or "None.".
- **Void part:** read-only with the void notice; no Edit.
- **Locked revision:** only part-wide fields (name, notes, sourcing, tracking, price, min stock).
- **Offline:** "You’re offline. Inventory needs a connection" and nothing saves; keep that, and
  keep unsaved field text on screen until reconnecting.
- **Phone:** one column; the reordering above matters most here.

## Changes needed

- [ ] Reorder sections in edit mode (`web/src/routes/Part.svelte`).
- [ ] Template and in-category name suggestions for **Add parameter** (`Part.svelte`, using
  `paramTemplates` from `web/src/lib/inventory/api.ts`).
- [ ] **Start Rev B** button in the locked-revision note (`Part.svelte`).
- [ ] <kbd>E</kbd> / <kbd>Esc</kbd> shortcuts for edit mode.
