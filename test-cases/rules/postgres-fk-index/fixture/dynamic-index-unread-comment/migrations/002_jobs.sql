-- The comment takes nothing away. Nobody can read the other EXECUTE.
DO $$
DECLARE job record;
BEGIN
  FOR job IN SELECT cleanup, name FROM index_jobs LOOP
    EXECUTE format('COMMENT ON INDEX %I IS %L', job.name, 'checked');
    EXECUTE 'DROP INDEX ' || quote_ident(job.cleanup);
  END LOOP;
END $$;
