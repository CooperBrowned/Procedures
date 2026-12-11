-- §20 Workspaces (v0.3). Every folder and procedure belongs to a workspace. Each user has a
-- personal workspace (WS-03) that replaces My Procedures; existing items move into their
-- owner's personal workspace. Workspaces are never deleted (WS-09).

CREATE TABLE workspaces (
  id                 TEXT PRIMARY KEY,
  name               TEXT NOT NULL,
  personal_owner_id  TEXT UNIQUE REFERENCES users(id),   -- WS-03; NULL for shared workspaces
  archived           INTEGER NOT NULL DEFAULT 0,          -- WS-09
  created_by         TEXT NOT NULL REFERENCES users(id),
  created_ms         INTEGER NOT NULL,
  updated_ms         INTEGER NOT NULL,
  CHECK (personal_owner_id IS NULL OR archived = 0)
);

-- WS-04/05. A member is a user, or an email that hasn't signed in yet (pending, as SHR-03).
CREATE TABLE workspace_members (
  id            TEXT PRIMARY KEY,
  workspace_id  TEXT NOT NULL REFERENCES workspaces(id),
  user_id       TEXT REFERENCES users(id),
  email         TEXT COLLATE NOCASE,
  role          TEXT NOT NULL CHECK (role IN ('admin', 'editor', 'viewer')),
  added_by      TEXT REFERENCES users(id),
  created_ms    INTEGER NOT NULL,
  CHECK ((user_id IS NULL) != (email IS NULL))
);
CREATE UNIQUE INDEX workspace_members_user ON workspace_members(workspace_id, user_id) WHERE user_id IS NOT NULL;
CREATE UNIQUE INDEX workspace_members_email ON workspace_members(workspace_id, email) WHERE email IS NOT NULL;
CREATE INDEX workspace_members_by_user ON workspace_members(user_id);
CREATE INDEX workspace_members_by_email ON workspace_members(email);

-- WS-06. Only the SHA-256 of the link token is stored, like sessions.
CREATE TABLE invite_links (
  id            TEXT PRIMARY KEY,
  workspace_id  TEXT NOT NULL REFERENCES workspaces(id),
  token_hash    TEXT NOT NULL UNIQUE,
  role          TEXT NOT NULL CHECK (role IN ('editor', 'viewer')),
  expires_ms    INTEGER,
  max_uses      INTEGER CHECK (max_uses IS NULL OR max_uses > 0),
  uses          INTEGER NOT NULL DEFAULT 0,
  domain        TEXT COLLATE NOCASE,
  created_by    TEXT NOT NULL REFERENCES users(id),
  created_ms    INTEGER NOT NULL,
  revoked_ms    INTEGER
);
CREATE INDEX invite_links_workspace ON invite_links(workspace_id);

CREATE TRIGGER workspaces_no_delete BEFORE DELETE ON workspaces
BEGIN SELECT RAISE(ABORT, 'workspaces are archived, never deleted'); END;

ALTER TABLE folders ADD COLUMN workspace_id TEXT REFERENCES workspaces(id);
ALTER TABLE procedures ADD COLUMN workspace_id TEXT REFERENCES workspaces(id);

-- Personal workspaces, with the user as the only (admin) member, for existing users who have
-- something at the top of My Procedures to put in one. Nobody else gets one until they ask
-- (WS-03 v0.4); new people mostly join a team's workspace.
INSERT INTO workspaces (id, name, personal_owner_id, created_by, created_ms, updated_ms)
SELECT lower(hex(randomblob(16))), 'Personal', u.id, u.id, u.created_ms, u.created_ms FROM users u
WHERE EXISTS (SELECT 1 FROM folders f WHERE f.owner_id = u.id AND f.parent_id IS NULL)
   OR EXISTS (SELECT 1 FROM procedures p WHERE p.owner_id = u.id AND p.folder_id IS NULL);

INSERT INTO workspace_members (id, workspace_id, user_id, role, added_by, created_ms)
SELECT lower(hex(randomblob(16))), w.id, w.personal_owner_id, 'admin', w.personal_owner_id, w.created_ms
FROM workspaces w WHERE w.personal_owner_id IS NOT NULL;

-- Top-level items go to their owner's personal workspace; nested items follow their top folder.
UPDATE folders SET workspace_id = (SELECT id FROM workspaces WHERE personal_owner_id = folders.owner_id) WHERE parent_id IS NULL;
-- Folders nest at most 32 deep (acl::MAX_FOLDER_DEPTH); repeat until every level is filled.
WITH RECURSIVE tops(id, ws, depth) AS (
  SELECT id, workspace_id, 0 FROM folders WHERE parent_id IS NULL
  UNION ALL
  SELECT f.id, t.ws, t.depth + 1 FROM folders f JOIN tops t ON f.parent_id = t.id WHERE t.depth < 40
)
UPDATE folders SET workspace_id = (SELECT ws FROM tops WHERE tops.id = folders.id) WHERE workspace_id IS NULL;
UPDATE procedures SET workspace_id = COALESCE(
  (SELECT workspace_id FROM folders WHERE folders.id = procedures.folder_id),
  (SELECT id FROM workspaces WHERE personal_owner_id = procedures.owner_id));

CREATE INDEX folders_workspace ON folders(workspace_id, parent_id);
CREATE INDEX procedures_workspace ON procedures(workspace_id, folder_id);
