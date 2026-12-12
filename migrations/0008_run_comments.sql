-- Comments from runs, per step, so the editor can show what people said about a step in
-- earlier runs while the next revision is written. The run's Durable Object is the record;
-- this is a copy it keeps in step (like the runs row). Step ids carry over from revision to
-- revision (REV-02), so node_id matches the same step in a later draft.
CREATE TABLE run_comments (
  id            TEXT PRIMARY KEY,            -- the comment's id
  run_id        TEXT NOT NULL REFERENCES runs(id),
  procedure_id  TEXT NOT NULL REFERENCES procedures(id),
  node_id       TEXT NOT NULL,
  by_user       TEXT NOT NULL,
  text          TEXT NOT NULL,               -- the latest version
  edited        INTEGER NOT NULL DEFAULT 0,
  images        TEXT NOT NULL DEFAULT '[]',  -- JSON [{sha256, thumb_sha256, full_sha256}]
  hidden        INTEGER NOT NULL DEFAULT 0,
  created_ms    INTEGER NOT NULL
);
CREATE INDEX run_comments_procedure ON run_comments(procedure_id, node_id);

-- Runs from before this table have their comments copied in the first time someone opens the
-- editor for their procedure. New runs start copied.
ALTER TABLE runs ADD COLUMN comments_indexed INTEGER NOT NULL DEFAULT 0;
