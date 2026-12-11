# See where a part is used

**Who:** lead / author; team members checking before using the last one · **How often:** weekly ·
**Device:** either · **Requirements:** TRC-01, PART-17, PART-19..20, BOM-02, MAKE-03

## Starting point

A part is going obsolete, a supplier changed it, or someone wants to know what breaks if it runs
out. They want every BOM, mix and procedure that uses it.

## Today

Start: a team member's `/`. Find the part: top-bar search → tap (2 taps) or scan its label.

1. On the part (`Part.svelte`), scroll down past details, parameters, stock, photos and the BOM:
   - **Procedures**: each procedure revision that makes, uses, installs or removes it ("Rev B makes
     it").
   - **Used in**: each part whose BOM has it, with the revisions ("Rev A, B").
2. Tap any row to go there.

Both sections exist only when there's something in them. Where-used is one level up; there's no
"all the way to the top" view.

**Taps:** 2 + scroll · **Screens:** 2

## Problems

- **New user:** when nothing uses the part, there's no section, so "not used anywhere" and "the app
  doesn't show this" look the same.
- **New user:** the sections are at the bottom of a long page; on a phone that's many screens down.
- **Veteran:** one level only. To see which top-level assemblies need a resistor, you click up the
  chain one parent at a time.
- **Veteran:** no export of the where-used list.
- The void dialog lists BOM users only, though PART-20 asks for stock, procedures and mixes too.

## Proposed

1. Find the part (search / scan / Recent: 1–2 taps).
2. A short line under the part's header: "Used in 3 BOMs and 2 procedures" (or "Not used in any BOM
   or procedure"), linking to the **Used in** section.
3. **Used in** always shows, with the empty text when empty. Rows show the parent's IPN, name,
   which of its revisions, and whether that revision is locked, superseded or draft.
4. A **Show the whole tree** toggle expands each parent to its own parents, up to the top.
5. **⋯ › Export where-used (CSV)** for veterans doing a change review.

**Taps:** 3 (search, result, the "Used in" line) · 2 for a veteran by scan

**Veteran shortcuts:** scan; the header line jumps straight there; CSV export.

## Edge cases

- **Viewer:** sees the same lists.
- **Void or obsolete parent:** shown with its tag, so a dead assembly doesn't cause alarm.
- **Mix:** a mix that uses the part appears as a parent, labelled **Mix** (TRC-01 includes mixes).
- **Offline:** needs a connection; say so.
- **Phone:** the header line matters most here; avoids scrolling.

## Changes needed

- [ ] Header summary line and always-visible **Used in** with an empty state
  (`web/src/routes/Part.svelte`).
- [ ] Recursive where-used (worker endpoint `whereUsed` is one level today; add `?depth=all`).
- [ ] Where-used CSV.
- [ ] Void dialog lists stock and procedures too (`Part.svelte`, PART-20).
