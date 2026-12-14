-- v0.3 (PROC-11, RUN-15, SHR-06 amended): procedures and runs can be filed under their
-- workspace's categories (the current year's tree, IPN-05), and folders are retired.
--
-- Folders are never deleted (SEC: nothing is hard-deleted): they stay in their table, marked
-- inactive and unused. Before that, everything a folder gave is moved onto the procedures
-- inside it, so nobody loses access: each share on a folder (or a folder above it) becomes the
-- same share on the procedure, the higher role winning, and the owner of each such folder
-- becomes an editor of the procedure (folder owners were editors of their contents, §5.1).

ALTER TABLE procedures ADD COLUMN category_id TEXT;
ALTER TABLE runs ADD COLUMN category_id TEXT;
CREATE INDEX procedures_category ON procedures(workspace_id, category_id);
CREATE INDEX runs_category ON runs(category_id);

WITH RECURSIVE up(procedure_id, procedure_owner, folder_id, depth) AS (
  SELECT id, owner_id, folder_id, 0 FROM procedures WHERE folder_id IS NOT NULL
  UNION ALL
  SELECT up.procedure_id, up.procedure_owner, f.parent_id, up.depth + 1
  FROM up JOIN folders f ON f.id = up.folder_id
  WHERE f.parent_id IS NOT NULL AND up.depth < 32
),
given(procedure_id, subject_kind, subject_id, role, created_by, created_ms) AS (
  SELECT up.procedure_id, g.subject_kind, g.subject_id, g.role, g.created_by, g.created_ms
  FROM up JOIN grants g ON g.resource_type = 'folder' AND g.resource_id = up.folder_id
  WHERE NOT (g.subject_kind = 'user' AND g.subject_id = up.procedure_owner)
  UNION ALL
  SELECT up.procedure_id, 'user', f.owner_id, 'editor', f.owner_id, f.created_ms
  FROM up JOIN folders f ON f.id = up.folder_id
  WHERE f.owner_id != up.procedure_owner
)
INSERT INTO grants (id, resource_type, resource_id, subject_kind, subject_id, role, created_by, created_ms)
SELECT lower(hex(randomblob(16))), 'procedure', procedure_id, subject_kind, subject_id,
       MIN(role), -- 'editor' sorts before 'viewer'
       MIN(created_by), MIN(created_ms)
FROM given
GROUP BY procedure_id, subject_kind, subject_id
ON CONFLICT (resource_type, resource_id, subject_kind, subject_id) DO UPDATE SET role = MIN(grants.role, excluded.role);

UPDATE procedures SET folder_id = NULL WHERE folder_id IS NOT NULL;
UPDATE folders SET inactive = 1 WHERE inactive = 0;
