# Add photos of a part

**Who:** anyone with edit rights; often a team member in the shop · **How often:** weekly ·
**Device:** phone (camera), sometimes desktop with files · **Requirements:** PART-04, PART-15,
IMG-01, IMG-05

## Starting point

The part is on the bench and the person has a phone. Or a render or datasheet picture is on the
desktop.

## Today

Start: a team member's `/`.

1. Find the part: top-bar magnifier → type → tap it (2 taps), or **Search › Scan** a label (2 taps
   plus the scan).
2. On the part (`Part.svelte`), tap **Edit**. Before that, a part with no photos shows no Photos
   section at all.
3. **Photos** section (`PartPhotos.svelte`), below stock: **Add photos** opens the file picker; on
   a phone that offers the camera. Up to 20, compressed on the device.
4. Thumbnails get **‹ ›** to reorder and **×** to remove. Tap one to view it full size.
5. **Done editing**.

Designed parts: photos belong to the revision. On a locked revision **Add photos** never appears;
you need a new revision first.

**Taps:** 5 (search, result, Edit, Add photos, Done) plus the camera · **Screens:** 2 + camera

## Problems

- **New user:** with no photos, there's no hint that photos are possible until Edit is on.
- **New user:** on a designed part with a locked revision, Photos simply has no button and no
  explanation. Starting a new revision just to add a shop photo of the real board is heavy.
- **Veteran:** Edit → scroll past stock → Add photos, every time. In the shop the Photos section is
  below the fold on a phone.
- **Offline:** inventory edits need a connection, so a photo taken in a basement with no signal is
  lost unless retaken. (Run photos queue offline; part photos don't.)

## Proposed

1. Scan the label (Home's **Scan** button on a phone, 1 tap + scan) or search (2 taps).
2. Editors see **Add photo** in the Photos section even outside edit mode. Tapping it turns on edit
   mode and opens the camera.
3. Locked designed revision: the section says "Rev A is locked, so its photos are fixed. **Start
   Rev B** to change them." Worth deciding with Cooper whether shop photos of built units belong on
   stock items instead (they show the real thing, not the design).
4. Photos taken offline wait on the device with the "unsynced" badge, like run photos, and upload
   when back online.

**Taps:** 3 (new user: search, result, Add photo) · 2 (veteran: scan, Add photo)

**Veteran shortcuts:** scan; the camera opens straight from **Add photo**; several files at once on
desktop (already works).

## Edge cases

- **Viewer:** sees photos, no button. No photos → no section (as today).
- **Empty:** "No photos yet." with **Add photo** for editors.
- **Storage full:** the app banner already explains; **Add photo** should say the same inline.
- **Phone vs desktop:** phone opens the camera; desktop opens files.

## Changes needed

- [ ] Show **Add photo** to editors without edit mode; it switches edit mode on
  (`web/src/lib/inventory/PartPhotos.svelte`, `web/src/routes/Part.svelte`).
- [ ] Locked-revision explanation with **Start Rev B** (`PartPhotos.svelte`).
- [ ] Queue part photos offline through the outbox (`web/src/lib/offline/outbox.svelte.ts`).
- [ ] Decide: shop photos on the part revision or on the stock item.
