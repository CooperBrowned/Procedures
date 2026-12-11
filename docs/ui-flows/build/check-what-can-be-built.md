# Check if there's enough stock to build

**Who:** lead (planning), team member (before starting) · **How often:** weekly ·
**Device:** either · **Requirements:** BOM-06, MAKE-02, MAKE-06, STK-07

## Starting point

"Can we build 5 battery packs this week?" or "Is everything here for this run?" Taps are counted
from `/` (`Home.svelte`, titled **Personal**).

## Today

The answer is in three places, each partial.

**A. On the part** (`lib/inventory/BuildCheck.svelte`, in `BomSection.svelte`)

1. Home: **Workspaces** → workspace → **Parts** (a small link under the workspace name) → browse
   or search → the part (about 5 taps).
2. Scroll past stock and photos to the BOM. Open **Can we build it?**.
3. "Build [1] from stock": change the number. It shows "**3** can be built from available stock.
   Short of 1 part for 5." and a table: Part, Needed, Available, Short.

Only for designed parts with BOM lines, not mixes. One level down. Materials the procedure adds
(**Also uses**) aren't counted.

**B. In the procedure's draft editor** (`MakePanel.svelte`): **Parts** → **Each run uses**, with In
stock and Short. Drafts only; a locked procedure has no such view.

**C. On a run, after it starts** (`Run.svelte`): "Not enough in stock for this run: 18650 cell
(short 2). You can still work through it." Online only.

The **Start a run** dialog shows no stock check (MAKE-06 says it should).

**Taps:** 6 (A) · **Screens:** 5

## Problems

- **Everyone:** the real question is about the build procedure ("can we run it 5 times?"), and the
  procedure page can't answer it. The part's check misses procedure materials.
- **New user:** **Can we build it?** is a closed line deep in the part page.
- **Team member:** they learn about a shortage only after the run exists.
- **Veteran:** the quantity resets to 1 each time.

## Proposed

Using the model in [navigation.md](../navigation.md).

1. **Procedures** tab → the build procedure. Under the header, for procedures that make parts:
   "Stock for **3** runs · short of flux for 5". Tap it for the table and a quantity box.
2. The same line in the **Start a run** dialog ([start a run](../runs/start-a-run.md)).
3. On the part, **Can we build it?** stays with the BOM; the **Made by** section links to the
   procedure's check, which includes materials.
4. Shortages of parts with a minimum stock also show on workspace Home under **Needs attention**.

**Taps:** 2 (Procedures, procedure; the answer is on screen) · +1 to change the quantity ·
3 on the part (Parts, part, Can we build it?)

**Veteran shortcuts:** the last quantity is remembered per procedure; search goes straight to the
procedure.

## Edge cases

- **Viewer:** sees the check; it changes nothing.
- **Empty:** no stock at all: "0 can be built" with the shortage table, and **Add stock** for
  editors.
- **Offline:** stock is online-only (STK-15): "Stock check needs a connection."
- **Mixes:** expanded into ingredients (BOM-04), as today.
- **Reserved stock:** there's no reservation; two open runs can both count the same lots. Say so
  under the number: "Open runs aren't subtracted."

## Changes needed

- [ ] Build check line on the procedure page for procedures that make parts (`Procedure.svelte`,
      via `deriveMake`, extended with a run count and "max runs").
- [ ] Same line in `StartRunDialog.svelte` (MAKE-06).
- [ ] Remember the quantity per procedure and per part (`BuildCheck.svelte`).
- [ ] Link from the part's **Made by** to the procedure check (`Part.svelte`).
