# Organize procedures into folders, or move them to another workspace

**Who:** lead / admin / solo · **How often:** occasionally (in bursts when tidying) ·
**Device:** desktop · **Requirements:** SHR-06, SHR-01, WS-01, WS-10, AUD-01

## Starting point

The Rockets list has grown to 40 procedures. The lead wants folders ("Avionics", "Recovery") and to
put things in them. Sometimes a procedure written in a personal workspace should move to the team.

## Today

**Create a folder.** Solo from `/`: **⋯ → New folder**, type **Name**, **Create** (`Home.svelte`).
Team member: **Workspaces** → **Rockets** → **⋯ → New folder** → **Create** (`Workspace.svelte`).
Inside a folder, the same from the folder's **⋯** (`Folder.svelte`). Rename: folder **⋯ → Rename**.

**Move a procedure or folder.** Open it, then **⋯ → Move** (`Procedure.svelte` / `Folder.svelte`).
The dialog (`MoveDialog.svelte`) "Move "Arm the flight computer"" opens at the current workspace,
says "Currently in …", lists its folders, and has **+ New folder here**.

1. Tap a folder (and its subfolders as needed).
2. Tap **Move to Avionics**. "It's already here." if nothing would change.

**To another workspace:** tap **All workspaces** in the dialog's trail, pick the workspace (only
ones where you're an editor), optionally a folder, then **Move to Rockets**. A notice says members
of the old workspace lose access unless shared directly; a folder takes its contents along. A
procedure that makes or uses parts is refused: "This procedure makes or uses parts from its
workspace, so it can't move to another one." (WS-10)

**Taps:** new folder 3 solo · 5 team. Move 5 solo · 7 team. Across workspaces 6 solo · 8 team. · **Screens:** 2–3 + dialog

## Problems

- **New user:** fine. The dialog is clear and the cross-workspace warning is good.
- **Veteran:** one item at a time. Filing 20 procedures is 20 × (open, ⋯, Move, folder, Move to).
  No drag and drop, no multi-select, and the dialog doesn't remember the last folder used.
- The WS-10 refusal comes only after picking the destination.
- **New folder** is buried in **⋯** on the list it belongs to.

## Proposed

1. **Procedures** tab. **⋯ → New folder** (keep it under **⋯**: it's occasional), or **+ New folder
   here** inside the move dialog.
2. To file one item: open it → **⋯ → Move**. The dialog lists **Recent destinations** at the top
   (last three folders), then the browser as today.
3. To file many (desktop): **Select** in the list's **⋯**, tick rows, **Move 6 items…** opens the
   same dialog. Dragging rows onto a folder in the list also works.
4. Across workspaces: same dialog, **All workspaces** at the top. Procedures that can't move
   (WS-10) are flagged before you pick, not after.

**Taps:** move one 6 (new user, via Procedures tab) · 4 (veteran, recent destination).
Many: ~3 + 1 per item ticked.

**Veteran shortcuts:** multi-select, drag onto a folder, recent destinations.

## Edge cases

- **Viewer:** no **New folder** or **Move**.
- **Outsider** with an editor share on a folder: the dialog starts at **All workspaces** with
  **Shared with me** folders (as today).
- **Empty** list: the empty state offers **New procedure** and **New folder**.
- **Offline:** moves need a connection; disable with a reason.
- **Phone:** move one at a time is fine; no drag.

## Changes needed

- [ ] Recent destinations in `MoveDialog.svelte` (stored per device).
- [ ] Multi-select and bulk move in the procedure list (`ItemList.svelte`, a bulk move API or a
      loop over `library.move`).
- [ ] Drag a row onto a folder (desktop) in `ItemList.svelte`.
- [ ] Mark items that reference parts as not movable across workspaces, before the move.
