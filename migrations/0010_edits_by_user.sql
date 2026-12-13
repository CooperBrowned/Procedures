-- UI-09: Home lists what each person edited last.
CREATE INDEX IF NOT EXISTS edits_by_user ON edits(user_id, kind, ms);
