-- LBL-01: QR labels encode /q/{code}, which points at a record (part, stock item or location)
-- by id, so re-filing a part never breaks a printed label.
CREATE TABLE qr_codes (
  code          TEXT PRIMARY KEY,
  workspace_id  TEXT NOT NULL REFERENCES workspaces(id),
  kind          TEXT NOT NULL CHECK (kind IN ('part', 'item', 'location')),
  record_id     TEXT NOT NULL,
  created_ms    INTEGER NOT NULL,
  UNIQUE (workspace_id, kind, record_id)
);
