# Check what's low and needs ordering

**Who:** lead, whoever does the ordering; team members glance at it · **How often:** weekly ·
**Device:** desktop to order, phone to glance · **Requirements:** STK-07, STK-14, PART-04, PART-09,
TRC-05

## Starting point

It's ordering day, or someone took the last few of something and wonders if it's on the list.
Parts that matter have a **Minimum stock**. There are no purchase orders in v1 (STK-14): the person
orders from the supplier's site and adds the stock when it arrives.

## Today

Start: a team member's `/` (Home, titled **Personal**, error where the procedures would be).

1. **Workspaces** → workspace → **Stock** → **Low stock** (in the row under the title,
   `InvNav.svelte`) → `LowStock.svelte`. 4 taps.
2. **At or below the minimum**: each row is the part name, IPN, "8 available · minimum 10 · <when
   it's projected to get there>". Then **Watching**: parts with a minimum that are still above it.
   "Nothing is low." when empty.
3. Tap a row → the part page (`Part.svelte`): stock, suppliers, price. Order from there. 1 tap.
4. Footer: "Set a part's minimum stock on its page. Projections use the last 90 days of uses and
   stocktakes and need at least 3." Every part revision also has a runout date (STK-16), on its
   stock list row, its item pages and its part page.

Setting a minimum: part page → **Edit** → **Minimum stock** → **Done editing**. 3 taps.

**Taps:** 4 to see the list, 5 to open one part · **Screens:** 2

## Problems

- **New user:** Low stock is a small link under the Stock title, four taps deep. Nothing elsewhere
  says something is low; the Home page never mentions it.
- **New user:** the list says what's low, not what to order: no supplier, SKU, pack size, or how
  many to buy to get back above the minimum.
- **Veteran:** ordering means opening each part, one by one, to see its preferred supplier.
- **Veteran:** no CSV of the low list to paste into a cart or send to whoever orders (TRC-05 covers
  stock on hand, not this list).
- Setting a minimum is buried in edit mode, away from the stock numbers it relates to.
- Available counts only OK, not-installed stock (STK-07); damaged stock doesn't show here, which is
  right, but the row doesn't say "plus 3 damaged".

## Proposed

1. Home → **Needs attention**: "3 parts low" (shown only when something is). 1 tap → Stock with the
   **Low stock** filter on.
2. Or **Stock** tab → **Low stock** filter chip (with its count). 2 taps.
3. Each row: part, available, minimum, projection, **To order** (minimum minus available, rounded up
   to the preferred listing's pack), and the preferred supplier and SKU with its link.
4. **⋯** → **Export CSV** of this list: part, IPN, available, minimum, to order, supplier, SKU, link,
   pack price.
5. Part page stock summary: **Set a minimum** (editors), inline, next to "8 available".

**Taps:** 1 from Home when something is low, 2 otherwise (new user and veteran) · 3 to export

**Veteran shortcuts:** Home's count; the filter remembered in the URL; CSV for ordering.

## Edge cases

- **Viewer:** sees the list and exports it; can't set minimums.
- **Empty (no minimums set):** "No part has a minimum yet. Set one on a part's page to watch it."
  with a link to Parts.
- **Not enough history:** "not enough history" instead of a date (STK-14), as today.
- **Offline:** needs a connection; shows the offline notice.
- **Phone:** rows wrap; supplier link opens in the browser.

## Changes needed

- [ ] **Needs attention** low-stock count on workspace Home (new Home page, `lowStock` API).
- [ ] Fold `LowStock.svelte` into the Stock page as a filter.
- [ ] **To order** and preferred supplier in each row (server `low-stock` response, or join on the
  client from the part's suppliers).
- [ ] CSV export of the low list (`lib/exchange/csv.ts` or a worker endpoint).
- [ ] Inline **Set a minimum** in `PartStock.svelte`.
