-- M3: sharing and access requests (SHR-04).

ALTER TABLE access_requests ADD COLUMN resolved_by TEXT REFERENCES users(id);
ALTER TABLE access_requests ADD COLUMN resolution TEXT CHECK (resolution IN ('granted_viewer', 'granted_editor', 'dismissed'));

-- One open request per person per item; owners list their open requests.
CREATE UNIQUE INDEX access_requests_one_open ON access_requests(resource_type, resource_id, requester_id) WHERE resolved_ms IS NULL;

-- Email grants are stored lowercased so lookups can use the index.
UPDATE grants SET subject_id = lower(subject_id) WHERE subject_kind = 'email';

-- Shared-with-me and search scan grants by subject.
CREATE INDEX IF NOT EXISTS grants_subject_resource ON grants(subject_kind, subject_id, resource_type);
