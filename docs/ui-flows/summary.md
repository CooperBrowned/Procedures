# Summary

All 79 flows, what they cost today and as proposed, the bugs found while mapping them, the decisions
that are Cooper's, and the order to build it in.

Taps today are from what a team member sees at `/`, so they include getting into the workspace
(**Workspaces** → the workspace, +2) unless search is shorter. Proposed taps are from the
workspace's Home: new user · veteran, where they differ. Dropdowns count as two taps; typing isn't
counted.

## Decisions for Cooper

These came up while mapping and change behaviour, not just layout, so they're yours.

1. **Invite links and the sign-up allowlist.** Production only lets umd.edu and terpmail.umd.edu
   addresses create accounts (`ALLOWED_SIGNUPS`, D20), and invite links don't get past that (WS-06).
   A Rockets member with a Gmail address is refused even with the link. Being added by email does
   get them in. Options:
   - **(a)** Let a valid invite link count as permission to sign up. Recommended: it's what people
     expect a link to do.
   - **(b)** Keep it as is, and tell admins to add outside emails by hand.

   **Deferred by Cooper (2026-12-11):** he's only inviting umd.edu and terpmail people for now, so
   the allowlist stays as it is and this comes back if he wants to invite others.
2. **Can a retired (inactive) procedure still start runs?** It can today. PROC-02 suggests it
   shouldn't. ([retire a procedure](procedures/retire-a-procedure.md))
3. **Completing a run offline.** Runs that use no parts can be completed offline today, but MAKE-07
   and OFF-03 say completing any run is online-only. Recommended: keep the code and amend the spec,
   so only runs that use stock need a connection. ([complete a run](runs/complete-a-run.md))
4. **Reporting a problem in a run.** Today it's a comment, and it isn't counted as an issue.
   Proposed: a **⚠ Problem** comment counts as an issue (amends RUN-23).
   ([report an issue](runs/report-an-issue-in-a-run.md))
5. **A Hold / quarantine status for stock.** Only Damaged and Scrap exist.
   ([split or change status](stock/split-or-change-status.md))

## Bugs found

**Status (2026-12-11):** steps 1 and 2 fixed every row below except these, which belong to later
steps: the build check in the Start dialog and scanning in part checks (step 4, **done**), copy-a-part
creating instantly (step 5), image paste and **Keep full resolution** (step 6), and remembered label
size and made-part location (step 3). The browser's own Back button doesn't ask about unsaved
category edits (in-app links and closing the tab do).

