# Draft: the Schedule tab (goals, a Gantt of what makes them, and their runs)

*Status: **paused 2026-12-14**: too much for now. Reviewed (answers to Q1–Q8 at the end). The
work so far is on the branch `schedule-wip`: the plan engine (`procedures-core` `inv/schedule.rs`,
unit-tested), migration 0014 (goals, tasks, `runs.goal_task_id`), the goals API with integration
tests (`tests/goals.test.ts`, passing), and the start of the web (API client, the Schedule tab).
Not started: the Schedule list page, New goal dialog, goal page/Gantt, tasks → runs, Home and part
page links. Numbering decided: goals `G00001` (G reserved from part letters), tasks numbered in
their goal like runs, `G00001 TK2`. In the meantime the part page has a build timeline (how long one
would take from today), which reuses the plan engine.*

## Tasks that aren't builds (asked 2026-12-14, for when this resumes)

Goals also need tasks no procedure makes: analysis, a design review, a test campaign, waiting on
a launch window. The approach that fits the rest: a third task kind, **custom**, next to make and
buy. You add it by hand to a goal (or under any task, so it sits in the BOM tree where it
belongs, e.g. "FEA of the fin can" under the fin can). It has a title, an owner, a duration in
days, optional hands-on hours and optional notes or a link. It's scheduled like the others: it
ends when its parent starts, or on a pinned date, and the tasks under it end before it starts. A
re-plan keeps it because it isn't part of the BOM expansion: its key is its own id, and its parent
key ties it into the tree. It's done when someone marks it done, since there's no run to complete.
Later, it could point at a procedure without being a run of it (a "how we do the analysis"
document), or at a document.

## The idea in one paragraph

You say **"I want 2 × Flight computer (S00012B) by 1 March"**. That is a **goal**. The app reads the
part's BOM down to the bottom, finds which procedure makes each designed part (MAKE-01) and what
must be bought, and lays it out **backwards from the date**: the final assembly ends on 1 March, the
sub-assemblies end when it starts, bought parts must arrive before the run that uses them. You see it
as a Gantt chart. Each bar is a **task**: "run P00007A twice, Avery, due 20 Feb" or "order 40 ×
C00013 by 2 Feb (14-day lead time)". A task turns into runs with one tap; the runs are filed under
the goal, with their deadline and assignee filled in. The goal shows its progress from its runs.

