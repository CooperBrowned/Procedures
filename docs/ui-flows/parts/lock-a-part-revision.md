# Lock a part revision, and start the next one

**Who:** lead / author · **How often:** monthly per part · **Device:** desktop ·
**Requirements:** PART-13..18, IPN-08, REV-04, UI-06, MAKE-03

## Starting point

A designed part's draft (say Rev A) is ready: the design is released, and builds should use exactly
this. Later, a change is needed and Rev B has to start.

## Today

Start: a team member's `/`. Find the part: top-bar search → tap (2 taps).

**Lock**

1. On the part (`Part.svelte`), the header shows **Lock Rev A** whenever you're viewing the draft,
   in or out of edit mode.
2. Confirmation **Lock Rev A?**: "Rev A (…) becomes final: its description, BOM, form and
   parameters can never change again. Every part in its BOM must already be released…" →
   **Lock Rev A**.
3. If something blocks it (a BOM line on a draft child, no unit form…), the server refuses and the
   reason shows as a toast that disappears.
4. Done: the revision bar says **Locked**. If a procedure still makes an older revision, a banner
   lists it: "Start a new revision of it to make Rev B" with **Dismiss**.

**Start the next revision**

5. **⋯ › Start a new revision** (only when no draft exists). No confirmation. Rev B appears as a
   copy of Rev A, edit mode turns on.
6. If the year stamp changed since Rev A, dialog **New revision** asks for a category in this
   year's tree → **Start revision**.
7. An abandoned draft: **Mark inactive** in the revision bar.

**Taps:** lock 4 (search, result, Lock, confirm) · next revision 4 (search, result, ⋯, Start a new
revision) · **Screens:** 2 + dialog

## Problems

- **New user:** the reason a lock fails is a toast. It's gone before a long list of blocking BOM
  lines can be read, and nothing on the page marks those lines.
- **New user:** **Start a new revision** is hidden in ⋯; the locked-revision note in edit mode tells
  you to do it without offering it.
- **Requirement gap:** PART-14 asks for a confirmation when starting a revision ("creates a draft,
  changes nothing current"). There is none.
- **Requirement gap:** PART-15 / REV-04 ask for "THIS CANNOT BE UNDONE" in the lock dialog; the text
  says "can never change again" but not those words.
- **Veteran:** **Lock Rev A** sits next to **Edit** on every visit to a draft, a big target for a
  rare, final action.

## Proposed

1. Find the part (search, Recent: 2 taps).
2. The revision bar holds the revision actions: **Draft** tag, **Lock Rev A…**, **Mark inactive**.
   On a locked latest revision: **Start Rev B…**.
3. **Lock Rev A…** opens a dialog with a readiness list first: ✓ name, ✓ category, ✓ unit form,
   ✗ "2 BOM lines use draft revisions: Fin can (Rev B draft), Motor mount (Rev A draft)", each a
   link. The confirm button is disabled until everything is ✓, and says **Lock Rev A. This cannot
   be undone.**
4. **Start Rev B…** confirms once (PART-14 text) and opens Rev B in edit mode. The year-change
   category step joins the same dialog when needed.
5. After locking, the "procedures still make an older revision" banner stays as today.

**Taps:** lock 4 (search, result, Lock, confirm) · next revision 4 (search, result, Start Rev B,
confirm). Same count, but every step is visible and failures are explained up front.

**Veteran shortcuts:** search / Recent; the readiness list saves a failed round-trip.

## Edge cases

- **Viewer:** sees revision tags and letters, no lock or start buttons.
- **Catalogue part:** no revisions; nothing here applies.
- **Mix:** locks like any designed part.
- **Offline:** needs a connection; buttons disabled.
- **Phone:** works; the readiness list is a short vertical list.

## Changes needed

- [ ] Move revision actions into the revision bar (`web/src/routes/Part.svelte`).
- [ ] Readiness check in the lock dialog (needs a dry-run lock or the BOM flags from
  `web/src/lib/inventory/BomSection.svelte`; maybe a `?check=1` on the lock endpoint).
- [ ] Confirmation for starting a revision (PART-14) and REV-04 wording for locking (PART-15).
- [ ] **Start Rev B** button in the locked-revision edit note.
