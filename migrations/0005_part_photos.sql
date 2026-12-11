-- PART-04: part photos. An image uploaded to a workspace's parts is visible to that
-- workspace's members (IMG-07), as image_refs does for procedures.
CREATE TABLE image_ws_refs (
  sha256        TEXT NOT NULL REFERENCES images(sha256),
  workspace_id  TEXT NOT NULL REFERENCES workspaces(id),
  PRIMARY KEY (sha256, workspace_id)
);
CREATE INDEX image_ws_refs_workspace ON image_ws_refs(workspace_id);
