# Retire a part (obsolete or void)

**Who:** obsolete: any editor · void: admin only · **How often:** monthly / rarely ·
**Device:** desktop · **Requirements:** PART-19..21, UI-06, TRC-08

## Starting point

A part is no longer bought or made (obsolete, reversible), or it was created by mistake, a
duplicate or a wrong category (void, final). Parts can never be deleted (PART-21).

## Today

Start: a team member's `/`. Find the part: top-bar search → tap (2 taps).

**Mark obsolete**

1. On the part (`Part.svelte`): **⋯ › Mark obsolete**.
2. Confirmation **Mark obsolete?** ("hidden from lists and pickers… You can undo this at any time")
   → **Mark obsolete**. The header gets an **Obsolete** tag.
3. Undo: **⋯ › Not obsolete** (no confirmation).

**Void (admins)**

1. **⋯ › Void…** → dialog **Void this part?**: explains it's final and suggests *Mark obsolete*
   instead; lists "N parts use it in a BOM"; **Type `C26EPA_00012` to confirm**; **Reason**.
2. **Void part** (enabled only when the IPN matches and a reason is given). The page shows "Voided
   … by …: ‘reason’" and becomes read-only.

To see them again: **Parts** list → tick **Obsolete** or **Void**.

**Taps:** obsolete 5 (search, result, ⋯, Mark obsolete, confirm) · void 7 (search, result, ⋯,
Void…, IPN, reason, Void part) · **Screens:** 2 + dialog

## Problems

- **New user:** fine overall: the void dialog explains the difference well.
- **Rule conflict:** obsolete is reversible, yet it asks for confirmation. README says confirm only
  what can't be undone.
- **Requirement gap:** the void dialog lists BOM users only. PART-20 asks for stock, procedures and
  mixes too. Stock left on a voided part has no warning.
- **Veteran:** retiring a family of parts (all 0402 resistors) is one part at a time.
- **Non-admin editor** wanting a void: the item is hidden, with no hint to ask an admin.

## Proposed

1. Find the part (search / Recent: 2 taps).
2. **⋯ › Mark obsolete** applies at once, with a toast **Marked obsolete · Undo**.
3. **⋯ › Void…** (admins) lists everything that depends on it: BOMs, mixes, procedures and stock
   on hand ("12 ea in Shelf B"), each a link. Typed IPN and reason stay (it's final).
4. Editors who aren't admins see **⋯ › Void…** too; it opens a short note "Only admins can void.
   Ask Ana or Ben, or mark it obsolete."
5. On the Parts list, select several (checkboxes on desktop) → **Mark obsolete**.

**Taps:** obsolete 4 (search, result, ⋯, Mark obsolete) · void 7 (unchanged)

**Veteran shortcuts:** Undo toast instead of a dialog; bulk obsolete from the list.

## Edge cases

- **Viewer:** no retire actions; tags show the state.
- **Used in BOMs:** parents show "Obsolete" or "Void" flags; draft parents list it under "needs a
  look" (works today).
- **Obsolete parts in search:** hidden from global search and pickers (as PART-19 says); the Parts
  list's **Obsolete** filter shows them.
- **Offline:** needs a connection.

## Changes needed

- [ ] Replace the obsolete confirmation with an Undo toast (`web/src/routes/Part.svelte`,
  `web/src/lib/ui/feedback.svelte.ts`).
- [ ] Void dialog: list stock, procedures and mixes (PART-20).
- [ ] Explain the admin-only void to editors.
- [ ] Bulk obsolete from `web/src/routes/Parts.svelte`.
