# Set up a procedure that builds a part (the "build order")

**Who:** lead / author · **How often:** rarely (once per product, again per new part revision) ·
**Device:** desktop · **Requirements:** MAKE-01, MAKE-02, MAKE-03, MAKE-04, MAKE-05, MAKE-11,
BOM-01, WS-10

## Starting point

The part exists as a designed part with a BOM (say "Battery pack", BOM: 4 × 18650 cell). The lead
wants the procedure "Build a battery pack" to turn stock into packs when a run finishes.

## How the link works today

- The link lives on the **procedure revision**, not on the part. A draft's editor has a closed card
  at the top called **Parts** (`lib/editor/MakePanel.svelte`, inside `Editor.svelte`). Its summary
  reads "This procedure doesn't make or use stock." or "Makes Battery pack · uses 1 part".
- Inside: **Makes** (**Add something it makes**: designed parts only; the latest locked revision is
  pinned; quantity per run), **Also uses** (**Add a material**, for things in no BOM), **Installs**
  and **Removes** (serial-numbered parts), and **Build time per run (hours)**.
- What gets used is worked out, not typed: the outputs' BOMs × quantity, mixes expanded, plus
  materials. It shows as **Each run uses**: Part, Qty, In stock, Short.
- Steps can point at an input: a **Part used** check with **Stock picked for**, or a **Number**
  check with **Sets how much was used of** (`VerificationRow.svelte`).
- Locking is refused until every part revision it names is locked ("Can't lock yet: …"); the card
  shows "N to fix before locking". On lock, the server records the links.
- The part's page then lists it under **Procedures**: "Build a battery pack Rev A makes it" (or
  uses / installs / removes it). Only locked procedure revisions are listed.

## Today

1. Home (`/`): **Workspaces** → workspace → procedure (3 taps). New procedure instead: workspace
   page **New procedure** → title → **Create** opens Rev A's editor.
2. Procedure page: **Edit draft Rev B** (if there's no draft: **⋯** → **New revision**, +1).
3. Tap **Parts** to open it.
4. **Makes**: type in **Add something it makes**, tap the part. Change the quantity if not 1.
5. **Also uses**: type, tap, per material (2 each).
6. On a step: **Add a verification** → **Part used**, type its label, **Stock picked for** → the
   part (4 taps).
7. **Lock Rev B** → tick "I understand Rev B can never be edited again" → **Lock Rev B**.

**Taps:** 10 (one output, no materials) · +2 per material · +4 per part check · **Screens:** 4

## Problems

- **New user:** the card is called just **Parts**, starts closed, and sits above the steps. A lead
  thinking "this procedure builds that part" won't guess it's there.
- **New user:** starting from the part (the natural place) gives nothing: no "how is this built?"
  and no button to set it up.
- **Everyone:** after locking, the procedure page and the locked revision page never say what the
  procedure makes. It shows on the part page, near the bottom, and in runs.
- **MAKE-03 gap:** nothing on the procedure says "Makes a superseded revision". Only the part page
  shows a one-time banner after locking a new part revision.
- **Veteran:** fine once known: pick by name or part number, quantities save on change.

## Proposed

Using the model in [navigation.md](../navigation.md).

**From the part** (the main path)

1. **Parts** tab → the part.
2. A **Made by** section, next to the BOM: either the procedures that make it, or "No procedure
   builds this yet" with **New build procedure**.
3. **New build procedure** → title (prefilled "Build Battery pack") → **Create**. The editor opens
   with **Makes** already set to this part and the card open.
4. Add materials and part checks as today, then **Lock Rev A**.

**From the procedure**

The card is renamed **Makes & uses**. Closed when empty ("Doesn't make or use parts · Set up"),
open when it has lines. Locked revisions show it read-only, with "Makes a superseded revision"
when that's true.

**Taps:** 7 from the part (Parts, part, New build procedure, Create, lock ×3) · 9 from the
procedure side

**Veteran shortcuts:** search for the part; **Copy to a new part** keeps working for similar
products.

## Edge cases

- **Viewer:** sees **Made by** and the read-only card; no **New build procedure**.
- **Part not locked:** **New build procedure** still works; the card says "Lock Battery pack Rev A
  before locking this procedure."
- **Other workspace:** parts and procedures must share a workspace (WS-10); the picker only offers
  this workspace's parts.
- **Offline:** drafts are online-only (EDIT-16); the card reads as on the locked view.

## Changes needed

- [ ] **Made by** section with **New build procedure** on the part page (`Part.svelte`), moved up
      next to `BomSection`.
- [ ] Create a procedure with a prefilled **Makes** line (`library.createProcedure` + `setMake`).
- [ ] Rename the card and open it when non-empty (`MakePanel.svelte`).
- [ ] Read-only **Makes & uses** on locked revisions, with the superseded flag (`Revision.svelte`,
      `RevisionView.svelte`; MAKE-03).
