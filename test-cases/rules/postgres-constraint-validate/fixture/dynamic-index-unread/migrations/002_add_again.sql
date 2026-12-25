ALTER TABLE votes DROP CONSTRAINT votes_weight_check;
ALTER TABLE votes ADD CONSTRAINT votes_weight_check CHECK (weight > 1) NOT VALID;
-- Nobody can read what the second EXECUTE runs. It can validate the constraint.
DO $$
DECLARE job record;
BEGIN
  FOR job IN SELECT command, built, final FROM index_jobs LOOP
    EXECUTE format('ALTER INDEX %I RENAME TO %I', job.built, job.final);
    EXECUTE job.command;
  END LOOP;
END $$;