| Bug | Where | Flow |
|---|---|---|
| `/` shows an error for anyone without a personal workspace, and its New procedure, New folder and Import fail. The logo, the installed app, **Not now**, and every "Go to Personal" link lead there. | `Home.svelte`, `vite.config.ts` start_url, `NotFound`, `NoAccess`, `Run` | [first sign-in from invite](getting-in/first-sign-in-from-invite.md) |
| Nothing in the app can make a personal workspace. | (missing) | [create a personal workspace](getting-in/create-personal-workspace.md) |
| Run links in a trace go to `/runs/:id` (Not found). | `lib/exchange/TraceTree.svelte:23` | [trace a lot](stock/trace-a-lot.md) |
| **Assign people** on a started run is hidden unless the user is in an email-domain org. | `Run.svelte` | [assign a run](runs/assign-a-run.md) |
| The Start run dialog has no build check (MAKE-06). A shortage shows only after the run exists. | Start run dialog | [check what can be built](build/check-what-can-be-built.md) |
| A part check says "type or scan" but has no scan button, and a scanned `/q/` code most likely isn't matched (read from code, not run). | Run part check, `make.rs::resolve_code` | [build parts with a run](build/build-parts-with-a-run.md) |
| A refused sign-up loses the invite and gives advice that doesn't apply. | `/?signin=invite-only` | [first sign-in from invite](getting-in/first-sign-in-from-invite.md) |
| Sign out does nothing offline, stays on `/settings`, and leaves offline copies on the device. | `Settings.svelte` | [sign out](workspace/sign-out.md) |
| **Start a new revision** of a part has no confirmation (PART-14). **Lock Rev** has no "can't be undone" warning (PART-15). | `Part.svelte` | [lock a part revision](parts/lock-a-part-revision.md) |
| The void dialog lists only BOM users, not stock or procedures (PART-20). | `Part.svelte` | [retire a part](parts/retire-a-part.md) |
| **Copy to a new part** creates it instantly and uses up a part number. | `Part.svelte` | [copy a part](parts/copy-a-part.md) |
| The mix checkbox is offered for catalogue parts (PART-03 says designed only). | New part dialog | [create a catalogue part](parts/create-a-catalogue-part.md) |
| The digits box allows 3–9, but the server accepts 4–6. | `Categories.svelte` | [part numbering settings](workspace/part-numbering-settings.md) |
| The new-year box looks pre-filled (it's a placeholder), so **Start new year** stays disabled until you type. | `Categories.svelte` | [start a new year](parts/start-a-new-year.md) |
| ~~Unsaved category edits are lost without warning.~~ Each change now saves from its own dialog; codes can always be edited, so nothing fails on save for a locked code. | `Categories.svelte` | [set up categories](parts/set-up-categories.md) |
| Empty Parts and Stock pages say "set up categories first" / "add from a part" with no button. | `Parts.svelte`, `Stock.svelte` | [set up categories](parts/set-up-categories.md), [add stock](stock/add-stock-that-arrived.md) |
| A Damaged item offers **Use up…**, which the server refuses. | `StockItem.svelte` | [use stock](stock/use-stock.md) |
| Stock **Export CSV** ignores the search, location and status filters. | `Stock.svelte` | [export stock](stock/export-stock.md) |
| The unit field is hidden for counted parts, so counting by weight can't be used. | Add stock and stock-op dialogs | [count stock](stock/count-stock.md) |
| Offline, **Add stock** does nothing visible; the other stock dialogs fail on submit. | Stock dialogs | [add stock](stock/add-stock-that-arrived.md) |
| Split gives a "Done" toast with no link to the new item. | `StockItem.svelte` | [split or change status](stock/split-or-change-status.md) |
| No screen shows "History verified" (STK-11). | Stock pages | [see stock history](stock/see-stock-history.md) |
| Previewing a locked revision says **Back to editing**, and the tabs stay visible during previews. | `Revision.svelte`, `App.svelte` | [preview a draft](procedures/preview-a-draft-as-a-run.md) |
| No image paste or drag-and-drop in the editor (EDIT-07), and no **Keep full resolution** (IMG-02). | `NodeCard.svelte` | [add images to a step](procedures/add-images-to-a-step.md) |
| Access requests reach only the owner, not the workspace's editors and admins. | Notices | [request access](procedures/request-access.md) |
| The share dialog doesn't show who has access through the workspace. | Share dialog | [share a procedure](procedures/share-a-procedure.md) |
| Search results show no workspace or folder, don't include runs, and the Home box says "Search procedures by title". Offline, it silently skips parts and stock. | `Search.svelte`, `SearchBox` | [find a procedure](procedures/find-a-procedure.md), [find a part](parts/find-a-part.md) |
| Label size resets to 62 mm every time, and made parts always go to the top location. | Label dialog, make run | [print a label](stock/print-a-label.md) |
| The Workspaces page still says parts and stock are coming "soon", and has no empty state. | `Workspaces.svelte` | [switch workspace](getting-in/switch-workspace.md) |
| End-to-end tests wouldn't catch the `/` breakage: test sign-in still makes a personal workspace. **Fixed in step 1:** the invite test now signs the invitee in with no workspace (`personal: false`) and walks Welcome → paste link → join → `/` lands in the team's workspace. | `e2e/flows.spec.ts` | — |

## Build order

1. **Navigation and landing** (fixes the `/` breakage):
   - workspace switcher, tabs (bottom bar on phones), workspace Home, Procedures tab, account menu,
     Scan in the top bar, back button on the run page;
   - landing rules, the Welcome page, and making a personal workspace on request;
   - personal workspace moves to `/w/:id`. Test sign-in keeps making one by default (most tests
     don't care), and the team-member path is covered by a test that opts out.
   - **Done.** Workspace settings (rename, archive, leave) came along with it, since the Procedures
     tab no longer has room for them.
2. **The bugs above** that aren't part of step 1.
3. **Stock** (the most frequent shop work):
   - **Add stock** on the Stock tab, with part scan;
   - remembered location and label size;
   - the phone action bar with Use and Move;
   - By location with **Count this location**, and the Low stock filter.
4. **Runs and building:**
   - the Runs view and build check in the Start dialog;
   - scan in part checks, and made items linked from the run;
   - **Made by / New build procedure** on the part page.
5. **Parts:**
   - category drill-down;
   - a New part dialog that remembers kind and category and takes a supplier;
   - copying a part opens a prefilled dialog;
   - section buttons that open editing.
6. **Procedures:**
   - a visible **New revision** button, and recent drafts on Home;
   - paste and drop images;
   - a folder picker that remembers.
7. **Workspace:**
   - Workspace settings page polish (built in step 1);
   - invite-link improvements (only what doesn't depend on decision 1, which is deferred).

## All flows

### Getting in

| Flow | Today | Proposed | Main changes |
|---|---|---|---|
| [First sign-in from an invite](getting-in/first-sign-in-from-invite.md) | 3, then a broken `/` | 3 | `/` goes to last workspace; sign-in page mentions the invite; fix **Not now** |
| [Sign in again](getting-in/sign-in-again.md) | 1–2 | 1–2 | Remembered workspace; back to `/` after sign-out |
| [Join another workspace](getting-in/join-another-workspace.md) | 1 | 1 | **Not now** returns to the current workspace |
| [Switch workspace](getting-in/switch-workspace.md) | 2 | 2 | Switcher in the top bar, remembered per device |
| [Create a team workspace](getting-in/create-team-workspace.md) | 3 | 3 | **All workspaces**; Get started list on the new Home |
| [Create a personal workspace](getting-in/create-personal-workspace.md) | impossible | 4, deliberately | Behind **Just for yourself?** and an explanation |
| [First sign-in with no invite](getting-in/first-sign-in-no-invite.md) | 2, to an error | 2 | Welcome led by a paste-invite-link box |

### Procedures

| Flow | Today (solo / team) | Proposed | Main changes |
|---|---|---|---|
| [Create a procedure](procedures/create-procedure.md) | 2 / 4 | 3 | Procedures tab; folder picker remembers |
| [Edit a draft](procedures/edit-draft-procedure.md) | 2 / 4 | 3 · 1 | Drafts in Continue on Home |
| [Add images to a step](procedures/add-images-to-a-step.md) | 5 / 7 | 6 · 2 + paste | Paste and drop; Keep full resolution |
| [Lock a revision](procedures/lock-a-revision.md) | 5 / 7 | 6 · 4 | Warn on empty drafts and untitled steps |
| [Start a new revision](procedures/start-a-new-revision.md) | 3 / 5 | 3 · 2 | Visible **New revision** button |
| [View revision history](procedures/view-revision-history.md) | 1–2 / 3–4 | 2–3 | Who locked it, run count, compare |
| [Organize folders](procedures/organize-folders.md) | 5 / 7 | 6 · 4 | Recent destinations; move several at once |
| [Share a procedure](procedures/share-a-procedure.md) | 5–6 / 7–8 | 6 · 5 | Show workspace access; remember role |
| [Import or export](procedures/import-or-export-a-procedure.md) | 4–5 / 6–7 | 5 · 2–3 | Export on the procedure page; drop to import |
| [Find a procedure](procedures/find-a-procedure.md) | 2 | 1–2 | Recent on Home; workspace and folder in results |
| [Retire a procedure](procedures/retire-a-procedure.md) | 4 / 6 | 5 · 4 | Inactive banner with **Reactivate** |
| [Request access](procedures/request-access.md) | 1 + 2 | 1 + 2 | Requests also reach workspace admins |
| [Preview a draft as a run](procedures/preview-a-draft-as-a-run.md) | 3 / 5 | 4 · 2 | Hide tabs; right "back" label |
| [Reuse steps from another procedure](procedures/reuse-steps-from-another-procedure.md) | draft + 5 | 5 · 3 | Rename to **Copy steps**; recent procedures |

### Runs

| Flow | Today | Proposed | Main changes |
|---|---|---|---|
| [Start a run](runs/start-a-run.md) | 5 | 4 · 3 | Build check in the Start dialog; Recent on Home |
| [Assign a run](runs/assign-a-run.md) | 6–7 | 6 · 4 | Fix the Assign gate; recent-people chips |
| [Work on a run](runs/work-on-a-run.md) | 2 per step | same | Hint when Next leaves a step undone; back button |
| [Continue a run](runs/continue-a-run.md) | 1 own, 4–6 a teammate's | 1 · 3 | From the server, on Home; runs in search |
| [Report a problem](runs/report-an-issue-in-a-run.md) | 3 + typing | 2 + typing | **⚠ Problem** counts as an issue |
| [Complete a run](runs/complete-a-run.md) | 2 | 2 | "N left" opens what's missing |
| [Review a finished run](runs/review-a-finished-run.md) | 5–7 | 4 · 3 | One-page summary |
| [Work on a run offline](runs/work-on-a-run-offline.md) | same as online | same | Auto-save assigned runs to the device |
| [Check on the team's runs](runs/check-on-the-teams-runs.md) | 5 + ~4 per procedure | 1–2 | Workspace **Runs** view; Needs attention |

### Building parts

| Flow | Today | Proposed | Main changes |
|---|---|---|---|
| [Link a procedure to what it builds](build/link-a-procedure-to-what-it-builds.md) | 10 | 7 from the part · 9 | **Made by / New build procedure** on the part |
| [Check what can be built](build/check-what-can-be-built.md) | 6 | 2 | Build check on the procedure page and Start dialog |
| [Build parts with a run](build/build-parts-with-a-run.md) | ~9, +2 labels | ~7, +2 | Scan at part checks; remember location and label size |
| [See what a part was built from](build/see-what-a-part-was-built-from.md) | 3 with label, 5+ without | 1 · 2 | Fix run link; "made by" line |

### Parts and BOMs

| Flow | Today | Proposed | Main changes |
|---|---|---|---|
| [Set up categories](parts/set-up-categories.md) | 12 | 8 | No dead ends; warn before losing edits |
| [Create a catalogue part](parts/create-a-catalogue-part.md) | 13 | 11 · 5 | Remember kind and category; supplier in the dialog |
| [Create a designed part](parts/create-a-designed-part.md) | 10 | 9 · 5 | Opens ready to edit; "Next" checklist |
| [Edit part details](parts/edit-part-details.md) | 5–8 | 6 · 4 | Suggested parameter names; **Start Rev B** in the locked note |
| [Add a supplier and price](parts/add-a-supplier-and-price.md) | 10 | 7 · 5 | **Add supplier** on the section |
| [Add part photos](parts/add-part-photos.md) | 5 | 3 · 2 | Add photo without Edit |
| [Edit a BOM](parts/edit-a-bom.md) | 7 (+3/line) | 6 (+2/line) | **Edit BOM** button; focus Qty after picking |
| [Import a BOM from KiCad](parts/import-a-bom-from-kicad.md) | 9 | 6 · 5 | Button visible outside edit mode |
| [Lock a part revision](parts/lock-a-part-revision.md) | 4 | 4 | Readiness checklist; revision bar actions |
| [Find a part](parts/find-a-part.md) | 2 search / 6 browse | 2 / 3–4 | Category drill-down; parameter chips |
| [See where a part is used](parts/see-where-a-part-is-used.md) | 2 + scroll | 3 · 2 | "Used in N" near the top |
| [Retire a part](parts/retire-a-part.md) | 5–7 | 4–7 | Undo for obsolete; void lists everything affected |
| [Import parts from CSV](parts/import-parts-from-csv.md) | 8 | 7 | On the empty Parts page; remember mappings |
| [Export parts](parts/export-parts.md) | 3–5 | 3–4 | Count and "filtered" in the label |
| [Send a part to another workspace](parts/send-a-part-to-another-workspace.md) | 12 | 6 | Copy straight into a workspace you edit |
| [Decode a part number](parts/decode-a-part-number.md) | 5 + scroll | 1 | Tap a part number to decode it |
| [Copy a part](parts/copy-a-part.md) | 7 | 5 | Prefilled New part dialog |
| [See part history](parts/see-part-history.md) | 4 | 3 | "Last changed by"; readable diffs |
| [Start a new year](parts/start-a-new-year.md) | 8 | 4 · 2 | January line in Needs attention; bulk change category |

### Stock, locations and labels

| Flow | Today | Proposed | Main changes |
|---|---|---|---|
| [Add stock that arrived](stock/add-stock-that-arrived.md) | 8 (11 with label) | 5 · 4 | **Add stock** on the Stock tab with part scan; remember location |
| [Use stock](stock/use-stock.md) | 7–10 | 7 · 5 | Use / Move bar; **All of it**; remembered reasons |
| [Move stock](stock/move-stock.md) | 6 (4 scan-to-move) | 6 · 3 | Location picker with recent and scan |
| [Count stock](stock/count-stock.md) | 7 per item, ~65 per bin of 10 | 6 · 5; bin of 10: 13 | **Count this location** |
| [Split or change status](stock/split-or-change-status.md) | 5–12 | 7–8 · 5–6 | One **Change status…** with an amount |
| [Install into an assembly](stock/install-into-an-assembly.md) | 8 / 6 | 7 · 3 | **Install a part** from the assembly; scan both |
| [Set up locations](stock/set-up-locations.md) | ~150 for 21 bins | ~6 for 12 bins | Add many with numbering; label sheet for a shelf |
| [Check low stock](stock/check-low-stock.md) | 4 | 1 · 2 | Home count; how many to order, from whom |
| [Find stock](stock/find-stock.md) | 1 + typing | 1 + typing | Totals and places on part results |
| [Trace a lot](stock/trace-a-lot.md) | 3, links broken | 3 · 2 | Fix run links; trace CSV |
| [Print a label](stock/print-a-label.md) | 4–7 | 4 · 3; 12 bins: 6 | Remember size; batch labels |
| [Scan a label](stock/scan-a-label.md) | 2 | 1 | Scan in the top bar; Open / Move modes |
| [Export stock](stock/export-stock.md) | 4 | 3 | Export follows the filters |
| [See stock history](stock/see-stock-history.md) | 2–6 | 3 | Workspace-wide history; show "verified" |
| [Edit stock details](stock/edit-stock-details.md) | 3 per field | 3 · 2 | Date picker for expiry |

### Workspace and account

| Flow | Today | Proposed | Main changes |
|---|---|---|---|
| [Invite teammates](workspace/invite-teammates.md) | 3–4 | 3 | Links above members; remember settings; Share sheet |
| [Add a member by email](workspace/add-member-by-email.md) | 2 | 2 | Say nobody is notified; several emails at once |
| [Change a role or remove a member](workspace/change-role-or-remove-member.md) | 3–4 | 3 | Visible "Only admin" tag; handle being removed |
| [Part numbering settings](workspace/part-numbering-settings.md) | 3 | 2 | In **More**; digits limited to 4–6 |
| [Archive a workspace](workspace/archive-workspace.md) | 3 / unarchive 5 | 3 / 3 | Workspace settings; **Unarchive** in the notice |
| [Rename a workspace](workspace/rename-workspace.md) | 3 | 2 | Workspace settings |
| [Leave a workspace](workspace/leave-workspace.md) | 3 | 3 | **Leave** in Workspace settings |
| [Account settings](workspace/account-settings.md) | 1 | 2 | Account menu |
| [Install the app](workspace/install-app-offline.md) | no in-app path | 2–3 | **Install the app** in the account menu |
| [Sign out](workspace/sign-out.md) | 2 + long scroll | 2 | Account menu; works offline |
| [Site admin](workspace/site-admin.md) | 1–2 | 2 | In the account menu |

## Step 4 notes (2026-12-11)

- **Part checks** have a **Scan** button. A scanned stock label picks that item when it's a
  candidate; a serial item is added at once. Offline, or for a supplier's barcode, the text is kept
  and the server matches it at completion (`labels::resolve_pick_codes`, called from the run room's
  `/make`).
- **Start run** shows "✓ Stock for N runs" or "Short for this run: …" for procedures that make or use
  parts. Name, deadline and people sit under **More options**; focus starts on **Start run**.
- **Runs view** at `/w/:id/runs` (`GET /api/workspaces/:id/runs`), reached by the **Runs** tab
  (a Procedures | Runs switch until 2026-12-13): Open/Completed, assigned to me/nobody, overdue, with issues; filters remembered. Home's
  Needs attention counts the workspace's overdue runs and runs with issues, each linking to the
  filtered view.
- **After completion:** each made item is linked, with **Print label(s)**. What's made goes to the
  last location stock went to on this device.
- **Part page:** **Made by** lists the procedures that build a designed part, or offers **New build
  procedure** (title "Build <part>", the editor opens with Makes set). Other procedure uses moved to
  **Used by procedures**.

## Added by Cooper (2026-12-11)

- Images in the editor: paste, drag-and-drop and multi-select upload; the full-screen viewer fills
  the screen, zooms keeping its aspect ratio, and closes on a click outside the image. **Done**
  right after step 4:
  - Multi-select had never worked: the upload loop read `feedback.attempt()`'s undefined as a
    failure and stopped after the first file. The same mistake meant the export dialog never closed
    after exporting, and a run started offline never opened; both fixed.
  - Paste works in the instructions (at the cursor), anywhere in a step, with nothing focused (into
    the step on screen), and from the phone's **Paste** button (renamed from "Paste steps"). Drop
    works on a step; a drop beside one no longer opens the picture in a new tab.
  - A pasted screenshot is named after the step, not "image". The same picture twice is one
    attachment. **Keep full resolution** (IMG-02) sits under the pictures, remembered per device.
  - The viewer is its own full-screen layer: fitted, click to zoom to full size around the point
    clicked, drag to pan, click outside / Escape / ✕ to close.
- Before the UI is called done: a screenshot of every state on desktop and phone, each with what
  the user is trying to do, their first instincts and whether each works.


## Steps 5–7 notes (2026-12-11)

- **Parts (step 5):** the Parts tab browses by category (drill-down rows with part counts,
  breadcrumbs), lists what I used last first (the default sort), and keeps kind / obsolete / void / category behind
  **Filters**. **Copy to a new part** opens a prefilled dialog; nothing is created until Create (the
  server copy takes `name` and `category_id`). **New part** remembers kind, category and form per
  workspace and takes a supplier, link and pack price for catalogue parts. Parameters, Notes and the
  BOM have their own **Edit** buttons; on a locked revision the BOM's offers to start the next one.
- **Instructions:** Ctrl/⌘+B, I, K, E and Shift+7/8 (again to undo), a small formatting toolbar, and
  list continuation on Enter.
- **Procedures (step 6):** one **New procedure** dialog everywhere: "In: workspace › folder" with
  **Change**, defaulting to the folder on screen, else the last one used on this device; optional
  description. A locked procedure has a plain **Edit** that explains and starts the next revision.
  Home lists **Drafts in progress** (`GET /api/workspaces/:id/drafts`, editors only).
- **Workspace (step 7):** Members takes several addresses at once (pasted lists), remembers the role,
  and says the people aren't notified, with **Copy address**; a **Find a member** box past 10
  members. Workspace settings renames in place (Enter saves). **Install the app** in the account
  menu: the browser's prompt, or the steps (iPhone/iPad Safari, other browsers); hidden when
  installed.
- Invite-link changes stay deferred (decision 1).

## First-instinct review (2026-12-11)

Every state screenshotted on desktop and phone (`e2e/audit.spec.ts`, `AUDIT=1`), with who is there,
what they want and what they'd try first, in [docs/ui-audit/README.md](../ui-audit/README.md).
About 70 findings: the fixes made are listed there, and the ones left for Cooper (search for
locations, stock counts in the parts list, a Runs tab, the editor's Parts panel) are under "Still open".
