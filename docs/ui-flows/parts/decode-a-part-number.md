# Read a part number (the decoder diagram)

**Who:** everyone, team members most; admins print it for the wall · **How often:** often in the
first weeks, then rarely · **Device:** phone (looking at a label) or desktop · **Requirements:**
IPN-01, IPN-03, IPN-07, IPN-12

## Starting point

Someone sees `S_00012_B · 27LAV` on a label, a BOM or a drawing and wants to know what it means: made
or bought, which revision, which year and category.

## Today

Start: a team member's `/`.

1. **Workspaces** → the workspace → **Parts** (small link). 3 taps.
2. **⋯ › Categories & part numbers** (`Categories.svelte`). The header says "Part numbers look like
   S_00001_A · 27LAV: kind, number, revision, then category year and codes."
3. Scroll past the tree to **How to read our part numbers**: an SVG with an example number, each
   segment labelled, and a code table per level (`IpnDecoder.svelte`). **Download SVG** saves it.
4. Older years: the **Year** dropdown shows that year's tree and diagram (read-only).

On a part page, the category path is in the breadcrumbs and the number shows under the name, but the
number itself isn't explained there.

**Taps:** 5 + scroll · 6 to download · **Screens:** 4

## Problems

- **New user:** the diagram is on an admin-looking page, two menus deep. A team member wouldn't
  guess "Categories & part numbers" holds the explanation.
- **New user:** the diagram explains an example, not the number in hand; you decode yours by hand
  with the table.
- **Phone:** the SVG is wide (a column per level); on a phone it shrinks to tiny text.
- **Veteran:** fine once learned; they rarely need it.

## Proposed

1. Anywhere a number is shown big (part page header, scan result), tap it → a small panel decodes
   **that** number: "S = designed · 00012 · Rev B (locked, latest) · filed in 2027, L = Launch
   vehicle › AV = Avionics". It also lists the part's other numbers (IPN-03) and **How our numbers work**.
2. **How our numbers work** opens the diagram. It also lives at **More › Categories & part
   numbers**, which every member sees (read-only for non-admins).
3. On phones the diagram stacks: the example on top, each level's table below.
4. **Download SVG** stays for printing.

**Taps:** 1 from a part page (tap the number) · 2 to the full diagram (More, Categories)

**Veteran shortcuts:** none needed; scanning a label and tapping the number does it.

## Edge cases

- **Viewer:** same as everyone.
- **Empty:** no categories yet → the diagram shows "No categories yet" (as today) and, for admins,
  **Set up categories**.
- **Old year:** the panel decodes a category written with an old year (`26LAV`) with that year's tree (IPN-07),
  so it still reads correctly.
- **Offline:** the panel can decode from a cached tree; the full diagram needs it loaded once.

## Changes needed

- [ ] Tap-to-decode panel on the IPN in `web/src/routes/Part.svelte` (decoding logic exists in
  `procedures-core`, IPN-13; expose it to the client or decode from the tree in
  `web/src/lib/inventory/api.ts`).
- [ ] Phone layout for `web/src/lib/inventory/IpnDecoder.svelte`.
- [ ] Keep **Categories & part numbers** visible to all members under More (navigation.md §3 hides
  items people "can't use"; they can read this one).
