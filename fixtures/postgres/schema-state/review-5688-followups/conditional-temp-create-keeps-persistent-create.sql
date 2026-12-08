DO $$ BEGIN
  IF current_setting('app.mode', true) = 'legacy' THEN
    CREATE TEMP TABLE scratch (x int);
  END IF;
END $$;
