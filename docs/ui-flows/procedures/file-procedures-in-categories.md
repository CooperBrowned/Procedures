# File procedures and runs under categories, or move them to another workspace

**Who:** lead / admin / solo · **How often:** occasionally (in bursts when tidying) ·
**Device:** desktop or phone · **Requirements:** PROC-03, RUN-24, IPN-05..07, WS-10, AUD-01

*(v0.3: this replaces folders, SHR-06 amended. Each folder's shares moved onto the procedures in
it when folders were retired, so nobody lost access.)*

## Starting point

The Rockets list has grown to 40 procedures. The lead wants them grouped ("Avionics", "Recovery").
The workspace already has categories for its part numbers (Parts › ⋯ › **Categories & part
numbers**), and procedures and runs are filed under the same ones.

## Today

**File a new procedure.** On the **Procedures** tab, tap into the category (rows at the top, each
with how many procedures are filed in or under it), then **New procedure**: the dialog's
**Category** is the one you're in, else the last one used on this device; **Not filed** is a
choice. Import (**⋯ → Import procedure…**) files into the category you're in.

**File or refile one.** Open it, **⋯ → Category…**, pick, **Save**. Recorded in its activity.

**Runs.** A run starts in its procedure's category. On the run, **⋯ → Category…** files it
elsewhere (or nowhere); completed runs too. The **Runs** tab's **Filters → Category** narrows the
list to a category and those under it, or **Not filed**.

**Browse.** Procedures tab: category rows, breadcrumbs back up (**All procedures › Launch vehicle ›
Avionics**), then every procedure filed in or under it. **Not filed** is a row of its own. Search
works within the workspace from the box at the top.

**To another workspace:** **⋯ → Move to another workspace**, pick one where you're an editor,
**Move**. It arrives without a category (categories belong to a workspace), and so do its runs.
A procedure that makes or uses parts is refused (WS-10).

**Taps:** file one 4 (⋯, Category…, pick, Save) · new procedure in a category 2 + 1 per level ·
**Screens:** 1 + dialog

## Edge cases

- **Viewer:** no **Category…**; browsing and the filter work.
- **No categories yet:** no category rows; the dialog says an admin sets them up.
- **Removing a category** with procedures or runs filed under it is refused, like one with parts
  (IPN-06). A new year's tree takes them along (IPN-07).
- **Offline:** filing needs a connection (the tree comes from the workspace's inventory).

## Changes needed

- [ ] File several at once (select rows, **Category…**).
- [ ] Mark procedures that reference parts as not movable across workspaces, before the move.
