-- Nobody can read what the second EXECUTE runs. It can drop an index.
DO $$
DECLARE job record;
BEGIN
  FOR job IN SELECT cleanup, built, final FROM index_jobs LOOP
    EXECUTE format('ALTER INDEX %I RENAME TO %I', job.built, job.final);
    EXECUTE job.cleanup;
  END LOOP;
END $$;
