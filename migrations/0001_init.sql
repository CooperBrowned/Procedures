-- Procedures D1 schema v1. Global index only: run event logs live in Run Durable Objects,
-- draft CRDT documents live in Draft Durable Objects, image bytes live in R2.
-- All times are UTC epoch milliseconds (SYNC-07). All IDs are UUIDv7 text (OFF-04).
-- Nothing is ever hard-deleted: delete triggers below enforce it (REV-08, RUN-05, AUD-03).

PRAGMA foreign_keys = ON;

-- §4 Organizations -------------------------------------------------------------------------

CREATE TABLE orgs (
  id          TEXT PRIMARY KEY,
  name        TEXT NOT NULL,
  created_ms  INTEGER NOT NULL
);

-- ORG-01: exact domains; a domain belongs to at most one org (PRIMARY KEY).
CREATE TABLE org_domains (
  domain      TEXT PRIMARY KEY COLLATE NOCASE,
  org_id      TEXT NOT NULL REFERENCES orgs(id)
);
CREATE INDEX org_domains_org ON org_domains(org_id);

-- §3 Accounts ------------------------------------------------------------------------------

CREATE TABLE users (
  id            TEXT PRIMARY KEY,
  google_sub    TEXT NOT NULL UNIQUE,          -- AUTH-04 identity key
  email         TEXT NOT NULL COLLATE NOCASE,  -- AUTH-07 refreshed on each sign-in
  email_domain  TEXT NOT NULL COLLATE NOCASE,
  display_name  TEXT NOT NULL,
  org_id        TEXT REFERENCES orgs(id),      -- ORG-04 recomputed on sign-in and domain changes
  is_admin      INTEGER NOT NULL DEFAULT 0,    -- ORG-05
  created_ms    INTEGER NOT NULL,
  last_login_ms INTEGER NOT NULL
);
CREATE INDEX users_email ON users(email);
CREATE INDEX users_domain ON users(email_domain);
CREATE INDEX users_org ON users(org_id);

-- AUTH-06: only the SHA-256 of the session token is stored.
CREATE TABLE sessions (
  token_hash    TEXT PRIMARY KEY,
  user_id       TEXT NOT NULL REFERENCES users(id),
  created_ms    INTEGER NOT NULL,
  expires_ms    INTEGER NOT NULL,
  last_seen_ms  INTEGER NOT NULL
);
CREATE INDEX sessions_user ON sessions(user_id);

-- §5 Folders, procedures, sharing ---------------------------------------------------------

CREATE TABLE folders (
  id          TEXT PRIMARY KEY,
  name        TEXT NOT NULL,
  parent_id   TEXT REFERENCES folders(id),     -- NULL = owner's My Procedures root
  owner_id    TEXT NOT NULL REFERENCES users(id),
  inactive    INTEGER NOT NULL DEFAULT 0,
  created_ms  INTEGER NOT NULL,
  updated_ms  INTEGER NOT NULL
);
CREATE INDEX folders_parent ON folders(parent_id);
CREATE INDEX folders_owner ON folders(owner_id);

CREATE TABLE procedures (
  id           TEXT PRIMARY KEY,
  title        TEXT NOT NULL,
  description  TEXT NOT NULL DEFAULT '',
  folder_id    TEXT REFERENCES folders(id),    -- NULL = owner's My Procedures root
  owner_id     TEXT NOT NULL REFERENCES users(id),
  inactive     INTEGER NOT NULL DEFAULT 0,     -- PROC-02
  created_ms   INTEGER NOT NULL,
  updated_ms   INTEGER NOT NULL
);
CREATE INDEX procedures_folder ON procedures(folder_id);
CREATE INDEX procedures_owner ON procedures(owner_id);
CREATE INDEX procedures_title ON procedures(title COLLATE NOCASE);

