-- UI-09: when each person last opened each procedure, so Home's Recent is the same on every
-- device (it was kept on the device). One row per person per procedure.
CREATE TABLE views (
  kind     TEXT NOT NULL CHECK (kind IN ('procedure')),
  id       TEXT NOT NULL,
  user_id  TEXT NOT NULL,
  ms       INTEGER NOT NULL,
  PRIMARY KEY (kind, id, user_id)
);
CREATE INDEX views_by_user ON views(user_id, kind, ms);
