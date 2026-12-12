-- The serial numbers (or lot) a run that makes something was given when it started, as JSON
-- [{part_id, name, ipn, serials, lot}], so the run page can show them before it's finished.
-- The Workspace DO holds the reservation itself; this is the copy the run page reads.
ALTER TABLE runs ADD COLUMN reserved TEXT;
