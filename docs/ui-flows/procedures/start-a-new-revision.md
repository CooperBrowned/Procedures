# Change a procedure that's already locked

**Who:** lead / solo · **How often:** weekly · **Device:** desktop, mostly ·
**Requirements:** REV-01, REV-02, REV-03, REV-07, REV-08, EDIT-22

## Starting point

Rev A is locked and in use. Someone found a mistake in step 4. The lead wants to fix it, which
means a new revision (Rev B) that starts as a copy of Rev A.

## Today

**Solo, from `/`:** tap the procedure (`Home.svelte`). **Team member:** **Workspaces** → **Rockets**
→ the procedure (+1 per folder). Then either:

- **Procedure page** (`Procedure.svelte`): **⋯ → New revision**. Only shown when there's no draft and
  the latest revision is locked. The header's buttons are **Start run** and **⋯**; there is no
  **Edit** button.
- **Or** tap **Rev A** in **Revisions**, then **Start a new revision** in the banner "Locked revisions
  can't change. Edits go into a new revision." (`Revision.svelte`). Also in that page's **⋯**.

Either way the new draft opens at `/p/:id/rev/B` with Rev A's content. No confirmation.

Each step in the draft has **Comments from past runs (N)** under it when runs left comments on
that step: who, **Rev A Run 3** (a link to the run), when, the text and photos. It's collapsed until
opened and missing when there are none, so the fix for step 4 can start from what people wrote
about step 4 (EDIT-22).

**Taps:** 3 solo · 5 team member · **Screens:** 2–3

## Problems

- **New user:** the procedure page has no visible way to change the procedure. "Edit" is the word
  they look for; it's in **⋯** under the name "New revision", which assumes they know the model.
  The banner that explains it is one page deeper, on the revision.
- **Veteran:** fine once learned (3 taps), but always via **⋯**.
- **Stray drafts:** drafts can't be deleted (REV-08). A misclick leaves a Rev B draft; it can only
  be marked inactive, and then the next draft is Rev C (REV-03 gap).
- **Phone:** works.

## Proposed

1. **Procedures** tab → the procedure.
2. The header shows **Start run** (main action) and a visible secondary button: **Edit draft Rev B**
   when a draft exists, otherwise **New revision**. Its tooltip and the line under it say "Rev A
   is locked. Changes go into Rev B, a copy of Rev A."
3. Tap **New revision**. The Rev B draft opens with a one-line banner, "Rev B started from Rev A.
   Rev A stays runnable until you lock this one." No confirmation: a draft is cheap and nothing
   runs from it.

**Taps:** 3 (new user) · 2 (veteran: search or Recent → procedure → **New revision**)

**Veteran shortcuts:** search (<kbd>/</kbd>), Recent; the locked revision's banner button stays.

## Edge cases

- **Viewer:** no button; the page says who can change it.
- **A draft already exists:** the button reads **Edit draft Rev B** (REV-01: one draft at a time).
- **Latest revision is an inactive draft:** **New revision** is allowed and takes the next letter;
  history explains the gap (REV-03).
- **Offline:** creating a draft needs a connection; disable with a reason.
- **Phone:** the secondary button may fold into **⋯** on narrow screens, but keep it first.

## Changes needed

- [ ] Visible **New revision** / **Edit draft Rev B** button on the procedure page
      (`Procedure.svelte` header actions).
- [ ] "Started from Rev A" banner on a fresh draft (`Revision.svelte`).
- [ ] Offline: disable with a reason.
- [ ] navigation.md §6 allows one visible secondary button beside the main action.
