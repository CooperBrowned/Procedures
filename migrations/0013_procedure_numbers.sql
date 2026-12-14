-- v0.3 (PROC-04, RUN-03b): procedures are numbered like parts (`P00001A`), from their
-- workspace's part counter, which lives in the workspace's Durable Object. So this only makes
-- room: the workspace numbers its procedures (oldest first) the first time they're listed or
-- opened. A run is its procedure revision's number and its run number (`P00001A RN3`), so
-- runs need nothing new.
ALTER TABLE procedures ADD COLUMN code TEXT;      -- `P00001`, without a revision
ALTER TABLE procedures ADD COLUMN number INTEGER; -- the counter value, for bare-number search
-- Numbers it had in workspaces it was moved out of (WS-10), so old labels and searches find it.
ALTER TABLE procedures ADD COLUMN former_codes TEXT NOT NULL DEFAULT '[]';
CREATE INDEX procedures_number ON procedures(workspace_id, number);
CREATE INDEX procedures_unnumbered ON procedures(workspace_id) WHERE code IS NULL;
