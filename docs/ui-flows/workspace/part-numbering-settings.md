# Set up part categories and the part number format

**Who:** workspace admin (everyone can read it) · **How often:** a burst when the workspace starts,
then rarely · **Device:** desktop · **Requirements:** IPN-01, IPN-02, IPN-04, IPN-05, IPN-06,
IPN-11, PART-06, WS-04

## Starting point

A new workspace has no categories, and parts can't be made without one (every part number includes
its category's code). The admin wants to set the codes, and maybe the kind letters and digit count.

## Today

Assumed start: the workspace page (`/w/<id>`, `Workspace.svelte`).

1. Tap **Parts** in the subtitle: `/w/<id>/parts` (`Parts.svelte`). Empty: "No parts yet. Set up
   categories first: every part number includes its category's code." (text only, no button).
2. Tap **⋯** (More actions).
3. Tap **Categories & part numbers**: `/w/<id>/categories` (`web/src/routes/Categories.svelte`).

The page, top to bottom:

- An example part number ("Part numbers look like S26LAV_00001_A…") and "N of M numbers used".
- **Year NN**, with a year dropdown once there's more than one.
- **Code length per level** (e.g. "1, 2"). A level is fixed once a part this year is filed at it or below; deeper levels, or a new one, can still change.
- The category tree: per row a **Code** and **Name**, **Add sub-category**, **Parameters (n)**, **×**.
  Each leaf shows the next part numbers. Used categories show "N parts" and a fixed code.
- **Add top-level category**, **Discard** (when changed), **Save categories**: one save for the
  whole tree.
- **How to read our part numbers** (a decoder, `IpnDecoder.svelte`), for everyone.
- Admins only: **Part number format** (**Designed letter**, **Catalogue letter**, **Number digits**,
  **Save format**; fixed once the first part exists) and **Year stamp** (see
  [start a new year](../parts/start-a-new-year.md)).

**Taps:** 3 to open, then about 3 per category (**Add**, type code, type name) and **Save
categories** · **Screens:** 3

## Problems

- **New user:** it's hidden under **⋯** on the Parts page; the Parts empty state names the fix but
  has no button. "Code length per level" comes before any category and is hard to grasp up front.
- **Veteran:** fine once found; the save-everything-at-once model is clear, with **Discard**.
- The digits field allows 3–9, the server accepts 4–6 (IPN-02): out-of-range values fail on save.
- Viewers and editors reach the page through the same **⋯**, though for them it's the decoder.

## Proposed

1. **More** tab › **Categories & part numbers** (or **Get started** › **Set up part categories** on
   a new workspace, or the button in the Parts empty state).
2. Empty state: "Categories give every part number its code, e.g. L for Launch vehicle." with
   **Add top-level category** and a filled-in example to start from. **Code length per level** moves
   under an **Advanced** fold with **Part number format**, showing its default.
3. Add categories; **Save categories**.

**Taps:** 2 to open (new user) · 2 (veteran)

**Veteran shortcuts:** Enter in a Name adds the next sibling; Tab moves Code → Name; the page stays
on the year last viewed.

## Edge cases

- **Viewer / editor:** the same tab item, read-only: the tree and **How to read our part numbers**,
  plus "Only workspace admins can change categories" with the admins' names.
- **Used category:** code fixed, can't gain children, can still be renamed (as today).
- **Archived workspace:** read-only, like a viewer.
- **Offline:** inventory needs a connection; say so in the page header (as Parts does).
- **Phone:** readable; editing works but is cramped. Fine: this is a desktop job.

## Changes needed

- [ ] **More** tab item for everyone, read-only for non-admins (navigation.md §3).
- [ ] Button in the Parts empty state (`Parts.svelte`).
- [ ] **Advanced** fold for code widths and part number format (`Categories.svelte`).
- [ ] Digits input limited to 4–6 to match the server (`Categories.svelte`).
- [ ] Name admins in the read-only note (`Categories.svelte`).
