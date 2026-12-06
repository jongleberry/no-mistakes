VACUUM (VERBOSE) events;
PERFORM pg_sleep(1);
DO $$ BEGIN PERFORM pg_sleep(2); END $$;
