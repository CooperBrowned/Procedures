# Lock a revision so the team can run it

**Who:** lead / solo · **How often:** weekly · **Device:** desktop, mostly ·
**Requirements:** REV-04, REV-05, REV-06, REV-07, MAKE-03, UI-06, EDIT-16

## Starting point

The draft is finished and has been checked (ideally with **Preview run**). The lead wants it
frozen so runs can start.

## Today

Open the draft: 2 taps solo, 4 team member (procedure page → **Edit draft Rev A**). Then on the
draft page (`Revision.svelte`):

1. Tap **Lock Rev A** (primary, top right).
2. Confirmation dialog (`FeedbackHost.svelte`): "Lock Rev A?", **THIS CANNOT BE UNDONE** in large
   type, "Rev A will be frozen forever…". Tick **I understand Rev A can never be edited again**.
3. Tap **Lock Rev A** (enabled only after the tick). Toast "Rev A is locked"; the page reloads as
   the locked view: **Start run**, "Fingerprint …", and the banner "Locked revisions can't change.
   Edits go into a new revision."

The lock button is disabled with "Reconnect to lock" when offline, and "Reactivate this draft to
lock it" when the draft is inactive. A procedure that makes or uses parts is refused by the server
with "Can't lock yet: …" (MAKE-03); the Make panel lists the problems first.

**Taps:** 5 solo · 7 team member · **Screens:** 3 + dialog

## Problems

- **New user:** fine. The dialog is explicit and the result explains what happens next.
- **Veteran:** the dialog is required every time by REV-04; that's intended and stays.
- **Nothing tells the team** a new revision is ready. Open runs of the old revision continue (as
  they should), but people starting new runs have to notice the new letter.
- An empty draft (no steps) can be locked. Nothing warns.

## Proposed

1. In the draft (Home **Recent**, 1 tap; or Procedures tab → procedure → **Edit draft Rev A**, 3).
2. Tap **Lock Rev A**. Same dialog, same tick, same **Lock Rev A** (REV-04 unchanged). If the draft
   has no steps, or a step with no title, the dialog lists that above the warning.
3. After locking, the page offers **Start run** as its main action, as today.

**Taps:** 6 (new user) · 4 (veteran, from Recent)

**Veteran shortcuts:** Recent drafts. No shortcut around the confirmation, by design.

## Edge cases

- **Viewer:** no lock button.
- **Someone else locks it** while you edit: the editor switches to the locked view (as today, via
  the draft socket).
- **Offline:** button disabled with "Reconnect to lock" (as today).
- **Phone:** the button sits in the header; same dialog.

## Changes needed

- [ ] Warn in the lock dialog about empty drafts and untitled steps (`Revision.svelte` `lock()`).
- [ ] Recent drafts on Home (shared with [edit-draft-procedure](edit-draft-procedure.md)).