-- SHR-01/02/03. subject_kind: user | email (pending) | org | everyone.
CREATE TABLE grants (
  id             TEXT PRIMARY KEY,
  resource_type  TEXT NOT NULL CHECK (resource_type IN ('procedure', 'folder')),
  resource_id    TEXT NOT NULL,
  subject_kind   TEXT NOT NULL CHECK (subject_kind IN ('user', 'email', 'org', 'everyone')),
  subject_id     TEXT NOT NULL DEFAULT '',     -- '' for everyone
  role           TEXT NOT NULL CHECK (role IN ('viewer', 'editor')),
  created_by     TEXT NOT NULL REFERENCES users(id),
  created_ms     INTEGER NOT NULL,
  CHECK (subject_kind != 'everyone' OR role = 'viewer'),
  UNIQUE (resource_type, resource_id, subject_kind, subject_id)
);
CREATE INDEX grants_resource ON grants(resource_type, resource_id);
CREATE INDEX grants_subject ON grants(subject_kind, subject_id);

-- SHR-04 [ASSUMED] in-app notice to the owner.
CREATE TABLE access_requests (
  id             TEXT PRIMARY KEY,
  resource_type  TEXT NOT NULL,
  resource_id    TEXT NOT NULL,
  requester_id   TEXT NOT NULL REFERENCES users(id),
  created_ms     INTEGER NOT NULL,
  resolved_ms    INTEGER
);
CREATE INDEX access_requests_resource ON access_requests(resource_type, resource_id);

-- §6 Revisions -----------------------------------------------------------------------------

CREATE TABLE revisions (
  id            TEXT PRIMARY KEY,
  procedure_id  TEXT NOT NULL REFERENCES procedures(id),
  letter_index  INTEGER NOT NULL,              -- REV-03: 0 = A
  letter        TEXT NOT NULL,
  state         TEXT NOT NULL CHECK (state IN ('draft', 'locked')),
  inactive      INTEGER NOT NULL DEFAULT 0,    -- REV-08
  content_json  TEXT,                          -- set at lock (canonical form); drafts live in the Draft DO
  content_hash  TEXT,                          -- REV-06
  created_by    TEXT NOT NULL REFERENCES users(id),
  created_ms    INTEGER NOT NULL,
  locked_by     TEXT REFERENCES users(id),
  locked_ms     INTEGER,
  CHECK (state = 'draft' OR (content_json IS NOT NULL AND content_hash IS NOT NULL AND locked_ms IS NOT NULL)),
  UNIQUE (procedure_id, letter_index)
);
-- REV-01: at most one active draft per procedure.
CREATE UNIQUE INDEX revisions_one_draft ON revisions(procedure_id) WHERE state = 'draft' AND inactive = 0;

-- REV-05: locked revisions are immutable, enforced in the database as well as the Worker.
CREATE TRIGGER revisions_locked_immutable
BEFORE UPDATE ON revisions
WHEN OLD.state = 'locked' AND (
  NEW.state IS NOT OLD.state OR NEW.content_json IS NOT OLD.content_json OR
  NEW.content_hash IS NOT OLD.content_hash OR NEW.letter_index IS NOT OLD.letter_index OR
  NEW.procedure_id IS NOT OLD.procedure_id OR NEW.locked_ms IS NOT OLD.locked_ms
)
BEGIN
  SELECT RAISE(ABORT, 'locked revision is immutable');
END;

-- §8 Runs (index mirror of Run DO state for lists and filters, RUN-08) ---------------------

CREATE TABLE runs (
  id                  TEXT PRIMARY KEY,
  procedure_id        TEXT NOT NULL REFERENCES procedures(id),
  revision_id         TEXT NOT NULL REFERENCES revisions(id),
  content_hash        TEXT NOT NULL,           -- RUN-02
  name                TEXT NOT NULL,
  state               TEXT NOT NULL CHECK (state IN ('open', 'completed')),
  inactive            INTEGER NOT NULL DEFAULT 0,
  created_by          TEXT NOT NULL REFERENCES users(id),
  created_ms          INTEGER NOT NULL,
  deadline_ms         INTEGER,
  deadline_tz         TEXT,
  completed_by        TEXT REFERENCES users(id),
  completed_ms        INTEGER,
  progress_total      INTEGER NOT NULL DEFAULT 0,
  progress_completed  INTEGER NOT NULL DEFAULT 0,
  progress_skipped    INTEGER NOT NULL DEFAULT 0,
  issue_count         INTEGER NOT NULL DEFAULT 0,
  updated_ms          INTEGER NOT NULL
);
CREATE INDEX runs_procedure ON runs(procedure_id, created_ms DESC);
CREATE INDEX runs_revision ON runs(revision_id);

