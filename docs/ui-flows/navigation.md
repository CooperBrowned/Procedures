# Navigation model (proposed)

Today the app has three top tabs (**Personal · Workspaces · Shared with me**), and everything in a
team workspace, inventory included, hangs off small links on the workspace page. That made sense when
procedures were all there was. Now that most people work in one team workspace, and inventory is half
of what they do there, the workspace should be the place you are in, with everything it holds one tap
away.

This version folds in what mapping all 79 flows turned up (§9 lists what changed and why).

## 1. You are always in a workspace

Everything belongs to a workspace (WS-01), so the app always shows one: the **current workspace**.
It's the one you last used on this device, or the one the thing you just opened or scanned belongs
to.

- A personal workspace is just a workspace named **Personal**. It no longer lives at `/`.
- Every workspace page is under `/w/:id/…`. Links to procedures, runs, parts and stock items keep
  working; opening one (or scanning its label) makes its workspace current.
- **Shared with me** is the exception: someone outside a workspace who was given one procedure sees
  it under **Shared with me**, with no workspace tabs, because they aren't a member.
- Switching workspace keeps the tab you're on: from Rockets' **Parts** to Personal's **Parts**.

## 2. Top bar (every page)

| Item | What it does |
|---|---|
| **‹ Back** (run page and editor only) | Back to where you came from. Those pages hide the tabs, so they need a way out other than the logo. |
| **Logo** | Home of the current workspace. |
| **Workspace switcher**: the current workspace's name, with ▾ | Your workspaces (Personal among them if you have one), **Shared with me** (only when something is), then **All workspaces** (create, archived). Always there, even with one workspace, so new users learn where workspaces live and veterans switch in two taps. It never offers to make a personal workspace. |
| **Search** (magnifier, or <kbd>/</kbd>) | Procedures, runs, parts and stock in all your workspaces. The current workspace's results come first, and each result says which workspace and folder it's in. |
| **Scan** (phone only) | Opens the camera on any page. A label opens what it's on: a part, an item, or a location's contents. |
| Connection status, notices | As today. |
| **Account** (your name or avatar) | Settings, Install the app, Admin (site admins only), Sign out. Admin leaves the top bar. |

## 3. Workspace tabs

**Home · Procedures · Runs · Parts · Stock · More**

Each kind of thing sits next to its instances: a procedure and its runs, a part and its stock. The
icons say the same: a checklist and a stack of checklists, a machined block and a pile of blocks.

- **Desktop:** a row under the top bar.
- **Phone:** a bar at the bottom of the screen, where a thumb reaches (UI-02), with an icon and a
  short label each.
- Hidden on the run page, in the procedure draft editor and in a preview run. Those have their own
  bottom bars, and the screen belongs to the work.
- A tab stays highlighted on the pages under it: a part's page highlights **Parts**.
- **Runs** is the whole workspace's runs (open, assigned, overdue, done), so a lead can see
  everything in one place. A run's page highlights it.
- **Parts** opens on the category tree plus **Recent parts**, with search and filters on top
  (IPN-11), and **All parts** for the flat list.
- **Stock** opens on the stock list, with a **By location** view (a drill-down that carries the
  location actions: add, rename, labels, **Count this location**, **Add stock here**) and a **Low
  stock** filter.
- **More:** Categories & part numbers, Members & invite links, Workspace settings. **Everyone sees
  all three.** Non-admins get them read-only: the part-number decoder and the member list are useful
  to everyone, and Workspace settings is where anyone can **Leave**.

## 4. Workspace Home

What a person opening the app wants first, in this order:

1. **Continue where you left off**: open runs you worked on (from the server, so a phone and a
   laptop agree), plus drafts you're editing, which open straight into the editor.
2. **Assigned to me**: your open runs from **every** workspace, each labelled with its workspace when
   it isn't the current one. Assignments shouldn't hide behind a switch.
3. **Needs attention**: low stock, overdue runs, runs with problems reported, and once a year "It's
   2027; part numbers still say 26". Shown only when there's something.
4. **Recent** (UI-09): what you edited, opened or worked on lately in this workspace, the same on
   every device: procedures, runs, parts and stock items, newest first, each with its kind's tab
   icon and "Edited 3 h ago" or "Opened yesterday". Six show, **Show N more** for the rest; runs
   already listed above aren't repeated. Offline, the procedures this device opened stand in.

A brand-new workspace shows a **Get started** list instead: write a procedure, set up part
categories, bring in your parts list, invite your team. Each line disappears once it's done.

On a phone, Home also has a large **Scan** button.

## 5. Where you land

