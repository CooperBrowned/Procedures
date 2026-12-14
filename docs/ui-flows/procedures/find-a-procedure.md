# Find a procedure

**Who:** everyone · **How often:** daily · **Device:** either ·
**Requirements:** UI-07, PROC-02, SHR-07, WS-01, WS-11, OFF-02

## Starting point

A team member needs "Pack the main chute" before a launch, or a lead wants the procedure they wrote
last week. They know part of the title, or roughly where it lives.

## Today

**Search** (any page, `App.svelte`): tap the magnifier in the top bar, or press <kbd>/</kbd>. The
Search page (`Search.svelte`) searches as you type: **Procedures** by title in every workspace and
share you can see (up to 50, most recently changed first), then **Parts** and **Stock** per workspace. **⋯ › Show inactive**
includes inactive ones. **Scan** reads a label. Home (`/`) also has a box "Search procedures by
title" + **Search** that opens the same page.

1. Tap the magnifier (or <kbd>/</kbd>), type "chute".
2. Tap the result.

**Browse** *(v0.3)*. The **Procedures** tab (`WorkspaceProcedures.svelte`) has its own search box
(this workspace only) and browses by category like Parts (PROC-03): category rows with counts,
breadcrumbs, then the procedures filed in or under it, and a **Not filed** row. Shared items:
**Shared with me** tab. Each list has **⋯ › Show inactive**. Rows say "category · owner name"
(`ItemList.svelte`).

**Taps:** search 2 · browse 1 + 1 per category level · **Screens:** 2–4

## Problems

- **New user:** a team member browsing from `/` sees Personal, not their team. Search results show
  only "Procedure · Ana"; two "Pre-flight checklist"s from different workspaces look identical.
- Search is title-only. "Where's the one about the e-match?" fails if "e-match" is only in a step.
- **Veteran:** no recent procedures on Home; finding yesterday's procedure is a search every time.
- **Offline:** lists and searches show the last copy saved on this device (OFF-02): a list you
  opened before, or a search you already ran. A new search fails. Nothing says the results are old.

## Proposed

1. **Home → Recent**: procedures opened lately, one tap.
2. **Procedures** tab: the current workspace's folders and procedures, with the folder tree as
   breadcrumbs (**Procedures › Recovery**), **⋯ › Show inactive** remembered.
3. **Search** (magnifier or <kbd>/</kbd>): results grouped with the current workspace first, each
   row showing **workspace › folder** and the current revision ("Rev C"). Matches in step titles
   show below title matches, with the step: "Step 4: Check e-match continuity".

**Taps:** Recent 1 · browse 2 (+1 per folder) · search 2 (new user and veteran)

**Veteran shortcuts:** <kbd>/</kbd> from anywhere; Recent; <kbd>Enter</kbd> opens the top result.

## Edge cases

- **Outsider** (only shared items): the switcher's **Shared with me** is their list; search
  still finds them.
- **Inactive:** hidden unless **⋯ › Show inactive** is on; a direct URL still opens it (PROC-02).
- **Empty:** "No procedures match "chute"." plus "Show inactive" if any inactive match.
- **Offline:** "Offline: showing what's saved on this device" above lists; search falls back to
  filtering procedures cached on the device by title.

## Changes needed

- [ ] Workspace and folder path, and current revision, in search results (`/api/search` returns
      them; `Search.svelte`, `ItemList.svelte`).
- [ ] Current workspace first in results.
- [ ] Search step titles too (server: `library.rs` `search`; index on node titles).
- [ ] Recent procedures on Home (new Home; `recentItems` already exists for runs).
- [ ] Offline notice on search and lists.
