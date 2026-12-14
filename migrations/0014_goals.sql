-- v0.3 (SCHED-01..09): goals ("2 × S00012B by 1 March") and the tasks that make them: a make
-- task per part a procedure makes, a buy task per part that's bought, and rows for what stock on
-- hand covers. A goal is numbered in its workspace (`G00001`), a task within its goal
-- (`G00001 TK2`), as runs are within a procedure. Nothing is ever deleted: a cancelled goal keeps
-- its state, and a re-plan retires rows it no longer has (`live = 0`).
CREATE TABLE goals (
  id            TEXT PRIMARY KEY,
  workspace_id  TEXT NOT NULL REFERENCES workspaces(id),
  number        INTEGER NOT NULL,
  code          TEXT NOT NULL,                   -- `G00001`
  title         TEXT NOT NULL,
  part_id       TEXT NOT NULL,                   -- in the workspace's Durable Object
  revision_id   TEXT,
  part_ipn      TEXT NOT NULL,                   -- as planned, for lists
  part_name     TEXT NOT NULL,
  qty           TEXT NOT NULL,                   -- canonical decimal
  due           TEXT NOT NULL,                   -- YYYY-MM-DD
  owner_id      TEXT REFERENCES users(id),
  state         TEXT NOT NULL DEFAULT 'active' CHECK (state IN ('active', 'done', 'cancelled')),
  use_stock     INTEGER NOT NULL DEFAULT 1,
  choices       TEXT NOT NULL DEFAULT '{}',      -- SCHED-06: {row key: make | buy | no_stock}
  planned_ms    INTEGER NOT NULL,
  created_by    TEXT NOT NULL REFERENCES users(id),
  created_ms    INTEGER NOT NULL,
  updated_ms    INTEGER NOT NULL,
  UNIQUE (workspace_id, number)
);
CREATE INDEX goals_workspace ON goals(workspace_id, state, due);

CREATE TABLE goal_tasks (
  id            TEXT PRIMARY KEY,
  goal_id       TEXT NOT NULL REFERENCES goals(id),
  key           TEXT NOT NULL,                   -- the row's BOM path, stable across re-plans
  number        INTEGER,                         -- TK number in the goal; NULL for stock rows
  position      INTEGER NOT NULL,                -- order in the plan (parents first)
  kind          TEXT NOT NULL CHECK (kind IN ('make', 'buy', 'stock')),
  part_id       TEXT NOT NULL,
  procedure_id  TEXT,                            -- make tasks with a procedure
  runs_needed   INTEGER NOT NULL DEFAULT 0,
  start         TEXT NOT NULL,                   -- YYYY-MM-DD
  end           TEXT NOT NULL,
  pinned_end    TEXT,                            -- SCHED-07: a date someone set
  owner_id      TEXT REFERENCES users(id),
  ordered_on    TEXT,                            -- SCHED-08: buy tasks
  uses_stock    INTEGER NOT NULL DEFAULT 0,      -- counted stock on hand (SCHED-03 warning)
  row_json      TEXT NOT NULL,                   -- the plan row (quantities, procedure, flags)
  live          INTEGER NOT NULL DEFAULT 1,
  updated_ms    INTEGER NOT NULL,
  UNIQUE (goal_id, key)
);
CREATE INDEX goal_tasks_goal ON goal_tasks(goal_id, position);
CREATE INDEX goal_tasks_owner ON goal_tasks(owner_id, end) WHERE live = 1 AND kind != 'stock';
CREATE INDEX goal_tasks_part ON goal_tasks(part_id) WHERE live = 1;

-- SCHED-09: a run made from a task.
ALTER TABLE runs ADD COLUMN goal_task_id TEXT REFERENCES goal_tasks(id);
CREATE INDEX runs_goal_task ON runs(goal_task_id) WHERE goal_task_id IS NOT NULL;
