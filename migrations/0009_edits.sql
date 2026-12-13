-- UI-08: who last edited each procedure or worked on each run, and when, for the lists' "by me"
-- orders. One row per person per procedure or run, kept in step by the Worker (procedure and
-- revision changes), the Draft DO (editing sessions) and the Run DO (every recorded event).
CREATE TABLE edits (
  kind     TEXT NOT NULL CHECK (kind IN ('procedure', 'run')),
  id       TEXT NOT NULL,
  user_id  TEXT NOT NULL,
  ms       INTEGER NOT NULL,
  PRIMARY KEY (kind, id, user_id)
);
CREATE INDEX edits_by_id ON edits(kind, id, ms);

-- What the database already knows. Draft editing sessions and step recordings before this
-- migration live only in their Durable Objects and aren't counted.
INSERT INTO edits (kind, id, user_id, ms)
  SELECT 'procedure', procedure_id, actor_user_id, MAX(ts_ms) FROM audit_log
  WHERE procedure_id IS NOT NULL AND actor_user_id IS NOT NULL
    AND target_type IN ('procedure', 'revision') AND action NOT LIKE '%.exported'
  GROUP BY procedure_id, actor_user_id;

INSERT INTO edits (kind, id, user_id, ms)
  SELECT 'run', id, user_id, MAX(ms) FROM (
    SELECT target_id AS id, actor_user_id AS user_id, ts_ms AS ms FROM audit_log
      WHERE target_type = 'run' AND actor_user_id IS NOT NULL AND action NOT LIKE '%.exported'
    UNION ALL SELECT run_id, by_user, created_ms FROM run_comments
    UNION ALL SELECT id, created_by, created_ms FROM runs
    UNION ALL SELECT id, completed_by, completed_ms FROM runs WHERE completed_by IS NOT NULL AND completed_ms IS NOT NULL
  )
  GROUP BY id, user_id;
