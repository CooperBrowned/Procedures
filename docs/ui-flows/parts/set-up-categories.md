# Set up part categories and numbering

**Who:** admin · **How often:** once per workspace, then rarely · **Device:** desktop ·
**Requirements:** IPN-01, IPN-04..07, IPN-10..12, PART-06

## Starting point

A new team workspace with no categories. The admin wants parts to be filed sensibly before
anyone creates the first one. Nothing in hand except an idea of how the parts split up.

## Today

Start: a team member's `/` (`Home.svelte`, titled **Personal**). With no personal workspace it
shows an error where the procedures would be, so the way in is the tabs.

1. Tap **Workspaces** (top tabs, `App.svelte`), then the workspace (`Workspaces.svelte`).
2. Tap **Parts** in the small line under the workspace name (`Workspace.svelte`), or
   **⋯ (More actions) › Parts**.
3. The empty list says "No parts yet. Set up categories first: every part is filed in a
   category." There is no button. **New part** opens a dialog that says the same and offers
   only **Close** (`NewPartDialog.svelte`).
4. Tap **⋯ › Categories & part numbers** (`Categories.svelte`).
5. Optional: **Code length per level** (hint "1, 2").
6. **Add top-level category** → a dialog with **Code** and **Name** → **Add** (saved at once). On a
   row, **⋯ › Add sub-category…** → Code, Name → **Add**. **⋯ › Parameters…** → **Add parameter**
   (name, unit) → **Save parameters** to make new parts ask for them.
7. The tree is one line per category, closed under a chevron, with the parts filed at or below it.
   **⋯ › Edit code and name…** (dialog **Edit category**) is always there: codes and names change
   at any time. Editing the code of a category with parts says its parts show the code beside their
   numbers and to reprint labels. A category with parts can't be removed or gain sub-categories.
   Part numbers don't hold codes, so no 🔒 and no "next numbers" in the tree.
8. Scroll past the tree and the diagram to **Part number format**: **Designed letter**, **Catalogue
   letter**, **Number digits**, **Save format**. These freeze once the first part exists.

**Taps:** 5 to reach the page; 12 for a one-branch tree (two levels); +4 to change the format ·
**Screens:** 4

## Problems

- **New user:** both places that say "set up categories first" are dead ends: no button, no link.
  The page itself is two menus deep inside Parts, which is itself a small text link.
- **New user:** the number format must be decided before the first part, but it sits at the bottom
  below the diagram, and nothing says it will freeze until it already has. (Code lengths can
  change later.)
- **New user:** a blank tree with one hint ("e.g. L for Launch vehicle"). No example to copy.
- **Non-admins** see "Only workspace admins can change categories." but not who the admins are.
- **Veteran:** edits are a working copy saved with one button; leaving the page drops them without a
  warning. The "N parts" tag on a category is not a link to those parts (IPN-11 says the tree is the
  browse structure).

## Proposed

1. Home's **Get started** list shows **Set up part categories** to admins (1 tap). Otherwise
   **More › Categories & part numbers** (2 taps). The Parts empty state and the New part dialog get
   a **Set up categories** button for admins; others see "Ask an admin: Ana, Ben."
2. While the workspace has no parts, the page runs top to bottom as three steps: **1. Number
   format** (letters and digits, with a live example number and "Fixed once the
   first part exists"), **2. Categories**, **3. How to read our part numbers**. Once a part exists,
   the format shrinks to one read-only line and the tree comes first.
3. The empty tree offers **Start from an example** next to **Add top-level category**: a small tree
   to rename or delete.
4. Saving stays explicit (the server checks the whole tree at once, IPN-06). Leaving with unsaved
   changes asks first. Each category's "N parts" links to the Parts list filtered to it.

**Taps:** 8 (new user, from Get started) · 2 + edits (veteran)

**Veteran shortcuts:** Enter in a Name field adds a sibling row; Tab goes Code → Name; Ctrl+S saves.

## Edge cases

- **Viewer / editor:** read-only tree with the codes, parameter templates and the diagram.
- **Empty:** the three-step layout above; the tree step shows the example button.
- **Offline:** inventory needs a connection; the page says so and Save is disabled.
- **Phone:** readable, but authoring is desktop. Code fields are narrow; that's fine.

## Changes needed

- [ ] Add a **Set up categories** button (admins) or admin names (others) to the empty state in
  `web/src/routes/Parts.svelte` and to `web/src/lib/inventory/NewPartDialog.svelte`.
- [ ] Reorder `web/src/routes/Categories.svelte` for workspaces with no parts; warn that the format
  freezes.
- [ ] Unsaved-changes guard in `Categories.svelte`.
- [ ] Link each category's "N parts" tag to `/w/:id/parts?category=…`.
- [ ] Optional: **Start from an example** tree.
- [ ] **Get started** item on workspace Home (navigation.md §4).
