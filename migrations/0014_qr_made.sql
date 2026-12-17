-- LBL-07: a label printed during a run names what the run will make (`made`,
-- `{run}/{part}/{serial or lot}`) before the stock item exists. SQLite can't widen a CHECK, so
-- the table is rebuilt with every code kept as it was: printed labels keep working.
CREATE TABLE qr_codes_new (
  code          TEXT PRIMARY KEY,
  workspace_id  TEXT NOT NULL REFERENCES workspaces(id),
  kind          TEXT NOT NULL CHECK (kind IN ('part', 'item', 'location', 'made')),
  record_id     TEXT NOT NULL,
  created_ms    INTEGER NOT NULL,
  UNIQUE (workspace_id, kind, record_id)
);
INSERT INTO qr_codes_new (code, workspace_id, kind, record_id, created_ms)
  SELECT code, workspace_id, kind, record_id, created_ms FROM qr_codes;
DROP TABLE qr_codes;
ALTER TABLE qr_codes_new RENAME TO qr_codes;