Everything it needs is already stored: BOMs, which procedure revision makes which part (outputs),
**build time** per procedure revision and per designed part (MAKE-11, kept "for the future schedule
view"), and **lead time** on supplier listings (PART-09). Stock on hand comes from Stock.

## What you see

**Schedule tab** (between Runs and Parts). A list of the workspace's goals: title, part and
quantity, due date, owner, a progress bar, and a flag when it's late or at risk. Filters like the
other lists: search, **Filters** (Mine, Late, Done), **Sort** (due date first). **New goal**.

**New goal** dialog:
1. Part (search or scan; a designed part, a recipe, or anything with a procedure that makes it),
   revision (latest locked by default), quantity, due date.
2. Owner (you by default) and an optional title ("Flight 3 avionics").
3. **Plan** shows the tree it worked out before you create anything (see below), with what's in
   stock subtracted. You can change any line before **Create goal**.

**A goal's page** (`/w/{ws}/schedule/{id}`), Gantt on desktop:

```
                                Feb 1      Feb 8      Feb 15     Feb 22     Mar 1
Flight computer ×2 (S00012B)                                                │ due
├─ Assemble FC  P00007A ×2 runs   AL  ............................[████████]│
│  ├─ Populate board  P00004A ×2   JK  ..................[██████]           │
│  │  ├─ PCB C00013 ×2  buy        AL  [order by Feb 1 ◆ 14 d ············]  │
│  │  └─ MCU C00014 ×2  in stock ✓                                          │
│  └─ Machine enclosure P00009B ×1 JK  .........[████]                       │
└─ Conformal coat (material)  M00005  in stock ✓                            │
                         today ▲
```

- One row per task, indented by the BOM. Bars: **make** tasks (a procedure, N runs; length = build
  time), **buy** tasks (a diamond on the order-by date, a thin line through the lead time).
- Each row shows its **owner** (initials chip; tap to change) and its state: *planned*, *runs
  open (2/3 steps…)*, *done*, *late* (red: its start date has passed and it isn't started).
- A vertical **today** line and the **due** line. Slack shows as the gap before a bar.
- **Phone**: no Gantt. The same tasks as a list grouped by week ("This week", "Next week",
  "Feb 15–21"…), each row with its dates, owner chip and state. Same actions.

**Actions on a task** (its row's ⋯, or select several):
- **Create runs**: makes the task's N runs now, each with the deadline = the task's end date,
  assigned to the task's owner, named "for Flight 3 avionics", filed under the goal's category, and
  linked to the goal. They show in Runs like any other run, with a "Goal: Flight 3 avionics" link.
- **Change owner**, **Change dates** (pin a date; the tasks under it re-plan around it),
  **Make instead / Buy instead**, **Use stock / Make all**.
- **Mark ordered** (buy tasks): a date, so the bar shows it's on its way. (No purchase orders:
  they're a later feature, D57.)

**On the goal**: **Create all runs**, **Move due date** (re-plans every task not yet started and
asks whether to move the deadlines of runs already created), **Re-plan** (if the BOM or
procedures changed since), **Mark done**, **Cancel** (asks what to do with its open runs).

**Elsewhere**:
- **Home**: "Your tasks" (tasks you own starting this week or late), above Drafts in progress.
- **Run page**: "Goal: Flight 3 avionics · task 2 of 6" in the header meta, linking back.
- **Part page**: "Goals: 2 × due Mar 1" in its Used in section.

## How the plan is worked out

1. **Expand** the part's BOM (the locked revision's), multiplying quantities down the tree.
   Recipes expand into their ingredients (as MAKE-02 does).
2. For each line: **in stock** (enough on hand, Q3) → done, no task. **Designed** (or preferred
   *make*) → a **make** task with the procedure whose locked revision outputs that part revision
   (if several do, the one used most recently; you can pick another). Runs needed = ⌈quantity ÷
   that procedure's output per run⌉. **Catalogue / raw / preferred buy** → a **buy** task with the
   preferred supplier's lead time.
3. **Schedule backwards** from the due date: a task ends when its parent starts; a make task lasts
   the part's **lead time** (elapsed days, curing and waiting included) if it has one, else its
   hands-on **build hours** (runs × the procedure's build time) turned into days at 8 h a day,
   7 days a week (Q4), whichever is longer; a buy task's order-by date is its need date minus the
   lead time. Several children of one parent all end at the parent's start (as late as possible;
   ALAP). Anything whose start is already past is **late by N days**, shown in red, and the goal
   shows "at risk: 3 tasks late".
4. The plan is **saved** with the goal (a snapshot), so a later BOM edit doesn't silently change
   it. The goal says "The BOM changed since this was planned" with **Re-plan**.

Not in the first version (noted so it isn't designed out): people's capacity and levelling (two
tasks for one person on the same day just overlap), holidays, dependencies other than the BOM,
splitting a task across several people, sharing stock fairly between goals (Q3).

## Where it lives (for me)

- D1: `goals` (workspace, part + revision, quantity, due date + timezone, owner, title, state,
  category, planned-at) and `goal_tasks` (goal, parent task, kind make/buy, part + revision,
  procedure, quantity, runs needed, start/end dates, pinned?, owner, ordered-on). `runs.goal_task_id`
  links runs. Audit for every change (AUD-01); nothing hard-deleted.
- The **expansion** runs in the workspace's Durable Object (it has the BOMs, stock and which
  procedures make what), like the existing build check. The **scheduling** is pure code in
  `procedures-core`, so it's unit-tested without a server.
- The Gantt is plain SVG/CSS (no chart library), text in text nodes (SEC-03).
- Requirements: a new §26 Schedule (SCHED-01…), plus amendments to RUN-03 (a run may belong to a
  goal task) and UI-02 (the tab). UI flows: plan a goal, turn tasks into runs, see my tasks, move a
  due date.

## Rough size

Bigger than categories + folder removal, smaller than inventory. Four steps, each shippable:
1. Goals and the plan (expansion + backward schedule + New goal + the goal page as a list).
2. The Gantt (desktop) and week list (phone), owners, states.
3. Tasks → runs (one, several, all), run ↔ goal links, deadlines kept in step.
4. Home "Your tasks", part page "Goals", re-plan, cancel, docs and audit screenshots.

## Decisions (answered 2026-12-14)

- **Q1** Name: **Goal**.
- **Q2** One owner per task (its runs are assigned to them); the goal has its own owner.
- **Q3** Subtract stock on hand when planning, don't reserve it, warn when two goals count the
  same stock.
- **Q4** Lead time is elapsed time (bought: the supplier's; made: the part's own, when given);
  build time is hands-on hours. The calendar is 7-day weeks of 8 hours, used only to turn build
  hours into days when a made part has no lead time. Hands-on hours are also shown per task (and
  totalled per owner), so a later version can warn when one person has too much on a day.
- **Q5** Runs are created only when you tap **Create runs**.
- **Q6** Bought parts are buy tasks with an order-by date and **Mark ordered**; no purchasing.
- **Q7** No goals inside goals in the first version.
- **Q8** Workspace editors create goals; viewers see the schedule.

### Original questions


- **Q1 Name.** *Goal* (what you called it), *Build*, or *Work order* (the usual
  manufacturing word). Default: **Goal**.
- **Q2 Who's in charge.** One owner per task (the runs are assigned to them), the goal has its
  own owner who sees everything. Default: **yes, both**.
- **Q3 Stock on hand.** Subtract what's in stock when planning (shown as "in stock ✓", editable
  per line), without reserving it, so two goals can count the same stock; the plan warns when
  that happens. Or always make everything. Default: **subtract, don't reserve, warn**.
- **Q4 Working time.** Build hours → days at **8 h per working day, Mon–Fri**, a workspace
  setting. Or plain calendar days. Default: **8 h, Mon–Fri**.
- **Q5 When runs are made.** Only when you tap Create runs (tasks are just a plan until then),
  or all at once when the goal is created. Default: **when you tap** (runs reserve serial numbers
  and show in everyone's Runs list, so making them early adds noise).
- **Q6 Bought parts.** Shown as buy tasks with an order-by date and **Mark ordered**, no
  purchasing. Default: **yes**.
- **Q7 Goals inside goals.** A goal for a sub-assembly that a bigger goal also needs (e.g. "spare
  avionics" and "Flight 3")? First version: no; each goal plans its own tree. Default: **no**.
- **Q8 Who can make goals.** Workspace editors; viewers see the schedule. Default: **editors**.
