# Try a draft out as a run before locking it

**Who:** lead / solo · **How often:** each time a draft is nearly done · **Device:** either (a phone
shows what the shop will see) · **Requirements:** EDIT-21, REV-04, UI-02, UI-03

## Starting point

The draft looks right in the editor. Before locking it forever, the lead wants to tap through it
the way a team member will: verifications, ranges, required photos.

## Today

Open the draft: 2 taps solo, 4 team member (procedure page → **Edit draft Rev B**). On the draft
page (`Revision.svelte`):

1. Tap **Preview run** (header, next to **Lock Rev B**; tooltip "See and try this draft exactly as a
   run of it will look. Nothing is saved.").
2. The run screen (`Run.svelte` in preview mode) with "Preview of Rev B: how a run of it will look
   and behave. Nothing you do here is saved." Complete steps, enter numbers, see "Out of range".
   **⋯ → Start the preview over** resets it.
3. **Back to editing** (or the browser's Back, since `?preview=1` is in the address). The editor and
   its undo history are as you left them.

Each step card also has a **Write / Preview** toggle for one step at a time (`NodeCard.svelte`).
For a locked revision the same preview is under **⋯ → Preview as a run**.

**Taps:** 3 solo · 5 team member · **Screens:** 2

## Problems

- **New user:** works well; **Preview run** is visible and explained.
- **Locked revision:** the preview's button still says **Back to editing**, though there's nothing
  to edit.
- **Phone:** the workspace tabs stay on screen in preview (only `/r/` pages hide them), so the
  preview isn't quite what a run looks like.
- Reloading on a preview address drops back to the editor (by design; there's no saved snapshot).

## Proposed

1. In the draft (Home **Recent**, 1 tap; or Procedures tab → procedure → **Edit draft Rev B**, 3).
2. **Preview run**, as today. Hide the tab bar during the preview, as on a real run.
3. **Back to editing** for drafts; **Back to Rev B** for locked revisions.
4. On a desktop, offer **Open on my phone**: a QR code of the preview address, since the shop
   uses phones.

**Taps:** 4 (new user) · 2 (veteran, from Recent)

**Veteran shortcuts:** browser Back to leave; the per-step **Preview** toggle.

## Edge cases

- **Viewer:** can preview (nothing is saved); no lock button.
- **Empty draft:** "No steps yet" in the preview, with **Back to editing**.
- **Offline:** previews the copy saved on the device.
- **Make procedures:** the preview shows the parts it would use, but nothing moves in stock.

## Changes needed

- [ ] Hide workspace tabs during a preview (navigation shell; `App.svelte` today checks only
      `/r/`).
- [ ] "Back to Rev B" label for locked previews (`Run.svelte` preview header).
- [ ] Optional: QR "Open on my phone" on the draft page.