| Situation | Lands on |
|---|---|
| Opened an invite link, signed out | Sign-in page saying "Sign in to join a workspace", then the invite page, then **that workspace's Home**. |
| Signed in, opened `/`, the logo or the installed app | The workspace last used on this device, if they're still a member. |
| No workspace used on this device yet | The workspace they joined most recently. |
| In no workspace, but something is shared with them | **Shared with me**. |
| In no workspace at all | **Welcome**. |
| Removed from the current workspace, or tapped **Not now** on an invite | The next workspace by the rules above, else Welcome. |

**Welcome** starts with a box: "Have an invite link? Paste it here." Most people who reach this page
are team members who signed in without their link. Below it are **Create a workspace for a team**
and, under **Just for yourself?**, **Create a personal workspace**. That second button explains what a
personal workspace is (private, not your team's) before it makes one. Nobody gets a personal
workspace without asking (WS-03, v0.4). It can be made here or from **All workspaces**, and nowhere
else.

## 6. On every page

- **The main action is easy to reach.** On desktop it's a filled button at the top right. On a phone
  it's in a bar just above the tabs, where a thumb reaches.
- **One main action, two where the work needs two.** The procedure page has **Start run** plus
  **Edit draft Rev B** / **New revision**. A stock item has **Use** and **Move**. Everything else
  goes under **⋯**.
- **Revision actions** (Lock Rev A…, Start Rev B…) sit in the revision bar, where people look for
  them, not in ⋯.
- **Section buttons switch on edit mode themselves.** **Add supplier**, **Add photo** and **Edit
  BOM** on a part go straight to editing that section, instead of asking you to find **Edit** first.
- **Breadcrumbs** start from the tab (**Parts › Electrical › Power**). The workspace is already in
  the switcher.
- **Empty states** say what this page is for and hold the button that fills it. No empty state
  points somewhere without a link.
- **No access** says why. On workspace pages it names the admins to ask. On procedure and folder
  links it says nothing about whether the item exists (SHR-04).
- **Remembered per person and device:** last workspace, last location used for stock, label size,
  last category for new parts, list filters, the "Put in" location for made parts.
- **Confirm only what can't be undone.** Locking, voiding and completing ask. Marking obsolete
  gets an **Undo** toast instead.

## 7. Offline

Pages that need a connection (inventory, completing runs that use stock) say so on the button
itself, greyed with "Needs a connection", instead of failing after you tap.

## 8. What changes from today

| Today | Proposed |
|---|---|
| Tabs **Personal · Workspaces · Shared with me** | The workspace switcher, then **Home · Procedures · Runs · Parts · Stock · More** |
| Personal workspace at `/`, made for everyone | `/w/:id` like any other, made only on request |
| `/` shows the personal workspace | `/` goes to the last workspace used |
| Workspace page = its procedure list, plus small links to Members, Parts and Stock | Workspace **Home**, plus a **Procedures** tab with a **Runs** view |
| Locations and Low stock as separate pages | Views inside **Stock** |
| Scan only on the Search page | Scan in the top bar on phones and on Home |
| **Admin** in the top bar | In the account menu |
| Main actions at the top right on phones | In a bar above the tabs |

## 9. Changed after mapping the flows

| Change | Why (flow) |
|---|---|
| More's items show to everyone, read-only for non-admins | Decoder and member list are for everyone; anyone must be able to leave ([leave a workspace](workspace/leave-workspace.md), [decode a part number](parts/decode-a-part-number.md)) |
| Welcome leads with "paste your invite link" | People who reach it are mostly team members without their link ([first sign-in, no invite](getting-in/first-sign-in-no-invite.md)) |
| Main action in a bottom bar on phones; two actions allowed | Thumb reach in the shop; a stock item is used and moved equally often ([use stock](stock/use-stock.md), [move stock](stock/move-stock.md)) |
| Scan in the top bar on phones | Scanning is the fastest way in from anywhere in the shop ([scan a label](stock/scan-a-label.md)) |
| **Runs** view in Procedures | Leads had no way to see all open or overdue runs ([check on the team's runs](runs/check-on-the-teams-runs.md)) |
| Assigned runs from every workspace on Home | People are assigned in more than one workspace ([continue a run](runs/continue-a-run.md)) |
| Back button on run and editor pages | The only ways out were a small breadcrumb and the logo ([work on a run](runs/work-on-a-run.md)) |
| Parts tab opens on categories | IPN-11 makes the category tree the way to browse ([find a part](parts/find-a-part.md)) |
| Shared-with-me context for outsiders | They aren't members, so no workspace can be current ([share a procedure](procedures/share-a-procedure.md)) |
| Switching keeps the tab | Comparing Parts across workspaces shouldn't mean re-navigating ([switch workspace](getting-in/switch-workspace.md)) |
