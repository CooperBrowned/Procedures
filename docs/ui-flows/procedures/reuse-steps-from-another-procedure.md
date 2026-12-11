# Reuse steps from another procedure

**Who:** lead / solo · **How often:** weekly while writing · **Device:** desktop ·
**Requirements:** EDIT-18, EDIT-19, EDIT-20

## Starting point

The lead is writing "Arm the flight computer" and the first five steps ("Check e-match continuity",
etc.) already exist in "Arm the payload". They want a copy, not a retype.

## Today

Open the draft: 2 taps solo, 4 team member. Two ways:

**Import steps** (`Editor.svelte`):

1. Page **⋯ → Import steps from another procedure** (adds at the end), or a step's **⋯ → Import steps
   below…** (adds after it).
2. Dialog "Import steps": type in **Search procedures**, tap the procedure. Its latest locked
   revision loads (switch with **Revision**).
3. Tick steps or substeps, then **Import 5 steps**. Copied substeps become steps (EDIT-20). Images
   and verifications come along.

**Copy and paste** (also across tabs):

1. In the source: a locked revision's **⋯ → Copy all steps**, or in a draft select steps (Ctrl/⌘-click,
   Shift-click, or row **⋯ → Select**) and **Copy** / <kbd>Ctrl</kbd>+C.
2. In the target draft: **⋯ → Paste steps**, the docked **Paste steps** (phone), a row's **Paste
   below**, or <kbd>Ctrl</kbd>+V. If the browser blocks clipboard reading (common on phones), a
   "Paste steps" box asks you to paste into it.

**Taps:** import 2–4 (to draft) + 5 · copy/paste ~6–8 across two pages · **Screens:** 2–3 + dialog

## Problems

- **New user:** "Import steps" is in **⋯**; an empty draft doesn't mention it. "Import procedure"
  (a file) and "Import steps" (from the app) sound alike.
- **Veteran:** copy/paste with the keyboard is fast. The import search starts empty and doesn't
  show recent procedures.
- **Phone:** the paste fallback box is clumsy but works.

## Proposed

1. In the draft. An empty draft's empty state says: "No steps yet. **+ Add step**, or **Copy steps
   from another procedure**."
2. The import dialog opens with **Recent procedures** listed before you type, shows workspace and
   folder on each result, and keeps **Revision** and the tick list as today.
3. Rename the menu item **Copy steps from another procedure…** so it doesn't sound like file import.

**Taps:** 5 from the draft (new user) · 3 (veteran, recent procedure; or keyboard copy/paste)

**Veteran shortcuts:** <kbd>Ctrl</kbd>+C / V across tabs (as today); recent procedures in the picker.

## Edge cases

- **Viewer** of the source: can copy (viewing is enough, EDIT-18); can't paste into a draft they
  can't edit.
- **Source in another workspace:** allowed; parts referenced by "Part used" verifications may not
  exist here; say so on import (WS-10).
- **Offline:** drafts are online-only; nothing to paste into.

## Changes needed

- [ ] Empty-draft state with **Copy steps from another procedure** (`Editor.svelte`).
- [ ] Recent procedures and workspace/folder labels in the import picker (`Editor.svelte`).
- [ ] Rename the menu items (`Revision.svelte`, `Editor.svelte`).
- [ ] Warn when imported steps reference parts from another workspace.
