# Scan a label

**Who:** everyone, mostly team members · **How often:** many times a day · **Device:** phone in the
shop · **Requirements:** LBL-01, LBL-04, LBL-05, UI-02

## Starting point

A QR label on a bag, a bin, a drawer or an assembly. The person wants to see what it is, or do
something with it (use, move, count). Phone in one hand, item in the other.

## Today

Start: a team member's `/` (Home, titled **Personal**, error where the procedures would be).

**A. In the app**

1. Top bar magnifier → **Search** (`Search.svelte`). 1 tap.
2. **Scan** (next to the search box) → dialog **Scan** (`lib/scan/ScanDialog.svelte`): camera view
   with "Point the camera at a label's QR code." and "Or type the code under the QR" + **Go**. 1 tap.
3. On a hit the dialog closes and opens the record (`recordPath` in `lib/inventory/api.ts`): a
   stock item (`StockItem.svelte`), a part (`Part.svelte`), or a location
   (`Locations.svelte?at=…`). A QR or barcode that isn't ours is searched for as text. A label from a
   workspace you're not in: "That label isn't in any of your workspaces."
4. The dialog also has **Scan to move stock…** (see [move-stock.md](move-stock.md)).

**B. The phone's camera app**

Point the camera at the label → open the link `/q/<code>` (`QCode.svelte`, "Opening the label…") →
the record. Signed out: sign-in first. Not yours: **Label not found** with "ask them to add you to
the workspace it belongs to" and **Your workspaces**. On iPhone the link opens in Safari, not the
installed Home Screen app.

**Taps:** A 2 · B 0 in the app · **Screens:** 2

## Problems

- **New user:** the scanner is behind the magnifier, on the Search page. Nobody looks for a camera
  under "search".
- **Veteran:** two taps before the camera, every time; the scanner closes after one label.
- After the scan you land on a page whose actions sit at the top right, out of thumb reach.
- A location label opens the Locations page, which on a phone shows the whole tree first and the
  bin's contents below it.
- A part label opens the part page, where stock is below the fold.
- The camera works in iOS Safari and Android Chrome (bundled decoder, LBL-04), and typing the code
  works when the camera can't read it. Both good.

## Proposed

1. Home: a large **Scan** button on phones (as navigation.md). 1 tap. **Search** keeps its **Scan**.
2. The scanner has two modes, **Open** and **Move**; **Open** is the default.
3. What a scan opens, ready to act:
   - **Stock item:** its page with the bottom bar **Use · Move · ⋯**.
   - **Location:** its view in **Stock › By location**, contents first, with **Move stock here**,
     **Count this location** and **Add stock here**.
   - **Part:** its page with the stock summary and **Add stock** at the top.
4. Scanning a label from a workspace that isn't current switches to that workspace (and the switcher
   shows it), as navigation.md §1 says for links.

**Taps:** 1 (new user and veteran)

**Veteran shortcuts:** the Home button; **Move** mode for put-away; typed codes on desktop.

## Edge cases

- **Viewer:** scans open records read-only; **Move** mode is hidden.
- **No camera permission:** "The camera isn't available. Allow camera access for this site, or type
  the code." (as today), with the code field focused.
- **Signed out (camera app):** sign in, then straight to the record.
- **Not a member:** **Label not found**, naming the workspace's admins if the server can say so
  without leaking (today it can't; keep the generic text).
- **Offline:** resolving a code needs the server; say "Scanning needs a connection" rather than
  "not found".
- **Desktop:** most have no camera aimed at labels; typed codes and USB scanners (which type) work.

## Changes needed

- [ ] Home **Scan** button on phones (new workspace Home page) opening `ScanDialog.svelte`.
- [ ] **Open / Move** modes in one scanner (`ScanDialog.svelte`, `ScanMove.svelte`).
- [ ] Location scans land on the contents (see [set-up-locations.md](set-up-locations.md));
  `recordPath` in `api.ts` points at the new Stock location view.
- [ ] Offline message instead of "not found" when `resolveCode` fails for lack of a connection
  (`ScanDialog.svelte`, `QCode.svelte`).
