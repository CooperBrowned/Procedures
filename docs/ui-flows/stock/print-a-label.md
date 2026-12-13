# Print a label for a stock item, part or location

**Who:** team member, lead · **How often:** daily when stock comes in, in batches at setup ·
**Device:** phone or desktop, printing on a Brother label printer, Avery sheets or a Nelko P21 ·
**Requirements:** LBL-01, LBL-02, LBL-03, LBL-06

## Starting point

A bag of new stock, a fresh bin, or a part's drawer needs a QR label. The label printer is on the
bench, often driven from a desktop.

## Today

Start: a team member's `/` (Home, titled **Personal**, error where the procedures would be).

1. Get to the record:
   - **Stock item:** magnifier → search → item → **Label** (top of the page, everyone sees it). 3 taps.
   - **Part:** search → part → **⋯** → **Label…**. 4 taps.
   - **Location:** **Workspaces** → workspace → **Stock** → **Locations** → the location → **Label**.
     6 taps.
   - **What a run made:** run page after completion → **Labels for them** (one sheet for all).
2. Dialog **Label: <name>** (`lib/labels/LabelDialog.svelte`): "Making the label…", then **Label size**
   (**Nelko P21 (14 × 40 mm)**, the default, then **Brother 62 mm continuous (62 × 29 mm)**,
   **Brother 29 × 90 mm**, **Avery 5160 sheet (30 per page)**; a size picked is remembered on the
   device), a preview, and buttons **PDF** (primary), **PNG**, **SVG**, **QR only (SVG)**, **Text
   (.txt)**. Under **3D-printed text (no QR)**: **Thickness** 0.2 or 0.1 mm, **STL**, **3MF**.
3. Other sizes: tap **PDF**: a file downloads. 1 tap. Printing happens outside the app: open the file, print.
4. **Nelko P21 (14 × 40 mm)** (LBL-06): the preview is the printer's own dots, and the main button
   is **Print on P21**, with **Darkness** (1–15, remembered) and **Choose printer…**. The first
   time, the browser lists serial ports: pick the P21 ("Standard Serial over Bluetooth link" on
   Windows). After that it prints in one tap, and the status line says "Printed." Lid open, out of
   labels or still busy is said in words. Without Web Serial (iPhone, Safari, Firefox) the dialog
   says to use Chrome or Edge, or a PNG in the Nelko app.

"The QR code opens this stock item for anyone in the workspace, even after re-filing."

**Taps:** 4 for an item (+ the system print steps) · 5 part · 7 location · **Screens:** 2 + dialog

## Problems

- **New user:** after **PDF** the app does nothing visible; on a phone the file lands in Downloads and
  printing is up to them.
- ~~**Veteran:** the size resets to Brother 62 mm every time, even if you always use Avery sheets.~~
  The size picked is remembered; the default is the P21.
- **Veteran:** one label at a time, except what a run made. Five serials just added, or twelve new
  bins, mean five or twelve trips.
- No label offer at the moments you need one: after adding stock, after splitting, after adding a
  location.
- Location labels are six taps deep.

## Proposed

1. **Label** stays visible on every stock item, part and location (in **⋯** on the part page, as
   today, since parts are labelled less often).
2. The dialog remembers the last size and format on this device. Main button **Print**: opens the
   browser's print dialog with the page sized to the label. **Download PDF** next to it; the other
   formats and 3D text under **Other formats**.
3. Batch labels:
   - After **Add stock**: **Print label** for everything just added
     ([add-stock-that-arrived.md](add-stock-that-arrived.md)).
   - Stock list or location view: **Select** → tick rows → **Labels**.
   - A location: **⋯** → **Labels for everything inside** (bins) or **Labels for the stock here**.
4. Sheets: with Avery chosen, "12 labels on 1 sheet" as today.

**Taps:** one item 4 (new user: **Search**, item, **Label**, **Print**) · 3 (veteran: **Scan**,
**Label**, **Print**) · 12 bins in one go: 6 (**Stock**, **By location**, shelf, **⋯**, **Labels for
everything inside**, **Print**), against ~40 today

**Veteran shortcuts:** remembered size and format; batch from selection; label offer after adding.

## Edge cases

- **Viewer:** can print labels (as today); labels don't change anything.
- **Offline:** the QR needs the server's short link; cached links could print, new ones can't. Say so.
- **Phone:** **Print** uses the phone's print sheet (AirPrint, Brother app); **Download PDF** remains.
- **3D text:** unchanged; under **Other formats**.

## Changes needed

- [ ] Remember size and format per device; **Print** button using a print-sized page
  (`LabelDialog.svelte`, `lib/labels/pdf.ts`).
- [ ] **Print label** after Add stock and Split (`AddStockDialog.svelte`, `StockItem.svelte`).
- [ ] Select mode with **Labels** in the Stock list and location view (`Stock.svelte`,
  `Locations.svelte`).
- [ ] **Labels for everything inside** a location.
