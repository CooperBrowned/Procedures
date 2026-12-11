# Install a part into an assembly, or take it out

**Who:** team member (editor) · **How often:** weekly, more during builds · **Device:** phone at
the bench · **Requirements:** STK-03, STK-04, STK-05, STK-10, TRC-02, UI-02

## Starting point

An assembly with a serial number is on the bench (a power board SN002), and a serial part goes into
it (a buck converter SN001), or comes out for repair. Both usually have labels. Only serial items
install; lot and untracked stock is used up instead (STK-04, STK-10). Building inside a run records
this automatically; this flow is for work outside a run.

## Today

Start: a team member's `/` (Home, titled **Personal**, error where the procedures would be).

**Install** (you must start from the child, the part going in)

1. magnifier → search "SN001" or the part → under **Stock**, tap the child (`StockItem.svelte`).
   2 taps.
2. **⋯** → **Install into…** (serial items with status OK only). 2 taps.
3. Dialog **Install: <item>** (`StockOpDialog.svelte`): **What it goes into** is a part picker. Type
   the assembly's part name and pick it (2 taps), then pick its serial item from the list, which shows
   each one's location (1 tap). "Install into **Power board SN002** **Change**". Note: "Installed
   items stay on record and can be removed later. Lot and untracked stock is used up instead."
4. **Install**. The child shows "Installed in Power board SN002 (removable)" and the tag
   **Installed (removable)**; the parent's **Contents** tree lists it. 1 tap.

**Take it out**

1. Open the child (2 taps; or from the parent's **Contents** tree).
2. **Remove** (the main button while installed) → **Put it in**, a location dropdown → **Remove
   (uninstall)**. Back to OK at that location. 4 taps.

**Taps:** install 8 · uninstall 6 · **Screens:** 2 + dialog

## Problems

- **New user:** the assembly's page, where you'd look, has no way to install anything. Its
  **Contents** section only lists what's there ("Nothing installed in it.").
- **New user:** **Remove** reads like "delete this item".
- **Veteran:** finding the parent means knowing its part name, then its serial, in two steps. No scan,
  no recent assemblies, no search by serial.
- **Veteran:** taking out asks for a location every time; it doesn't suggest where the part was before.
- Lot or untracked parts fitted outside a run can only be **Used up**, with no link to the assembly,
  so genealogy (TRC-02) misses them. That's by design (runs record it), but nothing says so here.

## Proposed

1. **From the assembly** (the common case at the bench): Home **Scan** its label → its page →
   **Contents** → **Install a part** → scan the child's label, or search by serial (only OK serial
   items not installed elsewhere) → **Install**.
2. **From the child:** **⋯** → **Install into…** → **Scan the assembly's label**, recent assemblies,
   or one search box that takes a serial or a part name → **Install**.
3. Rename **Remove** to **Uninstall…**. **Put it back in** suggests the location it came from (the
   last one in its history), then recent locations.
4. In **Use…** for lot items, a line: "Fitting it into an assembly? Do it in a run to keep the
   record." with a link to the parent's procedures when there are any.

**Taps:** install 7 (new user: **Stock** tab, search, assembly, **Install a part**, search, pick,
**Install**) · 3 (veteran: scan assembly, **Install a part**, scan child, **Install**) ·
uninstall 4 (veteran: scan, **Uninstall…**, suggested location, **Uninstall**)

**Veteran shortcuts:** scan both labels; serial search; suggested return location.

## Edge cases

- **Viewer:** sees the **Contents** tree and "Installed in …" links, no buttons.
- **Child already installed elsewhere:** shown with "Installed in SN007, uninstall it first".
- **Parent is itself installed** (a sub-assembly): allowed, as today; the tree nests.
- **Damaged child:** can't install (as today); the dialog says why instead of hiding the option.
- **Offline:** disabled with "Needs a connection".
- **Desktop:** same; search accepts Enter.

## Changes needed

- [ ] **Install a part** in the parent's **Contents** section (`StockItem.svelte`), reusing the
  install op from the child's side.
- [ ] Parent/child picker with scan, serial search and recent assemblies (`StockOpDialog.svelte`;
  the stock search already matches serials).
- [ ] Rename **Remove** → **Uninstall…**; suggest the previous location (`StockItem.svelte`,
  `StockOpDialog.svelte`, history from the item detail).
- [ ] Explain why Install is unavailable instead of hiding it.
