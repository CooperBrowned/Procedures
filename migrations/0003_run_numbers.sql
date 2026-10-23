-- RUN-03a: runs are numbered 1, 2, 3… within their procedure, in the order they were created.
ALTER TABLE runs ADD COLUMN number INTEGER;

UPDATE runs SET number = (
  SELECT COUNT(*) FROM runs r2
  WHERE r2.procedure_id = runs.procedure_id
    AND (r2.created_ms < runs.created_ms OR (r2.created_ms = runs.created_ms AND r2.id <= runs.id))
);

CREATE UNIQUE INDEX runs_number ON runs(procedure_id, number);

-- A run's number never changes.
CREATE TRIGGER runs_number_fixed
BEFORE UPDATE OF number ON runs
WHEN OLD.number IS NOT NULL AND NEW.number IS NOT OLD.number
BEGIN
  SELECT RAISE(ABORT, 'run numbers never change');
END;