-- RUN-07: a completed run never goes back to open.
CREATE TRIGGER runs_no_reopen
BEFORE UPDATE OF state ON runs
WHEN OLD.state = 'completed' AND NEW.state != 'completed'
BEGIN
  SELECT RAISE(ABORT, 'completed run cannot be reopened');
END;

CREATE TABLE run_assignees (
  run_id   TEXT NOT NULL REFERENCES runs(id),
  user_id  TEXT NOT NULL REFERENCES users(id),
  PRIMARY KEY (run_id, user_id)
);
CREATE INDEX run_assignees_user ON run_assignees(user_id);

-- §11 Images -------------------------------------------------------------------------------

-- IMG-06: content-addressed and immutable. R2 key = sha256.
CREATE TABLE images (
  sha256         TEXT PRIMARY KEY,
  variant        TEXT NOT NULL CHECK (variant IN ('compressed', 'thumb', 'full')),
  mime           TEXT NOT NULL,
  bytes          INTEGER NOT NULL,
  width          INTEGER,
  height         INTEGER,
  metadata_json  TEXT,                         -- IMG-05a
  uploaded_by    TEXT NOT NULL REFERENCES users(id),
  uploaded_ms    INTEGER NOT NULL
);

-- IMG-07: which procedures (and therefore which viewers) an image is reachable from.
CREATE TABLE image_refs (
  sha256        TEXT NOT NULL REFERENCES images(sha256),
  procedure_id  TEXT NOT NULL REFERENCES procedures(id),
  PRIMARY KEY (sha256, procedure_id)
);
CREATE INDEX image_refs_procedure ON image_refs(procedure_id);

-- §12 Audit --------------------------------------------------------------------------------

CREATE TABLE audit_log (
  id             INTEGER PRIMARY KEY AUTOINCREMENT,
  ts_ms          INTEGER NOT NULL,
  actor_user_id  TEXT,                         -- NULL for system actions
  action         TEXT NOT NULL,
  target_type    TEXT NOT NULL,
  target_id      TEXT NOT NULL,
  procedure_id   TEXT,                         -- AUD-02 scope
  details_json   TEXT NOT NULL DEFAULT '{}'
);
CREATE INDEX audit_procedure ON audit_log(procedure_id, id);
CREATE INDEX audit_actor ON audit_log(actor_user_id, id);

-- AUD-03: append-only.
CREATE TRIGGER audit_no_update BEFORE UPDATE ON audit_log
BEGIN SELECT RAISE(ABORT, 'audit log is append-only'); END;
CREATE TRIGGER audit_no_delete BEFORE DELETE ON audit_log
BEGIN SELECT RAISE(ABORT, 'audit log is append-only'); END;

-- §16 Rate limits (SEC-06) -----------------------------------------------------------------

CREATE TABLE rate_limits (
  key              TEXT PRIMARY KEY,
  window_start_ms  INTEGER NOT NULL,
  count            INTEGER NOT NULL
);

-- No hard deletes of records (REV-08, RUN-05, PROC-02) ------------------------------------

CREATE TRIGGER procedures_no_delete BEFORE DELETE ON procedures
BEGIN SELECT RAISE(ABORT, 'procedures are never deleted; mark inactive'); END;
CREATE TRIGGER revisions_no_delete BEFORE DELETE ON revisions
BEGIN SELECT RAISE(ABORT, 'revisions are never deleted; mark inactive'); END;
CREATE TRIGGER runs_no_delete BEFORE DELETE ON runs
BEGIN SELECT RAISE(ABORT, 'runs are never deleted; mark inactive'); END;
CREATE TRIGGER folders_no_delete BEFORE DELETE ON folders
BEGIN SELECT RAISE(ABORT, 'folders are never deleted; mark inactive'); END;
CREATE TRIGGER images_no_delete BEFORE DELETE ON images
BEGIN SELECT RAISE(ABORT, 'images are never deleted'); END;

-- ORG-02 seed: exactly one org.
INSERT INTO orgs (id, name, created_ms) VALUES ('0192b0a0-0000-7000-8000-000000000001', 'University of Maryland', 1761091200000);
INSERT INTO org_domains (domain, org_id) VALUES
  ('umd.edu', '0192b0a0-0000-7000-8000-000000000001'),
  ('terpmail.umd.edu', '0192b0a0-0000-7000-8000-000000000001');
