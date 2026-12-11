# Add a picture to a step

**Who:** lead / solo · **How often:** weekly while writing · **Device:** either (photo from a phone,
screenshot on desktop) · **Requirements:** EDIT-02, EDIT-07, IMG-01–06, IMG-10, EDIT-16

## Starting point

A draft is open, or about to be. The lead has a photo of the connector on their phone, or a CAD
screenshot on the clipboard.

## Today

Open the draft first: 2 taps solo, 4 team member (see
[edit-draft-procedure](edit-draft-procedure.md)). Then, in the editor (`NodeCard.svelte`):

1. Pick the step: tap its row in the step list (desktop), or expand its card with ▸ (phone).
2. Tap **+ Image** (under the instructions). The system file picker opens; on a phone it offers the
   camera or the photo library. Several files can be picked.
3. Pick the file(s). The button shows **Uploading…**; each image is compressed on the device
   (IMG-01), uploaded, shown as a thumbnail, and a Markdown line `![name](…)` is appended to the
   instructions, where the run page renders it and opens it full screen.

Remove with the ✕ on a thumbnail (undoable). To move a picture within the text, cut and paste its
Markdown line.

**Taps:** 5 solo · 7 team member (plus the OS picker) · **Screens:** 3 + picker

## Fixed (2026-12-11)

Paste (in the text at the cursor, anywhere in the step, or with nothing focused), drop onto a step,
several files from the picker, and **Keep full resolution** all work; see summary.md. The problems
below are as found before the fix.

## Problems

- **Paste doesn't work.** EDIT-07 says images are insertable "by upload or paste"; pasting an image
  into the instructions does nothing (`YTextField.svelte` has no paste handler). Drag-and-drop
  from the desktop doesn't work either. Screenshots are the most common desktop case.
- **No "Keep full-resolution"** for instructional images: `uploadImage(procedureId, file, false)` is
  hard-coded in `NodeCard.svelte`, against IMG-02 ("per image").
- **New user:** the image always lands at the end of the instructions. A picture that belongs
  after line 2 needs Markdown editing; the alt text is the file name ("IMG_4412").
- **Veteran:** a picker round-trip for every screenshot.
- **Offline:** drafts are online-only, so no images either; the button is hidden in read-only mode
  rather than explained.

## Proposed

1. In the draft (Home **Recent** → draft, 1 tap; or Procedures tab → procedure → **Edit draft**, 3),
   pick the step.
2. Either tap **+ Image** (as today), or **paste** (<kbd>Ctrl</kbd>+V) or **drop** an image into the
   instructions box. It goes in **at the cursor**, not at the end.
3. A small caption field under each thumbnail sets the alt text, prefilled from the file name, and a
   **Keep full resolution** tick (off by default, IMG-02).

**Taps:** 6 (new user, via the Procedures tab) · 2 + paste (veteran, from Recent)

**Veteran shortcuts:** paste and drop; on phone, the picker opens straight to the camera roll.

## Edge cases

- **Viewer:** sees the pictures, no **+ Image** or ✕.
- **Storage nearly full** (IMG-08): the banner already warns at 90%; at 98% **+ Image** says why
  it's disabled.
- **Too big or wrong type** (IMG-03): a clear toast, nothing half-added.
- **Offline:** the step shows "Reconnect to add pictures" instead of hiding the button.
- **Phone:** **+ Image** is the main path; paste rarely applies.

## Changes needed

- [ ] Paste and drop images into the instructions, inserted at the cursor (`YTextField.svelte`,
      `NodeCard.svelte` `addImages`).
- [ ] Alt-text caption and **Keep full resolution** per image (`NodeCard.svelte`,
      `images/upload.ts`).
- [ ] Explain, don't hide, the image button when offline or storage is full.
